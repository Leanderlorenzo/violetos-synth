# Synth for VioletOS

A pocket synthesizer and looper for your Violet phone. Since version 3 it runs on the phone itself: it needs no Mac and no network.

- **Install:** in the VioletOS Store, install from **Leanderlorenzo/violetos-synth** or [download synth-aarch64.elf](https://github.com/Leanderlorenzo/violetos-synth/releases/latest/download/synth-aarch64.elf).
- **Try it in a browser:** open [VioletOS.dev](https://violetos.dev), a VioletOS phone in a web page. Synth is on its Home screen.

The app in [`app/`](app/) is a port to Rust of the browser original in [`synth/`](synth/), with a sound engine of its own.

## Build

With Rust and Zig (or clang) on macOS or Linux:

```sh
rustup target add aarch64-unknown-linux-musl --toolchain stable
app/build.sh          # app/dist/synth-aarch64.elf
```

`app/vendor` has a copy of VioletOS's library for apps. The package ID is `synth`.

## The version with a Mac

In [version 2](https://github.com/Leanderlorenzo/violetos-synth/releases/tag/v2.0.0) a nearby Mac runs the browser original, and the phone shows the picture, plays the sound and sends your touches back. It needs Chrome and [Violet Apps for Mac](https://github.com/Leanderlorenzo/Violet-Apps/releases/download/violetos-v2.0.0/Violet-Apps-2.0.0.zip) on the same Wi-Fi.

[Setup and privacy](violet/README.md) · [Original source](synth/) · [Original HTML](Titles/Synth.html) · [Full collection](https://github.com/Leanderlorenzo/Violet-Apps/tree/01002791f9a7d273ac290c5385bc386c2d012136)

Build it with Violet Agent on macOS by running `python3 violet/build.py`. The result is `violet/dist/synth-aarch64.elf`.

The [first standalone version](https://github.com/Leanderlorenzo/violetos-synth/releases/tag/v1.0.0) remains available. Its saved loops stay separate.
