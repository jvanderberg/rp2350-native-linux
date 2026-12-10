#!/bin/sh
# SPDX-License-Identifier: MIT
#
# Fetch the Doom shareware, version 1.9 (episode 1, Knee-Deep in the Dead),
# and put doom1.wad in DIR (default: this directory, where ./doom looks for
# it), with its README.TXT.
# Runs on the board (with xweb and unarc from the extras bundle next to
# this directory) or on a computer with curl and unarc or 7-Zip; see
# ../lib/fetch.sh.
#
#     ./fetch-shareware.sh [DIR]
#
# The shareware is id Software's, free to copy as it comes; it is not part
# of this repository.
set -e

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=SCRIPTDIR/../lib/fetch.sh
. "$here/../lib/fetch.sh"

dir=${1:-$here}
url=https://www.gamers.org/pub/idgames/idstuff/doom/doom19s.zip
md5=244d181457c9be5f28b91b488e67e042
wad_md5=f0cefca49926d00903cf57551d901abe

# the work in DIR, not /tmp: on the board /tmp is a small RAM disk
mkdir -p "$dir"
work=$(mktemp -d "$dir/.fetch.XXXXXX")
trap 'rm -rf "$work"' EXIT

fetch "$url" "$work/doom19s.zip"
check "$work/doom19s.zip" "$md5"

# The zip holds id's installer in two parts: a DOS program (DEICE.EXE's
# archive) with a ZIP after it, once they are joined.
unpack "$work/doom19s.zip" "$work" DOOMS_19.1 DOOMS_19.2
say "joining DOOMS_19.1 and DOOMS_19.2"
cat "$work/DOOMS_19.1" "$work/DOOMS_19.2" > "$work/dooms19.bin"
rm "$work/DOOMS_19.1" "$work/DOOMS_19.2" "$work/doom19s.zip"
unpack "$work/dooms19.bin" "$work/x" DOOM1.WAD README.TXT
check "$work/x/DOOM1.WAD" "$wad_md5"

mv "$work/x/DOOM1.WAD" "$dir/doom1.wad"
mv "$work/x/README.TXT" "$dir/"
say "installed doom1.wad and README.TXT in $dir"
if [ "$dir" = "$here" ]; then
    say "done; run it there: cd $dir && ./doom"
fi
