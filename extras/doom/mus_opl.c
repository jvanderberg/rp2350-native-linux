// SPDX-License-Identifier: MIT
//
// mus_opl.c: Doom's MUS music played, ahead of time, through its OPL2
// instruments (the GENMIDI lump) into IMF register writes, which core 1's
// OPL2 synth plays (../lib/rp2350-sound.h, RP_SND_OPL_MUSIC_PLAY).
//
// - The nine OPL2 channels are the voices; a note takes a free one (one
//   that last had the same instrument, if it can), or the oldest playing.
//   Each instrument's first voice only (an OPL2 has too few channels for
//   GENMIDI's double voices).
// - MUS channel 15 is percussion: its note picks the instrument (GENMIDI
//   128 on, for notes 35-81), which plays its own fixed note.
// - Volume: the note's times its channel's, as an attenuation of the
//   carrier (and of the modulator too, for additive instruments), in
//   OPL's 0.75 dB steps, MIDI's 40 log10 curve.
// - Pitch: 32 steps a semitone, so the pitch wheel's +-2 semitones
//   bend smoothly.
// - Only writes that change a register are kept, so most songs fit the
//   driver's 64 KiB.

#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "mus_opl.h"

#define VOICES 9
#define CHANNELS 16
#define PERCUSSION 15

// a GENMIDI instrument: flags (u16), fine tuning, fixed note, then two
// voices of 16 bytes: the modulator (6), feedback, the carrier (6), an
// unused byte, the base note offset (s16)
#define INSTR_BYTES 36
#define INSTRUMENTS 175
#define FLAG_FIXED 1

// an operator in a voice: tremolo/vibrato/multiplier (0x20), attack/decay
// (0x60), sustain/release (0x80), waveform (0xe0), key scale (the top bits
// of 0x40), level (0x40's low six)
enum { OP_TREMOLO, OP_ATTACK, OP_SUSTAIN, OP_WAVE, OP_SCALE, OP_LEVEL };

static const unsigned char op_mod[VOICES] = { 0x00, 0x01, 0x02, 0x08, 0x09, 0x0a, 0x10, 0x11, 0x12 };

struct voice {
    int keyed;                  // sounding
    int chan, note;             // MUS's, while keyed
    int pitch;                  // the note played, before the bend
    const unsigned char *instr; // loaded into its registers, or NULL
    unsigned age;               // when it last started or stopped
};

struct chan {
    int instr;
    int volume;                 // 0-127
    int note_volume;            // the last note's, 0-127
    int bend;                   // -64..63: 32 steps a semitone
};

struct song {
    unsigned char *b;
    int n, max, full;
    int last;                   // the last write's offset, or -1
    unsigned char reg[256], known[256];
    struct voice v[VOICES];
    struct chan c[CHANNELS];
    const unsigned char *genmidi;
    unsigned clock;
};

// OPL attenuation, 0.75 dB steps, for MIDI volume 0-127
static unsigned char attenuation[128];
// F-numbers at block 0 for MIDI notes 12-23 (C0-B0), 32 steps a semitone
static unsigned short fnums[12 * 32];

static void Tables(void)
{
    int i;

    if (fnums[0] != 0)
        return;
    attenuation[0] = 63;
    for (i = 1; i < 128; i++) {
        double db = -40.0 * log10(i / 127.0);
        int a = (int)(db / 0.75 + 0.5);

        attenuation[i] = a > 63 ? 63 : a;
    }
    for (i = 0; i < 12 * 32; i++) {
        double hz = 440.0 * pow(2.0, ((12 * 32 + i) / 32.0 - 69.0) / 12.0);

        fnums[i] = (unsigned short)(hz * 1048576.0 / 49716.0 + 0.5);
    }
}

static void Emit(struct song *s, int reg, int val)
{
    if (s->n + 4 > s->max) {
        s->full = 1;
        return;
    }
    s->b[s->n] = reg;
    s->b[s->n + 1] = val;
    s->b[s->n + 2] = s->b[s->n + 3] = 0;
    s->last = s->n;
    s->n += 4;
}

static void Write(struct song *s, int reg, int val)
{
    if (s->known[reg] && s->reg[reg] == val)
        return;
    s->known[reg] = 1;
    s->reg[reg] = val;
    Emit(s, reg, val);
}

// ticks to wait after the writes so far
static void Wait(struct song *s, unsigned ticks)
{
    while (ticks > 0 && !s->full) {
        unsigned have, d;

        if (s->last < 0)
            Emit(s, 0x00, 0);   // a register the OPL2 doesn't have
        if (s->full)
            return;
        have = s->b[s->last + 2] | s->b[s->last + 3] << 8;
        if (have == 0xffff) {
            Emit(s, 0x00, 0);
            continue;
        }
        d = ticks < 0xffffu - have ? ticks : 0xffffu - have;
        have += d;
        s->b[s->last + 2] = have & 0xff;
        s->b[s->last + 3] = have >> 8;
        ticks -= d;
    }
}

static const unsigned char *Instrument(struct song *s, int i)
{
    return s->genmidi + 8 + INSTR_BYTES * i;
}

static void Operator(struct song *s, int op, const unsigned char *d)
{
    Write(s, 0x20 + op, d[OP_TREMOLO]);
    Write(s, 0x60 + op, d[OP_ATTACK]);
    Write(s, 0x80 + op, d[OP_SUSTAIN]);
    Write(s, 0xe0 + op, d[OP_WAVE]);
}

static void Volume(struct song *s, int k)
{
    struct voice *v = &s->v[k];
    const unsigned char *vd = v->instr + 4;    // its first voice
    const unsigned char *mod = vd, *car = vd + 7;
    struct chan *c = &s->c[v->chan];
    int a = attenuation[c->note_volume * c->volume / 127];
    int car_level = (car[OP_LEVEL] & 0x3f) + a;
    int mod_level = mod[OP_LEVEL] & 0x3f;

    if (car_level > 63)
        car_level = 63;
    Write(s, 0x40 + op_mod[k] + 3, (car[OP_SCALE] & 0xc0) | car_level);
    // additive: the modulator is heard too
    if (vd[6] & 1) {
        mod_level += a;
        if (mod_level > 63)
            mod_level = 63;
    }
    Write(s, 0x40 + op_mod[k], (mod[OP_SCALE] & 0xc0) | mod_level);
}

static void Load(struct song *s, int k, const unsigned char *instr)
{
    const unsigned char *vd = instr + 4;

    if (s->v[k].instr == instr)
        return;
    Operator(s, op_mod[k], vd);
    Operator(s, op_mod[k] + 3, vd + 7);
    Write(s, 0xc0 + k, vd[6] & 0x0f);
    s->v[k].instr = instr;
}

static void Pitch(struct song *s, int k)
{
    struct voice *v = &s->v[k];
    int i = v->pitch * 32 + s->c[v->chan].bend, semi, octave, block;
    unsigned f;

    if (i < 0)
        i = 0;
    if (i > 128 * 32 - 1)
        i = 128 * 32 - 1;
    semi = i / 32;
    octave = semi / 12;
    f = fnums[(semi % 12) * 32 + i % 32];
    block = octave - 1;
    if (block < 0) {
        f >>= 1;
        block = 0;
    }
    while (block > 7) {
        f <<= 1;
        block--;
    }
    while (f > 1023)
        f >>= 1;                /* past OPL2's top: the same note an octave down */
    Write(s, 0xa0 + k, f & 0xff);
    Write(s, 0xb0 + k, (v->keyed ? 0x20 : 0) | block << 2 | f >> 8);
}

static void KeyOff(struct song *s, int k)
{
    struct voice *v = &s->v[k];

    if (!v->keyed)
        return;
    v->keyed = 0;
    v->age = ++s->clock;
    Write(s, 0xb0 + k, s->reg[0xb0 + k] & ~0x20);
}

static void NoteOff(struct song *s, int chan, int note)
{
    int k;

    for (k = 0; k < VOICES; k++)
        if (s->v[k].keyed && s->v[k].chan == chan && s->v[k].note == note)
            KeyOff(s, k);
}

static void NoteOn(struct song *s, int chan, int note)
{
    const unsigned char *instr;
    int k, best = -1, pitch;

    if (chan == PERCUSSION) {
        if (note < 35 || note > 81)
            return;
        instr = Instrument(s, 128 + note - 35);
    } else {
        instr = Instrument(s, s->c[chan].instr);
    }
    NoteOff(s, chan, note);
    // a free voice, the one that has this instrument if any, else the one
    // free longest; or the one playing longest
    for (k = 0; k < VOICES; k++) {
        struct voice *v = &s->v[k];

        if (v->keyed)
            continue;
        if (best < 0 || (v->instr == instr && s->v[best].instr != instr) ||
            ((v->instr == instr) == (s->v[best].instr == instr) && v->age < s->v[best].age))
            best = k;
    }
    if (best < 0) {
        for (k = 0; k < VOICES; k++)
            if (best < 0 || s->v[k].age < s->v[best].age)
                best = k;
        KeyOff(s, best);
    }
    k = best;
    if (instr[0] & FLAG_FIXED)
        pitch = instr[3];
    else
        pitch = note + (short)(instr[4 + 14] | instr[4 + 15] << 8);
    Load(s, k, instr);
    s->v[k].chan = chan;
    s->v[k].note = note;
    s->v[k].pitch = pitch < 0 ? 0 : pitch > 127 ? 127 : pitch;
    s->v[k].age = ++s->clock;
    Volume(s, k);
    // the voice is off (KeyOff, if it was stolen): keyed on, its envelope
    // starts again
    s->v[k].keyed = 1;
    Pitch(s, k);
}

static void AllOff(struct song *s, int chan)
{
    int k;

    for (k = 0; k < VOICES; k++)
        if (s->v[k].keyed && (chan < 0 || s->v[k].chan == chan))
            KeyOff(s, k);
}

unsigned char *MUS_ToIMF(const unsigned char *mus, int len,
                         const unsigned char *genmidi, int genmidi_len,
                         int max, int *out_len)
{
    struct song *s;
    const unsigned char *p, *end;
    unsigned char *out;
    int i, start, score_len;

    if (len < 16 || memcmp(mus, "MUS\x1a", 4) != 0 ||
        genmidi_len < 8 + INSTR_BYTES * INSTRUMENTS || memcmp(genmidi, "#OPL_II#", 8) != 0)
        return NULL;
    score_len = mus[4] | mus[5] << 8;
    start = mus[6] | mus[7] << 8;
    if (start >= len)
        return NULL;
    if (score_len > len - start)
        score_len = len - start;
    s = calloc(1, sizeof *s);
    if (s == NULL)
        return NULL;
    s->b = malloc(max);
    if (s->b == NULL) {
        free(s);
        return NULL;
    }
    Tables();
    s->max = max;
    s->last = -1;
    s->genmidi = genmidi;
    for (i = 0; i < CHANNELS; i++) {
        s->c[i].volume = 100;
        s->c[i].note_volume = 127;
    }
    // waveforms other than sine on, rhythm mode off, every voice off
    Write(s, 0x01, 0x20);
    Write(s, 0xbd, 0x00);
    for (i = 0; i < VOICES; i++)
        Write(s, 0xb0 + i, 0);

    p = mus + start;
    end = p + score_len;
    while (p < end && !s->full) {
        int ev = *p++, chan = ev & 15, type = (ev >> 4) & 7, a, b;

        if (type == 6 || type == 7)
            break;              // the score's end
        switch (type) {
        case 0:                 // release a note
            if (p >= end)
                goto done;
            NoteOff(s, chan, *p++ & 0x7f);
            break;
        case 1:                 // play a note, with a volume if bit 7
            if (p >= end)
                goto done;
            a = *p++;
            if (a & 0x80) {
                if (p >= end)
                    goto done;
                s->c[chan].note_volume = *p++ & 0x7f;
            }
            NoteOn(s, chan, a & 0x7f);
            break;
        case 2:                 // the pitch wheel, 128 the middle
            if (p >= end)
                goto done;
            s->c[chan].bend = (*p++ - 128) / 2;
            for (i = 0; i < VOICES; i++)
                if (s->v[i].keyed && s->v[i].chan == chan)
                    Pitch(s, i);
            break;
        case 3:                 // a system event: 10, 11 all off
            if (p >= end)
                goto done;
            a = *p++;
            if (a == 10 || a == 11)
                AllOff(s, chan);
            else if (a == 14) {
                s->c[chan].volume = 100;
                s->c[chan].bend = 0;
            }
            break;
        case 4:                 // a controller: 0 instrument, 3 volume
            if (p + 1 >= end)
                goto done;
            a = *p++;
            b = *p++ & 0x7f;
            if (a == 0) {
                s->c[chan].instr = b;
            } else if (a == 3) {
                s->c[chan].volume = b;
                for (i = 0; i < VOICES; i++)
                    if (s->v[i].keyed && s->v[i].chan == chan)
                        Volume(s, i);
            }
            break;
        default:                // 5: a measure's end
            break;
        }
        if (ev & 0x80) {
            unsigned t = 0;

            do {
                if (p >= end)
                    goto done;
                b = *p++;
                t = t * 128 + (b & 0x7f);
            } while (b & 0x80);
            Wait(s, t);
        }
    }
done:
    // nothing left sounding when it loops
    s->full = 0;
    if (s->n + 4 * VOICES > s->max)
        s->n = s->max - 4 * VOICES;
    for (i = 0; i < VOICES; i++)
        Emit(s, 0xb0 + i, s->reg[0xb0 + i] & ~0x20);
    Wait(s, 1);
    out = realloc(s->b, s->n);
    if (out == NULL)
        out = s->b;
    *out_len = s->n;
    free(s);
    return out;
}
