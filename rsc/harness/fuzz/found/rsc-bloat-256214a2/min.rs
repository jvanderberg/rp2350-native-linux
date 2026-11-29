//@ max-text: 28308
struct S2 {
    f0: bool,
    f1: (i64, i32, f32),
    f3: bool,
    f4: u32,
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
fn first<T: Copy>(xs: &[T], d: T) -> T {
    if xs.is_empty() { d } else { xs[0] }
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for i8 {
    fn make(n: u32) -> i8 {
        n as i8
    }
}
use std::cmp::Ordering;
fn largest<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a > b { a } else { b }
}
fn less<T: PartialOrd>(a: &T, b: &T) -> bool {
    a < b
}
const C0: [f64; 5] = [3.38e-176f64, 44.641f64, 0.0f64, 93.21f64, 9.0e107f64];
const C1: [i8; 26] = [45i8; 26];
const C2: u8 = 65u8;
fn div_u32(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { a / b }
}
fn sub_i32(a: i32, b: i32) -> i32 {
    if (b < 0 && a > i32::MAX + b) || (b > 0 && a < i32::MIN + b) { a } else { a - b }
}
impl S2 {
    fn f2(&mut self, a0: &mut [u64], a1: &mut Vec<f32>, mut a2: f64) -> [u32; 5] {
        let mut v1: f32 = ((if (C1 >= C1) { (self.f1.2 + pick(C0.partial_cmp(&(if (!(*self).f3) { [(((match C2 { 37u8 => a2, w2 => C0[(C2 as usize) % 5] }) * pick::<f64>((self.f3 ^ self.f3), C0[(C2 as usize) % 5], C0[2])) / (match C2 { 23..=44u8 if (((-(sub_i32(60i32, self.f1.1) >> 1)) < (-(-410_244_409 >> 1))) || ((self.f4 + self.f4) <= ((if (C2 >= C2) { self.f1.2 } else { (C2 as f32) }) as u32))) => (C0[(C2 as usize) % 5] * -62.129f64), 9 | 12 | 216u8 => C0[(C2 as usize) % 5], 5 => first(&C0[..], a2), _ => C0[(C2 as usize) % 5] })), C0[(C2 as usize) % 5], first(&C0[..], C0[(C2 as usize) % 5]), ((pick((33.508f32 <= (*self).f1.2), -32768i16, pick(self.f0, 30_813i16, 26014i16)) & (7472i16 % (((29i16 / ((19_796i16 & 16383) + 1)) & 16383) + 1))) as f64), (((match C2 { 127 => -26.512f64, 40 | 244 if (((((1073741824isize & 1_073_741_823) - (-6isize & 1_073_741_823isize)) & 1073741823) + (52isize & 1073741823)) >= pick::<isize>((less(&C0, &pick((*self).f3, C0, C0)) == C0.partial_cmp(&pick(self.f0, [first(&C0[..], C0[3]), ((((-960336.148078f64 + C0[4]) / (0b1001010000101011010001110110010usize as f64)) - pick::<f64>((false ^ self.f0), (C0[1] * C0[4]), -21.430f64)) - (match C2 { p4 @ 20..=223 if (C2.partial_cmp(&(if (self.f1.1 >= (*self).f1.1) { (C2 / p4) } else { (('b5: { if (C0.partial_cmp(&[(a2 * C0[(C2 as usize) % 5]), (match p4 { p6 @ 11..=35 if ('\u{7f}' < (if (C0 < pick::<[f64; 5]>((self.f1.1 == self.f1.1), [C0[(p4 as usize) % 5], (C0[(p4 as usize) % 5] / a2), a2, (f64::NAN / first(&C0[..], a2)), (-(a2 % C0[(p6 as usize) % 5]))], pick::<[f64; 5]>((*self).f3, C0, C0))) { 'a' } else { pick::<char>(((0i16 % 128i16) != 0), (163u8 as char), '\u{ff}') })) => (-288666.0f64 * pick::<f64>(self.f3, a2, a2)), _ => C0[0] }), (((a2 - a2) * C0[(C2 as usize) % 5]) * (if ((*self).f1.1 <= (self.f1.1 % (*self).f1.1)) { (p4 as f64) } else { a2 })), pick((((-(self.f1.1 >> 1)) >= self.f1.1) ^ (C1 == C1)), pick(((p4 < 25u8) & (0xfffeu16 > 65)), 1.59e126f64, a2), a2), (-5771.55f32 as f64)]) != Some(Ordering::Equal)) { break 'b5 C2; } p4 }) & p4) })) != Some(Ordering::Greater)) => (C0[2] - -37.883f64), 1u8..=u8::MAX if (a0[(C2 as usize) % a0.len()] == a0[(C2 as usize) % a0.len()]) => first(&C0[..], C0[(C2 as usize) % 5]), 62..=174 if matches!(C2, 61..100) => a2, 254u8 => 4.3e131f64, p8 @ 19..=129 => a2, w9 => largest(C0[1], C0[(w9 as usize) % 5]) })), a2, largest(C0[(C2 as usize) % 5], pick::<f64>((C0[(C2 as usize) % 5] >= C0[(C2 as usize) % 5]), (C0[0] / (63u16 as f64)), ((-C0[(C2 as usize) % 5]) - C0[(C2 as usize) % 5]))), ((51.994f64 + ('b10: { if false { break 'b10 a2; } a2 })) + ((84.968f64 * pick(self.f3, a2, a2)) / C0[(C2 as usize) % 5]))], C0)).is_none()), 2isize, ((-1069540023isize >> 1) / -1isize))) => a2, 100 => C0[(C2 as usize) % 5], 70 if (C0 == (if (self.f1.0 > (if (-8_152_708_476_644_759_776i64 == 90) { (*self).f1.0 } else { (!-9_223_372_036_854_775_807i64) })) { C0 } else { C0 })) => 866236.82f64, 16..36 => C0[3], _ => a2 }) * a2) * a2)] } else { C0 })).is_none(), (largest(pick(false, (*self).f1.2, 4294967296.0f32), self.f1.2) % 3.79e8f32), ((-(self.f1.2 + (*self).f1.2)) * (*self).f1.2))) } else { ((0usize & ('b12: { if ((65i16 <= -2) && (!true)) { break 'b12 pick::<usize>(PartialEq::eq(&C1, &[<i8 as Make>::make((*self).f4); 26]), (4177927534usize >> (a0[(C2 as usize) % a0.len()] & 31)), 0x1busize); } 82usize })) as f32) }) % largest((*self).f1.2, pick::<f32>((C0 > [(-a2); 5]), self.f1.2, -38.245f32)));
        let mut v13: i32 = self.f1.1;
        let v15: u64 = (matches!(v13, 72)).into();
        [pick((v15 > v15), 1, div_u32(self.f4, self.f4)), 0xb07d2375u32, pick::<u32>((v15.partial_cmp(&a0[(v13 as usize) % a0.len()]) != Some(Ordering::Less)), (*self).f4, self.f4), 4294967294u32, self.f4]
    }
}
fn main() {
}
