// rsc-reject (sema or std): a map, filter_map or flat_map anywhere after a filter_map, even
// with its parameter annotated; rsc: error[E0277]: the trait bound `Map<FilterMap<Range<u64>,
// {closure}>, {closure}>: Iterator<u64>` is not satisfied (line 7). filter, take, skip,
// take_while, enumerate and the consumers (count, fold, find, for_each, ..) after a
// filter_map work, and so does map(|&x| x) in the filter_map's place.
fn main() {
    println!("{}", (0u64..3).filter_map(|x| Some(x)).map(|y: u64| y).count());
}
