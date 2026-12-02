"""Package the already-built VOXSTEN Windows x64 NSIS and portable artifacts locally."""
import hashlib
import json
import os
import re
import shutil
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

repo = Path(__file__).resolve().parents[1]
config = json.loads((repo / 'src-tauri/tauri.conf.json').read_text(encoding='utf-8'))
version = config['version']
assert config['identifier'] == 'software.nzds.voxsten' and re.fullmatch(r'\d+\.\d+\.\d+', version)
assert config['mainBinaryName'] == 'voxsten'
# Allow packaging artifacts built on another host (e.g. a Windows build copy mounted over SSHFS).
release = Path(os.environ.get('VOXSTEN_RELEASE_DIR') or repo / 'src-tauri/target/release')
output = Path(os.environ.get('VOXSTEN_OUTPUT_DIR') or repo / 'dist/voxsten')
output.mkdir(parents=True, exist_ok=True)
installers = [p for p in (release / 'bundle/nsis').glob(f'*_{version}_x64-setup.exe')
              if p.name.casefold().startswith(('voxsten_', 'vøxsten_'))]
assert len(installers) == 1, f'Expected one VØXSTEN NSIS package, found {installers}'
installer = output / f'voxsten-{version}-windows-x64-setup.exe'
portable = output / f'voxsten-{version}-windows-x64-portable.zip'
resources = {}
for source, destination in config['bundle']['resources'].items():
    # "target/release/X" ships from the release dir; other paths are repo-relative.
    resources[destination] = release / source[len('target/release/'):] if source.startswith('target/release/') else repo / 'src-tauri' / source
files = {'voxsten.exe': release / 'voxsten.exe', **resources}
for name, source in files.items():
    assert Path(name).name == name and source.is_file(), (name, source)
shutil.copy2(installers[0], installer)
with ZipFile(portable, 'w', compression=ZIP_DEFLATED, compresslevel=3) as archive:
    for name, source in files.items():
        archive.write(source, name)
with ZipFile(portable) as archive:
    assert archive.testzip() is None and set(archive.namelist()) == set(files)
checksums = []
for artifact in (installer, portable):
    with artifact.open('rb') as stream:
        checksum = hashlib.file_digest(stream, 'sha256').hexdigest()
    checksums.append(f'{checksum}  {artifact.name}')
    print(f'{artifact.name}: {artifact.stat().st_size} bytes; SHA256 {checksum}')
(output / 'SHA256SUMS.txt').write_text('\n'.join(checksums) + '\n', encoding='ascii')
