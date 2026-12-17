#!/bin/sh
# Downloads Parakeet TDT 0.6B v2 (English, 8-bit) into Pebble's models folder and checks
# its SHA-256. Copied from Odyn's fetch-model.sh. PEBBLE_MODELS picks another folder.
set -eu

models="${PEBBLE_MODELS:-$HOME/Library/Application Support/Pebble/models}"
repo="https://huggingface.co/handy-computer/parakeet-tdt-0.6b-v2-gguf/resolve/58239cf6d0ecb0af921e7936c1e5e0a8dba91dbb"
file="parakeet-tdt-0.6b-v2-Q8_0.gguf"
sum="f0d0e99cebb6d3b83f1f7069b82b5d3c2e39a54545b0da039cb4bafd9c4e5caa"

mkdir -p "$models"
if [ -f "$models/$file" ] && [ "$(shasum -a 256 "$models/$file" | cut -d' ' -f1)" = "$sum" ]; then
  echo "Already there, and the checksum is right: $models/$file"
else
  echo "Downloading $file (730 MB) to $models"
  curl -fL --proto '=https' -o "$models/$file.part" "$repo/$file"
  got=$(shasum -a 256 "$models/$file.part" | cut -d' ' -f1)
  if [ "$got" != "$sum" ]; then
    rm -f "$models/$file.part"
    echo "The checksum is wrong, so the file was removed. Got $got, expected $sum." >&2
    exit 1
  fi
  mv "$models/$file.part" "$models/$file"
  echo "The checksum is right: $models/$file"
fi
# The model's licence (CC-BY-4.0) and notice stay next to it.
for text in LICENSE NOTICE; do
  kept="$models/${file%.gguf}.$text"
  [ -f "$kept" ] || curl -fsSL --proto '=https' -o "$kept" "$repo/$text"
done
