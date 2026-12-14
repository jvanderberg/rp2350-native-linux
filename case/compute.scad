// compute.scad: the compute box, a small tower on its side, workstation style.
//
// Parts (set `part`, or use render.sh):
//   assembly  everything in place, with stand-in components
//   body      tray side, top, bottom and panel channels (print tray side down)
//   door      removable side panel with vents (print outer face down)
//   front     front panel: power button, LED, 2x USB-A, microSD
//   rear      rear panel: HDMI, USB-C power in, 2x USB-A, vents
//
// Frame: x = width (0 = tray side, W = door), y = depth (0 = front),
//        z = height (0 = bottom). Components mount on the tray wall (x = 0)
//        like a motherboard; ports sit in separate front and rear panels that
//        slide into channels, so a wrong cutout means reprinting one plate.

include <lib.scad>

part  = "assembly";
check = -1;          // collision check index (render.sh sets it)
echo_count = false;
echo_name  = -1;

$fn = $preview ? 40 : 72;

// ---- Box -------------------------------------------------------------------
W = 52;              // width, door included
H = 140;             // height: the 115.8 mm USB hub board plus its end grips, clear of the door screw columns
D = 140;             // depth
wall   = 2.4;
door_t = 2.4;
corner_r = 4;        // rounding of the side profile

panel_t   = 2.4;     // front / rear panel thickness
panel_clr = 0.25;    // play in the channels
inset     = 1.0;     // how far the panel's frame lip sits behind the body edge
rib_t     = 1.6;     // channel rib thickness
rib_h     = 2.0;     // channel rib height off the wall

WB = W - door_t;                         // body width (door sits on top)
xm = (wall + WB) / 2;                    // interior centre line
yf_out = inset + rib_t + panel_clr / 2;  // front panel outer face
yf_in  = yf_out + panel_t;               // front panel inner face
yr_out = D - yf_out;
yr_in  = D - yf_in;

// Door screw columns, in the four interior corners.
col_y = [yf_in + panel_clr / 2 + rib_t + boss_d / 2 + 0.3,
         yr_in - panel_clr / 2 - rib_t - boss_d / 2 - 0.3];
col_z = [wall + boss_d / 2, H - wall - boss_d / 2];

// ---- Ports -------------------------------------------------------------------
// [type, x, z, rotation(, cradle = true)]. x and z are body coordinates of the
// cutout centre, for both panels (rear ports are not mirrored: x still counts
// from the tray). Types: usba usbc hdmi microsd sd sdffc button16 button12 led3 led5
// (see lib.scad). The USB hub's ports are added to the rear panel by hub_cutouts().
xr = 31.5;                              // rear panel: column beside the hub's ports
front_ports = [
    ["button12", xm, 100, 0],           // power: 12 mm momentary with LED ring
    ["led3",     xm, 86, 0],
    ["sdffc",    xm, 65, 90],           // full-size SD, slot upright; shield toward the door
];
rear_ports = [
    ["hdmi", xr, 110, 0],
    ["usbc", xr, 93,  0],               // power in
    ["pigtail", xr, 127, 0],           // 12 V lead to the monitor's DC jack (from a boost in this case)
];
front_bays  = [[H - 23, 12], [H - 10, 9]];   // decorative drive-bay plates: [z centre, height]
front_label = "RP2350";
label_z     = 11;
front_vent  = [19, 50];                // z range of the front intake slots
rear_vent   = [14, 80];                // z range of the rear grille (beside the hub)

// ---- Boards on the tray wall -----------------------------------------------
// [name, y0, z0, length (y), height (z), standoff, pcb_t, parts height, holes]
// Holes are [along y, along z] from the board's (y0, z0) corner.
pico = ["Pico LiPo 2 XL W", 30, 108.5, 77, 21, 5, 1.6, 8,
        [[2, 4.8], [2, 16.2], [75, 4.8], [75, 16.2]]];
boards = [pico];

// ---- USB hub ---------------------------------------------------------------
// Acer 5-port USB-C hub (4x USB-C 10 Gbps + 100 W PD in), board UC515-V2, out of
// its case. The bare board stands on edge, parallel to the tray wall, with its
// port edge in the rear panel: the 4 data ports show through, the PD input
// (next to the cable, at the top) stays behind the panel. The receptacles are
// mid-mount (they straddle the board), and both faces are covered in parts.
// Measured: length, depth, thickness, shell width, first port, port pitch, cable
// notch. Still from photos: PD position, mouth offset, shell offset, parts heights.
hub_pcb      = [115.8, 17.75, 1.0];   // length (along the port edge), depth, thickness
hub_z0       = (H - hub_pcb[0]) / 2;   // bottom (far) end of the board: centred between the door screw columns
hub_standoff = 4.5;              // tray wall to the PCB (the shells hang 1.9 below it, 0.6 clear of the rear rib)
hub_port1    = 14.46 - 8.8 / 2;  // far end to the first port's far-side shell wall, less half a shell
hub_pitch    = 29.75 - 8.8;      // two adjacent ports measured across their outer walls, less a shell
hub_ports    = [for (i = [0 : 3]) hub_port1 + i * hub_pitch]; // data port centres, from the far end: 10.06, 31.01, 51.96, 72.91
hub_pd       = 93.4;             // PD port centre (no cutout; scaled from photos)
hub_rcpt     = [8.8, 3.1, 7.4];  // receptacle shell: width, height (measured), depth
hub_shell_proud = [1.9, 0.2];    // shell past the tray-side face, past the door-side face (3.1 = 1.9 + 1.0 + 0.2)
hub_rcpt_off = (hub_shell_proud[1] - hub_shell_proud[0]) / 2;   // shell centre off the PCB mid-plane, + toward the door: -0.85
hub_cable    = [hub_pcb[1] / 2, 4.5, 8, 4.75]; // upstream cable in a notch in the top end, centred on the board: centre from the port edge, cable dia, notch width, notch depth
hub_proud    = 0;                // receptacle mouths are flush with the PCB edge (measured)
hub_skin     = 0.8;              // rear panel skin the PCB edge rests against
hub_smd_h    = 0.75;             // small parts on both faces (by the port edge; the inductors further back are separate)
hub_edge_keep = 1.0;             // part-free strip at each end of the board that the grips may cover
hub_far_t    = 1.3;              // far end: tiny parts just past the bare strip make it 1.3 thick there (measured)
hub_ind_h    = 2.75;             // inductors on the tray-side face, behind the receptacles (tallest measured); kept as a band, positions unknown
hub_grip_base = 1.2;             // end grip floor beyond the board's end
hub_stops    = hub_ports;        // back-edge stops on the tray, one right behind each data port (from the far end)
hub_stop     = [0.3, 4, 10];     // gap to the board's back edge, depth, height

hub_xp = wall + hub_standoff;                    // PCB face toward the tray
hub_cx = hub_xp + hub_pcb[2] / 2 + hub_rcpt_off; // receptacle centre line (mid-mount, off centre)
hub_edge_y = yr_out - hub_skin - 0.1;            // PCB port edge, against the skin
hub_mouth_y = hub_edge_y - hub_proud;            // receptacle mouths
hub_back_y = hub_edge_y - hub_pcb[1];            // board's back edge
// rear panel pocket for the port edge: 0.2 mm round the shells and the parts
hub_pocket_x0 = min(hub_xp - hub_smd_h, hub_cx - hub_rcpt[1] / 2) - 0.2;
hub_pocket_x1 = max(hub_xp + hub_pcb[2] + hub_smd_h, hub_cx + hub_rcpt[1] / 2) + 0.2;
// the cable's solder blob on the board, and the cable leaving the top end
hub_blob_y = [hub_cable[0] - hub_cable[2] / 2, hub_cable[0] + hub_cable[2] / 2];   // from the port edge
hub_cable_x = hub_xp + hub_pcb[2] / 2;
// the rear top door-screw column starts beyond the cable (see columns())
hub_col_x0 = hub_cable_x + 2.5 + boss_d + 1;
function hub_cutouts() = [for (o = hub_ports) ["usbc", hub_cx, hub_z0 + o, 90, false]];

// ---- Battery ---------------------------------------------------------------
// Off-the-shelf 2x 18650 holder (side by side), stuck or screwed to the tray
// wall by the builder. The case has nothing for it: bat_area is only the space
// kept clear, sized for a typical holder (~77 x 41 x 21 mm), checked like a part.
bat_area = [22, 78, 42];   // x (off the tray), y (along the cells), z
bat_y0   = 32;
bat_z0   = wall + 1;

// ---- Feet ------------------------------------------------------------------
foot = [12, 14, 2.5];  // x, y, height

// =============================================================================

module profile2d() rrect([D, H], corner_r);

module ribs() {
    for (yr = [[inset, inset + rib_t],
               [yf_in + panel_clr / 2, yf_in + panel_clr / 2 + rib_t]]) {
        for (m = [0, 1]) {
            y0 = m == 0 ? yr[0] : D - yr[1];
            translate([wall - eps, y0, wall]) cube([rib_h + eps, rib_t, H - 2 * wall]);
            translate([wall, y0, wall - eps]) cube([WB - wall, rib_t, rib_h + eps]);
            translate([wall, y0, H - wall - rib_h]) cube([WB - wall, rib_t, rib_h + eps]);
        }
    }
}

// The rear top column stops short of the tray so the hub's cable can turn
// beneath it; a 45 degree gusset off the top wall carries its end when printing.
function col_x0(y, z) = (y == col_y[1] && z == col_z[1]) ? hub_col_x0 : wall - eps;
module column_section(y, z, x, len) {
    translate([x, y, z]) rotate([0, 90, 0]) cylinder(d = boss_d, h = len);
    // web to the wall so it prints solid
    translate([x, y - boss_d / 2, z < H / 2 ? wall - eps : z]) cube([len, boss_d, boss_d / 2 + eps]);
}
module columns() {
    for (y = col_y, z = col_z) {
        x0 = col_x0(y, z);
        column_section(y, z, x0, WB - x0);
        if (x0 > wall)
            hull() {
                column_section(y, z, x0, 0.01);
                translate([x0 - 1.15 * boss_d, y - boss_d / 2, H - wall - eps]) cube([0.01, boss_d, eps]);   // steeper than 45 when printed
            }
    }
}

module column_holes() {
    for (y = col_y, z = col_z)
        translate([WB - insert_depth, y, z]) rotate([0, 90, 0]) cylinder(d = insert_d, h = insert_depth + 1);
}

module board_standoffs(b) {
    for (h = b[8])
        translate([wall - eps, b[1] + h[0], b[2] + h[1]]) rotate([0, 90, 0])
            difference() {
                cylinder(d = 5.5, h = b[5] + eps);
                translate([0, 0, 1]) cylinder(d = m2_pilot_d, h = b[5]);
            }
}

// 45 degree chamfers across x: the body prints tray side down, where a square
// foot would be a ledge sticking out of a vertical wall.
module feet() {
    for (y = [10, D - 10 - foot[1]], x = [5, WB - 5 - foot[0]])
        hull() {
            translate([x, y, -eps]) cube([foot[0], foot[1], 2 * eps]);
            translate([x + foot[2], y, -foot[2]]) cube([foot[0] - 2 * foot[2], foot[1], eps]);
        }
}

module body() {
    difference() {
        union() {
            difference() {
                yz_extrude(0, WB) profile2d();
                translate([wall, -1, wall]) cube([WB, D + 2, H - 2 * wall]);
            }
            ribs();
            intersection() {
                columns();
                yz_extrude(0, WB) profile2d();
            }
            for (b = boards) board_standoffs(b);
            hub_stops();
            sd_stops();
            feet();
        }
        column_holes();
    }
}

module door() {
    lip = 3;
    difference() {
        union() {
            hull() {   // plate with a 0.8 mm chamfer on the outer edge
                yz_extrude(WB, W - 0.8) profile2d();
                yz_extrude(WB, W) offset(delta = -0.8) profile2d();
            }
            // registration lips just inside the top and bottom walls
            for (z = [wall + 0.3, H - wall - 0.3 - 1.6])
                translate([WB - lip, col_y[0] + boss_d / 2 + 1, z])
                    cube([lip + eps, col_y[1] - col_y[0] - boss_d - 2, 1.6]);
        }
        for (y = col_y, z = col_z) {
            translate([WB - 1, y, z]) rotate([0, 90, 0]) cylinder(d = screw_d, h = door_t + 2);
            translate([W - 1.8, y, z]) rotate([0, 90, 0]) cylinder(d1 = screw_d, d2 = screw_head_d + 0.4, h = 1.8 + eps);
        }
        // vent grille
        for (i = [0 : 8])
            translate([W - door_t - 1, 30, 22 + i * 9]) cube([door_t + 2, D - 60, 3.2]);
    }
}

// ---- Panels ----------------------------------------------------------------
// Drawn in panel-local coordinates: x and z are body coordinates, y = 0 is
// the outer face and +y points into the box.
module panel_blank() {
    translate([wall + panel_clr, 0, wall + panel_clr])
        cube([WB - wall - panel_clr, panel_t, H - 2 * wall - 2 * panel_clr]);
}

module panel_ports(ports) {
    difference() {
        union() {
            panel_blank();
            for (p = ports) if (len(p) < 5 || p[4])
                translate([p[1], panel_t - eps, p[2]]) rotate([0, p[3], 0]) cradle(p[0], panel_t);
        }
        for (p = ports)
            translate([p[1], 0, p[2]]) through_y(-1, panel_t + cradle_len + 1) rotate(p[3]) cutout2d(p[0]);
        children();
    }
}

engrave = 0.6;

module front_panel() {
    panel_ports(front_ports) {
        // drive-bay plates: a groove around each
        for (b = front_bays)
            translate([0, 0, b[0]]) through_y(-1, engrave) difference() {
                translate([xm, 0]) rrect_c([WB - wall - 10, b[1]], 1);
                translate([xm, 0]) rrect_c([WB - wall - 11.4, b[1] - 1.4], 0.4);
            }
        for (b = front_bays)   // a little eject button on each bay
            translate([WB - 9, 0, b[0] - b[1] / 2 + 3]) through_y(-1, engrave) rrect_c([5, 1.6], 0.5);
        // finger notch above any SD slot
        for (p = front_ports) if (p[0] == "microsd" || p[0] == "sd")
            translate([p[1], -0.01, p[2] + cut_size(p[0])[1] / 2]) rotate([-90, 0, 0])
                scale([1, 0.45, 1]) cylinder(d1 = 10, d2 = 8, h = 1.0);   // 45 degree sides: this face prints on the bed
        for (z = [front_vent[0] : 5 : front_vent[1] - 3])
            translate([xm, 0, z + 1.5]) through_y(-1, panel_t + 1) rrect_c([WB - wall - 16, 2.6], 1.3);
        if (front_label != "")
            translate([xm, engrave, label_z]) rotate([90, 0, 0])
                linear_extrude(engrave + 1)
                    text(front_label, size = 4.5, halign = "center", valign = "center", font = "Liberation Sans:style=Bold");
    }
}

// The hub rides on the rear panel. Both faces are covered in parts, so it is
// held only by its edges: each end sits in a slotted grip on the panel, and the
// port edge rests on the skin. Push the board into the grips, then slide panel
// and hub in together from the door side.
module rear_panel() {
    hub_end_grips();
    panel_ports(concat(hub_cutouts(), rear_ports)) {
        for (z = [rear_vent[0] : 5 : rear_vent[1] - 3])
            translate([xr, 0, z + 1.5]) through_y(-1, panel_t + 1) rrect_c([28, 2.6], 1.3);
        // pocket that lets the hub's receptacles sit hub_skin behind the outer face
        translate([hub_pocket_x0, hub_skin, hub_z0 - 1]) cube([hub_pocket_x1 - hub_pocket_x0, panel_t, hub_pcb[0] + 2]);
    }
}

// Panel-local (y = 0 is the outer face). A U channel over each end of the
// board: 0.15 mm play each side of the PCB (of the 1.3 mm section at the far
// end), 0.2 mm at the end, and the walls lap only hub_edge_keep - 0.1 onto the faces. The far (bottom) end's runs the
// full depth of the board; the top one stops short of the cable's solder blob.
module hub_end_grips() {
    wall_t = 1.6;
    play = 0.2;
    lap = hub_edge_keep - 0.1;
    edge = yr_out - hub_edge_y;          // the port edge, panel-local
    for (top = [false, true]) {
        // channel: 0.15 play each side; the far one is sized for the 1.3 mm section past the bare strip
        gap = (top ? hub_pcb[2] : hub_far_t) + 0.3;
        xg = hub_xp + hub_pcb[2] / 2 - gap / 2;
        zend = top ? hub_z0 + hub_pcb[0] : hub_z0;
        z0 = top ? zend - lap : zend - play - hub_grip_base;
        len = (top ? edge + hub_blob_y[0] - 0.5 : edge + hub_pcb[1] + 0.3) - hub_skin;
        difference() {
            translate([xg - wall_t, hub_skin - eps, z0]) cube([gap + 2 * wall_t, len, lap + play + hub_grip_base]);
            translate([xg, hub_skin - 1, top ? z0 - 1 : zend - play]) cube([gap, len + 2, lap + play + 1]);
        }
    }
}

// Blocks on the tray wall just behind the board's back edge: they take the push
// of plugging a cable in. They sit behind the board, so it slides past them.
module hub_stops() {
    for (c = hub_stops)
        translate([wall - eps, hub_back_y - hub_stop[0] - hub_stop[1], hub_z0 + c - hub_stop[2] / 2])
            cube([hub_standoff + hub_pcb[2] + 1.5 + eps, hub_stop[1], hub_stop[2]]);
}

// Stops on the tray wall right behind the SD adapter's rear corners: they take
// the push of a card going in (the rails only hold the board's edges). The
// FFC leaves between them. They sit behind the board, so it slides past them
// with the front panel. Assumes the "sdffc" port is rotated 90 (upright).
sd_stop = [0.3, 8, 3.4, 4.5, 1.5];   // gap, depth, overlap on the board (FFC clear), beyond its edge, past the pcb top
module sd_stops() {
    for (p = front_ports) if (p[0] == "sdffc") {
        y0 = yf_in + sdffc_setback(panel_t) + 0.05 + sdffc[1] + sd_stop[0];
        x1 = p[1] - sdffc[5] + sd_stop[4];           // pcb top is at p.x - card centre offset
        for (s = [-1, 1]) {
            ze = p[2] + s * sdffc[0] / 2;            // board edge
            translate([wall - eps, y0, s < 0 ? ze - sd_stop[3] : ze - sd_stop[2]])
                cube([x1 - wall + eps, sd_stop[1], sd_stop[2] + sd_stop[3]]);
        }
    }
}

// ---- Placement -------------------------------------------------------------
module place_front() translate([0, yf_out, 0]) children();
module place_rear()  translate([0, yr_out, 0]) mirror([0, 1, 0]) children();

// ---- Stand-in components (for the assembly view and collision checks) -----
module board_dummy(b) {
    translate([wall + b[5] + 0.05, b[1], b[2]]) {
        cube([b[6], b[3], b[4]]);
        translate([b[6], 1, 1]) cube([b[7], b[3] - 2, b[4] - 2]);
    }
}

module battery_dummy() {
    translate([wall + 0.05, bat_y0, bat_z0]) cube(bat_area);
}

// The hub stand-in in two parts, so the viewer can show the bare board:
// hub_board() is the 1.0 mm PCB (with its cable notch), the receptacles and the
// cable; hub_zone() is the space kept for the parts on both faces and the plugs.
module hub_board(cable = true) {
    ztop = hub_z0 + hub_pcb[0];
    difference() {
        translate([hub_xp + 0.05, hub_back_y, hub_z0]) cube([hub_pcb[2] - 0.1, hub_pcb[1], hub_pcb[0]]);
        translate([hub_xp - 1, hub_edge_y - hub_cable[0] - hub_cable[2] / 2, ztop - hub_cable[3]]) cube([hub_pcb[2] + 2, hub_cable[2], hub_cable[3] + 1]);
    }
    for (o = concat(hub_ports, [hub_pd]))   // mid-mount receptacles
        translate([hub_cx - hub_rcpt[1] / 2, hub_mouth_y - hub_rcpt[2], hub_z0 + o - hub_rcpt[0] / 2])
            cube([hub_rcpt[1], hub_rcpt[2], hub_rcpt[0]]);
    // upstream cable: solder blob in the notch, then the cable heading up
    translate([hub_cable_x - 2.5, hub_edge_y - hub_blob_y[1], ztop - hub_cable[3]]) cube([5, hub_cable[2], hub_cable[3] + 2]);
    if (cable) translate([hub_cable_x, hub_edge_y - hub_cable[0], ztop + 2 - eps]) cylinder(d = hub_cable[1], h = 7);
}

module hub_zone() {
    x1 = hub_xp + hub_pcb[2];
    ztop = hub_z0 + hub_pcb[0];
    translate([x1, hub_back_y + 1.5, hub_z0 + 20]) cube([1.0, 9, 70]);               // QFN hub chips
    // inductors, tray-side face: a band from just behind the receptacles to the back edge
    translate([hub_xp - hub_ind_h, hub_back_y + 0.3, hub_z0 + hub_edge_keep]) cube([hub_ind_h, hub_mouth_y - hub_rcpt[2] - 0.5 - hub_back_y - 0.3, hub_pcb[0] - 2 * hub_edge_keep]);
    for (x = [x1, hub_xp - hub_smd_h])   // passives, both faces, clear of the end strips
        translate([x, hub_back_y + 0.3, hub_z0 + hub_edge_keep]) cube([hub_smd_h, hub_pcb[1] - 0.6, hub_pcb[0] - 2 * hub_edge_keep]);
    for (o = hub_ports)   // the plug that has to reach each one through the panel
        translate([hub_cx - 1.3, hub_mouth_y, hub_z0 + o - 4.15]) cube([2.6, yr_out - hub_mouth_y + 0.02, 8.3]);
}

module hub_dummy(cable = true) {
    hub_board(cable);
    hub_zone();
}

function port_count() = len(front_ports) + len(rear_ports);
module port_dummy(i) {
    if (i < len(front_ports)) {
        p = front_ports[i];
        place_front() translate([p[1], panel_t, p[2]]) rotate([0, p[3], 0]) cradle_dummy(p[0], panel_t = panel_t);
    } else {
        p = rear_ports[i - len(front_ports)];
        place_rear() translate([p[1], panel_t, p[2]]) rotate([0, p[3], 0]) cradle_dummy(p[0], panel_t = panel_t);
    }
}

// components: boards, battery, hub, then ports
function comp_count() = len(boards) + 2 + port_count();
module comp(i) {
    if (i < len(boards)) board_dummy(boards[i]);
    else if (i == len(boards)) battery_dummy();
    else if (i == len(boards) + 1) hub_dummy();
    else port_dummy(i - len(boards) - 2);
}

function comp_name(i) =
    i < len(boards) ? boards[i][0] :
    i == len(boards) ? "battery area" :
    i == len(boards) + 1 ? "USB hub" :
    i - len(boards) - 2 < len(front_ports) ? str("front ", front_ports[i - len(boards) - 2][0]) :
    str("rear ", rear_ports[i - len(boards) - 2 - len(front_ports)][0]);

module compute_assembly() assembly();
function compute_dims() = [W, H, D, foot[2]];

// Named pieces for the web viewer, in this file's frame.
module compute_item(n) {
    if (n == "body") body();
    else if (n == "door") door();
    else if (n == "front") place_front() front_panel();
    else if (n == "rear") place_rear() rear_panel();
    else if (n == "pico") board_dummy(pico);
    else if (n == "hub") hub_board();
    else if (n == "hub_zone") hub_zone();
    else if (n == "battery") battery_dummy();
    else if (n == "front_ports") for (i = [0 : len(front_ports) - 1]) port_dummy(i);
    else if (n == "rear_ports") for (i = [len(front_ports) : port_count() - 1]) port_dummy(i);
}

module enclosure() {
    body();
    door();
    place_front() front_panel();
    place_rear() rear_panel();
}

module assembly(explode = 0, with_door = true) {
    color("#d8d8d4") body();
    if (with_door) color("#c8c8c4") translate([explode, 0, 0]) door();
    color("#303236") translate([0, -explode, 0]) place_front() front_panel();
    color("#303236") translate([0, explode, 0]) place_rear() rear_panel();
    color("#2e7d32") for (b = boards) board_dummy(b);
    color("#388e3c") hub_dummy();
    color("#1565c0") battery_dummy();
    color("#b0b0b0") for (i = [0 : port_count() - 1]) port_dummy(i);
}

// ---- Output ----------------------------------------------------------------
if (echo_count) echo(COMP_COUNT = comp_count());
if (echo_name >= 0) echo(COMP_NAME = comp_name(echo_name));
if (echo_count || echo_name >= 0) cube(1);
else if (check >= 0) {
    // Anything rendered here is a collision between component `check` and the
    // enclosure or a later component.
    intersection() {
        comp(check);
        union() {
            enclosure();
            if (check + 1 < comp_count()) for (j = [check + 1 : comp_count() - 1]) comp(j);
        }
    }
} else if (part == "assembly") assembly();
else if (part == "exploded") assembly(30);
else if (part == "open") assembly(with_door = false);
else if (part == "body")  rotate([0, -90, 0]) body();
else if (part == "door")  translate([0, 0, W]) rotate([0, 90, 0]) door();
else if (part == "front") rotate([90, 0, 0]) front_panel();
else if (part == "rear")  rotate([-90, 0, 0]) mirror([0, 1, 0]) rear_panel();   // the part as placed
