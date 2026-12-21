/* SPDX-License-Identifier: GPL-2.0-only */
/* Included in Musashi's m68kcpu.c for the fixed 68000 configuration.
 * Share the common addressing modes across MOVE opcodes. Keep the
 * generated handlers as the reference and the fallback for other opcodes.
 * Address resolution mutates An and PC, so read the source first. */
static inline uint mac_ea(uint mode, uint reg, uint size)
{
    uint *a = &REG_A[reg];
    uint delta = (reg == 7 && size == 1) ? 2 : size;
    switch (mode) {
    case 2: return *a;
    case 3: *a += delta; return *a - delta;
    case 4: *a -= delta; return *a;
    case 5: return *a + MAKE_INT_16(OPER_I_16());
    case 6: return m68ki_get_ea_ix(*a);
    default:
        switch (reg) {
        case 0: return MAKE_INT_16(OPER_I_16());
        case 1: return OPER_I_32();
        case 2: return EA_PCDI_16();
        default: return EA_PCIX_16();
        }
    }
}

/* The consumer truncates to the operand width. */
static inline uint mac_read(uint ea, uint size)
{
    if (ea < 16)
        return REG_DA[ea];
    if (ea == 60)
        return size == 4 ? OPER_I_32() : OPER_I_16();
    uint addr = mac_ea(ea >> 3, ea & 7, size);
    if (size == 4)
        return m68ki_read_32(addr);
    if (size == 2)
        return m68ki_read_16(addr);
    return m68ki_read_8(addr);
}

static inline void mac_move(uint op)
{
    uint n = op >> 12, dst = (op >> 6) & 7, reg = (op >> 9) & 7;
    uint size = n == 2 ? 4 : n == 3 ? 2 : 1;
    uint src = op & 63;
    /* Illegal addressing modes take the normal exception path. */
    if (src > 60 || (dst == 7 && reg > 1) || (size == 1 && (dst == 1 || (src >> 3) == 1))) {
        instruction_jump_table[op]();
        return;
    }
    uint value = mac_read(src, size);
    if (dst == 1) {
        REG_A[reg] = size == 2 ? MAKE_INT_16(value) : value;
        return;
    }
    if (size == 1)
        value &= 255;
    if (size == 2)
        value &= 65535;
    if (!dst) {
        uint mask = size == 4 ? 0 : size == 2 ? 0xffff0000 : 0xffffff00;
        REG_D[reg] = (REG_D[reg] & mask) | value;
    } else {
        uint addr = mac_ea(dst, reg, size);
        if (size == 4) {
            /* Predecrement writes the low word first on a 68000. */
            if (dst == 4) {
                m68ki_write_16(addr + 2, value & 0xffff);
                m68ki_write_16(addr, value >> 16);
            } else
                m68ki_write_32(addr, value);
        } else if (size == 2)
            m68ki_write_16(addr, value);
        else
            m68ki_write_8(addr, value);
    }
    FLAG_N = value >> ((size - 1) * 8);
    FLAG_Z = value;
    FLAG_V = FLAG_C = 0;
}

/* BRA and BSR are unconditional. */
static inline int mac_condition(uint cc)
{
    switch (cc) {
    case 0:
    case 1: return 1;
    case 2: return COND_HI();
    case 3: return COND_LS();
    case 4: return COND_CC();
    case 5: return COND_CS();
    case 6: return COND_NE();
    case 7: return COND_EQ();
    case 8: return COND_VC();
    case 9: return COND_VS();
    case 10: return COND_PL();
    case 11: return COND_MI();
    case 12: return COND_GE();
    case 13: return COND_LT();
    case 14: return COND_GT();
    default: return COND_LE();
    }
}

static inline void mac_bcc(uint op)
{
    uint cc = (op >> 8) & 15;
    uint off = op & 255;
    if (mac_condition(cc)) {
        uint base = REG_PC;
        uint jump = off ? MAKE_INT_8(off) : MAKE_INT_16(OPER_I_16());
        if (cc == 1)
            m68ki_push_32(REG_PC);
        REG_PC = base + jump;
        if (!cc && REG_PC == REG_PPC)
            USE_ALL_CYCLES();
    } else {
        if (!off)
            REG_PC += 2;
        USE_CYCLES(off ? CYC_BCC_NOTAKE_B : CYC_BCC_NOTAKE_W);
    }
}

static inline __attribute__((always_inline)) void mac_op(uint op)
{
    uint line = op >> 12;
    if (line >= 1 && line <= 3)
        mac_move(op);
    else if (line == 6)
        mac_bcc(op);
    else if ((op & 0xf100) == 0x7000) {
        uint v = MAKE_INT_8(op & 255);
        REG_D[(op >> 9) & 7] = v;
        FLAG_N = v >> 24;
        FLAG_Z = v;
        FLAG_V = FLAG_C = 0;
    } else if (op == 0x4e75)
        REG_PC = m68ki_pull_32();
    else
        instruction_jump_table[op]();
}
