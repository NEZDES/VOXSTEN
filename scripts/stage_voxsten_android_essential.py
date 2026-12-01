#!/usr/bin/env python3
"""Stage the pinned VØXSTEN Essential model generation into the Flutter Android
asset tree, reproducibly and fail-closed.

The three Essential files (INT8 ASR, vocabulary, Silero VAD) are exactly the
pins the Windows packager ships under ``models/essential``. This tool copies
them, byte for byte, into

    <repo-root>/flutter_app/android/app/src/main/assets/models/essential/

so a following ``flutter build apk --target-platform android-arm64`` bundles
them at ``assets/models/essential/<name>`` with no Gradle change. The pins are
imported from ``package_voxsten_flutter.ESSENTIAL_MODELS`` -- one source of
truth for both the Windows package and the Android asset bundle.

Contract:
  * No downloads, no signing, no network, no profile, device or GitHub access.
  * Every staged byte is checked against its pinned byte count and SHA-256 by
    a bounded streaming copy (constant memory; never reads past the pin).
  * Byte copies are built in a scratch directory this run owns and removes: a
    unique hidden directory beside the Android ``assets`` tree (outside
    ``src/main/assets``, same filesystem), never inside the packaged assets and
    never shared with another build. No other build's scratch is deleted.
  * A directory is published only after all pinned files verify, by one atomic
    rename, so a crash never leaves a partial ``models/essential`` behind. If a
    parallel build publishes first, this run re-checks the destination and
    accepts it only when it holds exactly the verified pins; foreign content is
    never replaced.
  * The published directory must hold exactly the pinned files: one plain
    regular file per pin and nothing else. Extra files, extra directories,
    symlinks, nested trees or a pin name that is not a plain file are treated
    as "not the verified generation" and refused.
  * If the target already exists with exactly the verified pinned content the
    run is an idempotent success. If it exists with anything else the tool
    refuses and leaves the existing assets untouched (never destroys user
    files).
  * ``--verify-apk`` inspects an already-built APK with the stdlib zip reader
    and confirms the entry set under ``assets/models/essential/`` is exactly
    the pinned names (no extras, no duplicates) and every entry matches its pin
    (bounded streaming read). It can be used alone or after staging.

Exit codes: 0 success; 2 usage, staging or verification failure.
"""
import argparse
import hashlib
import os
import shutil
import sys
import tempfile
from pathlib import Path
from zipfile import BadZipFile, ZipFile

_SCRIPT_DIR = Path(__file__).resolve().parent
if str(_SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(_SCRIPT_DIR))

from package_voxsten_flutter import ESSENTIAL_MODELS, ESSENTIAL_SUBDIR

# <repo-root> relative asset root and the APK-internal prefix it maps to.
ANDROID_ASSETS_REL = Path('flutter_app/android/app/src/main/assets')
APK_ASSET_PREFIX = 'assets/' + ESSENTIAL_SUBDIR.replace(os.sep, '/')

CHUNK = 1024 * 1024
STAGING_TAG = '.essential-staging-'


class StagingError(Exception):
    """Raised for any fail-closed staging or verification problem."""


def target_directory(repo_root):
    """Return the on-disk directory the three pinned files must land in."""
    return Path(repo_root) / ANDROID_ASSETS_REL / ESSENTIAL_SUBDIR


def _hash_stream(handle, limit):
    """Hash at most ``limit`` bytes from an open binary handle (bounded)."""
    hasher = hashlib.sha256()
    read = 0
    while read < limit:
        chunk = handle.read(min(CHUNK, limit - read))
        if not chunk:
            break
        hasher.update(chunk)
        read += len(chunk)
    return read, hasher.hexdigest()


def stream_verified_copy(source, destination, expected_bytes, expected_sha):
    """Copy ``source`` to ``destination`` while verifying size and SHA-256.

    Reads in bounded chunks and never reads more than ``expected_bytes + 1``
    bytes, so a growing or swapped source cannot trigger an unbounded read.
    Bytes stream straight into ``destination`` (a staging file); the caller
    discards the whole staging tree on any failure.
    """
    hasher = hashlib.sha256()
    written = 0
    with open(source, 'rb') as src, open(destination, 'wb') as dst:
        while True:
            allowance = expected_bytes - written + 1
            if allowance <= 0:
                raise StagingError(
                    f'{source.name} grew past pinned {expected_bytes} bytes')
            chunk = src.read(min(CHUNK, allowance))
            if not chunk:
                break
            written += len(chunk)
            if written > expected_bytes:
                raise StagingError(
                    f'{source.name} grew past pinned {expected_bytes} bytes')
            dst.write(chunk)
            hasher.update(chunk)
    if written != expected_bytes:
        raise StagingError(
            f'size mismatch for {source.name}: expected {expected_bytes} bytes, '
            f'read {written}')
    digest = hasher.hexdigest()
    if digest != expected_sha:
        raise StagingError(
            f'SHA256 mismatch for {source.name}: expected {expected_sha}, '
            f'found {digest}')


def _plain_pin_names(pins):
    """Reject pin names that are not one plain file name (no paths)."""
    for name, _, _ in pins:
        if name in ('', '.', '..') or os.path.basename(name) != name:
            raise StagingError(
                f'pin name must be a plain file name, not a path: {name!r}')


def directory_matches(directory, pins=None):
    """True only if ``directory`` holds exactly the pinned files, verified.

    The entry set is checked exactly: every child must be a plain regular file
    named after one pin. Extra files, extra directories, symlinks and nested
    trees all mean "not the verified generation", so bundled strays can never
    pass as an idempotent match.
    """
    pins = ESSENTIAL_MODELS if pins is None else pins
    directory = Path(directory)
    if directory.is_symlink() or not directory.is_dir():
        return False
    expected_names = {name for name, _, _ in pins}
    try:
        with os.scandir(directory) as iterator:
            entries = list(iterator)
    except OSError:
        return False
    if len(entries) != len(expected_names):
        return False
    for entry in entries:
        if entry.name not in expected_names:
            return False
        try:
            if entry.is_symlink() or not entry.is_file(follow_symlinks=False):
                return False
        except OSError:
            return False
    for name, expected_bytes, expected_sha in pins:
        path = directory / name
        try:
            if path.stat().st_size != expected_bytes:
                return False
            with open(path, 'rb') as handle:
                read, digest = _hash_stream(handle, expected_bytes + 1)
        except OSError:
            return False
        if read != expected_bytes or digest != expected_sha:
            return False
    return True


def _nearest_existing_directory(path):
    """Return the nearest existing directory at or above ``path``."""
    current = Path(path)
    while True:
        if current.is_dir():
            return current
        parent = current.parent
        if parent == current:
            raise StagingError(
                f'no existing directory to hold staging scratch for {path}')
        current = parent


def staging_root(repo_root):
    """Scratch parent for staged bytes, owned by the run that creates it.

    A sibling of the Android ``assets`` tree: outside ``src/main/assets`` so a
    scratch copy can never be packaged, and inside the repository tree so
    publishing stays one atomic rename on the same filesystem.
    """
    assets = Path(repo_root) / ANDROID_ASSETS_REL
    return _nearest_existing_directory(assets.parent)


def _publish(staging, target, pins):
    """Rename ``staging`` to ``target``; tolerate a parallel build's publish."""
    try:
        os.replace(staging, target)
    except OSError as error:
        if directory_matches(target, pins):
            return 'idempotent'
        if target.exists() or target.is_symlink():
            raise StagingError(
                f'refusing to replace {target}: it was published by a '
                f'parallel build and does not hold exactly the verified '
                f'pinned files') from error
        raise StagingError(f'could not publish {target}: {error}') from error
    return 'staged'


def stage(model_dir, repo_root, pins=None):
    """Stage the pinned generation into the Android asset directory.

    Returns ``(target, action)`` where action is ``'staged'`` for a fresh
    publish or ``'idempotent'`` when the target already matched. Raises
    ``StagingError`` and leaves any existing target untouched on any problem.
    """
    pins = ESSENTIAL_MODELS if pins is None else pins
    _plain_pin_names(pins)
    model_dir = Path(model_dir)
    if model_dir.is_symlink() or not model_dir.is_dir():
        raise StagingError(f'essential model directory not found: {model_dir}')

    target = target_directory(repo_root)
    if target.exists() or target.is_symlink():
        if directory_matches(target, pins):
            return target, 'idempotent'
        raise StagingError(
            f'refusing to modify existing target {target}: it does not hold '
            f'exactly the verified pinned files. Move it aside yourself to '
            f'restage.')

    target.parent.mkdir(parents=True, exist_ok=True)
    staging = Path(tempfile.mkdtemp(prefix=STAGING_TAG,
                                    dir=staging_root(repo_root)))
    try:
        for name, expected_bytes, expected_sha in pins:
            source = model_dir / name
            if source.is_symlink() or not source.is_file():
                raise StagingError(f'missing essential model file: {source}')
            stream_verified_copy(source, staging / name,
                                 expected_bytes, expected_sha)
        action = _publish(staging, target, pins)
    finally:
        shutil.rmtree(staging, ignore_errors=True)
    return target, action


def _apk_entry_set(archive, pins):
    """Return the pinned entry names, refusing extras and duplicates."""
    prefix = APK_ASSET_PREFIX + '/'
    expected = {f'{prefix}{name}' for name, _, _ in pins}
    entries = [name for name in archive.namelist()
               if name.startswith(prefix) and not name.endswith('/')]
    if len(entries) != len(set(entries)):
        seen, duplicates = set(), set()
        for name in entries:
            if name in seen:
                duplicates.add(name)
            seen.add(name)
        raise StagingError(
            f'APK has duplicate asset entries under {prefix}: '
            f'{", ".join(sorted(duplicates))}')
    found = set(entries)
    if found != expected:
        missing = sorted(expected - found)
        unexpected = sorted(found - expected)
        raise StagingError(
            f'APK asset entry set under {prefix} does not match the pins: '
            f'missing={missing} unexpected={unexpected}')
    return sorted(expected)


def verify_apk(apk_path, pins=None):
    """Confirm every pinned Essential entry inside an already-built APK.

    Reads each ``assets/models/essential/<name>`` entry in bounded chunks and
    checks its uncompressed byte count and SHA-256. The entry set under that
    prefix must be exactly the pins. Returns the APK path.
    """
    pins = ESSENTIAL_MODELS if pins is None else pins
    _plain_pin_names(pins)
    apk = Path(apk_path)
    if apk.is_symlink() or not apk.is_file():
        raise StagingError(f'APK not found: {apk}')
    try:
        with ZipFile(apk) as archive:
            entries = _apk_entry_set(archive, pins)
            pinned = {name: (expected_bytes, expected_sha)
                      for name, expected_bytes, expected_sha in pins}
            for entry in entries:
                expected_bytes, expected_sha = pinned[entry.rsplit('/', 1)[1]]
                size = archive.getinfo(entry).file_size
                if size != expected_bytes:
                    raise StagingError(
                        f'APK entry size mismatch for {entry}: expected '
                        f'{expected_bytes} bytes, found {size}')
                hasher = hashlib.sha256()
                read = 0
                with archive.open(entry) as handle:
                    while True:
                        chunk = handle.read(CHUNK)
                        if not chunk:
                            break
                        read += len(chunk)
                        if read > expected_bytes:
                            raise StagingError(
                                f'APK entry {entry} larger than pin')
                        hasher.update(chunk)
                if read != expected_bytes or hasher.hexdigest() != expected_sha:
                    raise StagingError(
                        f'APK entry SHA256 mismatch for {entry}')
    except BadZipFile as error:
        raise StagingError(f'not a valid APK/zip: {apk}: {error}')
    return apk


def parse_args(argv=None):
    parser = argparse.ArgumentParser(
        description='Stage the pinned VØXSTEN Essential models into the '
                    'Flutter Android asset tree (no downloads).')
    parser.add_argument(
        '--model-dir',
        help='explicit local directory holding the three pinned Essential '
             'files (v3_e2e_ctc.int8.onnx, v3_e2e_ctc_vocab.txt, '
             'silero_vad.onnx); only those names are read')
    parser.add_argument(
        '--repo-root', default=str(_SCRIPT_DIR.parent),
        help='repository root that contains flutter_app/ '
             '(default: the parent of this script)')
    parser.add_argument(
        '--verify-apk',
        help='verify assets/models/essential/* inside an already-built APK')
    return parser.parse_args(argv)


def main(argv=None) -> int:
    args = parse_args(argv)
    try:
        if not args.model_dir and not args.verify_apk:
            print('ERROR: provide --model-dir (to stage) and/or --verify-apk '
                  '(to verify a built APK)', file=sys.stderr)
            return 2
        if args.model_dir:
            target, action = stage(args.model_dir, args.repo_root)
            print(f'{action}: {target}')
            for name, expected_bytes, expected_sha in ESSENTIAL_MODELS:
                print(f'  {name}: {expected_bytes} bytes; SHA256 '
                      f'{expected_sha}')
        if args.verify_apk:
            apk = verify_apk(args.verify_apk)
            print(f'APK verified: {apk}')
            for name, _, _ in ESSENTIAL_MODELS:
                print(f'  {APK_ASSET_PREFIX}/{name}: ok')
    except StagingError as error:
        print(f'ERROR: {error}', file=sys.stderr)
        return 2
    return 0


if __name__ == '__main__':
    sys.exit(main())