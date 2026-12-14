#!/usr/bin/env bash
# Usage: ./render.sh [check|stl|png|web|all]   (default: all)
#   check  collision check: every stand-in component against the enclosure
#          and every other component
#   stl    printable parts into out/
#   print  stl, then check every part, as it sits on the bed, for overhangs
#          past 45 degrees (tools/overhang.py)
#   png    preview images into out/
#   web    out/viewer.html, the 3D viewer (see web.py)
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p out
what=${1:-all}
OS=(openscad --backend=manifold -q)

echo_var() { # file, -D setting, variable: value echoed by the file
    openscad -o out/echo.echo -D "$2" "$1" 2>/dev/null
    sed -n "s/^ECHO: $3 = \"*\([^\"]*\)\"*$/\1/p" out/echo.echo | head -1
}

check() {
    local f=$1 n bad=0
    n=$(echo_var "$f" echo_count=true COMP_COUNT)
    for ((i = 0; i < n; i++)); do
        log=$(openscad --backend=manifold -D "check=$i" -o out/check.stl "$f" 2>&1 || true)
        if ! grep -q -i "empty" <<<"$log"; then
            name=$(echo_var "$f" "echo_name=$i" COMP_NAME)
            echo "  COLLISION: $f component $i ($name)"
            bad=1
        fi
    done
    rm -f out/check.stl out/echo.echo
    [[ $bad == 0 ]] && echo "  $f: $n components, no collisions"
    return $bad
}

stl() {
    for p in body door front rear; do "${OS[@]}" -D "part=\"$p\"" -o "out/compute-$p.stl" compute.scad; done
    for p in bezel carrier cabinet base button fit_back; do "${OS[@]}" -D "part=\"$p\"" -o "out/monitor-$p.stl" monitor.scad; done
    ls -1 out/*.stl
}

png() {
    local O=("${OS[@]}" --imgsize=1400,1050 --colorscheme=Tomorrow --projection=p --autocenter --viewall)
    "${O[@]}" -D 'part="assembly"' --camera=0,0,0,62,0,218,0 -o out/compute-rear.png compute.scad
    "${O[@]}" -D 'part="assembly"' --camera=0,0,0,62,0,38,0  -o out/compute-front.png compute.scad
    "${O[@]}" -D 'part="open"'     --camera=0,0,0,70,0,120,0 -o out/compute-inside.png compute.scad
    "${O[@]}" -D 'part="assembly"' --camera=0,0,0,75,0,215,0 -o out/monitor-front.png monitor.scad
    "${O[@]}" -D 'part="assembly"' --camera=0,0,0,70,0,35,0  -o out/monitor-rear.png monitor.scad
    ls -1 out/*.png
}

case $what in
    check) check compute.scad; check monitor.scad; check monitor_flat.scad ;;
    stl) stl ;;
    print) stl >/dev/null; python3 tools/overhang.py out/*.stl ;;
    png) png ;;
    web) python3 web.py ;;
    all) check compute.scad; check monitor.scad; stl; python3 tools/overhang.py out/*.stl; png; python3 web.py ;;
esac
