#!/bin/sh
# SPDX-License-Identifier: MIT
#
# Fetch the Wolfenstein 3D shareware, version 1.4 (episode 1), and put its
# data files, named the way xwolf looks for them, in DIR (default: this
# directory, where ./xwolf looks for them), with signon.wl1, the sign-on
# picture, made from Wolf4SDL's signon.c (the commit in PROVENANCE).
# Runs on the board (with xweb and unarc from the extras bundle next to
# this directory) or on a computer with curl, xxd, and unarc or 7-Zip; see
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
url=https://www.gamers.org/pub/games/wolf3d/official/1wolf14.zip
md5=e6d75d885e408003d2f4751d8dfd1cb0
signon_url=https://raw.githubusercontent.com/KS-Presto/Wolf4SDL/dc8b250af35fb0ace68db5eb879490b50068c20e/signon.c
signon_md5=1cb20a247290220128d7e94e9f1ccf34
pic_md5=168767e99d553d8e3961282505016d74

command -v xxd > /dev/null || { echo "need xxd to make the sign-on picture" >&2; exit 1; }

# the work in DIR, not /tmp: on the board /tmp is a small RAM disk
mkdir -p "$dir"
work=$(mktemp -d "$dir/.fetch.XXXXXX")
trap 'rm -rf "$work"' EXIT

fetch "$url" "$work/1wolf14.zip"
check "$work/1wolf14.zip" "$md5"

# The zip holds a self-extracting ARJ archive (a DOS program with the
# archive after it) in three parts. The joined file has no .arj name, so
# that 7-Zip, too, looks for the archive in it.
unpack "$work/1wolf14.zip" "$work" WOLF3D1.1 WOLF3D1.2 WOLF3D1.3
say "joining WOLF3D1.1, WOLF3D1.2 and WOLF3D1.3"
cat "$work/WOLF3D1.1" "$work/WOLF3D1.2" "$work/WOLF3D1.3" > "$work/wolf3d1.bin"
unpack "$work/wolf3d1.bin" "$work/x"

for f in "$work"/x/*.WL1; do
    cp "$f" "$dir/$(basename "$f" | tr '[:upper:]' '[:lower:]')"
done
cp "$work/x/READ1ST.TXT" "$dir/" 2>/dev/null || true

# The sign-on picture: signon.c's first array (Wolfenstein's; the second is
# Spear of Destiny's), 320x200 bytes of palette indices.
fetch "$signon_url" "$work/signon.c"
check "$work/signon.c" "$signon_md5"
say "making signon.wl1, the sign-on picture"
sed -n '/^#ifndef SPEAR/,/^#else/p' "$work/signon.c" | grep -o '0x[0-9A-Fa-f][0-9A-Fa-f]' |
    sed 's/^0x//' | xxd -r -p > "$work/signon.wl1"
check "$work/signon.wl1" "$pic_md5"
cp "$work/signon.wl1" "$dir/"
say "installed the .wl1 files and READ1ST.TXT in $dir"
if [ "$dir" = "$here" ]; then
    say "done; run it there: cd $dir && ./xwolf"
fi
