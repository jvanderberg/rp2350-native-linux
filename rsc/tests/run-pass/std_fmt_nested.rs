//@ milestone: M5
// {:?} and {:#?} of nested std-lite types: Vec of Option, of tuples with
// String, Option<Vec<String>>, Box<Vec<_>>, Result<Vec<u8>, String>.

fn main() {
    let mut vo: Vec<Option<i32>> = Vec::new();
    vo.push(Some(1));
    vo.push(None);
    vo.push(Some(-3));
    println!("{:?}", vo);
    let mut pairs: Vec<(i32, String)> = Vec::new();
    pairs.push((1, String::from("one")));
    pairs.push((2, String::from("two \"2\"")));
    println!("{:?}", pairs);
    let mut names: Vec<String> = Vec::new();
    names.push(String::from("a"));
    let on: Option<Vec<String>> = Some(names);
    let none: Option<Vec<String>> = None;
    println!("{:?} {:?}", on, none);
    let mut inner: Vec<i32> = Vec::new();
    inner.push(7);
    inner.push(8);
    let b: Box<Vec<i32>> = Box::new(inner);
    println!("{:?} {}", b, b.len());
    let mut bytes: Vec<u8> = Vec::new();
    bytes.push(104);
    bytes.push(105);
    let ok: Result<Vec<u8>, String> = Ok(bytes);
    let err: Result<Vec<u8>, String> = Err(String::from("bad"));
    println!("{:?} {:?}", ok, err);
    let mut boxes: Vec<Box<i32>> = Vec::new();
    boxes.push(Box::new(4));
    boxes.push(Box::new(5));
    println!("{:?}", boxes);
    let ob: Option<Box<i32>> = Some(Box::new(6));
    println!("{:?}", ob);
    let mut grid: Vec<Vec<char>> = Vec::new();
    for r in 0..2 {
        let mut row = Vec::new();
        for c in 0..3 {
            row.push(if (r + c) % 2 == 0 { '#' } else { '.' });
        }
        grid.push(row);
    }
    println!("{:?}", grid);
    println!("{:#?}", pairs);
    println!("{:#?}", vo);
    let empty: Vec<Vec<i32>> = Vec::new();
    println!("{:?} {:#?}", empty, empty);
}
