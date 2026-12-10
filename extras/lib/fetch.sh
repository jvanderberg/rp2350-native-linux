# SPDX-License-Identifier: MIT
#
# Shared by the fetch-shareware.sh scripts: downloading and unpacking, on
# a computer or on the board. Source it with `here` set to the script's
# directory (the extras layout: ../lib, ../xweb, ../unarc next to it).
#
#   fetch URL FILE       curl, else xweb -get (the board: busybox wget
#                        has no HTTPS)
#   check FILE MD5       stop unless FILE's MD5 is MD5
#   unpack ARCHIVE DIR [NAME...]
#                        unarc (the board's, or one on PATH or built in
#                        ../unarc), else 7-Zip; ZIP, ARJ or LHA, also
#                        behind a DOS self-extractor
#
# The User-Agent is the scripts' own: gamers.org turns away Wget's (and
# a browser's).

here=${here:?source fetch.sh with here set}
ua=fetch-shareware

fetch() {
    if command -v curl > /dev/null; then
        curl -fsSL -A "$ua" -o "$2" "$1"
    elif [ -x "$here/../xweb/xweb" ]; then
        "$here/../xweb/xweb" -ua "$ua" -get "$1" "$2"
    else
        echo "need curl, or xweb (../xweb/xweb), to download $1" >&2
        exit 1
    fi
}

md5of() { (md5sum "$1" 2> /dev/null || md5 -r "$1") | cut -d' ' -f1; }

check() {
    sum=$(md5of "$1")
    if [ "$sum" != "$2" ]; then
        echo "$(basename "$1"): MD5 $sum, expected $2" >&2
        exit 1
    fi
}

unpack() {
    a=$1
    d=$2
    shift 2
    for u in "$here/../unarc/unarc" "$(command -v unarc)" \
        "$here/../unarc/target/release/unarc"; do
        if [ -n "$u" ] && [ -x "$u" ]; then
            "$u" -d "$d" "$a" "$@" > /dev/null
            return
        fi
    done
    for s in 7zz 7z; do
        if command -v $s > /dev/null; then
            $s x -y -o"$d" "$a" "$@" > /dev/null
            return
        fi
    done
    echo "need unarc (extras/unarc: ./build.sh host) or 7-Zip to unpack $(basename "$a")" >&2
    exit 1
}
