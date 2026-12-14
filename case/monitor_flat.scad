// monitor_flat.scad: a flat-panel style monitor box for a 5" 4:3
// HDMI LCD (the first draft; monitor.scad is the CRT-style one).
//
// Parts (set `part`, or use render.sh):
//   assembly  monitor with stand-in LCD, driver board, keypad and ports
//   desk      monitor on its stand next to the compute box
//   bezel     front frame (print face down)
//   back      back shell: keypad buttons, USB-C power in, HDMI in (print
//             back face down; its 45° slopes need no supports)
//   button    one keypad button cap (print one per key)
//   stand     neck (print on its side)
//   base      stand base (print flat)
//
// Frame: x across (0 = centre; +x is on your right seen from behind),
//        y up (0 = bottom edge), z depth (0 = front face, +z toward the back).

include <lib.scad>
use <compute.scad>

part  = "assembly";
check = -1;
echo_count = false;
echo_name  = -1;

$fn = $preview ? 40 : 72;

// ---- LCD -------------------------------------------------------------------
lcd      = [117.82, 88.5, 5.7]; // module outline incl. backlight: 5" 4:3 panel (measured; width taken in two parts, 69.5 + 48.32)
lcd_border = [6.44, 2.3, 6.84]; // outline edge to the active area: left/right, top, bottom (measured; bottom = flex cable edge)
lcd_view = [lcd[0] - 2 * lcd_border[0], lcd[1] - lcd_border[1] - lcd_border[2]];   // active area: 104.94 x 79.36
lcd_view_off = [0, (lcd_border[2] - lcd_border[1]) / 2];   // active-area centre relative to the outline centre: 2.27 up
lcd_clr  = 0.4;

// ---- Box -------------------------------------------------------------------
b_side  = 9;      // bezel border left / right
b_top   = 9;
b_chin  = 18;
front_t = 2.0;    // bezel plate in front of the LCD
mwall   = 2.2;
mcr     = 5;      // corner radius
rim_flat = 5;     // straight part of the back shell before the slope
slope    = 16;    // depth of the 45° slope (keep >= the inset of the hump)
hump     = [108, 80];   // back face size
hump_r   = 8;
chin_label = "";

MW = lcd[0] + 2 * lcd_clr + 2 * b_side;
MH = lcd[1] + 2 * lcd_clr + b_top + b_chin;
bz = front_t + lcd[2] + 0.5;      // bezel depth (LCD pocket + plate)
Z_back = bz + rim_flat + slope;   // back face
Zbi = Z_back - mwall;             // back face, inside
hy0 = (MH - hump[1]) / 2;         // bottom of the back face
lcd_c = [0, b_chin + lcd_clr + lcd[1] / 2];

corner_in = 4.5;  // screw positions from the outer edges

// ---- Inside, mounted on the back face --------------------------------------
// LCD driver board, component side toward the LCD. [x0, y0] is its lower
// left corner seen from behind.
drv      = [71, 50];
drv_pos  = [-hump[0] / 2 + mwall + 2, hy0 + mwall + 1.2];
drv_standoff = 3.5;
drv_comp_h   = 8;
drv_holes    = [[3, 3], [68, 3], [3, 47], [68, 47]];

// Keypad board, switches toward the back face. Buttons are x offsets from the
// board centre; labels are engraved under the holes (seen from behind).
kp        = [70, 14];
kp_c      = [0, hy0 + hump[1] - mwall - 1.2 - 7];
kp_keys   = [-24, -12, 0, 12, 24];
kp_labels = ["PWR", "MENU", "-", "+", "AUTO"];
kp_holes  = [-31.5, 31.5];          // standoff x offsets, on the board centre line
sw_h      = 5.0;                // tact switch: PCB to top of actuator
cap_d     = 5.0;
cap_flange = [8.0, 1.2];        // flange d, thickness
cap_proud = 1.5;

// Ports in the back face: [type, x, y, rotation] (see lib.scad for types).
back_ports = [                       // y measured up from the back face's bottom edge
    ["hdmi_pm", 37, hy0 + 22.2, 90],
    ["usbc",    37, hy0 + 50.2, 0],
];

// ---- Stand -------------------------------------------------------------------
tilt   = 8;        // lean back, degrees
lift   = 14;       // bottom edge above the base
stand_y = (drv_pos[1] + drv[1] + kp_c[1] - kp[1] / 2) / 2;   // between driver and keypad
stand_holes = [-16, 16];
neck_w = 46;
plate  = [neck_w, 11, 4];
base   = [130, 92, 5];
base_z0 = -18;
foot   = [neck_w, 8, 28];

// =============================================================================

module rim_outline(o = 0) translate([-MW / 2 + o, o]) rrect([MW - 2 * o, MH - 2 * o], mcr - o);
module hump_outline(o = 0) translate([-hump[0] / 2 + o, hy0 + o]) rrect([hump[0] - 2 * o, hump[1] - 2 * o], hump_r - o);

module shell_outer() hull() {
    translate([0, 0, bz]) linear_extrude(rim_flat) rim_outline();
    translate([0, 0, Z_back - eps]) linear_extrude(eps) hump_outline();
}
module shell_inner() hull() {
    translate([0, 0, bz - 1]) linear_extrude(rim_flat + 1) rim_outline(mwall);
    translate([0, 0, Zbi - eps]) linear_extrude(eps) hump_outline(mwall);
}

function corners() = [for (sx = [-1, 1], y = [corner_in, MH - corner_in]) [sx * (MW / 2 - corner_in), y]];

// ---- Bezel ---------------------------------------------------------------------
module bezel() {
    vw = [lcd_view[0] + 1.0, lcd_view[1] + 1.0];
    vc = lcd_c + lcd_view_off;
    difference() {
        linear_extrude(bz) rim_outline();
        // LCD pocket
        translate([lcd_c[0], lcd_c[1], front_t]) linear_extrude(bz) rrect_c([lcd[0] + 2 * lcd_clr, lcd[1] + 2 * lcd_clr], 0.5);
        // window, chamfered toward the front
        translate([vc[0], vc[1], -eps]) hull() {
            linear_extrude(eps) rrect_c([vw[0] + 2 * front_t, vw[1] + 2 * front_t], 1);
            translate([0, 0, front_t]) linear_extrude(1) rrect_c(vw, 0.5);
        }
        for (c = corners()) translate([c[0], c[1], bz - insert_depth]) cylinder(d = insert_d, h = insert_depth + 1);
        // accent groove across the chin
        translate([0, b_chin / 2 - 1, -1]) linear_extrude(1.5) rrect_c([MW - 40, 0.8], 0.4);
        if (chin_label != "")
            translate([0, b_chin / 2 + 3.5, -1]) linear_extrude(1.6) mirror([1, 0, 0])
                text(chin_label, size = 4, halign = "center", valign = "center", font = "Liberation Sans:style=Bold");
    }
}

// ---- Back shell ----------------------------------------------------------------
module port_frame(p) translate([p[1], p[2], Zbi]) rotate([-90, 0, 0]) rotate([0, p[3], 0]) children();

module back_shell() {
    difference() {
        union() {
            difference() {
                shell_outer();
                shell_inner();
            }
            intersection() {
                shell_outer();
                union() {
                    // corner screw columns
                    for (c = corners()) translate([c[0], c[1], bz]) cylinder(d = boss_d, h = Z_back);
                    // posts that hold the LCD in its pocket
                    for (sx = [-1, 1], dy = [-22, 22])
                        translate([sx * (lcd[0] / 2 - 2.5) - 1.8, lcd_c[1] + dy - 5, front_t + lcd[2]])
                            cube([3.6, 10, Z_back]);
                    // driver board standoffs
                    for (h = drv_holes) translate([drv_pos[0] + h[0], drv_pos[1] + h[1], Zbi - drv_standoff]) cylinder(d = 5.5, h = drv_standoff + 1);
                    // keypad standoffs
                    for (x = kp_holes) translate([kp_c[0] + x, kp_c[1], Zbi - kp_standoff() + 1.6]) cylinder(d = 5.5, h = kp_standoff());
                    // stand screw pads (screw heads inside)
                    for (x = stand_holes) translate([x, stand_y, Zbi - 1.5]) cylinder(d = 9, h = 2);
                }
            }
            for (p = back_ports) port_frame(p) cradle(p[0]);
            // the LCD posts reach past the shell's front edge into the pocket
            for (sx = [-1, 1], dy = [-22, 22])
                translate([sx * (lcd[0] / 2 - 2.5) - 1.8, lcd_c[1] + dy - 5, front_t + lcd[2]])
                    cube([3.6, 10, bz - front_t - lcd[2] + 1]);
        }
        // screws into the bezel: clearance + counterbore from the back
        for (c = corners()) {
            translate([c[0], c[1], bz - 1]) cylinder(d = screw_d, h = Z_back);
            translate([c[0], c[1], bz + 5]) cylinder(d = screw_head_d, h = Z_back);
        }
        for (h = drv_holes) translate([drv_pos[0] + h[0], drv_pos[1] + h[1], Zbi - drv_standoff - 1]) cylinder(d = m2_pilot_d, h = drv_standoff);
        for (x = kp_holes) translate([kp_c[0] + x, kp_c[1], Zbi - kp_standoff() + 1]) cylinder(d = m2_pilot_d, h = kp_standoff() - 2);
        // keypad buttons and their labels
        for (i = [0 : len(kp_keys) - 1]) {
            translate([kp_c[0] + kp_keys[i], kp_c[1], Zbi - 3]) cylinder(d = cap_d + 0.6, h = mwall + 4);
            translate([kp_c[0] + kp_keys[i], kp_c[1] + 5.5, Z_back - 0.5]) linear_extrude(1)
                text(kp_labels[i], size = 2.6, halign = "center", valign = "center", font = "Liberation Sans:style=Bold");
        }
        // stand screws (M3 from inside into inserts in the stand plate)
        for (x = stand_holes) translate([x, stand_y, Zbi - 3]) cylinder(d = screw_d, h = mwall + 4);
        for (p = back_ports)
            translate([p[1], p[2], Zbi - 1]) linear_extrude(mwall + 2) rotate(p[3]) cutout2d(p[0]);
    }
}

function kp_standoff() = sw_h + cap_flange[1] + 0.3 + 1.6;   // back face to PCB bottom

module button_cap() {
    cylinder(d = cap_flange[0], h = cap_flange[1]);
    cylinder(d = cap_d, h = cap_flange[1] + mwall + cap_proud);
    translate([0, 0, cap_flange[1] + mwall + cap_proud - eps]) cylinder(d1 = cap_d, d2 = cap_d - 1, h = 0.5);
}

// Caps in place: flange inside the back face, 0.15 mm off it.
module caps_placed() {
    for (k = kp_keys) translate([kp_c[0] + k, kp_c[1], Zbi - cap_flange[1] - 0.15]) button_cap();
}

// ---- Stand -----------------------------------------------------------------------
// World frame for the desk: y up, z back, base top at y = 0.
module mon_tf() translate([0, lift, 0]) rotate([tilt, 0, 0]) children();

module neck() {
    difference() {
        union() {
            mon_tf() translate([-plate[0] / 2, stand_y - plate[1] / 2, Z_back + 0.05]) cube(plate);
            hull() {
                mon_tf() translate([-neck_w / 2, stand_y - plate[1] / 2, Z_back + plate[2] - 1]) cube([neck_w, plate[1], 1]);
                translate([-neck_w / 2, 0, Z_back + 14]) cube([neck_w, foot[1], foot[2]]);
            }
        }
        // inserts for the screws that come through the back face
        mon_tf() for (x = stand_holes) translate([x, stand_y, Z_back - 1]) cylinder(d = insert_d, h = insert_depth + 1);
        // inserts for the base screws
        for (dz = [7, foot[2] - 7]) translate([0, -1, Z_back + 14 + dz]) rotate([-90, 0, 0]) cylinder(d = insert_d, h = insert_depth + 1);
        // weight-saving window, also a cable pass
        hull() {
            mon_tf() translate([0, stand_y - 18, Z_back + 2]) rotate([0, 90, 0]) cylinder(d = 8, h = neck_w + 2, center = true);
            translate([0, foot[1] + 8, Z_back + 14 + foot[2] / 2]) rotate([0, 90, 0]) cylinder(d = 10, h = neck_w + 2, center = true);
        }
    }
}

module stand_base() {
    difference() {
        rotate([90, 0, 0]) linear_extrude(base[2]) translate([-base[0] / 2, base_z0]) rrect([base[0], base[1]], 10);
        for (dz = [7, foot[2] - 7]) translate([0, -base[2] - 1, Z_back + 14 + dz]) rotate([-90, 0, 0]) {
            cylinder(d = screw_d, h = base[2] + 2);
            cylinder(d1 = screw_head_d + 1, d2 = screw_d, h = 1 + 1.8);
        }
    }
}

// Stand in the monitor frame (for collision checks).
module stand_in_monitor_frame() rotate([-tilt, 0, 0]) translate([0, -lift, 0]) { neck(); stand_base(); }

// ---- Stand-in components ---------------------------------------------------------
module lcd_dummy() {
    translate([lcd_c[0] - lcd[0] / 2, lcd_c[1] - lcd[1] / 2, front_t + 0.01]) cube([lcd[0], lcd[1], lcd[2] - 0.02]);
}
module driver_dummy() {
    translate([drv_pos[0], drv_pos[1], Zbi - drv_standoff - 1.6]) {
        cube([drv[0], drv[1], 1.6]);
        translate([2, 2, -drv_comp_h]) cube([drv[0] - 4, drv[1] - 4, drv_comp_h]);
    }
}
module keypad_dummy() {
    translate([kp_c[0], kp_c[1], Zbi - kp_standoff()]) {
        translate([-kp[0] / 2, -kp[1] / 2, 0]) cube([kp[0], kp[1], 1.6]);
        for (k = kp_keys) translate([k, 0, 1.6]) {
            translate([-3, -3, 0]) cube([6, 6, 3.5]);
            cylinder(d = 3.5, h = sw_h);
        }
        translate([-kp[0] / 2 + 8, -kp[1] / 2 + 1, -3]) cube([kp[0] - 16, kp[1] - 2, 3]);   // leads, connector
    }
}
module port_dummy(i) { p = back_ports[i]; port_frame(p) cradle_dummy(p[0], pcb_len = 14, panel_t = mwall); }

function comp_count() = 5 + len(back_ports);
function comp_name(i) = ["LCD", "driver board", "keypad", "button caps", "stand"][i] != undef
    ? ["LCD", "driver board", "keypad", "button caps", "stand"][i] : str("port ", back_ports[i - 5][0]);
module comp(i) {
    if (i == 0) lcd_dummy();
    else if (i == 1) driver_dummy();
    else if (i == 2) keypad_dummy();
    else if (i == 3) caps_placed();
    else if (i == 4) stand_in_monitor_frame();
    else port_dummy(i - 5);
}

module enclosure() { bezel(); back_shell(); }

module monitor_assembly(open = false) {
    if (!open) color("#2b2d31") bezel();
    color("#d8d8d4") back_shell();
    if (!open) color("#0d1b2a") lcd_dummy();
    color("#2e7d32") driver_dummy();
    color("#2e7d32") keypad_dummy();
    color("#444") caps_placed();
    color("#b0b0b0") for (i = [0 : len(back_ports) - 1]) port_dummy(i);
}

module desk() {
    rotate([90, 0, 0]) {
        mon_tf() monitor_assembly();
        color("#d8d8d4") neck();
        color("#2b2d31") stand_base();
    }
    // compute box beside it, front facing the same way as the screen
    translate([MW / 2 + 70, -20, 0]) rotate([0, 0, 180]) compute_assembly();
}

// ---- Output ----------------------------------------------------------------------
if (echo_count) echo(COMP_COUNT = comp_count());
if (echo_name >= 0) echo(COMP_NAME = comp_name(echo_name));
if (echo_count || echo_name >= 0) cube(1);
else if (check >= 0) {
    intersection() {
        comp(check);
        union() {
            enclosure();
            if (check + 1 < comp_count()) for (j = [check + 1 : comp_count() - 1]) comp(j);
        }
    }
} else if (part == "assembly") monitor_assembly();
else if (part == "open") rotate([0, 180, 0]) monitor_assembly(open = true);
else if (part == "desk") desk();
else if (part == "bezel") bezel();
else if (part == "back") translate([0, 0, Z_back]) rotate([180, 0, 0]) back_shell();
else if (part == "button") button_cap();
else if (part == "stand") rotate([0, 90, 0]) neck();
else if (part == "base") rotate([-90, 0, 0]) stand_base();
