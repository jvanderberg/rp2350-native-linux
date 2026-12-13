#!/bin/sh
# SPDX-License-Identifier: MIT
# Run inside the build container, like atrans/busybox-atrans.sh.
set -eu
sed '/^  \.note\.gnu\.build-id/i\
  INCLUDE /native/extras/consoles/glass-ram.ld' /native/atrans/atrans-v3.ld >glass.ld
grep -q 'INCLUDE .*glass-ram.ld' glass.ld
