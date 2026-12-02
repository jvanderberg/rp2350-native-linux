//@ milestone: M2
fn mul(a: [[i64; 4]; 4], b: [[i64; 4]; 4]) -> [[i64; 4]; 4] {
    let mut c = [[0i64; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            for k in 0..4 {
                c[i][j] += a[i][k] * b[k][j];
            }
        }
    }
    c
}

fn trace(m: &[[i64; 4]; 4]) -> i64 {
    let mut t = 0;
    for i in 0..4 {
        t += m[i][i];
    }
    t
}

fn transpose(m: &mut [[i64; 4]; 4]) {
    for i in 0..4 {
        for j in i + 1..4 {
            let t = m[i][j];
            m[i][j] = m[j][i];
            m[j][i] = t;
        }
    }
}

fn main() {
    let a = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12], [13, 14, 15, 16]];
    let mut id = [[0i64; 4]; 4];
    for i in 0..4 {
        id[i][i] = 1 << 20;
    }
    let mut p = mul(a, id);
    println!("{:?}", p);
    for _ in 0..3 {
        p = mul(p, a);
        println!("{}", trace(&p));
    }
    transpose(&mut p);
    println!("{:?}", p[0]);
    let mut grid = [[0u8; 9]; 9];
    for i in 0..9 {
        for j in 0..9 {
            grid[i][j] = ((i * 3 + i / 3 + j) % 9 + 1) as u8;
        }
    }
    let mut ok = true;
    for i in 0..9 {
        let mut seen = [false; 10];
        for j in 0..9 {
            let v = grid[j][i] as usize;
            if seen[v] {
                ok = false;
            }
            seen[v] = true;
        }
    }
    println!("{} {:?}", ok, grid[4]);
    let cube = [[[1u16; 3]; 3]; 3];
    let mut s = 0u32;
    for i in 0..3 {
        for j in 0..3 {
            for k in 0..3 {
                s += cube[i][j][k] as u32 * (i * 9 + j * 3 + k) as u32;
            }
        }
    }
    println!("{}", s);
}
