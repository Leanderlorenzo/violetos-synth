# Violet Synth

Download [index.html](index.html) and open it in a browser. The instrument runs offline. Tap the opening drawing to skip it, or tap the Synth title while idle to replay it. The bottom handle links to the Violet website.

Hold a pad or press **1–7** to play. Tap the loop button, play a phrase, then tap the loop button again for playback. **Save** names the track. The folder opens saved tracks. Tracks and instrument settings stay in this browser. Moving the file or clearing browser storage can make them unavailable.

## Development

Use Node 22 and npm from this directory. The test uses Google Chrome.

```sh
npm ci
npm run build
npm test
```

- [Instrument](src/studio/synth.js) handles pads, knobs, layering, recording, and playback.
- [Voices](src/studio/synth-voice.js) and [audio](src/studio/instrument-audio.js) generate sound using Web Audio. [Screen](src/studio/synth-screen.js) draws the waveform.
- [Intro](src/reveal.js) choreographs the [robot](src/robot.js), [pencil](src/ink.js), and [control animation](src/bloom.js).
- [Entry point](src/main.js) opens Synth directly. [Build](build.mjs) embeds scripts, styles, audio, and the font in one file.

See [sound credits](src/CREDITS.txt), [Three.js](src/THREE-LICENSE.txt) and [Inter](src/inter-license.txt).
