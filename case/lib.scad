// lib.scad: helpers shared by compute.scad and monitor.scad.
// Units are millimetres throughout.

eps = 0.01;

// ---- Fasteners -------------------------------------------------------------
// M3 heat-set inserts by default. For self-tapping M3 screws straight into
// plastic, set insert_d = 2.6.
insert_d     = 4.0;   // hole for an M3 heat-set insert
insert_depth = 6.0;
screw_d      = 3.4;   // M3 clearance hole
screw_head_d = 6.4;   // counterbore / countersink diameter
boss_d       = 7.5;   // outside diameter of screw bosses
m2_pilot_d   = 1.8;   // board standoffs: M2 self-tapping pilot (3.2 for M2 inserts)

// ---- 2D shapes -------------------------------------------------------------
module rrect(size, r) {
    r2 = max(min(r, size[0] / 2 - eps, size[1] / 2 - eps), eps);
    translate([r2, r2]) offset(r = r2) square([size[0] - 2 * r2, size[1] - 2 * r2]);
}
module rrect_c(size, r) translate([-size[0] / 2, -size[1] / 2]) rrect(size, r);

// ---- Port cutouts ------------------------------------------------------------
// Each port type has a panel cutout and, for connectors on a breakout PCB, a
// cradle that holds the PCB square behind the cutout.
//
// cut_size(t)   = [w, h, corner r] of a rectangular cutout
// cradle_of(t)  = [pcb width, pcb thickness, connector centre above PCB top]
// conn_of(t)    = [w, depth, h] of the connector body (for collision checks)
function cut_size(t) =
    t == "usba"    ? [14.0, 6.6, 0.8] :
    t == "usbc"    ? [9.8, 4.0, 1.3] :
    t == "hdmi"    ? [16.0, 6.6, 0.8] :
    t == "microsd" ? [13.5, 3.0, 0.6] :
    t == "sd"      ? [26.0, 3.4, 0.6] :
    t == "sdffc"   ? [26.0, 3.0, 0.6] :   // full-size SD card, 24 x 2.0
    t == "hdmi_pm" ? [17.0, 7.5, 1.0] :   // panel-mount HDMI extension jack
    undef;

// Panel-mount jacks held by two screws: hole spacing (M3 clearance holes)
function ears_of(t) = t == "hdmi_pm" ? 28.5 : undef;

function cradle_of(t) =
    t == "usba"    ? [16.5, 1.6, 3.0] :
    t == "usbc"    ? [11.0, 1.6, 1.7] :
    t == "hdmi"    ? [26.0, 1.6, 2.9] :
    t == "microsd" ? [20.0, 1.6, 1.0] :
    t == "sd"      ? [30.0, 1.6, 1.7] :
    undef;

function conn_of(t) =
    t == "usba"    ? [13.1, 14.0, 5.7] :
    t == "usbc"    ? [8.9, 7.5, 3.3] :
    t == "hdmi"    ? [15.0, 11.0, 5.6] :
    t == "microsd" ? [12.0, 11.0, 1.8] :
    t == "sd"      ? [25.0, 26.0, 3.0] :
    t == "hdmi_pm" ? [22.0, 15.0, 12.0] :
    undef;

// Panel-mount parts without a PCB: [hole d, body d behind panel, body depth]
function round_of(t) =
    t == "button16" ? [16.3, 22.0, 34.0] :   // 16 mm metal pushbutton: nut ~22, 36 mm deep behind the face incl. contacts
    t == "button12" ? [12.3, 17.0, 30.0] :   // 12 mm metal pushbutton: nut ~17, about 30 mm behind the panel with its wiring
    t == "led3"     ? [3.2, 5.0, 8.0] :
    t == "led5"     ? [5.2, 7.0, 10.0] :
    t == "pigtail"  ? [4.6, 4.0, 15.0] :   // cable out (a ~4 mm 12 V DC lead), held by a zip tie inside
    undef;

// Metal pushbuttons with an LED ring, for the stand-ins:
// [bezel d, bezel proud, cap d, nut d, nut t, body d, body depth behind the panel, [contact block w, depth]]
function button_of(t) =
    t == "button16" ? [18.5, 2.5, 14, 22, 3, 16, 34, [12, 8]] :   // 16 mm latching, e.g. FILN (LED 12-24 V)
    t == "button12" ? [14.0, 2.0, 10, 17, 2.5, 12, 22, [10, 8]] : // 12 mm momentary PC-case button, e.g. Alrhso (LED 3-6 V, prewired)
    undef;

// Full-size SD socket on a small board with an FFC tail (an "SD extension"
// adapter). The socket's shield covers the board's whole width, so the board is
// held by its side edges in channels that take board and shield together, and
// the enclosure must stop it from behind: a card goes in hard. The FFC is
// soldered under the board's rear end, across the middle.
// [pcb w, pcb length, pcb t, height incl. shield, shield length, card centre above
//  pcb top, card sticks out past the board's front edge, height incl. rear parts]
// All measured (card top 3.0 over the board's underside, so its centre is 1.0
// over the pcb top; a latched card sticks out 5.1 past the board).
sdffc = [29.3, 36.7, 1.0, 3.75, 29.3, 1.0, 5.1, 2.75];
sdffc_card = [24, 32, 2.0];  // full-size SD card: width, length, thickness
sdffc_ffc = [22, 9];        // FFC width, overlap under the board

// Rails: [clearance, web, lip thickness, lip under the pcb, lip over the shield]
sdffc_rail = [0.2, 1.6, 1.2, 1.2, 1.0];

// The socket is push-push: the board sits sdffc_setback() behind the panel so
// a latched card stands sdffc_card_proud past the outer face, and the front of
// each channel is filled up to the board, which rests on it.
sdffc_card_proud = 0.5;
function sdffc_setback(panel_t = 2.4) = max(0, sdffc[6] - panel_t - sdffc_card_proud);

module sdffc_rails(panel_t = 2.4) {
    pw = sdffc[0]; pl = sdffc[1]; pt = sdffc[2]; ht = sdffc[3]; off = sdffc[5];
    c = sdffc_rail[0]; web = sdffc_rail[1]; tl = sdffc_rail[2]; lb = sdffc_rail[3]; lt = sdffc_rail[4];
    zb = -off - pt; zt = zb + ht;
    sb = sdffc_setback(panel_t);
    len = sb + pl - 1.5;
    for (s = [-1, 1]) mirror([s < 0 ? 1 : 0, 0, 0])
        difference() {
            translate([pw / 2 - lb, 0, zb - c - tl]) cube([lb + c + web, len, ht + 2 * c + 2 * tl]);
            translate([pw / 2 - lb - 1, sb, zb - c]) cube([lb + 1 + c, len, ht + 2 * c]);
            translate([pw / 2 - lb - 1, -1, zt]) cube([1 + lb - lt, len + 2, tl + 2 * c + 1]);
        }
}

module sdffc_dummy(panel_t = 2.4) translate([0, sdffc_setback(panel_t), 0]) {
    pw = sdffc[0]; pl = sdffc[1]; pt = sdffc[2]; ht = sdffc[3]; sl = sdffc[4]; off = sdffc[5];
    zb = -off - pt;
    translate([-pw / 2, 0.05, zb]) cube([pw, pl, pt]);                                  // pcb
    translate([-pw / 2, 0.05, zb + pt]) cube([pw, sl, ht - pt]);                        // socket shield
    translate([-pw / 2 + 1, sl + 0.5, zb + pt]) cube([pw - 2, pl - sl - 0.5, sdffc[7] - pt]);   // parts at the rear
    translate([-sdffc_ffc[0] / 2, pl - sdffc_ffc[1], zb - 0.4]) cube([sdffc_ffc[0], sdffc_ffc[1] + 12, 0.35]);   // FFC
    translate([-sdffc_card[0] / 2, -sdffc[6], -sdffc_card[2] / 2]) cube(sdffc_card);   // the card, latched
}

// Board-edge connectors that face a wall directly (no cradle): the hole the
// mating plug needs. vga = DE-15: D-shaped shroud hole + holes for the hex posts.
module cutout2d(t) {
    if (round_of(t) != undef) circle(d = round_of(t)[0]);
    else if (t == "dc")  circle(d = 10.5);
    else if (t == "rca") circle(d = 10.8);
    else if (t == "vga") {
        offset(r = 1.2) offset(delta = -1.2) polygon([[-9.7, 5.3], [9.7, 5.3], [8.2, -5.3], [-8.2, -5.3]]);
        for (u = [-12.5, 12.5]) translate([u, 0]) circle(d = 5.6);
    }
    else {
        s = cut_size(t);
        rrect_c([s[0], s[1]], s[2]);
        if (ears_of(t) != undef)
            for (u = [-1, 1]) translate([u * ears_of(t) / 2, 0]) circle(d = 3.2);
    }
}

// Cradle in the port's local frame: origin at the cutout centre on the panel's
// inner face, +y into the enclosure, +z along the PCB normal (component side).
// Two rails with slots take the PCB's side edges; the PCB slides in toward the
// panel until the connector sits in the cutout.
cradle_len  = 12;
cradle_rail = 2.4;
cradle_jaw  = 1.0;
cradle_clr  = 0.25;

module cradle(t, panel_t = 2.4) {
    c = cradle_of(t);
    if (t == "sdffc") sdffc_rails(panel_t);
    else if (t == "pigtail") pigtail_anchor();
    else if (c != undef) {
        pw = c[0]; pt = c[1]; off = c[2];
        ztop = -off; zbot = ztop - pt;
        for (s = [-1, 1]) {
            x0 = s * (pw / 2 + cradle_clr);
            difference() {
                translate([s > 0 ? x0 - cradle_jaw : x0 - cradle_rail, 0, zbot - 2.4])
                    cube([cradle_jaw + cradle_rail, cradle_len, pt + 4.8]);
                translate([s > 0 ? x0 - cradle_jaw - 1 : x0, -1, zbot - cradle_clr])
                    cube([cradle_jaw + 1, cradle_len + 2, pt + 2 * cradle_clr]);
            }
        }
    }
}

// Strain relief for a cable leaving through a "pigtail" hole: a block just
// under the cable with a tunnel across it; a zip tie goes round the cable and
// through the tunnel, so a tug on the lead pulls on the tie, not the joints.
pigtail_tie = [4.0, 1.8];   // tunnel for the tie band: width (along the cable), thickness
module pigtail_anchor() {
    cr = round_of("pigtail")[1] / 2;
    difference() {
        translate([-5, 3, -cr - 4.4]) cube([10, pigtail_tie[0] + 2, 4.4]);
        translate([-6, 4, -cr - 0.8 - pigtail_tie[1]]) cube([12, pigtail_tie[0], pigtail_tie[1]]);
    }
}

// Stand-in for the breakout PCB + connector, same frame as cradle().
module cradle_dummy(t, pcb_len = 24, panel_t = 2.4) {   // panel_t: how far the connector reaches into the panel
    c = cradle_of(t);
    k = conn_of(t);
    if (t == "sdffc") sdffc_dummy(panel_t);
    else if (c != undef) {
        pw = c[0]; pt = c[1]; off = c[2];
        translate([-pw / 2, 0.05, -off - pt]) cube([pw, pcb_len, pt]);
        translate([-k[0] / 2, -panel_t, -k[2] / 2]) cube([k[0], k[1] + panel_t, k[2]]);
    } else if (k != undef) {   // panel-mount jack: body behind the panel
        translate([-k[0] / 2, 0, -k[2] / 2]) cube([k[0], k[1], k[2]]);
    } else if (button_of(t) != undef) {
        b = button_of(t);
        translate([0, -panel_t - 0.05, 0]) rotate([90, 0, 0]) {
            cylinder(d = b[0], h = b[1]);                          // bezel, proud of the panel
            translate([0, 0, b[1] - eps]) cylinder(d = b[2], h = 0.6);   // the cap
        }
        translate([0, 0.05, 0]) rotate([-90, 0, 0]) {
            cylinder(d = b[3], h = b[4]);                          // nut
            cylinder(d = b[5], h = b[6]);                          // thread + switch body
            translate([-b[7][0] / 2, -b[7][0] / 2, b[6] - eps]) cube([b[7][0], b[7][0], b[7][1]]);   // contacts + wire bends
        }
    } else if (round_of(t) != undef) {
        r = round_of(t);
        translate([0, 0.05, 0]) rotate([-90, 0, 0]) cylinder(d = r[1], h = r[2]);   // nut / body behind the panel
    }
}

// Extrude a 2D shape drawn in (y, z) along +x from x0 to x1.
module yz_extrude(x0, x1) translate([x0, 0, 0]) rotate([90, 0, 90]) linear_extrude(x1 - x0) children();

// Extrude a 2D shape drawn in (u = x, v = z) over y∈[y0, y1].
module through_y(y0, y1) translate([0, y1, 0]) rotate([90, 0, 0]) linear_extrude(y1 - y0) children();
