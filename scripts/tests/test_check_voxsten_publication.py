"""Synthetic contract tests for scripts/check_voxsten_publication.py.

Every repository, commit, blob and scanner executable in this module is a
disposable fixture created under a temporary directory. The Gitleaks stand-in
is a local script that only writes a controlled JSON report; no real
credential file, remote, network call, release workflow or live security scan
is involved. Placeholder strings are deliberately fake.
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path, PurePosixPath

HERE = Path(__file__).resolve().parent
SCRIPT = HERE.parent / 'check_voxsten_publication.py'
PINNED_GITLEAKS_VERSION = '8.24.3'

STUB = '''#!/usr/bin/env python3
import json
import os
import sys
from pathlib import Path

state_path = os.environ['STUB_STATE']
argv = sys.argv[1:]
state = {
    'argv': argv,
    'cwd': os.getcwd(),
    'env': {key: value for key, value in os.environ.items()
            if key.startswith('GIT_') or key.startswith('GITLEAKS_')},
}
Path(state_path).write_text(json.dumps(state), encoding='utf-8')

if argv in (['version'], ['--version']):
    print(os.environ.get('STUB_VERSION', '8.24.3'))
    raise SystemExit(0)

mode = os.environ.get('STUB_MODE', 'clean')
if mode == 'error':
    sys.stderr.write('STUB-RAW-SCANNER-ERROR-MARKER\\n')
    raise SystemExit(7)

report = None
for index, value in enumerate(argv):
    if value == '--report-path' and index + 1 < len(argv):
        report = argv[index + 1]
    elif value.startswith('--report-path='):
        report = value.split('=', 1)[1]
if mode == 'missing-report':
    raise SystemExit(0)
if report is None:
    sys.stderr.write('stub: report path missing\\n')
    raise SystemExit(7)
if mode == 'empty-report-failure':
    Path(report).write_text('[]', encoding='utf-8')
    raise SystemExit(1)

findings = json.loads(os.environ.get('STUB_FINDINGS', '[]'))
if findings:
    print('STUB-RAW-FINDING-MARKER ' + os.environ.get('STUB_RAW_SECRET', 'STUB-FAKE-SECRET'))
if mode == 'garbage':
    Path(report).write_text('not-json', encoding='utf-8')
    raise SystemExit(0)
Path(report).write_text(json.dumps(findings), encoding='utf-8')
raise SystemExit(1 if findings else 0)
'''


class SyntheticRepo:
    """Minimal disposable Git repository; never touches a real checkout."""

    def __init__(self, root: Path):
        self.root = root
        self.root.mkdir(parents=True, exist_ok=True)
        self.git('init', '-q')
        self.git('config', 'user.name', 'Synthetic Fixture')
        self.git('config', 'user.email', 'fixture@example.invalid')
        self.git('config', 'commit.gpgsign', 'false')

    def git(self, *args, check=True):
        result = subprocess.run(
            ['git', '-C', str(self.root), *args],
            check=False, capture_output=True, text=True, timeout=60,
        )
        if check and result.returncode != 0:
            raise AssertionError(
                f'fixture git {args} failed: {result.stderr.strip()}'
            )
        return result

    def write(self, relative: str, data: bytes | str = b'fixture\n'):
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(data, str):
            data = data.encode('utf-8')
        path.write_bytes(data)

    def commit(self, message='synthetic fixture commit'):
        self.git('add', '-A')
        self.git('commit', '-q', '-m', message)
        return self.head()

    def head(self) -> str:
        return self.git('rev-parse', 'HEAD').stdout.strip()


class PreflightContractTest(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory(prefix='voxsten-preflight-test-')
        self.root = Path(self._tmp.name)
        self.repo = SyntheticRepo(self.root / 'repo')
        self.stub = self.root / 'stub-gitleaks.py'
        self.stub.write_text(STUB, encoding='ascii')
        self.stub.chmod(0o755)
        self.state_path = self.root / 'stub-state.json'

    def tearDown(self):
        self._tmp.cleanup()

    # -- helpers ---------------------------------------------------------
    def clean_repo(self) -> str:
        self.repo.write('README.md', '# synthetic fixture\n')
        self.repo.write('src/app.py', 'print("fixture")\n')
        return self.repo.commit()

    def scan(self, *extra, scanner=None, env=None, repo=None):
        target = Path(repo) if repo is not None else self.repo.root
        command = [sys.executable, str(SCRIPT), '--repo', str(target)]
        if scanner is not False:
            command += ['--gitleaks', str(scanner or self.stub)]
        command += list(extra)
        full_env = dict(os.environ)
        full_env.update({
            'STUB_STATE': str(self.state_path),
            'STUB_VERSION': PINNED_GITLEAKS_VERSION,
            'STUB_FINDINGS': '[]',
            'STUB_MODE': 'clean',
        })
        if env:
            full_env.update(env)
        result = subprocess.run(
            command, check=False, capture_output=True, text=True,
            timeout=120, env=full_env,
        )
        payload = json.loads(result.stdout) if result.stdout.strip() else {}
        return result, payload

    def assert_schema(self, payload):
        self.assertIsInstance(payload, dict)
        self.assertLessEqual(set(payload), {'commit', 'result', 'violations'})
        self.assertIn(payload.get('result'), {'pass', 'fail', 'blocked'})
        self.assertIsInstance(payload.get('violations'), list)
        for violation in payload['violations']:
            self.assertIsInstance(violation, dict)
            self.assertLessEqual(set(violation), {'category', 'path', 'rule'})
            self.assertIn('category', violation)
            if 'path' in violation:
                path = violation['path']
                self.assertIsInstance(path, str)
                self.assertFalse(path.startswith('/'))
                self.assertNotIn('..', PurePosixPath(path).parts)
        self.assertIsInstance(payload.get('commit'), str)

    def categories(self, payload):
        return {item['category'] for item in payload['violations']}

    def violation_set(self, payload):
        return {(item['category'], item.get('path'))
                for item in payload['violations']}

    # -- exact commit and scanner semantics ------------------------------
    def test_clean_commit_passes_with_minimal_output(self):
        sha = self.clean_repo()
        result, payload = self.scan()
        self.assert_schema(payload)
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertEqual(payload['commit'], sha)
        self.assertEqual(payload['result'], 'pass')
        self.assertEqual(payload['violations'], [])

    def test_scanner_receives_only_the_resolved_commit(self):
        sha = self.clean_repo()
        result, _payload = self.scan()
        self.assertEqual(result.returncode, 0)
        state = json.loads(self.state_path.read_text(encoding='utf-8'))
        argv = state['argv']
        self.assertEqual(argv[0], 'git')
        self.assertNotIn('--source', argv)
        self.assertEqual(argv[-1], str(self.repo.root.resolve()))
        # An explicit repo path keeps the target independent of the cwd.
        self.assertNotEqual(Path(state['cwd']).resolve(),
                            self.repo.root.resolve())
        log_opts = argv[argv.index('--log-opts') + 1]
        self.assertEqual(log_opts, f'{sha} -m')  # merge diffs are covered
        self.assertIn('--redact=100', argv)
        self.assertIn('--no-banner', argv)
        # Tool-default config, inline suppression disabled, ignore file pinned.
        config_path = Path(argv[argv.index('--config') + 1])
        self.assertFalse(self.repo.root.resolve() in config_path.resolve().parents)
        self.assertIn('--ignore-gitleaks-allow', argv)
        ignore_path = Path(argv[argv.index('--gitleaks-ignore-path') + 1])
        self.assertFalse(self.repo.root.resolve() in ignore_path.resolve().parents)
        joined = ' '.join(argv)
        self.assertNotIn('--all', joined)
        self.assertNotIn('refs/remotes', joined)
        self.assertNotIn('refs/heads', joined)
        self.assertNotIn('--no-merges', joined)

    def test_unresolved_ref_is_blocked(self):
        self.clean_repo()
        result, payload = self.scan('--ref', 'refs/heads/does-not-exist')
        self.assert_schema(payload)
        self.assertEqual(result.returncode, 2)
        self.assertEqual(payload['result'], 'blocked')
        self.assertIn('ref_unresolved', self.categories(payload))
        self.assertEqual(payload['commit'], '')

    def test_untracked_credentials_and_remote_refs_are_ignored(self):
        base = self.clean_repo()
        self.repo.write('state/STATUS.md', 'local fixture state\n')
        unrelated = self.repo.commit('unrelated state fixture')
        self.repo.git('update-ref', 'refs/remotes/upstream/main', unrelated)
        self.repo.git('reset', '--hard', base)
        self.repo.write('.env', 'SYNTHETIC_PLACEHOLDER=1\n')

        result, payload = self.scan()
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertEqual(payload['commit'], base)
        self.assertEqual(payload['result'], 'pass')
        self.assertEqual(payload['violations'], [])
        self.assertNotIn(unrelated, result.stdout)

    # -- prohibited tracked path classes --------------------------------
    def test_tracked_state_directory_is_rejected(self):
        self.clean_repo()
        self.repo.write('state/STATUS.md', 'local fixture state\n')
        self.repo.write('state/runs/00/result.json', '{}\n')
        self.repo.commit()
        result, payload = self.scan()
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertEqual(payload['result'], 'fail')
        self.assertIn(('tracked_state', 'state/STATUS.md'),
                      self.violation_set(payload))
        self.assertIn(('tracked_state', 'state/runs/00/result.json'),
                      self.violation_set(payload))

    def test_keystore_material_is_rejected(self):
        self.clean_repo()
        for relative in ('release/app.jks', 'release/app.keystore',
                         'certs/cert.p12', 'certs/cert.pfx'):
            self.repo.write(relative, b'synthetic keystore fixture\n')
        self.repo.commit()
        result, payload = self.scan()
        self.assertEqual(result.returncode, 1)
        paths = {path for category, path in self.violation_set(payload)
                 if category == 'keystore_material'}
        self.assertEqual(paths, {'release/app.jks', 'release/app.keystore',
                                 'certs/cert.p12', 'certs/cert.pfx'})

    def test_credential_files_are_rejected(self):
        self.clean_repo()
        for relative in ('.env', '.npmrc', 'config/credentials.json',
                         'config/secrets.yml', 'keys/server.pem',
                         'android/key.properties'):
            self.repo.write(relative, 'SYNTHETIC_PLACEHOLDER=1\n')
        self.repo.commit()
        result, payload = self.scan()
        self.assertEqual(result.returncode, 1)
        paths = {path for category, path in self.violation_set(payload)
                 if category == 'credential_material'}
        self.assertEqual(paths, {'.env', '.npmrc', 'config/credentials.json',
                                 'config/secrets.yml', 'keys/server.pem',
                                 'android/key.properties'})

    def test_public_env_templates_are_allowed(self):
        self.repo.write('.env.example', 'SYNTHETIC_PLACEHOLDER=1\n')
        self.repo.write('.env.test', 'SYNTHETIC_PLACEHOLDER=1\n')
        self.repo.commit()
        result, payload = self.scan()
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertEqual(payload['violations'], [])

    def test_log_artifacts_are_rejected(self):
        self.clean_repo()
        self.repo.write('build/output.log', 'synthetic log fixture\n')
        self.repo.write('logs/app.log', 'synthetic log fixture\n')
        self.repo.commit()
        result, payload = self.scan()
        self.assertEqual(result.returncode, 1)
        paths = {path for category, path in self.violation_set(payload)
                 if category == 'log_artifact'}
        self.assertEqual(paths, {'build/output.log', 'logs/app.log'})

    def test_executable_archives_are_rejected(self):
        self.clean_repo()
        for relative in ('dist/app.exe', 'dist/installer.msi',
                         'native/libgigaam.so', 'native/libgigaam.so.1',
                         'dist/bundle.zip', 'tests/fixtures/tiny.exe'):
            self.repo.write(relative, b'synthetic binary fixture\n')
        self.repo.commit()
        result, payload = self.scan()
        self.assertEqual(result.returncode, 1)
        paths = {path for category, path in self.violation_set(payload)
                 if category == 'executable_archive'}
        self.assertEqual(paths, {'dist/app.exe', 'dist/installer.msi',
                                 'native/libgigaam.so', 'native/libgigaam.so.1',
                                 'dist/bundle.zip', 'tests/fixtures/tiny.exe'})

    def test_model_weights_are_rejected_except_readme(self):
        self.repo.write('models/README.md', '# synthetic fixture\n')
        self.repo.write('models/model.onnx', b'synthetic weights\n')
        self.repo.commit()
        result, payload = self.scan()
        self.assertEqual(result.returncode, 1)
        self.assertIn(('model_weights', 'models/model.onnx'),
                      self.violation_set(payload))
        self.assertNotIn('models/README.md',
                         {path for _, path in self.violation_set(payload)})

    def test_small_public_fixtures_are_allowed(self):
        self.repo.write('tests/fixtures/tiny.zip', b'synthetic zip\n')
        self.repo.write('tests/fixtures/tiny.onnx', b'synthetic onnx\n')
        self.repo.write('tests/fixtures/tone.wav', b'synthetic audio\n')
        self.repo.commit()
        result, payload = self.scan()
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertEqual(payload['violations'], [])

    def test_oversized_fixture_fails_fixture_exception(self):
        self.repo.write('tests/fixtures/big.onnx', b'x' * (256 * 1024 + 1))
        self.repo.commit()
        result, payload = self.scan()
        self.assertEqual(result.returncode, 1)
        self.assertIn(('model_weights', 'tests/fixtures/big.onnx'),
                      self.violation_set(payload))

    def test_large_blobs_are_detected(self):
        self.repo.write('assets/blob.bin', b'0' * 4096)
        self.repo.commit()
        result, payload = self.scan('--max-blob-bytes', '1024')
        self.assertEqual(result.returncode, 1)
        self.assertIn(('large_blob', 'assets/blob.bin'),
                      self.violation_set(payload))

    def test_gitlinks_are_detected(self):
        sha = self.clean_repo()
        self.repo.git('update-index', '--add', '--cacheinfo',
                      f'160000,{sha},vendor/external')
        self.repo.git('commit', '-q', '-m', 'synthetic gitlink')
        result, payload = self.scan()
        self.assertEqual(result.returncode, 1)
        self.assertIn(('gitlink_dependency', 'vendor/external'),
                      self.violation_set(payload))

    def test_tracked_scanner_config_override_is_rejected(self):
        self.repo.write('gitleaks.toml', '[allowlist]\n')
        self.repo.commit()
        result, payload = self.scan()
        self.assertEqual(result.returncode, 1)
        self.assertIn(('scanner_config_override', 'gitleaks.toml'),
                      self.violation_set(payload))

    # -- scanner findings and fail-closed behaviour ---------------------
    def test_secret_findings_are_redacted_to_rule_and_path(self):
        sha = self.clean_repo()
        fake = 'SYNTHETIC-FIXTURE-SECRET-9f3a'
        findings = [{
            'RuleID': 'fixture-detector',
            'File': 'src/app.py',
            'Secret': fake,
            'Match': 'synthetic-match ' + fake,
            'Commit': sha,
            'Description': 'synthetic finding',
        }]
        result, payload = self.scan(
            env={'STUB_FINDINGS': json.dumps(findings),
                 'STUB_RAW_SECRET': fake})
        self.assertNotIn(fake, result.stdout)
        self.assertNotIn(fake, result.stderr)
        self.assertNotIn('STUB-RAW-FINDING-MARKER', result.stdout)
        self.assertNotIn('STUB-RAW-FINDING-MARKER', result.stderr)
        self.assert_schema(payload)
        self.assertEqual(result.returncode, 1)
        self.assertEqual(payload['result'], 'fail')
        self.assertEqual(payload['violations'], [{
            'category': 'secret_finding',
            'path': 'src/app.py',
            'rule': 'fixture-detector',
        }])

    def test_finding_from_unrelated_commit_is_blocked(self):
        self.clean_repo()
        branch = self.repo.git('symbolic-ref', '--short', 'HEAD').stdout.strip()
        self.repo.git('checkout', '--orphan', 'unrelated')
        self.repo.write('other.txt', 'synthetic unrelated fixture\n')
        self.repo.commit('unrelated synthetic commit')
        other = self.repo.head()
        self.repo.git('checkout', '-q', branch)
        findings = [{'RuleID': 'fixture-detector', 'File': 'other.txt',
                     'Commit': other}]
        result, payload = self.scan(
            env={'STUB_FINDINGS': json.dumps(findings)})
        self.assertEqual(result.returncode, 2)
        self.assertEqual(payload['result'], 'blocked')
        self.assertIn('scanner_error', self.categories(payload))
        self.assertNotIn(other, result.stdout)

    def test_missing_scanner_fails_closed(self):
        sha = self.clean_repo()
        result, payload = self.scan(
            scanner=self.root / 'missing-gitleaks-binary')
        self.assert_schema(payload)
        self.assertEqual(result.returncode, 2)
        self.assertEqual(payload['result'], 'blocked')
        self.assertEqual(payload['commit'], sha)
        self.assertIn('scanner_unavailable', self.categories(payload))

    def test_scanner_version_mismatch_fails_closed(self):
        self.clean_repo()
        result, payload = self.scan(env={'STUB_VERSION': '8.24.2'})
        self.assertEqual(result.returncode, 2)
        self.assertEqual(payload['result'], 'blocked')
        self.assertIn('scanner_version_mismatch', self.categories(payload))

    def test_scanner_error_fails_closed_and_keeps_path_findings(self):
        self.clean_repo()
        self.repo.write('state/STATUS.md', 'local fixture state\n')
        self.repo.commit()
        result, payload = self.scan(env={'STUB_MODE': 'error'})
        self.assertNotIn('STUB-RAW-SCANNER-ERROR-MARKER', result.stdout)
        self.assertNotIn('STUB-RAW-SCANNER-ERROR-MARKER', result.stderr)
        self.assertEqual(result.returncode, 2)
        self.assertEqual(payload['result'], 'blocked')
        categories = self.categories(payload)
        self.assertIn('scanner_error', categories)
        self.assertIn('tracked_state', categories)

    def test_invalid_scanner_report_fails_closed(self):
        self.clean_repo()
        for mode in ('garbage', 'missing-report', 'empty-report-failure'):
            with self.subTest(mode=mode):
                result, payload = self.scan(env={'STUB_MODE': mode})
                self.assertEqual(result.returncode, 2)
                self.assertEqual(payload['result'], 'blocked')
                self.assertIn('scanner_error', self.categories(payload))


class DefensiveHardeningTest(PreflightContractTest):
    """Hostile-input cases around history provenance and scanner trust."""

    # -- exact original history -----------------------------------------
    def test_shallow_clone_is_blocked(self):
        self.clean_repo()
        clone = self.root / 'shallow'
        self.repo.git('clone', '-q', '--depth', '1',
                      f'file://{self.repo.root}', str(clone))
        self.assertEqual(
            subprocess.run(['git', '-C', str(clone), 'rev-parse',
                            '--is-shallow-repository'],
                           check=False, capture_output=True,
                           text=True).stdout.strip(),
            'true')
        result, payload = self.scan(repo=clone)
        self.assert_schema(payload)
        self.assertEqual(result.returncode, 2)
        self.assertEqual(payload['result'], 'blocked')
        self.assertIn('shallow_history', self.categories(payload))

    def test_replace_refs_are_blocked(self):
        sha = self.clean_repo()
        self.repo.git('checkout', '-q', '--orphan', 'benign')
        self.repo.write('README.md', '# benign view\n')
        benign = self.repo.commit('benign synthetic view')
        self.repo.git('replace', sha, benign)
        result, payload = self.scan('--ref', sha)
        self.assertEqual(result.returncode, 2)
        self.assertEqual(payload['result'], 'blocked')
        self.assertIn('replace_objects', self.categories(payload))

    def test_graft_file_is_blocked(self):
        sha = self.clean_repo()
        grafts = self.repo.root / self.repo.git(
            'rev-parse', '--git-path', 'info/grafts').stdout.strip()
        grafts.parent.mkdir(parents=True, exist_ok=True)
        grafts.write_text(f'{sha}\n', encoding='ascii')
        result, payload = self.scan()
        self.assertEqual(result.returncode, 2)
        self.assertEqual(payload['result'], 'blocked')
        self.assertIn('graft_history', self.categories(payload))

    def test_inherited_git_overrides_are_stripped(self):
        self.clean_repo()
        result, payload = self.scan(env={
            'GIT_DIR': '/nonexistent/inherited.git',
            'GIT_GRAFT_FILE': '/nonexistent/grafts',
            'GIT_SHALLOW_FILE': '/nonexistent/shallow',
            'GIT_REPLACE_REF_BASE': 'refs/evil/',
            'GIT_CONFIG_COUNT': '1',
            'GIT_CONFIG_KEY_0': 'core.fsmonitor',
            'GIT_CONFIG_VALUE_0': 'true',
            'GIT_CONFIG_GLOBAL': '/nonexistent/gitconfig',
        })
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertEqual(payload['result'], 'pass')
        state = json.loads(self.state_path.read_text(encoding='utf-8'))
        for key in ('GIT_DIR', 'GIT_GRAFT_FILE', 'GIT_SHALLOW_FILE',
                    'GIT_REPLACE_REF_BASE', 'GIT_CONFIG_COUNT',
                    'GIT_CONFIG_KEY_0', 'GIT_CONFIG_VALUE_0'):
            self.assertNotIn(key, state['env'])

    # -- local suppression / config discovery ---------------------------
    def test_worktree_suppression_files_block_the_run(self):
        self.clean_repo()
        for name in ('.gitleaksignore', '.gitleaks.toml', 'gitleaks.toml'):
            with self.subTest(name=name):
                suppression = self.repo.root / name
                suppression.write_text('[allowlist]\n', encoding='ascii')
                self.state_path.unlink(missing_ok=True)
                result, payload = self.scan()
                self.assertEqual(result.returncode, 2)
                self.assertEqual(payload['result'], 'blocked')
                self.assertIn('scanner_suppression_file',
                              self.categories(payload))
                self.assertFalse(self.state_path.exists(),
                                 'scanner must not run under local suppression')
                suppression.unlink()

    # -- findings provenance and sanitisation --------------------------
    def test_finding_without_commit_is_blocked(self):
        self.clean_repo()
        result, payload = self.scan(env={'STUB_FINDINGS': json.dumps(
            [{'RuleID': 'fixture-detector', 'File': 'src/app.py'}])})
        self.assertEqual(result.returncode, 2)
        self.assertEqual(payload['result'], 'blocked')
        self.assertIn('scanner_error', self.categories(payload))

    def test_finding_with_unsafe_labels_is_blocked(self):
        sha = self.clean_repo()
        cases = {
            'rule': {'RuleID': 'bad rule\nANSIESC', 'File': 'src/app.py',
                     'Commit': sha},
            'traversal': {'RuleID': 'fixture-detector', 'File': '../../etc/passwd',
                          'Commit': sha},
            'control-path': {'RuleID': 'fixture-detector', 'File': 'src/\x07.py',
                             'Commit': sha},
            'short-commit': {'RuleID': 'fixture-detector', 'File': 'src/app.py',
                             'Commit': sha[:12]},
        }
        for label, finding in cases.items():
            with self.subTest(case=label):
                result, payload = self.scan(
                    env={'STUB_FINDINGS': json.dumps([finding])})
                self.assertEqual(result.returncode, 2)
                self.assertEqual(payload['result'], 'blocked')
                self.assertIn('scanner_error', self.categories(payload))
                self.assertNotIn('etc/passwd', result.stdout)

    def test_duplicate_findings_are_collapsed(self):
        sha = self.clean_repo()
        finding = {'RuleID': 'fixture-detector', 'File': 'src/app.py',
                   'Commit': sha}
        result, payload = self.scan(
            env={'STUB_FINDINGS': json.dumps([finding, finding])})
        self.assertEqual(result.returncode, 1)
        self.assertEqual(len(payload['violations']), 1)

    def test_output_is_bounded_for_many_findings(self):
        sha = self.clean_repo()
        findings = [{'RuleID': 'fixture-detector', 'File': f'src/f{index}.py',
                     'Commit': sha} for index in range(300)]
        result, payload = self.scan(
            env={'STUB_FINDINGS': json.dumps(findings)})
        self.assertEqual(result.returncode, 1)
        self.assertLessEqual(len(payload['violations']), 201)
        self.assertIn('violations_truncated', self.categories(payload))
        self.assertLess(len(result.stdout), 65536)

    # -- default binary resolution --------------------------------------
    def test_default_scanner_resolution_uses_path(self):
        self.clean_repo()
        bindir = self.root / 'bin'
        bindir.mkdir()
        fake = bindir / 'gitleaks'
        fake.write_text(STUB, encoding='ascii')
        fake.chmod(0o755)
        env = {'PATH': str(bindir) + os.pathsep + os.environ.get('PATH', '')}
        result, payload = self.scan(scanner=False, env=env)
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertEqual(payload['result'], 'pass')

    # -- deny classes for SCM and profile data -------------------------
    def test_scm_and_database_artifacts_are_rejected(self):
        self.clean_repo()
        for relative in ('.svn/wc.db', 'vendor/objects/a.pack',
                         '.hg/store/00changelog.i'):
            self.repo.write(relative, b'synthetic scm fixture\n')
        for relative in ('history.sqlite', 'profiles/profile.db',
                         'db/app.fdb', 'cache/app.sqlite-wal',
                         'tests/fixtures/tiny.sqlite'):
            self.repo.write(relative, b'synthetic database fixture\n')
        self.repo.commit()
        result, payload = self.scan()
        self.assertEqual(result.returncode, 1)
        scm = {path for category, path in self.violation_set(payload)
               if category == 'scm_artifact'}
        self.assertEqual(scm, {'.svn/wc.db', 'vendor/objects/a.pack',
                               '.hg/store/00changelog.i'})
        database = {path for category, path in self.violation_set(payload)
                    if category == 'database_profile_artifact'}
        self.assertEqual(database, {'history.sqlite', 'profiles/profile.db',
                                    'db/app.fdb', 'cache/app.sqlite-wal',
                                    'tests/fixtures/tiny.sqlite'})


if __name__ == '__main__':
    unittest.main()