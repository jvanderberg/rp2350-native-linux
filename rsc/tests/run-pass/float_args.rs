//@ milestone: M2
fn mix(a: f32, b: f64, c: i32, d: f32, e: f64, f: u64, g: f32) -> f64 {
    a as f64 + b * 2.0 + c as f64 * 3.0 + d as f64 * 4.0 + e * 5.0 + f as f64 * 6.0 + g as f64 * 7.0
}

fn pair(x: f64, y: f64) -> (f64, f64) {
    (x * y, x / y)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

struct V3 {
    x: f64,
    y: f64,
    z: f64,
}

fn cross(a: V3, b: V3) -> V3 {
    V3 { x: a.y * b.z - a.z * b.y, y: a.z * b.x - a.x * b.z, z: a.x * b.y - a.y * b.x }
}

fn dot(a: &V3, b: &V3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn main() {
    println!("{}", mix(1.0, 2.0, 3, 4.0, 5.0, 6, 7.0));
    println!("{}", mix(-0.5, 1e10, -7, 0.25, -1e-5, u64::MAX, 3.0));
    let (p, q) = pair(3.0, 4.0);
    println!("{} {}", p, q);
    for i in 0..5 {
        print!("{} ", lerp(10.0, 20.0, i as f32 / 4.0));
    }
    println!();
    let c = cross(V3 { x: 1.0, y: 0.0, z: 0.0 }, V3 { x: 0.0, y: 1.0, z: 0.0 });
    println!("{} {} {}", c.x, c.y, c.z);
    let d = cross(V3 { x: 1.5, y: -2.0, z: 3.0 }, V3 { x: 4.0, y: 5.0, z: -6.5 });
    println!("{} {} {} {}", d.x, d.y, d.z, dot(&d, &V3 { x: 1.5, y: -2.0, z: 3.0 }));
}
