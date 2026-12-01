#!/usr/bin/env python3
"""Fail-closed local publication preflight for one exact VØXSTEN commit.

The preflight resolves a local ref to a commit, inspects only that commit's
tracked tree, and asks a pinned Gitleaks to scan that commit and its ancestors
(``git log <sha>``). It never fetches, never contacts a remote, and never
scans unrelated refs.

Output is a single JSON object containing only the resolved commit, a result
state, and violation entries made of a rule/category label plus a safe
repository-relative path. Scanner stdout/stderr, match values, secrets and
scanner report contents are never printed.

Exit codes: 0 pass, 1 prohibited content, 2 blocked (cannot certify).
"""
from __future__ import annotations

import argparse
import json
import os
import posixpath
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path, PurePosixPath

PINNED_GITLEAKS_VERSION = '8.24.3'
DEFAULT_MAX_BLOB_BYTES = 8 * 1024 * 1024
PUBLIC_FIXTURE_MAX_BYTES = 256 * 1024
GIT_TIMEOUT_SECONDS = 60
SCANNER_VERSION_TIMEOUT_SECONDS = 30
SCANNER_TIMEOUT_SECONDS = 300
MAX_VIOLATIONS = 200
MAX_PATH_LENGTH = 1024
COMMIT_PATTERN = re.compile(r'^[0-9a-f]{40}(?:[0-9a-f]{24})?$')
RULE_PATTERN = re.compile(r'^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$')
CONTROL_CHARACTERS = re.compile(r'[\x00-\x1f\x7f]')
VERSION_PATTERN = re.compile(r'(\d+\.\d+\.\d+)')

SCANNER_CONFIG_NAMES = frozenset({
    'gitleaks.toml', '.gitleaks.toml', '.gitleaksignore',
})
# Tool-default rules only; local config discovery is defeated by --config.
SCANNER_CONFIG_CONTENT = '[extend]\nuseDefault = true\n'
KEYSTORE_EXTENSIONS = frozenset({
    '.jks', '.keystore', '.p12', '.pfx', '.p8', '.bks',
})
SCM_DIRECTORY_COMPONENTS = frozenset({'.git', '.svn', '.hg', '.bzr'})
SCM_ROOT_FILENAMES = frozenset({
    'packed-refs', 'orig_head', 'fetch_head', 'merge_head', 'merge_msg',
    'merge_rr', 'shallow', 'grafts', 'commondir',
})
SCM_PACK_SUFFIXES = frozenset({'.pack', '.idx', '.bitmap', '.keep', '.rev'})
# Local profile/history stores; any committed database is a leak surface.
DATABASE_EXTENSIONS = frozenset({
    '.sqlite', '.sqlite3', '.sqlitedb', '.sqlite-wal', '.sqlite-shm',
    '.db', '.db3', '.db-wal', '.db-shm', '.db-journal', '.mdb', '.accdb',
    '.dbf', '.realm', '.fdb', '.fbk', '.ldb',
})
CREDENTIAL_NAMES = frozenset({
    '.env', '.netrc', '.npmrc', '.pypirc', '.pgpass', 'key.properties',
    'credentials', 'credentials.json', 'secrets', 'secrets.json',
    'secrets.yaml', 'secrets.yml', 'secrets.toml',
    'id_rsa', 'id_dsa', 'id_ecdsa', 'id_ed25519',
})
CREDENTIAL_EXTENSIONS = frozenset({'.pem', '.key'})
PUBLIC_ENV_SUFFIXES = frozenset({
    '.env.example', '.env.sample', '.env.template', '.env.test', '.env.ci',
})
LOG_EXTENSIONS = frozenset({'.log'})
ARCHIVE_EXTENSIONS = frozenset({
    '.exe', '.msi', '.msix', '.dll', '.so', '.dylib', '.wasm',
    '.appimage', '.dmg', '.pkg', '.deb', '.rpm', '.apk', '.aab', '.ipa',
    '.jar', '.war', '.class', '.zip', '.7z', '.rar', '.tar', '.gz',
    '.tgz', '.xz', '.bz2', '.zst', '.iso', '.cab',
})
# Public fixtures may ship small data archives, never native executables.
FIXTURE_ARCHIVE_EXTENSIONS = frozenset({'.zip', '.tar', '.gz', '.tgz'})
MODEL_EXTENSIONS = frozenset({
    '.onnx', '.ort', '.pt', '.pth', '.ptl', '.ckpt', '.safetensors',
    '.gguf', '.tflite', '.mlmodel', '.npz', '.h5', '.keras',
})

STRIPPED_GIT_ENV = frozenset({
    'GIT_DIR', 'GIT_WORK_TREE', 'GIT_COMMON_DIR', 'GIT_INDEX_FILE',
    'GIT_OBJECT_DIRECTORY', 'GIT_ALTERNATE_OBJECT_DIRECTORIES',
    'GIT_NAMESPACE', 'GIT_REPLACE_REF_BASE', 'GIT_NO_REPLACE_OBJECTS',
    'GIT_GRAFT_FILE', 'GIT_SHALLOW_FILE', 'GIT_CONFIG', 'GIT_CONFIG_COUNT',
    'GIT_CONFIG_PARAMETERS', 'GIT_CONFIG_GLOBAL', 'GIT_CONFIG_SYSTEM',
    'GIT_CONFIG_NOSYSTEM', 'GIT_ATTR_NOSYSTEM', 'GIT_CEILING_DIRECTORIES',
    'GIT_DISCOVERY_ACROSS_FILESYSTEM', 'GIT_DEFAULT_HASH',
})
STRIPPED_ENV_PREFIXES = ('GIT_CONFIG_KEY_', 'GIT_CONFIG_VALUE_', 'GITLEAKS_')


class PreflightError(Exception):
    """Internal failure mapped to a safe category; messages are never printed."""

    def __init__(self, category: str):
        super().__init__(category)
        self.category = category


def _environment() -> dict[str, str]:
    """Hermetic environment: no inherited repository overrides or Gitleaks config."""
    environment = {
        key: value
        for key, value in os.environ.items()
        if key not in STRIPPED_GIT_ENV
        and not key.upper().startswith(STRIPPED_ENV_PREFIXES)
    }
    environment['GIT_TERMINAL_PROMPT'] = '0'
    environment['GIT_OPTIONAL_LOCKS'] = '0'
    # Controlled git config: neither system nor user files may alter the view.
    environment['GIT_CONFIG_NOSYSTEM'] = '1'
    environment['GIT_CONFIG_GLOBAL'] = os.devnull
    environment['GIT_CONFIG_SYSTEM'] = os.devnull
    environment['GIT_ATTR_NOSYSTEM'] = '1'
    return environment


def _git(repo: Path, *arguments: str) -> subprocess.CompletedProcess:
    try:
        return subprocess.run(
            ['git', '-C', str(repo), *arguments],
            check=False, capture_output=True, timeout=GIT_TIMEOUT_SECONDS,
            env=_environment(),
        )
    except (OSError, subprocess.SubprocessError):
        raise PreflightError('git_error') from None


def _resolve_commit(repo: Path, ref: str) -> str:
    inside = _git(repo, 'rev-parse', '--git-dir')
    if inside.returncode != 0:
        raise PreflightError('git_error')
    resolved = _git(repo, 'rev-parse', '--verify', '--end-of-options',
                    f'{ref}^{{commit}}')
    if resolved.returncode != 0:
        raise PreflightError('ref_unresolved')
    commit = resolved.stdout.decode('ascii', 'replace').strip()
    if not COMMIT_PATTERN.match(commit):
        raise PreflightError('ref_unresolved')
    kind = _git(repo, 'cat-file', '-t', commit)
    if kind.returncode != 0 or kind.stdout.strip() != b'commit':
        raise PreflightError('ref_unresolved')
    return commit


def _fixture_path(path: str) -> bool:
    return 'fixtures' in PurePosixPath(path).parts


def _safe_fixture(path: str, size: int | None) -> bool:
    """Public, size-bounded test fixtures are the only binary exception."""
    return (_fixture_path(path)
            and size is not None
            and 0 <= size <= PUBLIC_FIXTURE_MAX_BYTES)


def _versioned_native_suffix(lowered: str) -> bool:
    return bool(re.search(r'\.(?:so|dylib|dll)(?:\.\d+)+$', lowered))


def _classify(path: str, size: int | None) -> set[str]:
    parts = PurePosixPath(path).parts
    name = parts[-1] if parts else path
    lowered = name.casefold()
    suffix = PurePosixPath(lowered).suffix
    categories: set[str] = set()

    if parts and parts[0] == 'state':
        categories.add('tracked_state')

    for component in parts[:-1]:
        if component.casefold() == 'logs':
            categories.add('log_artifact')
    if suffix in LOG_EXTENSIONS:
        categories.add('log_artifact')

    if lowered.startswith('keystore') or suffix in KEYSTORE_EXTENSIONS:
        categories.add('keystore_material')

    public_env = lowered in PUBLIC_ENV_SUFFIXES
    if not public_env and (
            lowered in CREDENTIAL_NAMES
            or suffix in CREDENTIAL_EXTENSIONS
            or (lowered.startswith('service-account') and suffix == '.json')
            or lowered.startswith('.env.')):
        categories.add('credential_material')

    native_or_archive = suffix in ARCHIVE_EXTENSIONS or _versioned_native_suffix(lowered)
    fixture_data_archive = (suffix in FIXTURE_ARCHIVE_EXTENSIONS
                            and _safe_fixture(path, size))
    if native_or_archive and not fixture_data_archive:
        categories.add('executable_archive')

    if suffix in MODEL_EXTENSIONS and not _safe_fixture(path, size):
        categories.add('model_weights')
    if (parts and parts[0] == 'models' and lowered != 'readme.md'
            and not _safe_fixture(path, size)):
        categories.add('model_weights')

    if len(parts) == 1 and lowered in SCANNER_CONFIG_NAMES:
        categories.add('scanner_config_override')

    scm_metadata = (
        any(component.casefold() in SCM_DIRECTORY_COMPONENTS
            or component == 'CVS' for component in parts[:-1])
        or suffix in SCM_PACK_SUFFIXES
        or (len(parts) == 1 and lowered in SCM_ROOT_FILENAMES)
    )
    if scm_metadata:
        categories.add('scm_artifact')
    elif suffix in DATABASE_EXTENSIONS:
        categories.add('database_profile_artifact')

    return categories


def _tree_violations(repo: Path, commit: str,
                     max_blob_bytes: int) -> set[tuple[str, str, str | None]]:
    listing = _git(repo, 'ls-tree', '-r', '-l', '-z', commit)
    if listing.returncode != 0:
        raise PreflightError('git_error')

    violations: set[tuple[str, str, str | None]] = set()
    for entry in listing.stdout.split(b'\0'):
        if not entry:
            continue
        try:
            metadata, raw_path = entry.split(b'\t', 1)
            mode, kind, _object, raw_size = metadata.decode('ascii').split()
        except (ValueError, UnicodeDecodeError):
            raise PreflightError('git_error') from None
        path = raw_path.decode('utf-8', 'replace')
        if not path:
            raise PreflightError('git_error')

        if mode == '160000' or kind == 'commit':
            violations.add(('gitlink_dependency', path, None))
            continue
        if kind != 'blob':
            continue
        try:
            size = int(raw_size)
        except ValueError:
            raise PreflightError('git_error') from None

        for category in _classify(path, size):
            violations.add((category, path, None))
        if size > max_blob_bytes:
            violations.add(('large_blob', path, None))
    return violations


def _resolve_scanner(scanner: str | None) -> str | None:
    if scanner is None:
        return shutil.which('gitleaks')
    if '/' in scanner or '\\' in scanner:
        path = Path(scanner)
        if path.is_file() and os.access(path, os.X_OK):
            return str(path)
        return None
    return shutil.which(scanner)


def _safe_relative_path(value: object) -> str | None:
    if not isinstance(value, str) or not value or len(value) > MAX_PATH_LENGTH:
        return None
    if CONTROL_CHARACTERS.search(value):
        return None
    candidate = posixpath.normpath(value.replace('\\', '/'))
    if candidate in ('', '.', '..'):
        return None
    if candidate.startswith(('../', '/')) or '..' in PurePosixPath(candidate).parts:
        return None
    if re.match(r'^[A-Za-z]:', candidate):
        return None
    return candidate


def _git_path(repo: Path, name: str) -> Path:
    result = _git(repo, 'rev-parse', '--git-path', name)
    if result.returncode != 0:
        raise PreflightError('git_error')
    value = result.stdout.decode('utf-8', 'replace').strip()
    if not value:
        raise PreflightError('git_error')
    candidate = Path(value)
    return candidate if candidate.is_absolute() else repo / candidate


def _nonempty_file(path: Path) -> bool:
    try:
        return path.is_file() and path.stat().st_size > 0
    except OSError:
        return False


def _assert_original_history(repo: Path) -> None:
    """Refuse any view that is shallow, grafted or rewritten by replace refs."""
    shallow = _git(repo, 'rev-parse', '--is-shallow-repository')
    if shallow.returncode != 0:
        raise PreflightError('git_error')
    flag = shallow.stdout.strip()
    if flag not in (b'true', b'false'):
        raise PreflightError('git_error')
    if flag == b'true' or _nonempty_file(_git_path(repo, 'shallow')):
        raise PreflightError('shallow_history')
    if _nonempty_file(_git_path(repo, 'info/grafts')):
        raise PreflightError('graft_history')
    replace = _git(repo, 'for-each-ref', '--count=1',
                   '--format=%(refname)', 'refs/replace/')
    if replace.returncode != 0:
        raise PreflightError('git_error')
    if replace.stdout.strip():
        raise PreflightError('replace_objects')


def _worktree_suppression(repo: Path) -> bool:
    """Local Gitleaks config/ignore files can only suppress; never scan under them."""
    try:
        with os.scandir(repo) as entries:
            for entry in entries:
                if entry.name.casefold() not in SCANNER_CONFIG_NAMES:
                    continue
                try:
                    if entry.is_file():
                        return True
                except OSError:
                    return True
    except OSError:
        return False
    return False


def _scanner_findings(repo: Path, commit: str,
                      scanner: str | None) -> set[tuple[str, str, str | None]]:
    binary = _resolve_scanner(scanner)
    if binary is None:
        raise PreflightError('scanner_unavailable')

    try:
        version = subprocess.run(
            [binary, 'version'], check=False, capture_output=True,
            timeout=SCANNER_VERSION_TIMEOUT_SECONDS, env=_environment(),
        )
    except (OSError, subprocess.SubprocessError):
        raise PreflightError('scanner_unavailable') from None
    if version.returncode != 0:
        raise PreflightError('scanner_unavailable')
    match = VERSION_PATTERN.search(version.stdout.decode('utf-8', 'replace'))
    if not match or match.group(1) != PINNED_GITLEAKS_VERSION:
        raise PreflightError('scanner_version_mismatch')

    with tempfile.TemporaryDirectory(prefix='voxsten-publication-preflight-') as directory:
        report_path = Path(directory) / 'gitleaks.json'
        config_path = Path(directory) / 'default-gitleaks.toml'
        config_path.write_text(SCANNER_CONFIG_CONTENT, encoding='ascii')
        ignore_dir = Path(directory) / 'ignore'
        ignore_dir.mkdir()
        command = [
            binary, 'git',
            # Precedence 1 beats (target path)/.gitleaks.toml discovery; the
            # content is the tool's own default rule set, nothing else.
            '--config', str(config_path),
            '--gitleaks-ignore-path', str(ignore_dir),
            '--ignore-gitleaks-allow',
            '--no-banner',
            '--redact=100',
            '--report-format', 'json',
            '--report-path', str(report_path),
            # -m includes merge-commit diffs, which plain `git log -p` omits.
            '--log-opts', f'{commit} -m',
            str(repo.resolve()),
        ]
        try:
            scan = subprocess.run(
                command, check=False, capture_output=True,
                timeout=SCANNER_TIMEOUT_SECONDS, env=_environment(),
                cwd=directory,
            )
        except (OSError, subprocess.SubprocessError):
            raise PreflightError('scanner_error') from None
        if scan.returncode not in (0, 1):
            raise PreflightError('scanner_error')
        try:
            report = json.loads(report_path.read_text(encoding='utf-8'))
        except (OSError, ValueError):
            raise PreflightError('scanner_error') from None
        if not isinstance(report, list):
            raise PreflightError('scanner_error')
        if scan.returncode == 0 and report:
            raise PreflightError('scanner_error')
        if scan.returncode == 1 and not report:
            raise PreflightError('scanner_error')

        findings: set[tuple[str, str, str | None]] = set()
        finding_commits: set[str] = set()
        for item in report:
            if not isinstance(item, dict):
                raise PreflightError('scanner_error')
            rule = item.get('RuleID')
            path = _safe_relative_path(item.get('File'))
            commit_value = item.get('Commit')
            if not isinstance(rule, str) or not RULE_PATTERN.match(rule):
                raise PreflightError('scanner_error')
            if path is None:
                raise PreflightError('scanner_error')
            # Commit proof is mandatory: a finding without a commit is unusable.
            if (not isinstance(commit_value, str)
                    or not COMMIT_PATTERN.match(commit_value)):
                raise PreflightError('scanner_error')
            finding_commits.add(commit_value)
            findings.add(('secret_finding', path, rule))

    for finding_commit in finding_commits:
        ancestry = _git(repo, 'merge-base', '--is-ancestor',
                        finding_commit, commit)
        if ancestry.returncode != 0:
            raise PreflightError('scanner_error')
    return findings


def _sorted_violations(violations):
    return sorted(violations, key=lambda item: (
        item[0], item[1] or '', item[2] or ''))


def _payload(commit: str, result: str, violations,
             blocker: str | None = None) -> dict:
    ordered = _sorted_violations(violations)
    truncated = len(ordered) > MAX_VIOLATIONS
    items = [
        {'category': category, 'path': path, **({'rule': rule} if rule else {})}
        for category, path, rule in ordered[:MAX_VIOLATIONS]
    ]
    if truncated:
        items.append({'category': 'violations_truncated'})
    if blocker:
        items.append({'category': blocker})
    return {'commit': commit, 'result': result, 'violations': items}


def run_preflight(repo: Path, ref: str, scanner: str | None,
                  max_blob_bytes: int) -> tuple[dict, int]:
    try:
        commit = _resolve_commit(repo, ref)
    except PreflightError as error:
        return _payload('', 'blocked', (), error.category), 2

    try:
        _assert_original_history(repo)
    except PreflightError as error:
        return _payload(commit, 'blocked', (), error.category), 2

    violations: set[tuple[str, str, str | None]] = set()
    try:
        violations |= _tree_violations(repo, commit, max_blob_bytes)
    except PreflightError as error:
        return _payload(commit, 'blocked', (), error.category), 2

    if _worktree_suppression(repo):
        # Tracked config is prohibited content (fail); an untracked one means the
        # scanner cannot be trusted, so nothing is certified (blocked).
        if any(category == 'scanner_config_override'
               for category, _path, _rule in violations):
            return _payload(commit, 'fail', violations), 1
        return _payload(commit, 'blocked', violations,
                        'scanner_suppression_file'), 2

    try:
        violations |= _scanner_findings(repo, commit, scanner)
        blocker = None
    except PreflightError as error:
        blocker = error.category

    if blocker:
        return _payload(commit, 'blocked', violations, blocker), 2
    result = 'fail' if violations else 'pass'
    return _payload(commit, result, violations), (1 if violations else 0)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description='Fail-closed local publication preflight for one exact commit.',
    )
    parser.add_argument('--repo', default='.',
                        help='local Git worktree (default: current directory)')
    parser.add_argument('--ref', default='HEAD',
                        help='local ref or commit to certify (default: HEAD)')
    parser.add_argument('--gitleaks',
                        help='pinned Gitleaks executable (default: PATH lookup)')
    parser.add_argument('--max-blob-bytes', type=int,
                        default=DEFAULT_MAX_BLOB_BYTES,
                        help=f'large-blob threshold (default: {DEFAULT_MAX_BLOB_BYTES})')
    arguments = parser.parse_args(argv)
    if arguments.max_blob_bytes < 0:
        parser.error('--max-blob-bytes must be non-negative')

    try:
        payload, exit_code = run_preflight(
            Path(arguments.repo), arguments.ref, arguments.gitleaks,
            arguments.max_blob_bytes,
        )
    except Exception:  # noqa: BLE001 - fail closed on any unexpected error
        payload, exit_code = (
            _payload('', 'blocked', (), 'internal_error'), 2)
    sys.stdout.write(json.dumps(payload, ensure_ascii=False) + '\n')
    return exit_code


if __name__ == '__main__':
    sys.exit(main())