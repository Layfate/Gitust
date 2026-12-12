#!/usr/bin/env bash
# Starts the AppImage in a bare container image (no fonts, no fontconfig, no
# keyboard data, no git, no CA certificates) with networking disabled, showing
# its window on the host's Xvfb display. The one thing added is a Vulkan
# driver (Mesa's software one), which GPUI needs to draw and every desktop
# has; it brings libX11 and libxcb along, but not libxkbcommon(-x11).
# AlmaLinux 8's Mesa has no software Vulkan driver that works, so there the
# test checks Gitust gets as far as the GPU and reports it has none, cleanly.
#
# It passes when Gitust reports a visible window (GITUST_SMOKE_TEST), exits
# cleanly, and its log has no panic and shows the offline update check was
# handled. A screenshot of the window is saved for a look.
#
# Usage: scripts/appimage/test-clean.sh APPIMAGE IMAGE [OUT_DIR]
#   e.g. scripts/appimage/test-clean.sh dist/Gitust-0.3.0-x86_64.AppImage debian:12
# Needs docker, Xvfb, xdotool and ImageMagick on the host.
set -euo pipefail

appimage=$(readlink -f "${1:?usage: test-clean.sh APPIMAGE IMAGE [OUT_DIR]}")
image=${2:?usage: test-clean.sh APPIMAGE IMAGE [OUT_DIR]}
out=$(mkdir -p "${3:-appimage-test}" && cd "${3:-appimage-test}" && pwd)
name=$(echo "$image" | tr -c 'A-Za-z0-9\n' '-')

export DISPLAY=:99
if ! xdpyinfo >/dev/null 2>&1; then
  # No Composite, so no 32-bit visual: on one, Mesa's software Vulkan leaves
  # alpha at 0 and the screenshot comes out black.
  Xvfb :99 -screen 0 1280x800x24 -ac -extension Composite >/dev/null 2>&1 &
  xvfb=$!
  trap 'kill "$xvfb" 2>/dev/null || true' EXIT
  sleep 2
fi

home=$(mktemp -d)
chmod 777 "$home"
docker pull -q "$image"
echo "== $image: $(docker run --rm "$image" sh -c '(ldd --version 2>&1 || true) | head -n 1')"
gpu=yes
case "$image" in
  almalinux:8) gpu=no; setup="true" ;;
  almalinux*|fedora*) setup="dnf install -y -q vulkan-loader mesa-vulkan-drivers" ;;
  debian*|ubuntu*) setup="apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends libvulkan1 mesa-vulkan-drivers" ;;
  archlinux*) setup="pacman -Sy --noconfirm --needed vulkan-icd-loader vulkan-swrast" ;;
  *) echo "error: no Vulkan driver recipe for $image" >&2; exit 1 ;;
esac
cid=$(docker create "$image" sh -c "$setup")
docker start -a "$cid" >/dev/null
image=$(docker commit "$cid")
docker rm "$cid" >/dev/null
# --ipc host: Mesa shares images with the X server through MIT-SHM.
docker run --rm --network none --ipc host --user "$(id -u):$(id -g)" \
  -v /tmp/.X11-unix:/tmp/.X11-unix -v "$appimage:/opt/Gitust.AppImage:ro" -v "$home:/home/test" \
  -e DISPLAY=:99 -e HOME=/home/test -e APPIMAGE_EXTRACT_AND_RUN=1 -e GITUST_SMOKE_TEST=10 \
  "$image" /opt/Gitust.AppImage >"$out/$name-stdout.txt" 2>&1 &
app=$!
sleep 7
win=$(xdotool search --onlyvisible --name Gitust 2>/dev/null | head -n 1 || true)
import -window "${win:-root}" "$out/$name.png" || true
status=0
wait "$app" || status=$?
log="$home/.local/share/Gitust/gitust.log"
cat "$out/$name-stdout.txt"
cp "$log" "$out/$name-gitust.log" 2>/dev/null || true
cat "$log" 2>/dev/null || true

if [ "$status" -ne 0 ]; then
  echo "error: Gitust exited with status $status" >&2
  echo "-- which X libraries it found and loaded:"
  docker run --rm --network none --ipc host --user "$(id -u):$(id -g)" \
    -v /tmp/.X11-unix:/tmp/.X11-unix -v "$appimage:/opt/Gitust.AppImage:ro" -v "$home:/home/test" \
    -e DISPLAY=:99 -e HOME=/home/test -e APPIMAGE_EXTRACT_AND_RUN=1 -e GITUST_SMOKE_TEST=5 -e LD_DEBUG=libs \
    "$image" /opt/Gitust.AppImage 2>&1 \
    | grep -E 'find library=|trying file=|calling init:|error|cannot' | grep -iE 'x11|xcb|xau|error|cannot' | tail -n 60 || true
  exit 1
fi
if [ "$gpu" = yes ]; then
  grep -q 'window visible = true' "$out/$name-stdout.txt" || { echo "error: no visible window" >&2; exit 1; }
else
  grep -qE "couldn't open the window: .*(No GPU adapters|Failed to create surface)" "$log" \
    || { echo "error: expected Gitust to report that there's no GPU" >&2; exit 1; }
fi
if grep -q '\[PANIC\]' "$log"; then echo "error: Gitust panicked" >&2; exit 1; fi
grep -q 'update check skipped' "$log" || { echo "error: no sign the offline update check was handled" >&2; exit 1; }
echo "PASS: $image"
