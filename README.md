# Synth for VioletOS

Play triads, sevenths and ninths. Tap Record to start a loop, End loop to play it back, and Layer to overdub. Pick a voice, adjust the sound and save up to five local tracks.

## Install

Find **Synth** in the VioletOS Store or [download synth-aarch64.elf](https://github.com/Leanderlorenzo/violetos-synth/releases/latest/download/synth-aarch64.elf) for an AArch64 device. The package ID is `synth`. Keep the binary intact so the installer can read its capabilities.

## Build

Install Violet Agent on macOS. If needed, set `VIOLET_AGENT_APP` to its .app path. Run the following command from this repository.

```sh
python3 build.py
```

The result is `dist/synth-aarch64.elf`. No browser or web server is required.

The native adaptation uses the VioletOS SDK and local device storage. It has a smaller feature set than the browser version. See the [original project](https://github.com/Leanderlorenzo/Violet-Games-Leander-Lorenzo/tree/7fd046398623c7f090586a19f7a64ec59065c679/synth) for the source this edition is based on.
