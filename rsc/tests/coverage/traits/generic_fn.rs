//@ rank: 1
//@ item: fn largest<T: PartialOrd + Copy>(list: &[T]) -> T
//@ src: Book 10.1
fn largest<T: PartialOrd + Copy>(list: &[T]) -> T {
    let mut largest = list[0];
    for &item in list {
        if item > largest {
            largest = item;
        }
    }
    largest
}
fn largest_ref<T: PartialOrd>(list: &[T]) -> &T {
    let mut l = &list[0];
    for item in list { if item > l { l = item; } }
    l
}
fn main() {
    println!("{} {} {}", largest(&[34, 50, 25, 100, 65]), largest(&['y', 'm', 'a', 'q']), largest(&[1.5, 0.2]));
    println!("{}", largest_ref(&["b".to_string(), "c".to_string(), "a".to_string()]));
}
