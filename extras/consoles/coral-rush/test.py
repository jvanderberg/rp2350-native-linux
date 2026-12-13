# SPDX-License-Identifier: MIT
"""Drive the built cartridge via an unmodified Snes9x 2005 libretro core."""

import ctypes as c
import struct
import sys
from pathlib import Path

from PIL import Image

rom = Path(sys.argv[1])
data = rom.read_bytes()
assert len(data) == 524288
inv, checksum = struct.unpack_from("<HH", data, 0x7FDC)
assert checksum == sum(data) & 65535 == inv ^ 65535
if not sys.argv[2]:
    sys.exit("Pass CORE=/path/to/snes9x2005_libretro shared library to make test")
core = c.CDLL(sys.argv[2])
ptr, uint = c.c_void_p, c.c_uint


class Game(c.Structure):
    _fields_ = [("path", c.c_char_p), ("data", c.c_char_p), ("size", c.c_size_t), ("meta", c.c_char_p)]


callbacks = []
keys = 0
audio = bytearray()
frame = None


def register(name, result, *args):
    def install(fn):
        cb = c.CFUNCTYPE(result, *args)(fn)
        callbacks.append(cb)
        getattr(core, "retro_set_" + name)(cb)
        return fn

    return install


@register("environment", c.c_bool, uint, ptr)
def environment(cmd, p):
    return cmd == 10  # SET_PIXEL_FORMAT, RGB565


@register("video_refresh", None, ptr, uint, uint, c.c_size_t)
def video(p, w, h, stride):
    global frame
    if p:
        frame = (c.string_at(p, stride * h), w, h, stride)


@register("audio_sample_batch", c.c_size_t, ptr, c.c_size_t)
def samples(p, count):
    audio.extend(c.string_at(p, count * 4))
    return count


@register("input_poll", None)
def poll():
    pass


@register("input_state", c.c_int16, uint, uint, uint, uint)
def joypad(port, device, index, key):
    return (keys >> key) & 1 if port == 0 else 0


core.retro_init()
game = Game(bytes(rom), data, len(data), None)
core.retro_load_game.restype = c.c_bool
assert core.retro_load_game(c.byref(game))
core.retro_get_memory_data.restype = c.POINTER(c.c_uint16)
ram = core.retro_get_memory_data(2)


def play(n=1, buttons=0):
    global keys
    keys = buttons
    for _ in range(n):
        core.retro_run()


def capture(name):
    raw, w, h, stride = frame
    assert (w, h) == (256, 224)
    im = Image.frombytes("RGB", (w, h), raw, "raw", "BGR;16", stride)
    assert len(im.getcolors(65536)) > (180 if name == "title" else 60)
    im.resize((w * 3, h * 3), Image.Resampling.NEAREST).save(rom.with_name(name + ".png"))


# Libretro joypad masks. Only read the cartridge's WRAM, never change it.
B, Y, SELECT, START, LEFT, RIGHT, A = 1, 2, 4, 8, 64, 128, 256
TITLE, READY, RACE, PAUSE, WIN, LOSS = range(6)
MODE, SPEED, X, NITRO, BOOST, CRASH, STAGE, DISTANCE, TIME, PASSES = (0, 4, 5, 7, 8, 9, 10, 11, 13, 20)

# Verify a full 32-bar loop. 512 sixteenths alternate five and six
# frames. The audio must keep playing when the row pointer wraps.
play(240)
row = ram[47]
audio.clear()
play(2816)
assert ram[47] == row and any(audio[:4096])
assert ram[MODE] == TITLE and ram[47] and len(set(audio[-32000:])) > 100
capture("title")
play(10, SELECT)
assert not any(audio[-4096:])
play(5)
play(10, SELECT)
assert any(audio[-4096:])
play(2, START)
play(75)
assert ram[MODE] == READY
capture("ready")
play(212, B)  # Clear the first car before testing steering and boost.
assert ram[MODE] == RACE and ram[SPEED] == 196
capture("race")
# Keep the throttle down at the speed limit while changing direction.
for direction, sign in ((LEFT, -1), (RIGHT, 1)):
    x = ram[X]
    play(6, B | direction)
    assert ram[SPEED] == 196 and sign * (ram[X] - x) >= 6
play(3, START)
state = ram[SPEED : PASSES + 1]
play(120, B | RIGHT)
assert ram[MODE] == PAUSE and ram[SPEED : PASSES + 1] == state
play(3, START)
play(14, A | RIGHT)
assert ram[MODE] == RACE and ram[SPEED] < 150 and ram[X] > state[X - SPEED]
reserve = ram[NITRO]
play(10, B | Y | LEFT)
assert ram[BOOST] and ram[NITRO] < reserve

# Let the car stop. The game must time out and offer another run.
play(1400)
assert ram[MODE] == LOSS and ram[TIME] == 0
capture("timeout")


def retry():
    play(3, START)
    assert ram[MODE] == READY and not ram[STAGE] and not ram[PASSES]
    play(151)
    assert ram[MODE] == RACE


retry()
hit = False
for _ in range(3600):
    play(1, B)
    hit |= bool(ram[CRASH])
    if ram[MODE] == LOSS:
        break
assert hit and ram[MODE] == LOSS, "holding gas alone should not win"

retry()
stages = set()
for _ in range(3600):
    # Move toward the closest lane without a fast-approaching car.
    danger = {ram[27 + j] for j in range(3) if ram[24 + j] < 4800}
    x = ram[X]
    safe = (p for i, p in enumerate((68, 128, 188)) if i not in danger)
    target = min(safe, key=lambda p: abs(x - p), default=128)
    steer = LEFT if x > target + 3 else RIGHT if x < target - 3 else 0
    play(1, B | steer | (Y if ram[NITRO] else 0))
    stage = ram[STAGE]
    if stage not in stages and ram[DISTANCE] > 100 and ram[BOOST]:
        capture(f"stage{stage + 1}")
        stages.add(stage)
    if ram[MODE] != RACE:
        break
play(4)
assert stages == {0, 1, 2} and ram[MODE] == WIN
assert ram[PASSES] > 10 and ram[TIME] > 0
capture("finish")
print(f"Passed all three stages with {ram[PASSES]} passes and {ram[TIME]} seconds left.")
retry()
core.retro_unload_game()
core.retro_deinit()
