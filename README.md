# Synth for VioletOS

Use the original browser app on your Violet phone. **A nearby Mac running Chrome and the Violet Apps companion is required.** The AArch64 app handles the screen and controls while the Mac renders Synth.

1. [Download Violet Apps for Mac](https://github.com/Leanderlorenzo/Violet-Apps/releases/download/violetos-v2.0.0/Violet-Apps-2.0.0.zip). Unzip and open **Start Violet Apps.command**. Keep the Mac awake on the same Wi-Fi.
2. In the VioletOS Store, install from **Leanderlorenzo/violetos-synth** or [download synth-aarch64.elf](https://github.com/Leanderlorenzo/violetos-synth/releases/latest/download/synth-aarch64.elf).
3. Enter the address shown on the Mac. Compare the codes, tap Pair and type the matching code on the Mac.

[Setup and privacy](violet/README.md) · [Original source](synth/) · [Original HTML](Titles/Synth.html) · [Full collection](https://github.com/Leanderlorenzo/Violet-Apps/tree/01002791f9a7d273ac290c5385bc386c2d012136)

Build this title with Violet Agent on macOS by running `python3 violet/build.py`. The result is `violet/dist/synth-aarch64.elf`. The build uses the VioletOS package ID `synth`.

The [previous standalone version](https://github.com/Leanderlorenzo/violetos-synth/releases/tag/v1.0.0) remains available. Its saved data stays separate.
