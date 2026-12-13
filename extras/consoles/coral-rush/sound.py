# SPDX-License-Identifier: MIT
"""Build Breakwater, a 32-bar D minor score, plus its SPC700 player."""

import sys
from math import exp, pi, sin, tanh
from pathlib import Path
from random import Random
from struct import pack

out = Path(sys.argv[1])
rng = Random(592)
tau = 2 * pi
samples = bytearray()
directory = bytearray()


def instrument(n, waveform, loop=False):
    """Encode 16-sample groups with per-block BRR range and no prediction."""
    address = 0x5000 + len(samples)
    directory.extend(pack("<HH", address, address))
    assert n % 16 == 0
    for base in range(0, n, 16):
        block = [round(12800 * waveform(i)) for i in range(base, base + 16)]
        shift = next(s for s in range(13) if max(map(abs, block)) <= (7 << s))
        samples.append(shift * 16 + (3 if loop else 1) * (base == n - 16))
        values = [round(s / (1 << shift)) & 15 for s in block]
        samples.extend(16 * a + b for a, b in zip(values[::2], values[1::2]))
    return len(directory) // 4 - 1


def noise():
    return rng.uniform(-1, 1)


# One-shots at 16 kHz. The beater has a short descending attack,
# then settles to a deep A. The snare combines two shells and wires.
kick = instrument(
    3072,
    lambda i: (
        exp(-i / 1130)
        * tanh(
            2.2 * sin(tau * (0.00344 * i + 2.3 * (1 - exp(-i / 151))))
            + 0.3 * sin(0.0432 * i)
            + noise() * exp(-i / 70)
        )
    ),
)
snare = instrument(
    3328, lambda i: exp(-i / 890) * (0.70 * noise() + 0.30 * sin(0.079 * i) + 0.24 * sin(0.125 * i))
)
hat = instrument(
    1600,
    lambda i: (
        exp(-i / 365)
        * (0.47 * noise() + 0.21 * sin(2.7 * i) + 0.17 * sin(2.28 * i) + 0.15 * sin(1.83 * i))
    ),
)
crash = instrument(7008, lambda i: exp(-i / 2290) * (0.8 * noise() + 0.2 * sin(i * 1.99)))
bass = instrument(
    128,
    lambda i: tanh(1.8 * sin(tau * i / 128) + 0.54 * sin(tau * i / 64) + 0.22 * sin(tau * i / 32)),
    True,
)
lead = instrument(
    64,
    lambda i: (
        0.64 * sin(tau * i / 64)
        + 0.27 * sin(tau * i / 32)
        + 0.25 * sin(tau * i * 3 / 64)
        + 0.13 * sin(tau * i * 5 / 64)
    ),
    True,
)
# A sampled power fifth. Two complete cycles of the root per loop.
guitar = instrument(
    256,
    lambda i: (
        0.83 * tanh(2.1 * sin(tau * i / 128) + 1.3 * sin(tau * i * 3 / 256) + 0.57 * sin(tau * i / 64))
    ),
    True,
)
motor = instrument(
    128,
    lambda i: (
        0.6 * sin(tau * i / 128)
        + 0.23 * sin(tau * i * 3 / 128)
        + 0.15 * sin(tau * i / 16)
        + 0.14 * noise()
    ),
    True,
)

# Each entry is (sixteenth, MIDI note, duration). The first four bars
# are a call and answer. Reprise them over a busier bass after the break.
hook = [
    [(0, 74, 3), (3, 77, 1), (4, 81, 3), (7, 79, 1), (8, 77, 2), (10, 76, 2), (12, 74, 3)],
    [(0, 70, 3), (3, 74, 1), (4, 77, 3), (8, 81, 2), (10, 79, 2), (12, 77, 3)],
    [(0, 72, 3), (3, 77, 1), (4, 81, 3), (7, 84, 1), (8, 81, 2), (10, 79, 2), (12, 77, 3)],
    [(0, 76, 3), (3, 77, 1), (4, 79, 4), (9, 76, 2), (12, 72, 2), (14, 76, 2)],
    [(0, 74, 3), (3, 77, 1), (4, 81, 3), (7, 79, 1), (8, 77, 2), (10, 81, 2), (12, 86, 4)],
    [(0, 86, 3), (4, 84, 2), (6, 81, 2), (8, 82, 3), (12, 81, 2), (14, 77, 2)],
    [(0, 79, 3), (3, 77, 1), (4, 74, 3), (8, 70, 2), (10, 74, 2), (12, 79, 3)],
    [(0, 81, 6), (7, 79, 1), (8, 76, 2), (10, 73, 2), (12, 69, 2), (14, 73, 2)],
]
bridge = [
    [(0, 82, 6), (7, 81, 1), (8, 77, 4), (12, 74, 3)],
    [(0, 79, 6), (7, 81, 1), (8, 84, 4), (12, 79, 3)],
    [(0, 81, 6), (7, 79, 1), (8, 77, 4), (12, 76, 2), (14, 74, 2)],
    [(0, 76, 4), (4, 79, 4), (8, 81, 6)],
    [(0, 82, 6), (6, 81, 2), (8, 77, 3), (12, 74, 2), (14, 77, 2)],
    [(0, 84, 6), (6, 82, 2), (8, 79, 3), (12, 76, 2), (14, 79, 2)],
    [(0, 86, 4), (4, 82, 3), (8, 79, 4), (12, 74, 3)],
    [(0, 73, 2), (2, 76, 2), (4, 81, 2), (6, 85, 2), (8, 88, 4), (12, 85, 3)],
]
score = [bytearray(32) for _ in range(512)]


def note(step, voice, sample, pitch, level, duration=0):
    row = score[step % 512]
    row[voice * 4 : voice * 4 + 4] = pack("<HBB", pitch, sample, level)
    row[28] |= 1 << voice
    if duration:
        score[(step + duration) % 512][29] |= 1 << voice


def tone(step, voice, sample, midi, length, volume):
    rate = 64 if sample == lead else 128
    pitch = round(4096 * 440 * 2 ** ((midi - 69) / 12) * rate / 32000)
    assert 0 < pitch < 16384
    note(step, voice, sample, pitch, volume, length)


for bar in range(32):
    section, line = divmod(bar, 8)
    pos = bar * 16
    middle = section == 2
    roots = [34, 36, 33, 38, 34, 36, 31, 33] if middle else [38, 34, 29, 36, 38, 34, 31, 33]
    root = roots[line]
    for beat in range(16):
        step = pos + beat
        fill = line in (3, 7) and beat >= 12
        if beat in (0, 4, 8, 12) or (beat == 10 and bar % 2) or (beat == 15 and fill):
            note(step, 0, kick, 2048, 125 if beat % 4 == 0 else 96)
        if beat in (4, 12) or (fill and (line == 7 or beat == 14)):
            note(step, 1, snare, 2048 + 32 * (beat % 4), 120 if beat % 4 == 0 else 86)
        if line == beat == 0:
            note(step, 2, crash, 1550, 80)
        elif not beat % 2 or (section in (1, 3) and beat in (3, 11, 15)):
            note(step, 2, hat, 2610 if beat % 4 else 2350, (43, 28, 74, 30)[beat % 4])
        if section == 3 and beat in (3, 11):
            tone(step, 3, bass, root + 7, 1, 87)
        if not beat % 2:
            octave = beat in ((2, 10) if middle else (6, 14))
            tone(step, 3, bass, root + 12 * octave, 2, 110 if beat % 4 else 120)
        if beat in ((0, 8) if middle else (0, 3, 6, 10, 12)):
            tone(step, 4, guitar, root + 12, 6 if middle else 2, 80 if beat % 4 else 94)
    for offset, midi, length in (bridge if middle else hook)[line]:
        tone(pos + offset, 5, lead, midi, length, 105)
        if section in (1, 3):
            tone(pos + offset, 6, lead, midi - 12, length, 72)
        else:
            tone(pos + offset + 3, 6, lead, midi, length, 47)

# If a note immediately follows another, retrigger without an intervening
# key-off. Gain, pitch and source are changed only on note attacks.
for row in score:
    row[29] &= ~row[28]

# SPC700 native code. $f4/5 = row address, $f6 = motor pitch/mute,
# $f7 = effect. Read at 250 Hz and latch each new row just once.
code = bytearray()
jumps = []
labels = {}


def emit(*values):
    code.extend(values)


def mov(dp, value):
    emit(0x8F, value, dp)


def dsp(reg, value):
    mov(0xF2, reg)
    mov(0xF3, value)


def branch(op, target):
    emit(op, 0)
    jumps.append((len(code), target))


def jump(target):
    emit(0x5F, *pack("<H", 0x200 + labels[target]))


dsp(0x6C, 0x20)
dsp(0x5D, 0x0C)
dsp(0x5C, 0)
dsp(0x3D, 0)
for voice, (left, right) in enumerate(
    [(90, 90), (83, 85), (44, 59), (61, 61), (38, 26), (55, 55), (18, 32), (19, 19)]
):
    for reg, value in enumerate((left, right, 0, 1, motor, 0, 0, 100)):
        dsp(16 * voice + reg, value)
# Shape the chord stabs and melody with fast attacks and a softer tail.
dsp(0x45, 0xEF)
dsp(0x46, 0x6F)
dsp(0x55, 0xCE)
dsp(0x56, 0xAF)
dsp(0x4C, 128)
mov(0x10, 0)
mov(0x11, 0)
mov(0x12, 0)
mov(0xFA, 32)
mov(0xF1, 1)
labels["poll"] = len(code)
emit(0xE4, 0xFD)  # MOV A,$fd
branch(0xF0, "poll")  # BEQ
emit(0xE4, 0xF5, 0x68, 0x10)  # CMP A,#$10
branch(0x90, "poll")  # BCC (IPL still owns ports)
emit(0xE4, 0xF6)
branch(0x10, "play")  # BPL
dsp(0x0C, 0)
dsp(0x1C, 0)
jump("poll")
labels["play"] = len(code)
dsp(0x0C, 110)
dsp(0x1C, 110)
for reg, mask in ((0x72, 240), (0x73, 15)):
    emit(0xE4, 0xF6, 0x9F, 0x28, mask)  # XCN A / AND #mask
    mov(0xF2, reg)
    emit(0xC4, 0xF3)
emit(0xE4, 0xF7, 0x68, 1)  # collision accent, once per impact
branch(0xD0, "song")
emit(0xE4, 0x12)
branch(0xD0, "song")
dsp(0x24, crash)
dsp(0x22, 0x80)
dsp(0x23, 4)
dsp(0x27, 124)
dsp(0x4C, 4)
labels["song"] = len(code)
emit(0xFA, 0xF7, 0x12)
emit(0xBA, 0xF4, 0x5A, 0x10)  # MOVW YA,$f4 / CMPW YA,$10
branch(0xD0, "new")
jump("poll")
labels["new"] = len(code)
emit(0xDA, 0x10)  # MOVW $10,YA
for voice in range(7):
    emit(0x8D, 28, 0xF7, 0x10, 0x28, 1 << voice)  # MOV Y,#28 / MOV A,[$10]+Y / AND
    branch(0xF0, voice)
    emit(0x8D, 4 * voice)
    for reg in (2, 3, 4, 7):
        mov(0xF2, voice * 16 + reg)
        emit(0xF7, 0x10, 0xC4, 0xF3, 0xFC)  # read via Y, store to DSP, INC Y
    labels[voice] = len(code)
for reg, index in ((0x5C, 29), (0x4C, 28)):
    mov(0xF2, reg)
    emit(0x8D, index, 0xF7, 0x10, 0xC4, 0xF3)
jump("poll")
for end, name in jumps:
    delta = labels[name] - end
    assert -128 <= delta < 128
    code[end - 1] = delta & 255
assert len(code) < 0xA00
payload = code.ljust(0xA00, b"\0") + directory.ljust(0x400, b"\0")
payload += b"".join(score) + samples
assert len(payload) <= 32768
(out / "spc.bin").write_bytes(payload)
