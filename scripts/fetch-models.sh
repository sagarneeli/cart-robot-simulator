#!/usr/bin/env bash
# Puts the camera-mode models under web/public/vision,
# checked against pinned hashes, so the site serves them itself.
set -euo pipefail
cd "$(dirname "$0")/../web"
out=public/vision
mkdir -p "$out"

sum() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }

get() { # url, file, sha256
  if [ -f "$out/$2" ] && [ "$(sum "$out/$2")" = "$3" ]; then return; fi
  curl -sSfL -o "$out/$2.part" "$1"
  if [ "$(sum "$out/$2.part")" != "$3" ]; then
    echo "fetch-models: $2 does not match its pinned hash" >&2
    rm -f "$out/$2.part"
    exit 1
  fi
  mv "$out/$2.part" "$out/$2"
}

get https://storage.googleapis.com/mediapipe-models/object_detector/efficientdet_lite0/float16/1/efficientdet_lite0.tflite \
  detector.tflite 4b59100025bea1235a84c1038879a6cccc9f6c49f5e41144e91e74d99e780993
get https://storage.googleapis.com/mediapipe-models/pose_landmarker/pose_landmarker_lite/float16/1/pose_landmarker_lite.task \
  pose.task 59929e1d1ee95287735ddd833b19cf4ac46d29bc7afddbbf6753c459690d574a

