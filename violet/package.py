"""Package only the selected browser originals, runtime, licenses and clients."""
import hashlib
import json
import zipfile
from pathlib import Path

root = Path(__file__).resolve().parent
base = root.parent
dist = root / 'dist'
items = json.loads((root / 'titles.json').read_text())
out = dist / 'Violet-Apps-2.0.0.zip'
files = {}

def add(src, dest=None):
    assert src.is_file() and not src.is_symlink(), src
    dest = dest or src.relative_to(base)
    assert str(dest) not in files
    files[str(dest)] = src

add(base/'Start Violet Apps.command')
add(root/'README.md', 'Read me.txt')
add(root/'titles.json')
for name in ['server.cjs', 'session.cjs', 'media.cjs','package.json','package-lock.json']:
    add(root/'mac'/name)
pw = root/'mac/node_modules/playwright-core'
assert json.loads((pw/'package.json').read_text())['version'] == '1.60.0'
for f in pw.rglob('*'):
    if f.is_file() and not f.name.startswith('.'):
        add(f)
for pkg, name in items.items():
    title = name.replace(' ', '-')
    add(base/'Titles'/(title+'.html'))
    elf = dist/(pkg+'-aarch64.elf')
    data = elf.read_bytes()
    assert data[:6] == b'\x7fELF\x02\x01' and data[16:20] == b'\x03\x00\xb7\x00'
    assert data.endswith(b'VMF1') and len(data) <= 8388608
    add(elf, 'Install on Violet/'+elf.name)
    folder = title.lower()
    notice = base/folder/'NOTICES.txt'
    if notice.exists():
        add(notice, 'Notices/'+folder+'/NOTICES.txt')
    else:
        licenses = list((base/'Notices'/folder).rglob('*.txt'))
        assert licenses
        for f in licenses:
            add(f)
for crate in [root/'build/jpeg-decoder-0.3.2', *(root/'build/.cargo-home/registry/src').glob('*/*')]:
    for f in crate.rglob('LICENSE*'):
        if f.is_file():
            add(f, 'Notices/Rust/'+str(f.relative_to(crate.parent)))

with zipfile.ZipFile(out, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=7, strict_timestamps=False) as z:
    for dest, f in sorted(files.items()):
        z.write(f, 'Violet Apps/'+dest)
with zipfile.ZipFile(out) as z:
    assert z.testzip() is None
    assert z.getinfo('Violet Apps/Start Violet Apps.command').external_attr >> 16 & 0o111
    for name, f in files.items():
        assert z.read('Violet Apps/'+name) == f.read_bytes()
print(out.name, out.stat().st_size, 'bytes')
(dist/'SHA256SUMS.txt').write_text(''.join(
    hashlib.sha256(f.read_bytes()).hexdigest()+'  '+f.name+'\n'
    for f in [out, *(dist/(pkg+'-aarch64.elf') for pkg in items)]
))
