# Violet Apps for VioletOS

These phone apps need a Mac on the same Wi-Fi. The Mac runs the original browser code in Chrome. The phone shows the picture, plays audio and sends your touches back. Only one title can connect at a time.

## Get started

1. [Download the Mac companion and phone installers](https://github.com/Leanderlorenzo/Violet-Apps/releases/download/violetos-v2.0.0/Violet-Apps-2.0.0.zip) and unzip the folder on a Mac with Google Chrome and Violet Agent installed. Node.js 22 or newer can replace Violet Agent for running the companion.
2. Open **Start Violet Apps.command** on the Mac. Keep the window open. If macOS asks for access to the local network, allow it on your trusted Wi-Fi.
3. On VioletOS, install the title from its GitHub repository in the Store. If you install manually, the same AArch64 files are in **Install on Violet**.
4. Open the app. Enter the address shown on your Mac and tap **Connect**. Allow network access. The first time you use each title, check both six-digit codes. If they match, tap **Pair**, then type the code in the Mac window and press Return. Decline unexpected requests.
5. To switch titles, go Home on the phone and open the next app. Press Control-C in the Mac window when you finish.

| Title | Store repository | Manual installer |
| --- | --- | --- |
| Scanner | [Leanderlorenzo/violetos-scanner](https://github.com/Leanderlorenzo/violetos-scanner) | scanner-aarch64.elf |
| Synth | [Leanderlorenzo/violetos-synth](https://github.com/Leanderlorenzo/violetos-synth) | synth-aarch64.elf |
| Sketch | [Leanderlorenzo/violetos-sketch](https://github.com/Leanderlorenzo/violetos-sketch) | sketch-aarch64.elf |
| MAD MAX | [Leanderlorenzo/violetos-mad-max](https://github.com/Leanderlorenzo/violetos-mad-max) | mad-max-aarch64.elf |
| Mulholland Drive | [Leanderlorenzo/violetos-mulholland-drive](https://github.com/Leanderlorenzo/violetos-mulholland-drive) | mulholland-d-aarch64.elf |

VioletOS limits package IDs to 12 characters, so Mulholland Drive installs as `mulholland-d`.

## What stays on the Mac

The original HTML files run from the download in a dedicated Chrome session. Each app has separate storage under `~/Library/Application Support/Violet Apps`. Saved work in a different browser or the earlier standalone phone releases does not transfer automatically. Save before leaving the app. Keep the Mac awake and nearby. Video is compressed and audio is mono. Wi-Fi speed, Chrome graphics support and phone speed affect responsiveness.

Scanner starts with its built-in demo. When you choose Camera and approve access, live greyscale frames go to the paired Mac for barcode recognition. The companion does not save camera frames. Looking up other products uses Open Food Facts and needs internet access. Sketch's tracing guide opens a file picker on the Mac. Choose a file there.

The connection uses TLS and a saved pairing for each app. Use a private network that lets devices reach each other. If the address changes, enter the new one. If the Mac has multiple network adapters, set `VIOLET_APPS_HOST` to its Wi-Fi IPv4 address before launching. It listens on TCP port 7849. Do not forward that port to the internet. To unpair a phone, stop the companion and move that title's .paired file out of the data folder.

## Build from source

Install Violet Agent on macOS and Google Chrome. From this directory, run the following commands.

```sh
npm ci --ignore-scripts --prefix mac
python3 build.py
python3 build.py --test
python3 tests/smoke.py
python3 package.py
```

The official Violet Agent toolchain produces the AArch64 clients under `dist/`. The first build downloads a checksum-pinned JPEG decoder if needed. Set `VIOLET_AGENT_APP` for a nonstandard installation. The smoke tests use Node.js 22+, a temporary Mac profile and a loopback connection. They exercise pairing, touch, image decoding, a test barcode and audio without using your camera. Phone hardware and network conditions require a separate check.
