//@ milestone: M5
// Vec<Vec<T>>: build, jagged rows, transpose, multiply, and a grid walk
// with a Vec as a queue.

fn make(rows: usize, cols: usize, seed: i64) -> Vec<Vec<i64>> {
    let mut m = Vec::new();
    for r in 0..rows {
        let mut row = Vec::with_capacity(cols);
        for c in 0..cols {
            row.push((r as i64 * 3 + c as i64 * 7 + seed) % 10);
        }
        m.push(row);
    }
    m
}

fn show(name: &str, m: &Vec<Vec<i64>>) {
    println!("{} ({} rows):", name, m.len());
    for r in 0..m.len() {
        print!(" ");
        for c in 0..m[r].len() {
            print!(" {}", m[r][c]);
        }
        println!();
    }
}

fn transpose(m: &Vec<Vec<i64>>) -> Vec<Vec<i64>> {
    let mut t: Vec<Vec<i64>> = Vec::new();
    if m.is_empty() {
        return t;
    }
    for c in 0..m[0].len() {
        let mut row = Vec::new();
        for r in 0..m.len() {
            row.push(m[r][c]);
        }
        t.push(row);
    }
    t
}

fn mul(a: &Vec<Vec<i64>>, b: &Vec<Vec<i64>>) -> Vec<Vec<i64>> {
    let mut out = Vec::new();
    for i in 0..a.len() {
        let mut row = Vec::new();
        for j in 0..b[0].len() {
            let mut s = 0;
            for k in 0..b.len() {
                s += a[i][k] * b[k][j];
            }
            row.push(s);
        }
        out.push(row);
    }
    out
}

/// Cells reachable from (0, 0) through zeros, breadth first.
fn reach(g: &Vec<Vec<u8>>) -> usize {
    let mut seen: Vec<Vec<bool>> = Vec::new();
    for r in 0..g.len() {
        let mut row = Vec::new();
        for _ in 0..g[r].len() {
            row.push(false);
        }
        seen.push(row);
    }
    let mut queue: Vec<(usize, usize)> = Vec::new();
    queue.push((0, 0));
    seen[0][0] = true;
    let mut head = 0;
    while head < queue.len() {
        let (r, c) = queue[head];
        head += 1;
        let steps = [(0i32, 1i32), (1, 0), (0, -1), (-1, 0)];
        for k in 0..4 {
            let nr = r as i32 + steps[k].0;
            let nc = c as i32 + steps[k].1;
            if nr < 0 || nc < 0 || nr as usize >= g.len() || nc as usize >= g[nr as usize].len() {
                continue;
            }
            let (nr, nc) = (nr as usize, nc as usize);
            if g[nr][nc] == 0 && !seen[nr][nc] {
                seen[nr][nc] = true;
                queue.push((nr, nc));
            }
        }
    }
    queue.len()
}

fn main() {
    let a = make(2, 3, 1);
    let b = make(3, 2, 4);
    show("a", &a);
    show("b", &b);
    show("a^T", &transpose(&a));
    show("a*b", &mul(&a, &b));
    let mut jag: Vec<Vec<i64>> = Vec::new();
    for i in 0..4 {
        jag.push(Vec::new());
        for j in 0..i {
            jag[i].push(j as i64 * 2);
        }
    }
    jag[3][1] = 99;
    jag[0].push(-1);
    show("jag", &jag);
    let last = jag.pop();
    println!("popped row of {}", last.unwrap().len());
    let rows: [&str; 4] = ["0010", "0110", "0000", "1110"];
    let mut g: Vec<Vec<u8>> = Vec::new();
    for r in 0..rows.len() {
        let mut row = Vec::new();
        let b = rows[r].as_bytes();
        for c in 0..b.len() {
            row.push(b[c] - b'0');
        }
        g.push(row);
    }
    println!("reachable {}", reach(&g));
    let e: Vec<Vec<i64>> = Vec::new();
    println!("{}", transpose(&e).len());
}
