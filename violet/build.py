"""Build VioletOS AArch64 clients with the official Violet Agent toolchain."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import urllib.request

root = Path(__file__).resolve().parent
work = root / 'build'
dist = root / 'dist'
contents = Path(os.environ.get('VIOLET_AGENT_APP', '/Applications/Violet Agent.app')) / 'Contents'
sdk = contents / 'Resources/violet-runtime'
tc = contents / 'Helpers/toolchain'
py = tc / 'bin/python3'
catalog = json.loads((root / 'titles.json').read_text())
work.mkdir(exist_ok=True)
dist.mkdir(exist_ok=True)
os.environ.update(VIOLET_TOOLCHAIN_DIR=str(tc), PYTHONDONTWRITEBYTECODE='1',
                  VIOLET_AGENT_SDK=str(sdk), CARGO_HOME=str(work/'.cargo-home'),
                  RUSTC=str(tc/'bin/rustc'))

def setup():
    if not py.is_file():
        raise SystemExit('Install Violet Agent on macOS or set VIOLET_AGENT_APP.')
    reg = work/'.cargo-home/registry'
    if not reg.exists():
        shutil.copytree(tc/'cargo-home/registry',reg)
    name = 'jpeg-decoder-0.3.2'
    library = work / name
    if not (library/'Cargo.toml').is_file():
        local = next((Path.home()/'.cargo/registry/cache').glob('*/'+name+'.crate'),None)
        if local:
            data = local.read_bytes()
        else:
            data = urllib.request.urlopen('https://static.crates.io/crates/jpeg-decoder/'+name+'.crate',timeout=45).read()
        assert hashlib.sha256(data).hexdigest() == '00810f1d8b74be64b13dbf3db89ac67740615d6c891f0e7b6179326533011a07'
        (work/'jpeg.crate').write_bytes(data)
        with tarfile.open(work/'jpeg.crate') as f:
            for file in f:
                if file.isfile() and file.name.startswith(name+'/') and '..' not in Path(file.name).parts:
                    target = work/file.name
                    target.parent.mkdir(parents=True,exist_ok=True)
                    target.write_bytes(f.extractfile(file).read())
    shutil.copyfile(root/'Cargo.lock',work/'Cargo.lock')
    (work/'Cargo.toml').write_text(f'''[workspace]
members = ["apps/*"]
exclude = ["{name}"]
resolver = "2"
[workspace.dependencies]
violet = {{ path = "{sdk}/apps/lib/violet", default-features = false }}
jpeg-decoder = {{ path = "{library}", default-features = false }}
rustls = {{ version = "0.23", default-features = false, features = ["ring", "std"] }}
ring = "0.17"
[profile.release]
panic = "abort"
[profile.agent]
inherits = "release"
opt-level = 3
lto = "thin"
codegen-units = 1
strip = "symbols"
''')
    for p,title in catalog.items():
        d=work/'apps'/p
        d.mkdir(exist_ok=True,parents=True)
        shutil.copytree(root/'src',d/'src',dirs_exist_ok=True)
        (d/'Cargo.toml').write_text(f'''[package]
name = "{p}"
edition = "2021"
version = "2.0.0"
[dependencies]
violet.workspace = true
rustls.workspace = true
ring.workspace = true
jpeg-decoder.workspace = true
''')
        caps = 'net camera audio-out' if p=='scanner' else 'net' if p=='sketch' else 'net audio-out'
        (d/'src/title.rs').write_text('pub const TITLE: &str = '+json.dumps(title)+';\n')
        (d/'app.txt').write_text(title+'\n')
        (d/'manifest.txt').write_text('caps: '+caps+'\n')

if __name__ == '__main__':
    setup()
    if '--test' in sys.argv:
        subprocess.run([tc/'bin/cargo','test','--offline','--release','-p',next(iter(catalog))],cwd=work,check=True)
    else:
        for p in sys.argv[1:] or catalog:
            assert p in catalog
            subprocess.run([py,sdk/'tools/agent_build.py','build',p,work],cwd=work,check=True)
            data=(work/'target/agent-out'/p).read_bytes()
            assert data[:6]==b'\x7fELF\x02\x01' and data[16:20]==b'\x03\x00\xb7\x00'
            assert len(data)<=8388608 and data.endswith(b'VMF1')
            (dist/(p+'-aarch64.elf')).write_bytes(data)
