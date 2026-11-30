//@ rank: 3
//@ item: {:>width$}, {:>1$}, {:.*}, {:.prec$}
//@ src: RBE 1.2
fn main() {
    let width = 8;
    let prec = 2;
    println!("[{:>width$}]", "hi");
    println!("[{:>1$}]", "hi", 5);
    println!("[{:.*}]", 3, 1.23456);
    println!("[{:.prec$}] [{:width$.prec$}]", 2.71828, 2.71828);
    println!("[{:^w$}]", 'x', w = 5);
}
