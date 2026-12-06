#!/bin/sh
# SPDX-License-Identifier: MIT
#
# Fetch the Wolfenstein 3D shareware, version 1.4 (episode 1), and put its
# data files in DIR (default: data), named the way xwolf looks for them,
# with signon.wl1, the sign-on picture, made from Wolf4SDL's signon.c (the
# commit in PROVENANCE).
# Run it on a computer with curl, unzip, xxd and 7-Zip (7z or 7zz), not on
# the board: the data is inside an ARJ archive, which only 7-Zip unpacks.
#
#     ./fetch-shareware.sh [DIR]
#
# The shareware is id Software's, free to copy as it comes; it is not part
# of this repository.
set -e

dir=${1:-data}
url=https://www.gamers.org/pub/games/wolf3d/official/1wolf14.zip
md5=e6d75d885e408003d2f4751d8dfd1cb0
signon_url=https://raw.githubusercontent.com/KS-Presto/Wolf4SDL/dc8b250af35fb0ace68db5eb879490b50068c20e/signon.c
signon_md5=1cb20a247290220128d7e94e9f1ccf34
pic_md5=168767e99d553d8e3961282505016d74

if command -v 7zz > /dev/null; then
    sevenzip=7zz
elif command -v 7z > /dev/null; then
    sevenzip=7z
else
    echo "need 7-Zip (7z or 7zz) to unpack the data" >&2
    exit 1
fi
command -v xxd > /dev/null || { echo "need xxd to make the sign-on picture" >&2; exit 1; }

md5of() { (md5sum "$1" 2>/dev/null || md5 -r "$1") | cut -d' ' -f1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

curl -fsSL -o "$work/1wolf14.zip" "$url"
sum=$(md5of "$work/1wolf14.zip")
if [ "$sum" != "$md5" ]; then
    echo "1wolf14.zip: MD5 $sum, expected $md5" >&2
    exit 1
fi

# The zip holds a self-extracting ARJ archive (a DOS program with the
# archive after it) in three parts; 7-Zip finds the archive when not told
# what kind of file it is, so the joined file has no .arj name.
(cd "$work" && unzip -q 1wolf14.zip && cat WOLF3D1.1 WOLF3D1.2 WOLF3D1.3 > wolf3d1.bin)
mkdir -p "$work/x"
"$sevenzip" x -y -o"$work/x" "$work/wolf3d1.bin" > /dev/null

mkdir -p "$dir"
for f in "$work"/x/*.WL1; do
    cp "$f" "$dir/$(basename "$f" | tr 'A-Z' 'a-z')"
done
cp "$work/x/READ1ST.TXT" "$dir/" 2>/dev/null || true

# The sign-on picture: signon.c's first array (Wolfenstein's; the second is
# Spear of Destiny's), 320x200 bytes of palette indices.
curl -fsSL -o "$work/signon.c" "$signon_url"
sum=$(md5of "$work/signon.c")
if [ "$sum" != "$signon_md5" ]; then
    echo "signon.c: MD5 $sum, expected $signon_md5" >&2
    exit 1
fi
sed -n '/^#ifndef SPEAR/,/^#else/p' "$work/signon.c" | grep -o '0x[0-9A-Fa-f][0-9A-Fa-f]' |
    sed 's/^0x//' | xxd -r -p > "$work/signon.wl1"
sum=$(md5of "$work/signon.wl1")
if [ "$sum" != "$pic_md5" ]; then
    echo "signon.wl1: MD5 $sum, expected $pic_md5" >&2
    exit 1
fi
cp "$work/signon.wl1" "$dir/"
ls "$dir"
