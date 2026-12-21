#!/bin/bash
set -eu
cd "$(dirname "$0")"
out="$PWD/Naar computer.shortcut"
if [ ! -e "$out" ]; then
  /usr/bin/shortcuts sign --mode anyone --input "$PWD/Bron/PhotoRelay.shortcut" --output "$out"
fi
/usr/bin/open -R "$out"
echo "Open Naar computer.shortcut op je iPhone via iCloud Drive of importeer op de Mac met iCloud-synchronisatie."
