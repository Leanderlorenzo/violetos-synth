"""package.py PROGRAM: writes dist/synth-aarch64.elf, the program with its manifest after it."""
import struct
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
program = Path(sys.argv[1]).read_bytes()
if program[:6] != b"\x7fELF\x02\x01" or program[16:20] != b"\x03\x00\xb7\x00":
    raise SystemExit("not a position-independent program for AArch64")
# VioletOS reads it from the end: a mark, the length of the lines, and the lines.
manifest = (here / "manifest.txt").read_bytes()
package = program + manifest + struct.pack("<H", len(manifest)) + b"VMF1"
if len(package) > 8 << 20:
    raise SystemExit(f"{len(package)} bytes are more than the Store installs")
out = here / "dist/synth-aarch64.elf"
out.parent.mkdir(exist_ok=True)
out.write_bytes(package)
print(f"{out}: {len(package)} bytes")
