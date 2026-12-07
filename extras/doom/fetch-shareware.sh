#!/bin/sh
# SPDX-License-Identifier: MIT
#
# Fetch the Doom shareware, version 1.9 (episode 1, Knee-Deep in the Dead),
# and put doom1.wad in DIR (default: data), with its README.TXT.
# Run it on a computer with curl, unzip and 7-Zip (7z or 7zz), not on the
# board: the WAD is inside id's installer archive, which 7-Zip unpacks.
#
#     ./fetch-shareware.sh [DIR]
#
# The shareware is id Software's, free to copy as it comes; it is not part
# of this repository.
set -e

dir=${1:-data}
url=https://www.gamers.org/pub/idgames/idstuff/doom/doom19s.zip
md5=244d181457c9be5f28b91b488e67e042
wad_md5=f0cefca49926d00903cf57551d901abe

if command -v 7zz > /dev/null; then
    sevenzip=7zz
elif command -v 7z > /dev/null; then
    sevenzip=7z
else
    echo "need 7-Zip (7z or 7zz) to unpack the data" >&2
    exit 1
fi

md5of() { (md5sum "$1" 2>/dev/null || md5 -r "$1") | cut -d' ' -f1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

curl -fsSL -o "$work/doom19s.zip" "$url"
sum=$(md5of "$work/doom19s.zip")
if [ "$sum" != "$md5" ]; then
    echo "doom19s.zip: MD5 $sum, expected $md5" >&2
    exit 1
fi

# The zip holds id's installer: an archive in two parts that DEICE.EXE
# unpacks on DOS; 7-Zip finds the archive in the joined file.
(cd "$work" && unzip -q doom19s.zip && cat DOOMS_19.1 DOOMS_19.2 > dooms19.bin)
mkdir -p "$work/x"
"$sevenzip" x -y -o"$work/x" "$work/dooms19.bin" DOOM1.WAD README.TXT > /dev/null
sum=$(md5of "$work/x/DOOM1.WAD")
if [ "$sum" != "$wad_md5" ]; then
    echo "DOOM1.WAD: MD5 $sum, expected $wad_md5" >&2
    exit 1
fi

mkdir -p "$dir"
cp "$work/x/DOOM1.WAD" "$dir/doom1.wad"
cp "$work/x/README.TXT" "$dir/"
ls "$dir"
