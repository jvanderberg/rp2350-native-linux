//@ milestone: M2
struct Particle {
    x: i32,
    y: i32,
    vx: i16,
    vy: i16,
    alive: bool,
    id: u8,
}

fn step(ps: &mut [Particle]) -> u32 {
    let mut n = 0;
    for i in 0..ps.len() {
        if !ps[i].alive {
            continue;
        }
        ps[i].x += ps[i].vx as i32;
        ps[i].y += ps[i].vy as i32;
        if ps[i].x < 0 || ps[i].x > 100 {
            ps[i].vx = -ps[i].vx;
        }
        if ps[i].y < 0 {
            ps[i].alive = false;
        }
        ps[i].vy -= 1;
        n += 1;
    }
    n
}

fn center(ps: &[Particle]) -> (i32, i32) {
    let mut sx = 0;
    let mut sy = 0;
    let mut n = 0;
    for i in 0..ps.len() {
        if ps[i].alive {
            sx += ps[i].x;
            sy += ps[i].y;
            n += 1;
        }
    }
    if n == 0 { (0, 0) } else { (sx / n, sy / n) }
}

fn main() {
    let mut ps = [
        Particle { x: 0, y: 0, vx: 3, vy: 10, alive: true, id: 1 },
        Particle { x: 50, y: 20, vx: -7, vy: 5, alive: true, id: 2 },
        Particle { x: 99, y: 5, vx: 4, vy: 15, alive: true, id: 3 },
        Particle { x: 10, y: 90, vx: 0, vy: 0, alive: true, id: 4 },
        Particle { x: 30, y: 30, vx: 2, vy: 2, alive: false, id: 5 },
    ];
    for t in 0..30 {
        let n = step(&mut ps);
        if t % 5 == 0 {
            let (cx, cy) = center(&ps);
            println!("t={} alive={} center=({}, {})", t, n, cx, cy);
        }
    }
    for i in 0..ps.len() {
        let p = &ps[i];
        println!("{} {} {} {} {} {}", p.id, p.x, p.y, p.vx, p.vy, p.alive);
    }
}
