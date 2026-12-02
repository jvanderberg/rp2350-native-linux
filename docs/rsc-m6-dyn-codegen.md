# rsc M6: dyn Trait in codegen (what C has, and what it needs from 3.4)

Worker C (codegen, `.rmeta`, the runtime), for the coordinator to fold into
contract 3.4 (docs/rsc-m6-plan.md). Plan section 3.4 fixes the runtime
shape: vtables `{drop, size, align, methods…}` in `.rodata`, a virtual call
as `ldr` + `blx`, `&dyn` in two registers, and `Box<dyn>` dropped through
the vtable's drop and size. This note says what codegen has built for that,
and the smallest IR that would drive it.

## 1. Built (rsc6/codegen), behind internal functions

The IR can't say `dyn` yet, so each piece is reached from hand-built IR
through test hooks (`lower::TestDyn`, `cfg(test)` only). The test is
`lower_tests::dyn_program`: a two-method trait over a struct with drop
glue, one without, and a ZST, with fat pointers in an array and three
`Box<dyn>` drops. lower-link-test.sh links it with tcc and runs it under
qemu (`PASS dyn`).

| Piece | Where | What it emits |
|---|---|---|
| vtable | `Cx::vtable(ty, methods)` | `.rodata` words: `ty`'s drop glue (0 if none), size, align, then each method's address (0 for a `None` slot). ABS32 relocations, so a function's address keeps its Thumb bit. |
| virtual call | `Sel::call_virtual(recv, k, ..)` | the receiver's two words; the arguments as for any call, the data pointer first; then `ldr rX, [vt, #12 + 4k]`, `blx rX`. |
| `&dyn` | (no new code) | two words, data then vtable, which is the `Class::Pair` of `&[T]`: in registers, in memory and through calls (r0:r1, two stack words, returned in r0:r1). |
| `Box<dyn>` drop | `Sel::drop_box_dyn(data, vt)` | `bl rs_box_dyn_drop` (rsrt `dyn.c`): the vtable's drop on the data if non-null, then `rs_dealloc(data, size, align)`, which does nothing for size 0. A single call per site, in its own archive member. |

`call()` is now `call()` plus `emit_call()`. emit_call takes an optional
precomputed first word and a target, either an IR callee or a vtable slot.
Existing calls are emitted as before: no lower_tests program's text
changed size. All of the above is LIR-only so far. The v0 arms come
with the wiring (section 3). They are host-only, so they cost no board
text.

## 2. What codegen needs from the IR (proposal for 3.4)

1. **The type.** `TyKind::Dyn(..)`, unsized: its layout is
   `Class::Unsized`, like `str` and `[T]`. Codegen needs nothing from
   what it names: the trait and its arguments are sema's and mono's
   business.
   - `&dyn`, `&mut dyn`, `*const dyn` and `*mut dyn` get the `Pair` layout
     (one more pattern in the `Ref`/`RawPtr` arm of `layout.rs`).
   - `Box<dyn>` is then std's `Box { ptr: *mut dyn }`: 8 bytes, a flat
     struct of one Pair, so it already lives in registers.
2. **Vtables as data items.** Proposal: mono makes one
   `DataDef::Vtable { ty, methods: Vec<Option<FnId>> }` per (concrete
   type, trait).
   - `methods` are the concrete instances, in 3.4's method order.
     Supertraits' methods come first, as rustc orders them; codegen
     doesn't care which order 3.4 picks.
   - `None` marks a method a vtable can't call: `where Self: Sized`, or a
     by-value `self`.
   - Codegen emits each item with `Cx::vtable`, one arm in `declare_new`.
   - The drop slot comes from `drop_glue_of(ty)`. Sema already registers
     glue for every concrete type that needs a drop, so nothing new is
     needed there.
3. **Unsizing as an aggregate.** `&T`, `&mut T` or `*T` to `dyn`:
   `Rvalue::Aggregate(AggKind::FatPtr(target), [data, Const(DataAddr(vt))])`.
   - This is today's FatPtr aggregate, so the cast needs no new code.
   - `Box<T>` to `Box<dyn>` is the same pair as the Box's field:
     `Box { ptr: FatPtr(*mut dyn Tr)[p, vt] }`.
   - Please don't reuse `CastKind::Unsize`. It means array to slice (it
     adds the length), and codegen would then have to find the vtable
     itself, which needs a lookup table that the aggregate makes
     unnecessary.
4. **The call: `Callee::Virtual(k)`**, where `k` is the slot's index among
   the methods.
   - `args[0]` is the receiver: `&dyn` or `&mut dyn`, after autoref, the
     way method receivers are made today.
   - `args[1..]` are the rest. The return type is the destination's.
   - Codegen takes the ABI from the operands and the destination, so the
     callee needs no signature. Object-safe methods have no type
     parameters.
   - Mono rewrites `Callee::Trait` on a `dyn` self type to `Virtual`
     (S's side).
   - A `self: Box<Self>` receiver is supported (G139, 2026-11-30):
     `args[0]` is then the `Box<dyn Tr>`, whose one leaf is the same
     (data, vtable) pair as a `&dyn`'s, so no codegen change. A boxed
     FnOnce stays "unsupported" (closures note, section 7).
5. **Box<dyn> drop is codegen's.**
   - Sema makes no drop glue for `Box<dyn Tr>`, and mono doesn't
     instantiate Box's `Drop` impl at `T = dyn`, because `size_of::<dyn>()`
     has no value.
   - `needs_drop(Box<dyn Tr>)` must answer true, so elaboration keeps the
     `Drop` terminators.
   - Codegen lowers a `Drop` of a `Box<dyn ..>` place as
     `rs_box_dyn_drop(data, vt)`: one arm before the `drop_glue_of`
     lookup, in both lowerings.
   - That covers a `Box<dyn>` field in an ADT's glue, and elements dropped
     through `drop_in_place`, since both are `Drop` terminators on such a
     place.
   - If std needs `drop_in_place` of a bare `dyn` (no free), that's a
     second rsrt helper. Say so in 3.4.
6. **`Box<dyn Fn*>` and `&dyn FnMut`** (closures note, section 7) fall out
   of 2 to 4:
   - a closure type's vtable holds its body in the Fn or FnMut slot. The
     body takes `&Env`, and an Fn under FnMut is the same pointer.
   - The FnOnce slot is None (by-value `self`).
   - Calls stay untupled: `f(a, b)` is `Virtual(k)` with `[fat, a, b]`.
7. **`.rmeta`.**
   - Codegen's side, if dyn reaches std's tables or blobs: a data tag for
     `DataDef::Vtable`, a body-blob tag for `Callee::Virtual`, and a type
     tag for `TyKind::Dyn`, with one FORMAT bump.
   - Question for S: if `Dyn` names a trait id, the trait tables live in
     sema's opaque section. Then `Remap` needs a trait map that sema's
     import fills, or the type entry carries the trait as something sema
     can resolve.

Not needed for M6 unless std or the corpus asks for it: `size_of_val` and
`align_of_val` (vtable words 1 and 2), comparing `&dyn` values, and trait
upcasting.

## 3. Cost

- Built so far: +100 B of board text (554068 to 554168), all of it the
  `call()`/`emit_call()` split, whose first-word and slot paths stay in
  the binary. `Cx::vtable`, `call_virtual` and `drop_box_dyn` are
  unreachable until the IR drives them, and rsrt is linked into
  programs, not into rsc.
- Wiring, estimated:
  - the layout arm: about 50 B;
  - `Callee::Virtual` in the call path: about 150 B;
  - `DataDef::Vtable` in `declare_new`: about 50 B, plus `Cx::vtable`
    itself, about 200 B;
  - the `Box<dyn>` Drop arm: about 80 B;
  - the `.rmeta` arms: about 200 B.
- Total: about 0.7 to 1 KB, against the plan's 3 KB.
- Per program:
  - a virtual call is the ordinary call plus one 16-bit `ldr`;
  - an unsize is two words;
  - a vtable is 12 B plus 4 B per method;
  - each `Box<dyn>` drop site is one `bl`, and the helper is about 20 B,
    linked once.
