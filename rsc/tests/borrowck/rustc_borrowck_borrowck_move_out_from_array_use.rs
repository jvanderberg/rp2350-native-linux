//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/borrowck/borrowck-move-out-from-array-use.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn array() -> [(String, String); 3] {
    Default::default()
}

// Const Index + Const Index

fn move_out_from_begin_and_end() {
    let a = array();
    let [_, _, _x] = a;
    let [.., ref _y] = a;
}

fn move_out_from_begin_field_and_end() {
    let a = array();
    let [_, _, (_x, _)] = a;
    let [.., ref _y] = a;
}

fn move_out_from_begin_field_and_end_field() {
    let a = array();
    let [_, _, (_x, _)] = a;
    let [.., (ref _y, _)] = a;
}

// Const Index + Slice

fn move_out_by_const_index_and_subslice() {
    let a = array();
    let [_x, _, _] = a;
    let [ref _y @ .., _, _] = a;
}

fn move_out_by_const_index_end_and_subslice() {
    let a = array();
    let [.., _x] = a;
    let [_, _, ref _y @ ..] = a;
}

fn move_out_by_const_index_field_and_subslice() {
    let a = array();
    let [(_x, _), _, _] = a;
    let [ref _y @ .., _, _] = a;
}

fn move_out_by_const_index_end_field_and_subslice() {
    let a = array();
    let [.., (_x, _)] = a;
    let [_, _, ref _y @ ..] = a;
}

fn move_out_by_subslice_and_const_index_field() {
    let a = array();
    let [_y @ .., _, _] = a;
    let [(ref _x, _), _, _] = a;
}

fn move_out_by_subslice_and_const_index_end_field() {
    let a = array();
    let [_, _, _y @ ..] = a;
    let [.., (ref _x, _)] = a;
}

// Slice + Slice

fn move_out_by_subslice_and_subslice() {
    let a = array();
    let [x @ .., _] = a;
    let [_, ref _y @ ..] = a;
}

// Move + Assign

fn move_out_and_assign_end() {
    let mut a = array();
    let [_, _, _x] = a;
    a[2] = Default::default();
}

fn move_out_and_assign_end_field() {
    let mut a = array();
    let [_, _, (_x, _)] = a;
    a[2].1 = Default::default();
}

fn move_out_slice_and_assign_end() {
    let mut a = array();
    let [_, _, _x @ ..] = a;
    a[0] = Default::default();
}

fn move_out_slice_and_assign_end_field() {
    let mut a = array();
    let [_, _, _x @ ..] = a;
    a[0].1 = Default::default();
}

fn main() {}
