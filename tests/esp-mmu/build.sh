#!/usr/bin/env bash
# Build (and optionally flash) the MMU test.
#   ./build.sh esp32                 # TTGO VGA32 and other classic ESP32 boards
#   ./build.sh esp32s3 [quad]        # ESP32-S3, octal PSRAM unless "quad"
#   PORT=/dev/cu.usbserial-XXXX ./build.sh esp32 flash monitor
set -euo pipefail
cd "$(dirname "$0")"
target="${1:?usage: build.sh esp32|esp32s3 [quad] [idf.py args...]}"; shift
defaults="sdkconfig.defaults;sdkconfig.defaults.$target"
dir="build-$target"
if [ "${1:-}" = quad ]; then
    defaults="$defaults;sdkconfig.quad"; dir="$dir-quad"; shift
fi
if ! command -v idf.py >/dev/null; then
    . "${IDF_PATH:-$HOME/esp/esp-idf}/export.sh" >/dev/null
fi
args=(-B "$dir" -D IDF_TARGET="$target" -D SDKCONFIG="$dir/sdkconfig"
      -D SDKCONFIG_DEFAULTS="$defaults")
[ -n "${PORT:-}" ] && args+=(-p "$PORT")
idf.py "${args[@]}" build "$@"
