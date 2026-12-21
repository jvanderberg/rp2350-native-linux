/* SPDX-License-Identifier: GPL-2.0-only */
/* Continue common instruction sequences without another trip through
 * the dispatcher. Fetch each opcode afresh so RAM code can change.
 * Musashi charges the last instruction on return. This fixed-cycle
 * 68000 configuration charges eight cycles plus any branch adjustment. */
_Static_assert(CYC_INSTRUCTION(0) == 8, "fixed-cost 68000 required");

static inline void mac_next(uint opcode, uint bytes)
{
    REG_PPC = REG_PC;
    REG_IR = opcode;
    REG_PC += bytes;
    USE_CYCLES(8);
}

/* DBcc decrements just the low word when the condition is false. */
static inline void mac_dbcc(uint opcode, int take)
{
    mac_next(opcode, 4);
    if (!take)
        return;
    uint *d = &REG_D[opcode & 7];
    uint low = (*d - 1) & 65535;
    *d = (*d & 0xffff0000u) | low;
    if (low == 65535) {
        USE_CYCLES(CYC_DBCC_F_EXP);
    } else {
        uint base = REG_PPC + 2;
        REG_PC = base + MAKE_INT_16(cpu_read_instr_word(base));
        USE_CYCLES(CYC_DBCC_F_NOEXP);
    }
}

static inline void mac_after_btst(void)
{
    if (GET_CYCLES() <= 8)
        return;
    uint next = cpu_read_instr_word(REG_PC);
    if ((next & 0xfff8) == 0x56c8) /* DBNE */
        mac_dbcc(next, !FLAG_Z); /* Musashi stores inverted Z */
}

/* A search loop often advances a pointer before testing for equality. */
static inline void mac_after_cmp(void)
{
    if (GET_CYCLES() <= 8)
        return;
    uint add = cpu_read_instr_word(REG_PC);
    if ((add & 0xf1f8) != 0xd0c0) /* ADDA.W Dn,An */
        return;
    REG_A[(add >> 9) & 7] += MAKE_INT_16(REG_D[add & 7]);
    mac_next(add, 2);
    if (GET_CYCLES() <= 8)
        return;
    uint db = cpu_read_instr_word(REG_PC);
    if ((db & 0xfff8) == 0x57c8) /* DBEQ */
        mac_dbcc(db, FLAG_Z != 0);
}

static inline void mac_after_movem(void)
{
    while (GET_CYCLES() > 8) {
        uint next = cpu_read_instr_word(REG_PC);
        uint x = (next >> 9) & 7, y = next & 7, value;
        if ((next & 0xf1f8) == 0xb180) /* EOR.L Dx,Dy */
            value = REG_D[y] ^= REG_D[x];
        else if ((next & 0xf1f8) == 0x8080) /* OR.L Dy,Dx */
            value = REG_D[x] |= REG_D[y];
        else
            break;
        mac_next(next, 2);
        FLAG_N = value >> 24;
        FLAG_Z = value;
        FLAG_V = FLAG_C = 0;
    }
}

static void mac_clear_run(void);
static inline void mac_after_subq(void)
{
    if (REG_PPC == 0x40035c)
        mac_clear_run();
    if (GET_CYCLES() <= 8)
        return;
    uint b = cpu_read_instr_word(REG_PC);
    if ((b >> 8) != 0x66 || !(b & 255)) /* BNE.S */
        return;
    mac_next(b, 2);
    if (FLAG_Z)
        REG_PC += MAKE_INT_8(b & 255);
    else
        USE_CYCLES(CYC_BCC_NOTAKE_B);
}

/* Plus v3 Resource Manager. Scan the live type or ID list in RAM. The
 * ROM still chooses the map, handles patches, loads resources and sets
 * ResErr. The fast path ends before a partial CMP / ADDA / DBEQ group,
 * so a pending interrupt sees exactly the same state as single stepping. */
extern int mac_plus_resources;
static inline int mac_resource_scan(int types)
{
    const uint start = types ? 0x413f24 : 0x413f12;
    const uint stride = types ? 8 : 12;
    const uint counter = types ? 5 : 4;
    uint addr = REG_A[2], key = types ? REG_D[3] : REG_D[2] & 65535;
    int left = GET_CYCLES();
    if (REG_PPC != start || !mac_plus_resources || left <= 16 || overlay ||
        addr > RAM_SIZE - 4 || REG_D[0] != stride)
        return 0;

    uint count = REG_D[counter] & 65535, value, diff;
    do {
        value = types ? RAM_RD32(addr) : RAM_RD16(addr);
        addr += stride;
        diff = key - value;
        left -= 24;
        if (!diff)
            break;
        count = (count - 1) & 65535;
        if (count == 65535) {
            left -= CYC_DBCC_F_EXP;
            break;
        }
        left -= CYC_DBCC_F_NOEXP;
    } while (left > 16 && addr <= RAM_SIZE - 4);

    REG_D[counter] = (REG_D[counter] & 0xffff0000u) | count;
    REG_A[2] = addr;
    REG_PC = diff && count != 65535 ? start : start + 8;
    REG_IR = 0x57c8 | counter;
    FLAG_N = types ? NFLAG_32(diff) : NFLAG_16(diff);
    FLAG_Z = types ? diff : diff & 65535;
    FLAG_V = types ? VFLAG_SUB_32(value, key, diff) : VFLAG_SUB_16(value, key, diff);
    FLAG_C = types ? CFLAG_SUB_32(value, key, diff) : CFLAG_16(diff);
    SET_CYCLES(left + 8); /* the dispatcher charges the last opcode */
    return 1;
}

/* At the Plus trap dispatcher, specialize two straight-line spans.
 * Preserve the actual guest stack, including the saved registers below
 * SP. Never assume a stock trap target: System 6 patches the RAM table. */
extern int mac_plus_dispatch;
static inline void mac_cmpi_word(uint src, uint dst)
{
    uint res = dst - src;
    FLAG_N = NFLAG_16(res);
    FLAG_Z = res & 65535;
    FLAG_V = VFLAG_SUB_16(src, dst, res);
    FLAG_C = CFLAG_16(res);
}

static inline int mac_trap_save(void)
{
    uint sp = REG_SP - 12;
    if (REG_PPC != 0x401f54 || !mac_plus_dispatch ||
        (GET_CYCLES() > 32 && GET_CYCLES() <= 72) ||
        overlay || sp > RAM_SIZE - 0xa000 - 20)
        return 0;
    uint pc = RAM_RD32(sp + 16);
    uint address = ADDRESS_68K(pc);
    if ((address & 1) || (address >= RAM_SIZE && (address & 0xf00000) != ROM_ADDR))
        return 0;

    RAM_WR32(sp, REG_D[1]);
    RAM_WR32(sp + 4, REG_D[2]);
    RAM_WR32(sp + 8, REG_A[2]);
    REG_SP = sp;
    if (GET_CYCLES() <= 32) {
        REG_PC = 0x401f58;
        USE_CYCLES(24);
        return 1;
    }
    uint trap = cpu_read_instr_word(address);
    REG_A[2] = pc + 2;
    RAM_WR32(sp + 16, pc + 2);
    REG_D[2] = (REG_D[2] & 0xffff0000u) | (trap & 511);
    REG_D[1] = (REG_D[1] & 0xffff0000u) | trap;
    mac_cmpi_word(0xa800, trap);
    REG_IR = 0x0c41;
    REG_PC = 0x401f6c;
    USE_CYCLES(72);
    return 1;
}

static inline int mac_toolbox_target(void)
{
    uint sp = REG_SP, index = REG_D[2] & 65535;
    if (REG_PPC != 0x401f6e || !mac_plus_dispatch || GET_CYCLES() <= 36 ||
        overlay || sp > RAM_SIZE - 0xa000 - 20 || index > 511)
        return 0;
    uint target = RAM_RD32(0xc00 + 4 * index);
    RAM_WR32(sp + 12, target);
    FLAG_X = index >> 6;
    mac_cmpi_word(0xac00, REG_D[1] & 65535);
    REG_D[1] = RAM_RD32(sp);
    REG_D[2] = RAM_RD32(sp + 4);
    REG_A[2] = RAM_RD32(sp + 8);
    REG_SP = sp + 12;
    REG_IR = 0x4cdf;
    REG_PC = 0x401f82;
    USE_CYCLES(60);
    return 1;
}

/* Native part of the Plus RAM test. Every byte is still checked and
 * every error bit accumulates in D0. The final subtraction and branch
 * are left to the interpreter, as are partial groups at slice ends. */
extern int mac_plus_ramtest;
static __attribute__((cold,noinline)) int mac_check_ram(void)
{
    uint at = REG_A[0] & (RAM_SIZE - 1);
    if (REG_PPC != 0x400e96 || !mac_plus_ramtest || !IS_RAM(REG_A[0]) ||
        at > RAM_SIZE - 12 || GET_CYCLES() <= 72)
        return 0;
    uint a = RAM_RD32(at) ^ REG_D[2];
    uint b = RAM_RD32(at + 4) ^ REG_D[3];
    uint c = RAM_RD32(at + 8) ^ REG_D[4];
    REG_A[0] += 12;
    REG_D[5] = a;
    REG_D[6] = a | b;
    REG_D[7] = a | b | c;
    REG_D[0] |= REG_D[7];
    FLAG_N = NFLAG_32(REG_D[0]);
    FLAG_Z = REG_D[0];
    FLAG_C = FLAG_V = 0;
    REG_IR = 0x8087;
    REG_PC = 0x400ea6;
    USE_CYCLES(72);
    return 1;
}

static __attribute__((cold,noinline)) int mac_fill_ram(void)
{
    uint lo = CLAMP_RAM_ADDR(REG_A[0]), hi = CLAMP_RAM_ADDR(REG_A[1]);
    if (REG_PPC != 0x400e82 || !mac_plus_ramtest || GET_CYCLES() <= 40 ||
        !IS_RAM(REG_A[0]) || !IS_RAM(REG_A[1] - 12) ||
        lo > RAM_SIZE - 65536 - 12 || hi < 12 || hi > RAM_SIZE - 65536)
        return 0;
    /* Avoid the framebuffer and wraparound. Preserve the write order
     * even when the two patterns overlap near the middle of RAM. */
    RAM_WR32(lo, REG_D[2]);
    RAM_WR32(lo + 4, REG_D[3]);
    RAM_WR32(lo + 8, REG_D[4]);
    RAM_WR32(hi - 4, REG_D[6]);
    RAM_WR32(hi - 8, REG_D[5]);
    RAM_WR32(hi - 12, REG_D[4]);
    REG_A[0] += 12;
    REG_A[1] -= 12;
    REG_IR = 0x48e1;
    REG_PC = 0x400e8e;
    USE_CYCLES(64);
    return 1;
}

/* Idle poll: MOVE.W (A0),D1 / AND.W D0,D1 / BEQ.S back. Only ordinary
 * RAM is stable until the next interrupt check. Avoid devices entirely.
 * After each complete trip back to AND, all architectural state agrees. */
static inline void mac_after_poll(void)
{
    if (REG_IR != 0xc240 || FLAG_Z || GET_CYCLES() <= 24 || overlay ||
        REG_A[0] > RAM_SIZE - 2 || REG_PC < 4 || REG_PC > RAM_SIZE - 2 ||
        RAM_RD16(REG_PC) != 0x67fa || RAM_RD16(REG_PC - 4) != 0x3210 ||
        (RAM_RD16(REG_A[0]) & REG_D[0]))
        return;
    unsigned trips = (GET_CYCLES() - 1) / 24;
    USE_CYCLES(trips * 24);
}

/* Plus ROM memory fill. The original store and subtraction have
 * completed. Batch only complete branch/store/subtract iterations.
 * The last branch and stores near the framebuffer still run normally. */
static __attribute__((cold,noinline)) void mac_clear_run(void)
{
    uint addr = REG_A[0], count = REG_D[0];
    uint at = CLAMP_RAM_ADDR(addr);
    if (!count || GET_CYCLES() <= 24 || !IS_RAM(addr) ||
        at > RAM_SIZE - 65536 - 24 || ROM_RD32(0x35a) != 0x20c15380 ||
        ROM_RD16(0x35e) != 0x66fa)
        return;
    unsigned n = (GET_CYCLES() - 1) / 24;
    if (n > count) n = count;
    if (n > 6) n = 6;
    for (unsigned i = 0; i < n; ++i)
        RAM_WR32(at + 4 * i, REG_D[1]);
    REG_A[0] = addr + 4 * n;
    uint res = count - n;
    REG_D[0] = res;
    FLAG_N = NFLAG_32(res);
    FLAG_Z = res;
    FLAG_X = FLAG_C = 0;
    FLAG_V = VFLAG_SUB_32(1u, res + 1, res);
    USE_CYCLES(n * 24);
}
