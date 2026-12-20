#!/bin/bash
set -eu
cd "$(dirname "$0")"
if [[ ! -x "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" && ! -x "$HOME/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" ]]; then
    echo "Please install Google Chrome on this Mac and open Violet Apps again."
    exit 1
fi
if [[ ! -f violet/mac/node_modules/playwright-core/package.json ]]; then
    echo "Use the complete Violet Apps download. For a source checkout, run npm ci in violet/mac first."
    exit 1
fi
for node in "/Applications/Violet Agent.app/Contents/Helpers/node" "$(command -v node || true)" /opt/homebrew/bin/node /usr/local/bin/node; do
    if [[ -x "$node" ]] && "$node" -e 'process.exit(Number(process.versions.node.split(".")[0]) < 22 ? 1 : 0)'; then
        exec "$node" violet/mac/server.cjs
    fi
done
echo "Install Violet Agent in Applications or install Node.js 22 or newer, then reopen Violet Apps."
exit 1
