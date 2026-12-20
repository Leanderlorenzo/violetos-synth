"""Build a native release with the Violet Agent SDK installed on this Mac."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parent
name = 'synth'
contents = Path(os.environ.get('VIOLET_AGENT_APP', '/Applications/Violet Agent.app')) / 'Contents'
sdk = contents / 'Resources/violet-runtime'
tc = contents / 'Helpers/toolchain'
if not tc.is_dir():
    tc = contents / 'Resources/toolchain'
if not (sdk / 'tools/agent_build.py').exists():
    raise SystemExit('Install Violet Agent or set VIOLET_AGENT_APP to its .app path.')

with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp).resolve()
    crate = work / 'apps' / name
    shutil.copytree(root / 'src', crate / 'src')
    for file in ['Cargo.toml', 'app.txt', 'manifest.txt']:
        if (root / file).exists():
            shutil.copyfile(root / file, crate / file)
    (work / 'Cargo.toml').write_text('''[workspace]
members = ["apps/*"]
resolver = "2"
[workspace.dependencies]
violet = {path = "@SDK@/apps/lib/violet", default-features = false}
[profile.release]
panic = "abort"
[profile.agent]
inherits = "release"
opt-level = 3
lto = "thin"
codegen-units = 1
strip = "symbols"
'''.replace('@SDK@', str(sdk)))
    shutil.copyfile(root / 'Cargo.lock', work / 'Cargo.lock')
    shutil.copytree(tc / 'cargo-home/registry', work / '.cargo-home/registry')
    env = dict(os.environ, VIOLET_TOOLCHAIN_DIR=str(tc), PYTHONDONTWRITEBYTECODE='1')
    subprocess.run([tc / 'bin/python3', sdk / 'tools/agent_build.py', 'build', name, work],
                   cwd=work, env=env, check=True)
    path = 'agent-out' if (crate / 'manifest.txt').exists() else 'aarch64-unknown-linux-musl/agent'
    (root / 'dist').mkdir(exist_ok=True)
    output = root / 'dist' / (name + '-aarch64.elf')
    shutil.copyfile(work / 'target' / path / name, output)
    output.chmod(0o755)
    print(output)
