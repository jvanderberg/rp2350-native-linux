#!/bin/sh
# cref.sh OUT [CC]: build C pulse (../../../pulse) as a reference for the
# scripted tests, reading $PULSE_PROC instead of /proc like pulse-rs does.
# Only the two calls that name /proc change: open() and opendir() get a
# wrapper that swaps a leading "/proc" for $PULSE_PROC.
set -e
here=$(cd "$(dirname "$0")" && pwd)
src=$here/../../../pulse
out=$1
CC=${2:-cc}
# macOS hides SIGWINCH under _POSIX_C_SOURCE
[ "$(uname)" = Darwin ] && CFLAGS="-D_DARWIN_C_SOURCE"
tmp=$out.d
rm -rf "$tmp"
mkdir -p "$tmp/pulse"
cp "$src"/pulse.c "$src"/pulse_draw.c "$src"/pulse.h "$src"/pulse_ui.h "$tmp/pulse/"
cp -R "$src/../lib" "$tmp/lib"
{
	sed -n '1,/#include "pulse.h"/p' "$src/pulse_data.c"
	cat <<'C'
#include <stdlib.h>
static const char *proc_path(const char *p, char *buf, size_t n)
{
    const char *root = getenv("PULSE_PROC");

    if (root == NULL || strncmp(p, "/proc", 5) != 0)
        return p;
    snprintf(buf, n, "%s%s", root, p + 5);
    return buf;
}
static int open_p(const char *p, int fl)
{
    char b[512];
    return open(proc_path(p, b, sizeof b), fl);
}
static DIR *opendir_p(const char *p)
{
    char b[512];
    return opendir(proc_path(p, b, sizeof b));
}
#define open(p, f) open_p(p, f)
#define opendir(p) opendir_p(p)
C
	sed -n '/#include "pulse.h"/,$p' "$src/pulse_data.c" | sed 1d
} > "$tmp/pulse/pulse_data.c"
cd "$tmp/pulse"
for f in pulse.c pulse_draw.c pulse_data.c; do
	$CC $CFLAGS -c $f -o ${f%.c}.o
done
$CC -o "$out" pulse.o pulse_draw.o pulse_data.o
