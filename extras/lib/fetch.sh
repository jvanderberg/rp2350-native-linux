# SPDX-License-Identifier: MIT
#
# Shared by the fetch-shareware.sh scripts: downloading and unpacking, on
# a computer or on the board. Source it with `here` set to the script's
# directory (the extras layout: ../lib, ../xweb, ../unarc next to it).
#
#   say MESSAGE...       tell what is happening
#   fetch URL FILE       curl, else xweb -get (the board: busybox wget
#                        has no HTTPS)
#   check FILE MD5       stop unless FILE's MD5 is MD5
#   unpack ARCHIVE DIR [NAME...]
#                        unarc (the board's, or one on PATH or built in
#                        ../unarc), else 7-Zip; ZIP, ARJ or LHA, also
#                        behind a DOS self-extractor
#
# Sourcing it finds the downloader and the unpacker, and stops if either
# is missing, before anything is downloaded.
#
# The User-Agent is the scripts' own: gamers.org turns away Wget's (and
# a browser's).

here=${here:?source fetch.sh with here set}
ua=fetch-shareware

# the downloader and the unpacker, found before anything is downloaded
if command -v curl > /dev/null; then
    get=curl
elif [ -x "$here/../xweb/xweb" ]; then
    get=xweb
else
    echo "need curl, or xweb (../xweb/xweb), to download" >&2
    exit 1
fi
# this unarc, not another of the name (FreeArc's)
is_unarc() { [ -x "$1" ] && "$1" -h 2> /dev/null | grep 'ZIP, ARJ or LHA' > /dev/null; }
unarc=
for u in "$here/../unarc/unarc" "$(command -v unarc)" "$here/../unarc/target/release/unarc"; do
    if [ -n "$u" ] && is_unarc "$u"; then
        unarc=$u
        break
    fi
done
sevenzip=
if [ -z "$unarc" ]; then
    for s in 7zz 7z; do
        if command -v $s > /dev/null; then
            sevenzip=$s
            break
        fi
    done
    if [ -z "$sevenzip" ]; then
        echo "need unarc (extras/unarc: ./build.sh host) or 7-Zip to unpack" >&2
        exit 1
    fi
fi

say() { echo "fetch-shareware: $*"; }

fetch() {
    host=${1#*://}
    say "downloading $(basename "$2") from ${host%%/*}"
    if [ $get = curl ]; then
        curl -fsSL -A "$ua" -o "$2" "$1"
    else
        "$here/../xweb/xweb" -ua "$ua" -get "$1" "$2"
    fi
}

md5of() { (md5sum "$1" 2> /dev/null || md5 -r "$1") | cut -d' ' -f1; }

check() {
    say "checking $(basename "$1")"
    sum=$(md5of "$1")
    if [ "$sum" != "$2" ]; then
        echo "fetch-shareware: $(basename "$1"): MD5 $sum, expected $2" >&2
        exit 1
    fi
}

unpack() {
    a=$1
    d=$2
    shift 2
    say "unpacking $(basename "$a")"
    if [ -n "$unarc" ]; then
        "$unarc" -d "$d" "$a" "$@" > /dev/null
    else
        $sevenzip x -y -o"$d" "$a" "$@" > /dev/null
    fi
}
