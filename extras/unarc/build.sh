#!/bin/sh
# SPDX-License-Identifier: MIT
# build.sh [board|host]: build unarc, for the board (default) or this machine;
# see tools/board-cargo.sh.
exec "$(dirname "$0")/../../tools/board-cargo.sh" "$(dirname "$0")" "$@"
