//@ rank: 3
//@ item: break 'a value out of a labeled block
//@ src: RBE 8.2
fn main() {
    let x = 7;
    let kind = 'b: {
        if x < 0 {
            break 'b "negative";
        }
        if x % 2 == 0 {
            break 'b "even";
        }
        "odd"
    };
    println!("{kind}");
}
