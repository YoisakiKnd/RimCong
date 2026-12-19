"""Collect notices from the locked crates used in the Linux desktop and CLI builds."""
import json
from pathlib import Path
import subprocess
import sys


def cargo(*args):
    return subprocess.check_output(['cargo', *args], text=True)


out = Path(sys.argv[1])
metadata = json.loads(cargo('metadata', '--locked', '--format-version', '1', '--features', 'gui'))
roots = {(p['name'], p['version']): Path(p['manifest_path']).parent
         for p in metadata['packages'] if p['source']}
tree = cargo('tree', '--locked', '-p', 'rimcong-cli', '-p', 'rimcong-desktop',
             '--features', 'gui', '-e', 'normal,build', '--prefix', 'none', '--format', '{p} {l}')
index = []
for line in sorted({line.removesuffix(' (*)') for line in tree.splitlines() if line}):
    name, version, *_ = line.split()
    root = roots.get((name, version[1:]))
    if not root:
        continue
    index.append(line)
    if name in ('rust-i18n-macro', 'rust-i18n-support'):
        root = roots['rust-i18n', version[1:]]
    files = [p for p in root.iterdir() if p.is_file() and
             p.name.lower().startswith(('license', 'licence', 'copying', 'copyright', 'notice'))]
    if not files:
        if name.startswith('nsh-') or name == 'mac':
            files = [out / 'NSH-APACHE-2.0.txt']
        else:
            files = [out / f'{name}-MIT.txt']
    with (out / f'{name}-{version}.txt').open('wb') as dest:
        for path in sorted(files):
            dest.write(path.read_bytes() + b'\n')
(out / 'DEPENDENCIES.txt').write_text('\n'.join(index) + '\n', encoding='utf-8')
