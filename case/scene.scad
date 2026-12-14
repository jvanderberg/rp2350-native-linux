// scene.scad: both boxes side by side on a desk (z up, screens facing +y).
// web.py exports each named piece from here for the web viewer.
use <compute.scad>
use <monitor.scad>

item = "";        // "compute:<name>" or "monitor:<name>"; empty = everything
$fn = 48;

gap = 30;
md = monitor_dims();
cd = compute_dims();

module place_monitor() translate([0, 0, md[2]]) rotate([90, 0, 0]) children();
module place_compute() translate([md[0] / 2 + gap + cd[0], 0, cd[3]]) rotate([0, 0, 180]) children();

function after_colon(s) = let(i = search(":", s)[0]) [for (k = [i + 1 : len(s) - 1]) s[k]];
function join(a) = len(a) == 0 ? "" : str(a[0], join([for (k = [1 : len(a) - 1]) a[k]]));
function prefix(s) = let(i = search(":", s)[0]) join([for (k = [0 : i - 1]) s[k]]);

if (item == "") {
    place_compute() compute_assembly();
    place_monitor() monitor_assembly();
} else if (prefix(item) == "compute") place_compute() compute_item(join(after_colon(item)));
else if (prefix(item) == "monitor") place_monitor() monitor_item(join(after_colon(item)));
