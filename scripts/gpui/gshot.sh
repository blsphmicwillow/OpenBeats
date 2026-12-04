#!/bin/bash
# Screenshots the GPUI app headlessly: Xvfb -> weston (x11 backend, pixman) -> app on Wayland.
# Usage: scripts/gpui/gshot.sh <outdir> [step ...]
#   x,y,name       left-click at x,y, wait 2 s, save <name>.png (name optional)
#   x,y,name,N     click N times;  x,y,name,r  right-click
#   x,y,name,u|d   wheel up/down 5 notches at x,y
#   key,KEY,name   press a key (xdotool name, e.g. F9, Escape)
# Env: BIN (app binary; default target/debug/openbeats-gpui under CARGO_TARGET_DIR),
#      OB_HOME (fake $HOME so settings persist between runs).
# Needs: Xvfb, weston, xdotool, imagemagick, mesa lavapipe (Vulkan on CPU).
set -u
OUT=$1; shift; mkdir -p "$OUT"
RUN=$(mktemp -d); chmod 700 "$RUN"
BIN=${BIN:-${CARGO_TARGET_DIR:-target}/debug/openbeats-gpui}
OB_HOME=${OB_HOME:-$RUN/home}; mkdir -p "$OB_HOME"
pkill -x openbeats-gpui; pkill weston; pkill -f 'Xvfb :78'; sleep 1
Xvfb :78 -screen 0 1440x900x24 -extension Composite >/dev/null 2>&1 & sleep 2
export XDG_RUNTIME_DIR=$RUN
DISPLAY=:78 weston --backend=x11 --renderer=pixman --width=1440 --height=900 --socket=wl-ob --shell=kiosk >/dev/null 2>&1 & sleep 3
WAYLAND_DISPLAY=wl-ob VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json HOME=$OB_HOME RUST_LOG=warn \
  env -u DISPLAY "$BIN" >"$OUT/app.log" 2>&1 & sleep 12   # debug build on the CPU renderer is slow to start
DISPLAY=:78 import -window root "$OUT/start.png"
for p in "$@"; do
  IFS=, read -r x y n c <<<"$p"
  if [ "$x" = key ]; then DISPLAY=:78 xdotool key "$y"
  elif [ "${c:-}" = r ]; then DISPLAY=:78 xdotool mousemove "$x" "$y" click 3
  elif [ "${c:-}" = u ]; then DISPLAY=:78 xdotool mousemove "$x" "$y" click --repeat 5 --delay 80 4
  elif [ "${c:-}" = d ]; then DISPLAY=:78 xdotool mousemove "$x" "$y" click --repeat 5 --delay 80 5
  else DISPLAY=:78 xdotool mousemove "$x" "$y" click --repeat "${c:-1}" --delay 80 1; fi
  sleep 2; [ -n "${n:-}" ] && DISPLAY=:78 import -window root "$OUT/$n.png"
done
pkill -x openbeats-gpui; pkill weston; pkill -f 'Xvfb :78'
