// monitor.scad: a CRT-style monitor for a 5" 4:3 HDMI LCD.
//
// A deep cabinet with a tapered, vented rear hood, a thick bezel with the
// screen recessed behind a 45° bevel, and a pedestal foot. The LCD's
// control keypad comes out on the back, with USB-C power in and an HDMI
// panel-mount jack.
//
// Parts (set `part`, or use render.sh):
//   assembly  monitor with stand-in LCD, driver board, keypad and ports
//   bezel     front frame; its rear plug slides into the cabinet (print face down)
//   carrier   plate behind the LCD: holds it in the bezel, carries the driver
//             board (print flat)
//   cabinet   the body (print back face down: its slopes need no supports)
//   base      pedestal foot (print flat)
//   button    one keypad button cap (print one per key)
//
// Frame: x across (0 = centre; +x is on your right seen from behind),
//        y up (0 = underside of the cabinet), z depth (0 = bezel front,
//        +z toward the back).

include <lib.scad>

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
fpc_slot = [34, 7];             // carrier slot for the LCD's flex cable: 30 mm wide, centred on the bottom (long) edge

// ---- Bezel -------------------------------------------------------------------
b_side  = 14;     // border left / right of the LCD
b_top   = 14;
b_chin  = 24;
bevel_d = 5;      // how far the screen sits behind the bezel face (45° bevel)
window_r = 3;     // screen window corner radius, rounded like a CRT tube. The window
                  // grows past the active area just enough that the rounded corners
                  // clear its corner pixels (the extra shows the LCD's black mask)
plate_t = 1.2;    // lip in front of the LCD
mcr     = 7;      // front corner radius
plug_d  = 8;      // rear plug that slides into the cabinet
plug_t  = 2;
plug_clr = 0.3;
chin_label = "";
chin_led = true;  // a 3 mm power LED in the chin: the keypad's red/green LED, moved there on wires
chin_led_h = 5.3; // LED from its flange to the dome tip: the tip sits flush with the face

// ---- Cabinet -----------------------------------------------------------------
mwall   = 2.2;
front_d = 38;           // straight part behind the bezel
cab_d   = 93;           // cabinet depth behind the bezel: keeps the 42 mm LCD flex cable reaching the driver board
back    = [100, 86];    // back face (bottom edge flush with the cabinet floor); tall enough to keep the top slope printable (37°)
back_r  = 6;
top_vents = 7;          // slots across the sloping top

FW = lcd[0] + 2 * lcd_clr + 2 * b_side;
FH = lcd[1] + 2 * lcd_clr + b_top + b_chin;
lcd_z0 = bevel_d + plate_t;            // LCD front face
bz = lcd_z0 + lcd[2];                  // bezel back face: the carrier presses the LCD here
Z_back = bz + cab_d;
Zbi = Z_back - mwall;
lcd_c = [0, b_chin + lcd_clr + lcd[1] / 2];

// ---- Carrier -------------------------------------------------------------------
carrier_t = 2.5;
carrier_holes = [for (sx = [-1, 1], dy = [-25, 25]) [sx * (lcd[0] / 2 + lcd_clr + 3), lcd_c[1] + dy]];

// ---- LCD driver board ---------------------------------------------------------------
// The common HDMI/VGA/AV board (PCB800099 type), lying on rails on the cabinet
// floor, components up, its input edge against the back face so the jacks come
// straight out of it. Its 50-pin LCD connector is on the far edge, facing the LCD.
// Board coordinates: u along the input edge from the left end seen from behind,
// w in from the input edge. Holes measured; jack positions and how far each
// jack sticks out past the PCB edge read off a perspective-corrected photo
// scaled to the measured outline (about +-1 mm).
drv      = [90, 62.35];               // PCB: length along the jack edge, depth (measured)
drv_x0   = -drv[0] / 2;                 // left end of the board
drv_gap  = 0.3;                         // HDMI shell front to the back face (an HDMI plug only reaches ~2.5 mm in)
drv_front = 1.1;                        // HDMI shell front past the PCB edge
drv_rail_h = 5;                         // floor to PCB underside (standoff height)
drv_comp_h = 13;                        // tallest parts (DB15, RCA)
drv_hole_d = 3.3;
drv_hole_u = [4.35, 3.2];               // hole centres from the DC end and from the AV end, set by two fit prints
drv_hole_w = [17.44 + drv_hole_d / 2 - 1, drv[1] - 2.7 - drv_hole_d / 2 - 1];   // hole centres in from the jack edge: measured to
                                        // the hole edges, then 1 mm toward the jacks after the second fit print
drv_holes  = [for (u = [drv_hole_u[0], drv[0] - drv_hole_u[1]], w = drv_hole_w) [u, w]];
boss_d     = 8;                         // standoff diameter round an M3 heat-set insert (insert_d, insert_depth in lib.scad)
// [type, u (centre along the edge), height of the jack centre above the PCB top (edge-on photo),
//  how far the jack body sticks out past the PCB edge (vga: its flange)]
drv_ports = [
    ["dc",   10.7, 6.3, 2.5],
    ["hdmi", 27.3, 3.6, 1.1],
    ["vga",  56.3, 6.1, 0],
    ["rca",  81.5, 6.7, 0],
];
drv_dc_body = [9.6, 11.4];              // the DC jack's body pokes into the back face: hole for it
drv_pcb_y = mwall + drv_rail_h;         // PCB underside
drv_edge_z = Zbi - drv_gap - drv_front;  // PCB input edge
function drv_port_xy(p) = [drv_x0 + p[1], drv_pcb_y + 1.6 + p[2]];

// ---- Power in ---------------------------------------------------------------------
// "dc": a 12 V lead from the compute tower (its own boost) plugs straight into
//       the driver board's DC jack, which shows through the back face.
// "usb_boost": a USB-C socket on the back face (5 V from a hub port) and a
//       5 V -> 12 V boost inside, below.
power_in = "dc";

// ---- 5 V -> 12 V boost (power_in = "usb_boost") -------------------------------------
// USB-C in (5 V from the hub) -> boost module -> the driver board's 12 V input.
// An MT3608-size module (non-synchronous: its output Schottky keeps a barrel
// plug in the DC jack from backfeeding it, so both inputs can stay). It sits
// flat on the inside of the back face beside the USB-C socket, between two
// low rails; foam tape holds it.
boost   = [36, 17.2, 1.6, 6.5];          // length, width, PCB thickness, tallest part (trimmer) over the PCB
boost_c = [10, 32];                      // centre on the back face, beside the USB-C socket
boost_rail = [1.2, 3, 0.4];              // rail width, height off the back face, clearance

// Cabinet-to-bezel screws: through the side walls into the plug.
side_screw_y = [lcd_c[1] - 40, lcd_c[1] + 38];

// ---- Back face -----------------------------------------------------------------
// Keypad board (measured), switches toward the back face. Seen from behind it
// lies across with its cable end on the right; offsets are [x, y] from the
// board centre. The switches run along the lower long edge; the two 3 mm holes
// are at the ends, by the upper long edge. (The first fit print had the switch
// line 1.5 mm too low against the holes; the board was the right way up.)
kp        = [74.88, 20.1];      // length, width (1.6 thick)
kp_c      = [0, 58];
kp_key1   = 11.4 - 3.4 / 2;     // far end to the first switch centre (measured to its far side)
kp_keyN   = 50.5 - 3.4 / 2;     // far end to the last switch (POWER) centre (measured to its cable-side edge)
kp_keys   = [for (i = [0 : 4]) [-kp[0] / 2 + kp_key1 + i * (kp_keyN - kp_key1) / 4, -kp[1] / 2 + 6.9]];   // 9.775 pitch; 6.9 off the switch-side long edge (5.4, then 1.5 up after the fit print)
kp_labels = ["−", "+", "SRC", "MENU", "PWR"];
// Labels debossed in the outer back face above each key. Words run upward (the
// key pitch is under 10 mm, too tight for MENU across); the one-character
// symbols stay upright so the minus (U+2212, as wide as the plus) still reads as a minus.
kp_label_size  = 3.6;     // cap height of the words
kp_sym_size    = 6;       // the - and + symbols
kp_label_gap   = 5.5;     // key centre to the start of the label
kp_label_depth = 0.6;
module kp_label(t) {
    font = "Liberation Sans:style=Bold";
    if (len(t) == 1) translate([0, kp_sym_size / 2]) text(t, size = kp_sym_size, halign = "center", valign = "center", font = font);
    else rotate(90) text(t, size = kp_label_size, halign = "left", valign = "center", font = font);
}
kp_holes  = [[-kp[0] / 2 + 4.8, kp[1] / 2 - 6.66], [kp[0] / 2 - 4.8, kp[1] / 2 - 6.66]];   // both by the long edge away from the switches; 6.54 above the switch line
kp_conn   = [kp[0] / 2 - 2.5 - 14, kp[0] / 2 - 2.5, -kp[1] / 2 - 5.5, -kp[1] / 2 + 4.5, 5];   // cable connector: 14 long, 5 tall, 2.5 in from the cable end (measured); it and the plug hang off the switch-side edge (from photos): x0, x1, y0, y1, height
kp_led_on_board = false;   // the keypad's LED is moved to the bezel chin (chin_led); true = leave it on the keypad, showing through the back
kp_led    = [kp_keys[4][0] + ((26.8 - 1.7) - (25.5 - 1.5)), kp[1] / 2 - (5 - 1.5), 3, 13.5 - 1.6];   // 3 mm LED, 1.1 past POWER toward the cable end (both measured from the cable end to their far edges), by the far long edge: x, y, d, height over the PCB top; it pokes through the back face
sw_h      = 8.45 - 1.6;         // tact switch: PCB top to top of actuator (measured)
sw_shell  = 5.6 - 1.6;          // switch body height
cap_d     = 5.0;
cap_flange = [8.0, 1.2];
cap_proud = 1.5;

// [type, x, y, rotation] (types in lib.scad)
back_ports = power_in == "usb_boost" ? [["usbc", 38, 33, 0]] : [];

// ---- Pedestal ----------------------------------------------------------------------
base_top = [120, 70];
base_bot = [140, 90];
base_h   = 12;
base_zc  = bz + 42;             // under the cabinet, toward the front
base_pads = [[-52, base_zc], [52, base_zc]];   // screw pads in the floor [x, z], clear of the driver board

// =============================================================================

module front_outline(o = 0) translate([-FW / 2 + o, o]) rrect([FW - 2 * o, FH - 2 * o], mcr - o);
module back_outline(o = 0)  translate([-back[0] / 2 + o, o]) rrect([back[0] - 2 * o, back[1] - 2 * o], back_r - o);

module cab_outer() hull() {
    translate([0, 0, bz]) linear_extrude(front_d) front_outline();
    translate([0, 0, Z_back - eps]) linear_extrude(eps) back_outline();
}
module cab_inner() hull() {
    translate([0, 0, bz - 1]) linear_extrude(front_d + 1) front_outline(mwall);
    translate([0, 0, Zbi - eps]) linear_extrude(eps) back_outline(mwall);
}

// top surface height at depth z (the top slopes from FH down to back[1])
function top_y(z) = z <= bz + front_d ? FH : FH + (back[1] - FH) * (z - bz - front_d) / (cab_d - front_d);

// ---- Bezel ---------------------------------------------------------------------
module plug_outline() difference() {
    front_outline(mwall + plug_clr);
    front_outline(mwall + plug_clr + plug_t);
}

module bezel() {
    // margin m round the active area keeps its corner inside the arc: r(√2-1) <= m√2
    m = max(0.5, window_r * (sqrt(2) - 1) / sqrt(2) + 0.1);
    vw = [lcd_view[0] + 2 * m, lcd_view[1] + 2 * m];
    vc = lcd_c + lcd_view_off;
    sx_out = FW / 2 - mwall - plug_clr;   // plug outer face
    difference() {
        union() {
            hull() {   // 1 mm chamfer round the front edge
                translate([0, 0, 1]) linear_extrude(bz - 1) front_outline();
                linear_extrude(bz) front_outline(1);
            }
            translate([0, 0, bz - eps]) linear_extrude(plug_d + eps) plug_outline();
            // blocks in the plug for the side screws
            for (sx = [-1, 1], y = side_screw_y)
                translate([sx > 0 ? sx_out - 7 : -sx_out, y - 5, bz - eps]) cube([7, 10, plug_d + eps]);
        }
        // the recessed screen: 45° bevel, then the window
        translate([vc[0], vc[1], -eps]) hull() {
            linear_extrude(eps) rrect_c([vw[0] + 2 * bevel_d, vw[1] + 2 * bevel_d], window_r + bevel_d);
            translate([0, 0, bevel_d]) linear_extrude(plate_t + 1) rrect_c(vw, window_r);
        }
        // LCD pocket
        translate([lcd_c[0], lcd_c[1], lcd_z0]) linear_extrude(bz + plug_d) rrect_c([lcd[0] + 2 * lcd_clr, lcd[1] + 2 * lcd_clr], 0.5);
        // carrier screws (M2 self-tapping)
        for (h = carrier_holes) translate([h[0], h[1], bz - 5]) cylinder(d = m2_pilot_d, h = 6);
        // side screw inserts
        for (sx = [-1, 1], y = side_screw_y)
            translate([sx * (sx_out + 1), y, bz + plug_d / 2]) rotate([0, -sx * 90, 0]) cylinder(d = insert_d, h = insert_depth + 1);
        // chin: accent groove, LED, label
        translate([0, b_chin / 2 - 3, -1]) linear_extrude(1.5) rrect_c([FW - 50, 0.8], 0.4);
        if (chin_led) translate([-(FW / 2 - 16), b_chin / 2 + 1, 0]) {
            translate([0, 0, -1]) cylinder(d = 3.2, h = bz + 2);
            translate([0, 0, chin_led_h]) cylinder(d = 4.2, h = bz);   // flange seat, from the back
        }
        if (chin_label != "")
            translate([0, b_chin / 2 + 2.5, -1]) linear_extrude(1.6) mirror([1, 0, 0])
                text(chin_label, size = 4, halign = "center", valign = "center", font = "Liberation Sans:style=Bold");
    }
}

// ---- Carrier -------------------------------------------------------------------
module carrier() {
    w = lcd[0] + 2 * lcd_clr;
    h = lcd[1] + 2 * lcd_clr;
    difference() {
        union() {
            translate([0, 0, bz]) linear_extrude(carrier_t) {
                translate(lcd_c) rrect_c([w - 1, h - 1], 1);
                for (p = carrier_holes) hull() {
                    translate(p) circle(d = 7);
                    translate([p[0] * 0.9, p[1]]) circle(d = 7);
                }
            }
        }
        for (p = carrier_holes) translate([p[0], p[1], bz - 1]) cylinder(d = 2.4, h = carrier_t + 2);
        // flex cable slot at the LCD's bottom edge
        translate([lcd_c[0], lcd_c[1] - h / 2 + fpc_slot[1] / 2 + 2, bz - 1]) linear_extrude(carrier_t + 2) rrect_c(fpc_slot, 1);
        // big window: the carrier only needs to press on the LCD's edges
        translate([lcd_c[0], lcd_c[1] + 3, bz - 1]) linear_extrude(carrier_t + 2) rrect_c([w - 24, h - 30], 4);
    }
}

// ---- Cabinet -------------------------------------------------------------------
module port_frame(p) translate([p[1], p[2], Zbi]) rotate([-90, 0, 0]) rotate([0, p[3], 0]) children();
function kp_standoff() = sw_h + cap_flange[1] + 0.3;     // back face to keypad PCB top

module cabinet() {
    sx_out = FW / 2;
    difference() {
        union() {
            difference() { cab_outer(); cab_inner(); }
            intersection() {
                cab_outer();
                union() {
                    for (h = kp_holes) translate([kp_c[0] + h[0], kp_c[1] + h[1], Zbi - kp_standoff()]) cylinder(d = boss_d, h = kp_standoff() + 1);
                    // rails either side of the boost module, with stubs at its ends' corners
                    if (power_in == "usb_boost") for (sy = [-1, 1]) translate([boost_c[0] - boost[0] / 2 - boost_rail[2] - boost_rail[0], boost_c[1] + sy * (boost[1] / 2 + boost_rail[2]) + (sy < 0 ? -boost_rail[0] : 0), Zbi - boost_rail[1]]) {
                        cube([boost[0] + 2 * (boost_rail[2] + boost_rail[0]), boost_rail[0], boost_rail[1] + eps]);
                        for (ex = [0, boost[0] + boost_rail[2] * 2 + boost_rail[0]]) translate([ex, sy < 0 ? 0 : -3 + boost_rail[0], 0]) cube([boost_rail[0], 3, boost_rail[1] + eps]);
                    }
                    // a standoff under each driver board hole. The cabinet prints back face
                    // down, so each sticks out sideways from the floor: a 45° gusset on its
                    // back-face side carries it
                    for (h = drv_holes) hull() {
                        translate([drv_x0 + h[0], mwall - eps, drv_edge_z - h[1]]) rotate([-90, 0, 0]) cylinder(d = boss_d, h = drv_rail_h + eps);
                        translate([drv_x0 + h[0] - boss_d / 2, mwall - eps, drv_edge_z - h[1]]) cube([boss_d, eps, boss_d / 2 + drv_rail_h]);
                    }
                    // floor pads for the pedestal screws, chamfered so they print
                    for (p = base_pads) hull() {
                        translate([p[0] - 6, 0, p[1] - 6]) cube([12, mwall + 6, 12]);
                        translate([p[0] - 6, 0, p[1] - 6]) cube([12, mwall, 18 + mwall]);
                    }
                }
            }
            for (p = back_ports) port_frame(p) cradle(p[0]);
        }
        // side screws into the bezel plug
        for (sx = [-1, 1], y = side_screw_y) {
            translate([sx * (sx_out - mwall - 1), y, bz + plug_d / 2]) rotate([0, sx * 90, 0]) cylinder(d = screw_d, h = mwall + 2);
            translate([sx * (sx_out - 1.6), y, bz + plug_d / 2]) rotate([0, sx * 90, 0]) cylinder(d1 = screw_d, d2 = screw_head_d + 0.4, h = 1.6 + eps);
        }
        for (h = kp_holes) translate([kp_c[0] + h[0], kp_c[1] + h[1], Zbi - kp_standoff() - 1]) cylinder(d = insert_d, h = insert_depth + 1);   // M3 heat-set inserts
        if (kp_led_on_board) translate([kp_c[0] + kp_led[0], kp_c[1] + kp_led[1], Zbi - 1]) cylinder(d = kp_led[2] + 0.3, h = mwall + 2);   // the keypad's LED shows through
        for (i = [0 : len(kp_keys) - 1]) {
            translate([kp_c[0] + kp_keys[i][0], kp_c[1] + kp_keys[i][1], Zbi - 3]) cylinder(d = cap_d + 0.6, h = mwall + 4);
            translate([kp_c[0] + kp_keys[i][0], kp_c[1] + kp_keys[i][1] + kp_label_gap, Z_back - kp_label_depth]) linear_extrude(1)
                kp_label(kp_labels[i]);
        }
        for (p = back_ports)
            translate([p[1], p[2], Zbi - 1]) linear_extrude(mwall + 2) rotate(p[3]) cutout2d(p[0]);
        // vents: slots across the sloping top, and a row low on the back
        for (i = [0 : top_vents - 1]) {
            z = bz + front_d + 10 + i * (cab_d - front_d - 20) / max(top_vents - 1, 1);
            translate([-back[0] / 2 + 14, top_y(z) - 8, z - 1.2]) cube([back[0] - 28, 14, 2.4]);
        }
        for (i = [-7 : 3]) if (power_in != "usb_boost" || abs(i * 6 - boost_c[0]) > boost[0] / 2 + 3) translate([i * 6, 33, Zbi - 1]) linear_extrude(mwall + 2) rrect_c([2.4, 7], 1.2);   // clear of the boost module
        // the driver board's jacks
        for (p = drv_ports) translate([drv_port_xy(p)[0], drv_port_xy(p)[1], Zbi - 1]) linear_extrude(mwall + 2) cutout2d(p[0]);
        for (p = drv_ports) if (p[0] == "dc")
            translate([drv_port_xy(p)[0] - drv_dc_body[0] / 2, drv_pcb_y + 1.5, Zbi - 1]) cube([drv_dc_body[0], drv_dc_body[1] + 0.1, mwall + 2]);
        for (h = drv_holes) translate([drv_x0 + h[0], drv_pcb_y + 1, drv_edge_z - h[1]]) rotate([90, 0, 0]) cylinder(d = insert_d, h = insert_depth + 1);   // M3 heat-set inserts
        // pedestal screw inserts, from below
        for (p = base_pads) translate([p[0], -1, p[1]]) rotate([-90, 0, 0]) cylinder(d = insert_d, h = insert_depth + 1);
    }
}

// ---- Keypad caps ---------------------------------------------------------------
module button_cap() {
    cylinder(d = cap_flange[0], h = cap_flange[1]);
    cylinder(d = cap_d, h = cap_flange[1] + mwall + cap_proud);
    translate([0, 0, cap_flange[1] + mwall + cap_proud - eps]) cylinder(d1 = cap_d, d2 = cap_d - 1, h = 0.5);
}
module caps_placed() {
    for (k = kp_keys) translate([kp_c[0] + k[0], kp_c[1] + k[1], Zbi - cap_flange[1] - 0.15]) button_cap();
}

// ---- Pedestal ------------------------------------------------------------------
module base() {
    module tier(s0, s1, y0, y1) hull() {
        translate([0, y0, base_zc]) rotate([-90, 0, 0]) linear_extrude(eps) scale([s0[0], s0[1]]) circle(d = 1, $fn = 96);
        translate([0, y1 - eps, base_zc]) rotate([-90, 0, 0]) linear_extrude(eps) scale([s1[0], s1[1]]) circle(d = 1, $fn = 96);
    }
    difference() {
        union() {
            tier(base_bot, base_bot * 0.97, -base_h, -base_h + 3);
            tier(base_bot * 0.97, base_top * 1.06, -base_h + 3, -4);
            tier(base_top * 0.94, base_top, -4, -0.05);     // swivel ring
        }
        for (p = base_pads) translate([p[0], -base_h - 1, p[1]]) rotate([-90, 0, 0]) {
            cylinder(d = screw_d, h = base_h + 2);
            cylinder(d = screw_head_d + 0.4, h = base_h - 4 + 1);
        }
    }
}

// Fit test: just the cabinet's back face and the floor under the driver board,
// cut from the real cabinet (no side walls, no top), to check the keypad,
// button caps and driver board jacks, holes and rails before a full print.
fit_back_floor = 67;     // how far the floor reaches in from the back face: past the driver board's far rails
fit_back_h     = 76;     // how high the back face goes: above the keypad
fit_back_x     = [-(drv_x0 + drv_hole_u[0] - boss_d / 2) + 0.8, drv_x0 + drv[0] - drv_hole_u[1] + boss_d / 2 + 0.3];   // how far it reaches left and right of centre: just past the driver board's standoffs, clear of the side walls
module cabinet_fit_back() difference() {
    intersection() {
        cabinet();
        translate([-fit_back_x[0], -1, Zbi - fit_back_floor]) cube([fit_back_x[0] + fit_back_x[1], fit_back_h + 1, fit_back_floor + mwall + 1]);
    }
    // the pedestal screw pads reach in under the AV-end standoffs: leave them off (no slivers)
    for (p = base_pads) translate([p[0] - 6, mwall + eps, p[1] - 7]) cube([12, 20, 12 + 6 + mwall + 3]);
}

// ---- Stand-in components -------------------------------------------------------
// The panel, with its active area as a separate piece so the borders show.
module lcd_view_area(t) translate([lcd_c[0] + lcd_view_off[0] - lcd_view[0] / 2, lcd_c[1] + lcd_view_off[1] - lcd_view[1] / 2, lcd_z0 + 0.01]) cube([lcd_view[0], lcd_view[1], t]);
module lcd_dummy() difference() {
    translate([lcd_c[0] - lcd[0] / 2, lcd_c[1] - lcd[1] / 2, lcd_z0 + 0.01]) cube([lcd[0], lcd[1], lcd[2] - 0.02]);
    translate([0, 0, -0.01]) lcd_view_area(0.31);
}
module lcd_view_dummy() lcd_view_area(0.3);
module driver_dummy() {
    difference() {
        translate([drv_x0, drv_pcb_y + 0.05, drv_edge_z - drv[1]]) {
            cube([drv[0], 1.6, drv[1]]);
            translate([12, 1.6, 9]) cube([drv[0] - 24, 6, drv[1] - 18]);     // general parts, clear of the mounting holes
        }
        for (h = drv_holes) translate([drv_x0 + h[0], drv_pcb_y - 1, drv_edge_z - h[1]]) rotate([-90, 0, 0]) cylinder(d = drv_hole_d, h = 10);
    }
    for (p = drv_ports) {
        c = drv_port_xy(p);
        translate([c[0], 0, drv_edge_z + p[3]]) jack_dummy(p[0], c[1], Z_back - drv_edge_z - p[3] + 0.02);
    }
}
// A jack at the board edge (edge at z = 0, front toward +z) plus the plug
// that has to reach it through the back face (front to the outside: reach).
module jack_dummy(t, cy, reach) {
    ytop = drv_pcb_y + 1.65;
    if (t == "vga") {
        translate([-15.5, ytop, -11]) cube([31, 12.4, 10.9]);                 // body + flange
        translate([-8, cy - 4, -0.1]) cube([16, 8, 6]);                        // D shell
        for (u = [-12.5, 12.5]) translate([u, cy, -0.1]) cylinder(d = 4.8, h = 4.6);   // hex posts
    } else if (t == "hdmi") {
        translate([-7.5, ytop, -11]) cube([15, 6.6, 10.9]);
        translate([-7, cy - 2.3, 0]) cube([14, 4.6, reach]);              // plug
    } else if (t == "dc") {
        translate([-4.5, ytop, -14]) cube([9, 11, 13.9]);
        translate([0, cy, 0]) cylinder(d = 9, h = reach);                 // plug overmold
    } else if (t == "rca") {
        translate([-5, ytop, -11]) cube([10, 12.5, 10.9]);
        translate([0, cy, -0.1]) cylinder(d = 8, h = 3);                       // barrel
        translate([0, cy, 0.5]) cylinder(d = 10, h = reach - 0.5);              // plug shell
    }
}
module keypad_dummy() {
    translate([kp_c[0], kp_c[1], Zbi - kp_standoff() - 1.65]) {
        translate([-kp[0] / 2, -kp[1] / 2, 0]) cube([kp[0], kp[1], 1.6]);
        for (k = kp_keys) translate([k[0], k[1], 1.6]) {
            translate([-3, -3, 0]) cube([6, 6, sw_shell]);
            cylinder(d = 3.4, h = sw_h);
        }
        if (kp_led_on_board) translate([kp_led[0], kp_led[1], 1.6]) cylinder(d = kp_led[2], h = kp_led[3]);   // LED
        translate([kp_conn[0], kp_conn[2], 1.6]) cube([kp_conn[1] - kp_conn[0], kp_conn[3] - kp_conn[2], kp_conn[4]]);   // cable connector
        translate([-kp[0] / 2 + 2, -kp[1] / 2 + 1, -1.5]) cube([kp[0] - 4, kp[1] - 2, 1.5]);   // solder joints
    }
}
module boost_dummy() translate([boost_c[0] - boost[0] / 2, boost_c[1] - boost[1] / 2, Zbi - 0.05]) {
    translate([0, 0, -boost[2]]) cube([boost[0], boost[1], boost[2]]);
    translate([5, 2, -boost[2] - 4]) cube([boost[0] - 10, boost[1] - 4, 4]);                 // inductor, IC, diode, caps
    translate([boost[0] - 11, 2, -boost[2] - boost[3]]) cube([9.5, 4.5, boost[3]]);          // trimmer
}
module port_dummy(i) { p = back_ports[i]; port_frame(p) cradle_dummy(p[0], pcb_len = 16, panel_t = mwall); }

comp_names = concat(["LCD", "driver board", "keypad", "button caps"], power_in == "usb_boost" ? ["boost converter"] : []);
function comp_count() = len(comp_names) + len(back_ports);
function comp_name(i) = i < len(comp_names) ? comp_names[i] : str("port ", back_ports[i - len(comp_names)][0]);
module comp(i) {
    if (i == 0) lcd_dummy();
    else if (i == 1) driver_dummy();
    else if (i == 2) keypad_dummy();
    else if (i == 3) caps_placed();
    else if (i == 4 && power_in == "usb_boost") boost_dummy();
    else port_dummy(i - len(comp_names));
}

module enclosure() { bezel(); carrier(); cabinet(); base(); }

function monitor_dims() = [FW, FH, base_h];

// Named pieces for the web viewer, in this file's frame.
monitor_items = ["bezel", "carrier", "cabinet", "base", "caps", "lcd", "lcd_view", "driver", "keypad", "boost", "ports"];
module monitor_item(n) {
    if (n == "bezel") bezel();
    else if (n == "carrier") carrier();
    else if (n == "cabinet") cabinet();
    else if (n == "base") base();
    else if (n == "caps") caps_placed();
    else if (n == "lcd") lcd_dummy();
    else if (n == "lcd_view") lcd_view_dummy();
    else if (n == "driver") driver_dummy();
    else if (n == "keypad") keypad_dummy();
    else if (n == "boost" && power_in == "usb_boost") boost_dummy();
    else if (n == "ports") for (i = [0 : 1 : len(back_ports) - 1]) port_dummy(i);
}

module monitor_assembly(open = false) {
    if (!open) color("#e9e4d6") bezel();
    color("#8a8a86") carrier();
    if (!open) color("#e9e4d6") cabinet();
    color("#d6d0c0") base();
    color("#0d1b2a") lcd_dummy();
    color("#2c5d8f") lcd_view_dummy();
    color("#2e7d32") driver_dummy();
    color("#2e7d32") keypad_dummy();
    if (power_in == "usb_boost") color("#1565c0") boost_dummy();
    color("#555") caps_placed();
    color("#b0b0b0") for (i = [0 : 1 : len(back_ports) - 1]) port_dummy(i);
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
} else if (part == "assembly") rotate([90, 0, 0]) monitor_assembly();
else if (part == "open") rotate([90, 0, 0]) monitor_assembly(open = true);
else if (part == "bezel") bezel();     // face is at z = 0: print it face down as is
else if (part == "carrier") translate([0, 0, -bz]) carrier();
else if (part == "cabinet") translate([0, 0, Z_back]) rotate([180, 0, 0]) cabinet();
else if (part == "base") rotate([90, 0, 0]) base();
else if (part == "button") button_cap();
else if (part == "fit_back") translate([0, 0, Z_back]) rotate([180, 0, 0]) cabinet_fit_back();   // fit test: prints like the cabinet, back face down
