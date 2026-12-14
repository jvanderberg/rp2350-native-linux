# Mini workstation enclosure

OpenSCAD models for a small RP2350 workstation: a **compute tower** and a
**CRT-style monitor** for a 5" 4:3 HDMI LCD. All sizes are
parameters at the top of each file.

| File | What |
|---|---|
| `compute.scad` | Tower: body (tray side, top, bottom), screw-on side door, slide-in front and rear panels |
| `monitor.scad` | CRT-style monitor: bezel, LCD carrier, cabinet, pedestal, keypad button caps; `fit_back`: just the back face and floor, to test-fit the driver and keypad boards |
| `monitor_flat.scad` | An earlier flat-panel monitor on a neck stand (kept for reference) |
| `lib.scad` | Port cutouts, PCB cradles, fastener sizes |
| `scene.scad` | Both boxes on a desk, for the viewer |
| `server.py` | Live viewer at http://localhost:8765: rebuilds the parts whose `.scad` files changed and pushes them to the open page |
| `ctl.py` | Drives the live viewer: camera, focus, show/hide, x-ray, explode, highlight, captions, screenshots |
| `viewer.html` | The viewer page (live through server.py, or static through web.py) |
| `render.sh` | `check` (collisions), `print` (overhangs in each part's print orientation), `stl`, `png`, `web`, or `all` |
| `tools/overhang.py` | Flags down-facing surfaces too steep to print without support (bridges and small holes listed separately) |
| `web.py` | Builds `out/viewer.html`, a static copy of the viewer with the models built in (three.js still loads from a CDN) |

```sh
python3 server.py   # live viewer: http://localhost:8765
./ctl.py view '{"preset": "iso-back", "focus": "monitor", "xray": 0.3, "highlight": "monitor:keypad", "note": "The keypad"}'
./ctl.py snap out/snap.png   # screenshot of what the viewer shows
./ctl.py state      # camera and visible parts, as the viewer reports them
./render.sh check   # every stand-in component vs the enclosure and each other
./render.sh print   # overhangs, with each part in its print orientation
./render.sh stl     # printable parts, already in print orientation, into out/
./render.sh web     # out/viewer.html: orbit, x-ray, explode, parts on/off
```

## Compute tower (52 × 140 × 140 mm)

The tower stands on its side like a workstation. The electronics mount on the
tray wall (x = 0) like a motherboard. The door screws onto the open side.
The front and rear panels are separate plates that slide into channels and are
held in place by the door, so a wrong cutout means reprinting a 2.4 mm plate,
not the whole body.

- **Front:** 12 mm momentary metal power button with a 3–6 V LED ring (needs about 30 mm behind the panel, wiring included), 3 mm LED, an upright full-size SD slot, intake slots, and two
  decorative drive-bay plates.
- **Rear:** 4× USB-C from the hub in a vertical column, HDMI, USB-C power in, the 12 V lead to the monitor,
  and a vent grille.
- **SD card:** a full-size SD socket adapter with an FFC tail stands on edge
  behind the front panel. It slides, from behind, into two rails off the panel
  that take board and shield by their edges, until it meets the filled front
  of the channels, 2.2 mm behind the panel: the socket is push-push, so a
  latched card stands only 0.5 mm proud (`sdffc_card_proud`). Two stops on the
  tray wall (part of the body) sit 0.3 mm behind its rear corners and take the
  push of a card going in; each covers 3.4 mm of the board and runs 4.5 mm past
  its edge, and the FFC leaves between them. Fit the adapter to the panel
  before sliding the panel in.
- **Inside:** Pico LiPo 2 XL W, the hub board, and an open area for an
  off-the-shelf 2× 18650 holder (nothing printed for it; stick or screw the
  holder to the tray wall).

The USB hub is an Acer 5-port USB-C hub (4× 10 Gbps + 100 W PD in) taken out
of its case. The bare board stands on edge, parallel to the tray wall, and rides on
the rear panel. Both of its faces are covered in parts, so it is held only by
its edges:

- the far (bottom) end sits in a slotted grip on the panel that runs the full
  depth of the board and laps 0.9 mm onto the faces; a short grip holds the
  top end's corner by the port edge, short of the cable's solder blob;
- the port edge rests against a 0.8 mm skin, so the receptacle mouths (flush
  with the board edge) sit about 0.9 mm behind the outer face;
- four blocks on the tray wall (part of the body), one right behind each data
  port, sit 0.3 mm off the back edge and take the push when a cable goes in.

The rear top door-screw column stops short of the tray so the cable can turn
under it toward the Pico. To assemble, push the board into the grips, then slide the panel and board in
together from the door side. The four data ports show through; the PD input, nearest the cable end at
the top, stays hidden.

Each USB, HDMI or SD connector sits on a small breakout PCB. A **cradle** on
the inside of the panel holds that PCB square to the cutout: two slotted rails
take the PCB's edges, and the PCB slides toward the panel until the connector
fills the cutout. A dab of glue fixes it there. `cradle_of()` in `lib.scad`
sets each type's PCB width, thickness and connector height. Measure your own
breakouts and change those values.

## CRT monitor (147 × 127 × 105 mm, plus a 12 mm pedestal)

The LCD drops into the bezel from behind, behind a 45° bevel. The carrier
plate screws to the bezel (4× M2) and presses the LCD in place. The driver
board sits on four standoffs on the cabinet floor (M3 heat-set inserts), components up, with its input edge
against the back face. Its DC, HDMI, VGA and AV jacks come straight out
through cutouts, and its LCD connector on the far edge faces the screen.
The bezel's rear plug slides into the cabinet and is held by 2 side screws on
each side. The back face also has the keypad (5 printed button caps) and vents. The keypad's red/green LED is
moved on wires to a 3 mm hole in the bezel chin, seated from behind with its tip
flush with the face. More vent slots
run across the sloping top.

Power: a 12 V lead (pigtail) from a boost in the compute tower leaves the
tower's rear panel through a 4.6 mm hole, held inside by a zip tie through
an anchor block, and plugs into the driver board's DC jack on the monitor's
back (5.5 × 2.1 mm barrel). `power_in = "usb_boost"` in monitor.scad keeps
the earlier alternative: a USB-C socket on the monitor's back and a 5 V to 12 V
boost module inside (a non-synchronous one, so a plug in the DC jack can't
backfeed it).

## Decisions

Settled so far, and why:

- **Batteries:** an off-the-shelf 2 × 18650 holder. The tower only reserves
  an area for it (`bat_area`); nothing in the print holds the cells.
- **SD card:** a full-size push-push SD socket on a small board with an FFC
  tail, slot upright in the front panel. Pushing a card in takes real force, so
  the board is held by rails on the panel and backed by stops on the body,
  behind its corners, made a little tall to allow for flex. The panel slides in
  past the stops.
- **USB hub:** the hub board out of its case, held on the rear panel by grips
  at its ends, with a body stop behind each port to take plug forces. The grip
  at the far end is wider, for the small parts there. The tower is 140 mm
  tall to fit the board's length. The rear panel gets test-printed to check the
  fit before anything else.
- **Monitor power:** a 12 V lead from a boost in the tower, out through the
  tower's rear panel, into the driver board's own DC jack. Not USB plus a
  boost in the monitor: that converts the power twice (battery to 5 V, then
  5 V to 12 V) and adds about 1.1 A through the diode feeding the hub. The
  USB version is kept behind `power_in = "usb_boost"`.
- **Monitor LED:** the keypad's red/green LED moves on wires to the bezel chin.
  The back face has no LED hole (`kp_led_on_board` puts it back).
- **Driver board:** measured outline and holes; jack positions read off
  perspective-corrected photos (±1 mm) and heights off an edge-on photo.
  The board sits so the HDMI socket's front is 0.3 mm behind the back face,
  because an HDMI plug reaches only about 2.5 mm in. The DC jack's body
  pokes into the back face through a rectangular hole.
- **Board mounting (monitor):** every hole gets its own standoff with an M3
  heat-set insert, not a long rail with screw holes (asked for after the fit
  print).
- **Cabinet depth:** set by the LCD's 42 mm flex cable, which has to reach
  the driver board's far edge.

Still open:

- The 12 V source in the tower (the charger board's 12 V output, or a boost
  module) and the charger board itself are not modelled yet.
- The length of the keypad cable to the driver board.
- The rear-panel test print may change the hub numbers.

## Assumed parts: measure and adjust

| Part | Assumed | Parameter |
|---|---|---|
| Pico LiPo 2 XL W | 77 × 21 mm; holes 2 mm from the ends and 11.4 mm apart (the Pico pattern) | `pico` |
| USB-C hub board (Acer 5-port, UC515-V2, out of its case) | measured: 115.8 × 17.75 × 1.0 mm; shells 8.8 × 3.1 mm, flush with the port edge, standing 1.9 mm past the tray-side face and 0.2 mm past the door side; ports 10.06 mm from the far end at a 20.95 mm pitch; cable in an 8 × 4.75 mm notch centred in the top end; small parts 0.75 mm on each face; inductors up to 2.75 mm on the tray-side face (kept as a band behind the receptacles); bare 1 mm at each end, 1.3 mm thick just past it at the far end. From photos: PD at 93.4 | `hub_pcb`, `hub_port1`, `hub_pitch`, `hub_pd`, `hub_shell_proud`, `hub_cable`, `hub_proud` |
| SD adapter (full-size socket, FFC tail, push-push) | measured: 29.3 × 36.7 × 1.0 mm board, 3.75 mm high over the shield, shield 29.3 mm long, rear parts 2.75 mm high, card (2.0 mm) top 3.0 mm over the board's underside, latched card 5.1 mm past the board's front edge | `sdffc`, `sdffc_ffc` (lib.scad), `sd_stop` |
| Battery holder | off the shelf, 2× 18650 side by side, about 77 × 41 × 21 mm; the space kept clear is 78 × 42 × 22 mm on the tray wall below the hub stops | `bat_area`, `bat_y0`, `bat_z0` |
| USB-A / USB-C / HDMI / microSD breakouts | see `cradle_of()` / `conn_of()` | `lib.scad` |
| LCD | 5" 4:3 panel: 117.82 × 88.5 × 5.7 mm outline, 30 mm wide, 42 mm long flex cable centred on the bottom edge (measured; the 93 mm cabinet depth keeps it reaching the driver board with about 7 mm to spare); border to the active area 6.44 left/right, 2.3 top, 6.84 bottom, so 104.94 × 79.36 mm active, 2.27 mm above centre (measured; the bottom is taken as the flex cable edge) | `lcd`, `lcd_border`, `fpc_slot` |
| LCD driver board | measured: PCB 90 × 62.35 mm, four 3.3 mm holes (centres 4.35 mm from the DC end and 3.2 mm from the AV end, 18.09 and 57.0 mm from the jack edge, all set by two fit prints), on four 8 mm standoffs with M3 heat-set inserts, each with a 45° gusset so it prints sideways off the floor; jack positions along the edge and how far each sticks out past the PCB read off a perspective-corrected photo (±1 mm): DC 10.7 (2.5 out), HDMI 27.3 (1.1 out), VGA 56.3 (flange flush), AV 81.5; jack centre heights above the PCB from an edge-on photo: DC 6.3, HDMI 3.6, VGA 6.1, AV 6.7; leads stick out ~2 mm underneath (the standoffs hold it 5 mm up) | `drv`, `drv_holes`, `drv_ports` |
| 12 V boost module (only with `power_in = "usb_boost"`) | MT3608 type, 36 × 17.2 mm, parts up to 6.5 mm over the PCB (trimmer) | `boost`, `boost_c` |
| Keypad board | measured: 74.88 × 20.1 × 1.6 mm; switches (−, +, SOURCE, MENU, POWER) centres 9.7 to 48.8 mm from the far end (9.775 mm pitch), switch line 6.9 mm from the bottom long edge, 6.85 mm tall over the PCB; 3 mm holes at both ends above the switches, 4.8 mm from the ends and 6.66 mm from the top edge, 6.54 mm above the switch line (the switch line moved 1.5 mm up after the fit print); cable connector 14 × 5 mm, 2.5 mm from the cable end; 3 mm LED (moved to the chin) 1.1 mm past POWER toward the cable end, 3.5 mm from the other long edge, 11.9 mm tall | `kp`, `kp_keys`, `kp_holes`, `kp_led`, `sw_h` |

The LCD's thickness sets how tightly the carrier holds it. The carrier sits on
the bezel's back face, exactly `lcd[2]` behind the LCD's front face. If the
LCD rattles, add a layer of foam tape.

## Hardware

- **Compute:** 4× M3 heat-set inserts and 4× M3×8 countersunk screws (door);
  M2 self-tapping screws for the boards; double-sided tape or screws for
  the battery holder.
- **Monitor:** 4× M3 inserts and 4× M3×8 countersunk screws (cabinet to
  bezel, through the sides); 4× M2 screws (carrier); 6× M3 inserts and M3
  screws for the driver board (4) and keypad (2); 2× M3 inserts and 2× M3×10
  screws (pedestal).
- For self-tapping M3 instead of inserts, set `insert_d = 2.6` in `lib.scad`.

## Printing

`./render.sh stl` exports each part already in print orientation. None of
them needs supports:

- **Compute body:** tray side down. The columns, ribs and standoffs all print
  vertical. The feet are chamfered at 45°, and the shortened rear top column
  hangs off the roof on a gusset steeper than 45°.
- **Door and panels:** outer face down.
- **Monitor bezel:** face down. The bevel is 45°.
- **Monitor cabinet:** back face down. The top and sides slope at 45° or less,
  and the floor pads are chamfered.
- **Carrier, pedestal and button caps:** flat.

`./render.sh print` checks this. It exports the parts, then scans each one,
as it sits on the bed, for down-facing surfaces leaning more than 45° from
vertical (`tools/overhang.py`). Flat ceilings up to 10 mm wide count as
bridges, and horizontal holes up to 8 mm are fine. The checker sees surfaces,
not support: a flat ledge that hangs off a wall shows up as a "bridge", so
read its list (`-v`) when you add a part.
