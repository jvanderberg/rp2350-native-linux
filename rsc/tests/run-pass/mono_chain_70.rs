//@ milestone: M6
// G183: a 70-deep chain of distinct generic fns (mono's MAX_DEPTH was
// 64, a false "recursion limit"; it is rustc's 128 now), and a
// 34-adapter iterator chain, which stopped at the same limit
fn f0<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f1::<T>(x + d, d) }
fn f1<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f2::<T>(x + d, d) }
fn f2<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f3::<T>(x + d, d) }
fn f3<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f4::<T>(x + d, d) }
fn f4<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f5::<T>(x + d, d) }
fn f5<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f6::<T>(x + d, d) }
fn f6<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f7::<T>(x + d, d) }
fn f7<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f8::<T>(x + d, d) }
fn f8<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f9::<T>(x + d, d) }
fn f9<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f10::<T>(x + d, d) }
fn f10<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f11::<T>(x + d, d) }
fn f11<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f12::<T>(x + d, d) }
fn f12<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f13::<T>(x + d, d) }
fn f13<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f14::<T>(x + d, d) }
fn f14<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f15::<T>(x + d, d) }
fn f15<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f16::<T>(x + d, d) }
fn f16<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f17::<T>(x + d, d) }
fn f17<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f18::<T>(x + d, d) }
fn f18<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f19::<T>(x + d, d) }
fn f19<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f20::<T>(x + d, d) }
fn f20<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f21::<T>(x + d, d) }
fn f21<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f22::<T>(x + d, d) }
fn f22<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f23::<T>(x + d, d) }
fn f23<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f24::<T>(x + d, d) }
fn f24<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f25::<T>(x + d, d) }
fn f25<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f26::<T>(x + d, d) }
fn f26<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f27::<T>(x + d, d) }
fn f27<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f28::<T>(x + d, d) }
fn f28<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f29::<T>(x + d, d) }
fn f29<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f30::<T>(x + d, d) }
fn f30<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f31::<T>(x + d, d) }
fn f31<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f32::<T>(x + d, d) }
fn f32<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f33::<T>(x + d, d) }
fn f33<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f34::<T>(x + d, d) }
fn f34<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f35::<T>(x + d, d) }
fn f35<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f36::<T>(x + d, d) }
fn f36<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f37::<T>(x + d, d) }
fn f37<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f38::<T>(x + d, d) }
fn f38<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f39::<T>(x + d, d) }
fn f39<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f40::<T>(x + d, d) }
fn f40<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f41::<T>(x + d, d) }
fn f41<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f42::<T>(x + d, d) }
fn f42<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f43::<T>(x + d, d) }
fn f43<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f44::<T>(x + d, d) }
fn f44<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f45::<T>(x + d, d) }
fn f45<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f46::<T>(x + d, d) }
fn f46<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f47::<T>(x + d, d) }
fn f47<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f48::<T>(x + d, d) }
fn f48<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f49::<T>(x + d, d) }
fn f49<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f50::<T>(x + d, d) }
fn f50<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f51::<T>(x + d, d) }
fn f51<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f52::<T>(x + d, d) }
fn f52<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f53::<T>(x + d, d) }
fn f53<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f54::<T>(x + d, d) }
fn f54<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f55::<T>(x + d, d) }
fn f55<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f56::<T>(x + d, d) }
fn f56<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f57::<T>(x + d, d) }
fn f57<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f58::<T>(x + d, d) }
fn f58<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f59::<T>(x + d, d) }
fn f59<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f60::<T>(x + d, d) }
fn f60<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f61::<T>(x + d, d) }
fn f61<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f62::<T>(x + d, d) }
fn f62<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f63::<T>(x + d, d) }
fn f63<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f64::<T>(x + d, d) }
fn f64<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f65::<T>(x + d, d) }
fn f65<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f66::<T>(x + d, d) }
fn f66<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f67::<T>(x + d, d) }
fn f67<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f68::<T>(x + d, d) }
fn f68<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f69::<T>(x + d, d) }
fn f69<T: Copy + core::ops::Add<Output = T>>(x: T, d: T) -> T { f70::<T>(x + d, d) }
fn f70<T: Copy>(x: T, _d: T) -> T { x }
fn main() {
    println!("{} {}", f0::<u32>(1, 2), f0::<i64>(-500, 3));
    let n: u64 = (0..10u64).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).sum();
    println!("{}", n);
}
