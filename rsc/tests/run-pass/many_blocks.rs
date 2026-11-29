//@ milestone: M2
// One fn of many blocks, and many overflow checks on one long line.
// Fuzz seed 5933826996 (gen.py 77ed908, --m5) took rsc 69 s: the LIR's
// liveness (a bitset per block) and isel's search for an overflow
// check's shared cold block were quadratic in a fn's blocks. The text
// bounds (about 1.6x and 1.4x the text at the fix, 39208 and 94076
// bytes) catch a lowering that grows faster than the blocks do; the
// panic's column, after a non-ASCII char on the long line, checks the
// check sites' locations. Made by a script: 300 steps, 300 terms.
//@ max-text: 65536
//@ max-text-v0: 131072

fn steps(x: u32, y: u32) -> u32 {
    let mut a = x;
    let mut b = y;
    if a & 1 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 0; }
    if a & 2 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 1; }
    b = match a % 5 { 0 => b ^ 2, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4 };
    if a & 8 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 3; }
    if a & 16 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 4; }
    b = match a % 5 { 0 => b ^ 5, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 32 };
    if a & 64 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 6; }
    if a & 128 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 7; }
    b = match a % 5 { 0 => b ^ 8, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 256 };
    if a & 512 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 9; }
    if a & 1024 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 10; }
    b = match a % 5 { 0 => b ^ 11, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2048 };
    if a & 4096 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 12; }
    if a & 1 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 13; }
    b = match a % 5 { 0 => b ^ 14, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2 };
    if a & 4 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 15; }
    if a & 8 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 16; }
    b = match a % 5 { 0 => b ^ 17, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 16 };
    if a & 32 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 18; }
    if a & 64 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 19; }
    b = match a % 5 { 0 => b ^ 20, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 128 };
    if a & 256 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 21; }
    if a & 512 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 22; }
    b = match a % 5 { 0 => b ^ 23, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1024 };
    if a & 2048 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 24; }
    if a & 4096 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 25; }
    b = match a % 5 { 0 => b ^ 26, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1 };
    if a & 2 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 27; }
    if a & 4 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 28; }
    b = match a % 5 { 0 => b ^ 29, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 8 };
    if a & 16 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 30; }
    if a & 32 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 31; }
    b = match a % 5 { 0 => b ^ 32, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 64 };
    if a & 128 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 33; }
    if a & 256 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 34; }
    b = match a % 5 { 0 => b ^ 35, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 512 };
    if a & 1024 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 36; }
    if a & 2048 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 37; }
    b = match a % 5 { 0 => b ^ 38, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4096 };
    if a & 1 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 39; }
    if a & 2 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 40; }
    b = match a % 5 { 0 => b ^ 41, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4 };
    if a & 8 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 42; }
    if a & 16 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 43; }
    b = match a % 5 { 0 => b ^ 44, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 32 };
    if a & 64 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 45; }
    if a & 128 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 46; }
    b = match a % 5 { 0 => b ^ 47, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 256 };
    if a & 512 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 48; }
    if a & 1024 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 49; }
    b = match a % 5 { 0 => b ^ 50, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2048 };
    if a & 4096 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 51; }
    if a & 1 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 52; }
    b = match a % 5 { 0 => b ^ 53, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2 };
    if a & 4 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 54; }
    if a & 8 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 55; }
    b = match a % 5 { 0 => b ^ 56, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 16 };
    if a & 32 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 57; }
    if a & 64 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 58; }
    b = match a % 5 { 0 => b ^ 59, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 128 };
    if a & 256 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 60; }
    if a & 512 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 61; }
    b = match a % 5 { 0 => b ^ 62, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1024 };
    if a & 2048 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 63; }
    if a & 4096 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 64; }
    b = match a % 5 { 0 => b ^ 65, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1 };
    if a & 2 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 66; }
    if a & 4 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 67; }
    b = match a % 5 { 0 => b ^ 68, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 8 };
    if a & 16 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 69; }
    if a & 32 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 70; }
    b = match a % 5 { 0 => b ^ 71, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 64 };
    if a & 128 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 72; }
    if a & 256 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 73; }
    b = match a % 5 { 0 => b ^ 74, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 512 };
    if a & 1024 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 75; }
    if a & 2048 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 76; }
    b = match a % 5 { 0 => b ^ 77, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4096 };
    if a & 1 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 78; }
    if a & 2 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 79; }
    b = match a % 5 { 0 => b ^ 80, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4 };
    if a & 8 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 81; }
    if a & 16 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 82; }
    b = match a % 5 { 0 => b ^ 83, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 32 };
    if a & 64 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 84; }
    if a & 128 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 85; }
    b = match a % 5 { 0 => b ^ 86, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 256 };
    if a & 512 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 87; }
    if a & 1024 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 88; }
    b = match a % 5 { 0 => b ^ 89, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2048 };
    if a & 4096 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 90; }
    if a & 1 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 91; }
    b = match a % 5 { 0 => b ^ 92, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2 };
    if a & 4 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 93; }
    if a & 8 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 94; }
    b = match a % 5 { 0 => b ^ 95, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 16 };
    if a & 32 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 96; }
    if a & 64 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 97; }
    b = match a % 5 { 0 => b ^ 98, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 128 };
    if a & 256 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 99; }
    if a & 512 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 100; }
    b = match a % 5 { 0 => b ^ 101, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1024 };
    if a & 2048 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 102; }
    if a & 4096 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 103; }
    b = match a % 5 { 0 => b ^ 104, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1 };
    if a & 2 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 105; }
    if a & 4 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 106; }
    b = match a % 5 { 0 => b ^ 107, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 8 };
    if a & 16 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 108; }
    if a & 32 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 109; }
    b = match a % 5 { 0 => b ^ 110, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 64 };
    if a & 128 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 111; }
    if a & 256 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 112; }
    b = match a % 5 { 0 => b ^ 113, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 512 };
    if a & 1024 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 114; }
    if a & 2048 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 115; }
    b = match a % 5 { 0 => b ^ 116, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4096 };
    if a & 1 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 117; }
    if a & 2 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 118; }
    b = match a % 5 { 0 => b ^ 119, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4 };
    if a & 8 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 120; }
    if a & 16 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 121; }
    b = match a % 5 { 0 => b ^ 122, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 32 };
    if a & 64 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 123; }
    if a & 128 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 124; }
    b = match a % 5 { 0 => b ^ 125, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 256 };
    if a & 512 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 126; }
    if a & 1024 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 127; }
    b = match a % 5 { 0 => b ^ 128, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2048 };
    if a & 4096 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 129; }
    if a & 1 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 130; }
    b = match a % 5 { 0 => b ^ 131, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2 };
    if a & 4 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 132; }
    if a & 8 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 133; }
    b = match a % 5 { 0 => b ^ 134, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 16 };
    if a & 32 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 135; }
    if a & 64 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 136; }
    b = match a % 5 { 0 => b ^ 137, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 128 };
    if a & 256 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 138; }
    if a & 512 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 139; }
    b = match a % 5 { 0 => b ^ 140, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1024 };
    if a & 2048 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 141; }
    if a & 4096 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 142; }
    b = match a % 5 { 0 => b ^ 143, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1 };
    if a & 2 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 144; }
    if a & 4 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 145; }
    b = match a % 5 { 0 => b ^ 146, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 8 };
    if a & 16 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 147; }
    if a & 32 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 148; }
    b = match a % 5 { 0 => b ^ 149, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 64 };
    if a & 128 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 150; }
    if a & 256 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 151; }
    b = match a % 5 { 0 => b ^ 152, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 512 };
    if a & 1024 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 153; }
    if a & 2048 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 154; }
    b = match a % 5 { 0 => b ^ 155, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4096 };
    if a & 1 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 156; }
    if a & 2 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 157; }
    b = match a % 5 { 0 => b ^ 158, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4 };
    if a & 8 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 159; }
    if a & 16 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 160; }
    b = match a % 5 { 0 => b ^ 161, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 32 };
    if a & 64 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 162; }
    if a & 128 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 163; }
    b = match a % 5 { 0 => b ^ 164, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 256 };
    if a & 512 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 165; }
    if a & 1024 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 166; }
    b = match a % 5 { 0 => b ^ 167, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2048 };
    if a & 4096 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 168; }
    if a & 1 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 169; }
    b = match a % 5 { 0 => b ^ 170, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2 };
    if a & 4 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 171; }
    if a & 8 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 172; }
    b = match a % 5 { 0 => b ^ 173, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 16 };
    if a & 32 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 174; }
    if a & 64 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 175; }
    b = match a % 5 { 0 => b ^ 176, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 128 };
    if a & 256 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 177; }
    if a & 512 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 178; }
    b = match a % 5 { 0 => b ^ 179, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1024 };
    if a & 2048 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 180; }
    if a & 4096 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 181; }
    b = match a % 5 { 0 => b ^ 182, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1 };
    if a & 2 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 183; }
    if a & 4 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 184; }
    b = match a % 5 { 0 => b ^ 185, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 8 };
    if a & 16 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 186; }
    if a & 32 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 187; }
    b = match a % 5 { 0 => b ^ 188, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 64 };
    if a & 128 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 189; }
    if a & 256 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 190; }
    b = match a % 5 { 0 => b ^ 191, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 512 };
    if a & 1024 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 192; }
    if a & 2048 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 193; }
    b = match a % 5 { 0 => b ^ 194, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4096 };
    if a & 1 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 195; }
    if a & 2 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 196; }
    b = match a % 5 { 0 => b ^ 197, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4 };
    if a & 8 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 198; }
    if a & 16 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 199; }
    b = match a % 5 { 0 => b ^ 200, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 32 };
    if a & 64 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 201; }
    if a & 128 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 202; }
    b = match a % 5 { 0 => b ^ 203, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 256 };
    if a & 512 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 204; }
    if a & 1024 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 205; }
    b = match a % 5 { 0 => b ^ 206, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2048 };
    if a & 4096 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 207; }
    if a & 1 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 208; }
    b = match a % 5 { 0 => b ^ 209, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2 };
    if a & 4 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 210; }
    if a & 8 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 211; }
    b = match a % 5 { 0 => b ^ 212, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 16 };
    if a & 32 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 213; }
    if a & 64 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 214; }
    b = match a % 5 { 0 => b ^ 215, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 128 };
    if a & 256 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 216; }
    if a & 512 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 217; }
    b = match a % 5 { 0 => b ^ 218, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1024 };
    if a & 2048 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 219; }
    if a & 4096 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 220; }
    b = match a % 5 { 0 => b ^ 221, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1 };
    if a & 2 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 222; }
    if a & 4 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 223; }
    b = match a % 5 { 0 => b ^ 224, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 8 };
    if a & 16 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 225; }
    if a & 32 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 226; }
    b = match a % 5 { 0 => b ^ 227, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 64 };
    if a & 128 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 228; }
    if a & 256 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 229; }
    b = match a % 5 { 0 => b ^ 230, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 512 };
    if a & 1024 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 231; }
    if a & 2048 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 232; }
    b = match a % 5 { 0 => b ^ 233, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4096 };
    if a & 1 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 234; }
    if a & 2 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 235; }
    b = match a % 5 { 0 => b ^ 236, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4 };
    if a & 8 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 237; }
    if a & 16 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 238; }
    b = match a % 5 { 0 => b ^ 239, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 32 };
    if a & 64 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 240; }
    if a & 128 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 241; }
    b = match a % 5 { 0 => b ^ 242, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 256 };
    if a & 512 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 243; }
    if a & 1024 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 244; }
    b = match a % 5 { 0 => b ^ 245, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2048 };
    if a & 4096 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 246; }
    if a & 1 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 247; }
    b = match a % 5 { 0 => b ^ 248, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2 };
    if a & 4 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 249; }
    if a & 8 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 250; }
    b = match a % 5 { 0 => b ^ 251, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 16 };
    if a & 32 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 252; }
    if a & 64 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 253; }
    b = match a % 5 { 0 => b ^ 254, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 128 };
    if a & 256 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 255; }
    if a & 512 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 256; }
    b = match a % 5 { 0 => b ^ 257, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1024 };
    if a & 2048 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 258; }
    if a & 4096 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 259; }
    b = match a % 5 { 0 => b ^ 260, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1 };
    if a & 2 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 261; }
    if a & 4 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 262; }
    b = match a % 5 { 0 => b ^ 263, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 8 };
    if a & 16 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 264; }
    if a & 32 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 265; }
    b = match a % 5 { 0 => b ^ 266, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 64 };
    if a & 128 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 267; }
    if a & 256 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 268; }
    b = match a % 5 { 0 => b ^ 269, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 512 };
    if a & 1024 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 270; }
    if a & 2048 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 271; }
    b = match a % 5 { 0 => b ^ 272, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4096 };
    if a & 1 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 273; }
    if a & 2 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 274; }
    b = match a % 5 { 0 => b ^ 275, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 4 };
    if a & 8 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 276; }
    if a & 16 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 277; }
    b = match a % 5 { 0 => b ^ 278, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 32 };
    if a & 64 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 279; }
    if a & 128 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 280; }
    b = match a % 5 { 0 => b ^ 281, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 256 };
    if a & 512 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 282; }
    if a & 1024 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 283; }
    b = match a % 5 { 0 => b ^ 284, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2048 };
    if a & 4096 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 285; }
    if a & 1 == 0 { a = (a ^ b >> 7) & 0xffff; } else { b = (b & 0xffff) + 286; }
    b = match a % 5 { 0 => b ^ 287, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 2 };
    if a & 4 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 288; }
    if a & 8 == 0 { a = (a ^ b >> 3) & 0xffff; } else { b = (b & 0xffff) + 289; }
    b = match a % 5 { 0 => b ^ 290, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 16 };
    if a & 32 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 291; }
    if a & 64 == 0 { a = (a ^ b >> 6) & 0xffff; } else { b = (b & 0xffff) + 292; }
    b = match a % 5 { 0 => b ^ 293, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 128 };
    if a & 256 == 0 { a = (a ^ b >> 1) & 0xffff; } else { b = (b & 0xffff) + 294; }
    if a & 512 == 0 { a = (a ^ b >> 2) & 0xffff; } else { b = (b & 0xffff) + 295; }
    b = match a % 5 { 0 => b ^ 296, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1024 };
    if a & 2048 == 0 { a = (a ^ b >> 4) & 0xffff; } else { b = (b & 0xffff) + 297; }
    if a & 4096 == 0 { a = (a ^ b >> 5) & 0xffff; } else { b = (b & 0xffff) + 298; }
    b = match a % 5 { 0 => b ^ 299, 1 => b >> 1, 3 => (b & 0xffff) + a % 7, _ => b | 1 };
    a ^ b
}

fn line(v: &[i32], k: i32) -> i32 {
    let s = "été"; let mut t = s.len() as i32; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k; t = t + v[4] * k; t = t + v[5] * k; t = t + v[6] * k; t = t + v[7] * k; t = t + v[0] * k; t = t + v[1] * k; t = t + v[2] * k; t = t + v[3] * k;
    t
}

fn run(n: u32) {
    let mut h = 0u32;
    let mut i = 0u32;
    while i < 20 {
        h = h ^ steps(i * 7919 + n, h);
        i += 1;
    }
    println!("{}", h);
    let v = [1, 2, 3, 4, 5, 6, 7, 8];
    println!("{}", line(&v, n as i32 * 3));
    println!("{}", line(&v, n as i32 * 2_000_000));
}

fn main() {
    run(1);
}
