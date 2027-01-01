# guard-verilog

[Source](https://github.com/SuperInstance/guard-verilog) · [API docs](https://docs.rs/guard-verilog) · [crates.io](https://crates.io/crates/guard-verilog)

`guard-verilog` lowers a checked `frozen-guard` Boolean expression to one scalar Verilog-2005 module. The module output matches that expression on every encoding of the stated width.

This crate emits gates. It does not check the predicate, pack a table, derive a Prolog proof, or simulate the module. A matching Icarus run does not show that the predicate is the right policy, that sampled bits are real system state, or that a board was wired to those ports.

## Install

```sh
cargo add guard-verilog
```

Library name: `guard_verilog`.

Depend on the published crate.

## Level 1 — emit one module

```rust
use frozen_guard::{check, Expr};
use guard_verilog::emit;

// bit0 request, bit1 fix_ok, bit2 depth_ok, bit3 fault
let allow = Expr::and(
    Expr::and(Expr::bit(0), Expr::bit(1)),
    Expr::and(Expr::bit(2), Expr::negate(Expr::bit(3))),
);
let checked = check(&allow, 4, |encoding| {
    encoding & 1 != 0 && encoding & 2 != 0 && encoding & 4 != 0 && encoding & 8 == 0
}).unwrap();
let verilog = emit("allow", &allow, 4, checked.passed).unwrap();
```

`emit` refuses unless `checked` is true. The flag is a caller statement. This crate does not run `frozen_guard::check`.

## Level 2 — ports and gates

The emitted module has:

- `input wire bit0` through `input wire bit{bits-1}`
- `output wire out`
- internal `wire` nets and `assign` gates for `~`, `&`, and `|`

Bit 0 is the least significant bit of the encoding, matching `frozen_guard::eval`. Width must be in `1..=16`. A bit index at or above `bits` is refused.

The module name must be a simple identifier: an ASCII letter or `_`, then ASCII letters, digits, or `_`. Verilog-2005 reserved identifiers are refused, including `design` and `logic`.

Emitted text uses only scalar `input wire`, `output wire`, internal `wire`, and `assign`. There is no `reg`, no `always`, and no vector port.

## Level 3 — falsify in Icarus

Write the emitted text to a `.v` file and compile with `iverilog -g2005`. Drive every encoding and compare `out` with `frozen_guard::eval`. The battle tests do that comparison for the play allow expression on all 16 encodings. Encoding 7 is the only allow encoding for that table: request, fix, depth, and no fault.

## Level 4 — what a successful emit does not prove

A successful emit shows that the caller marked the expression checked, the width and module name were legal, and the text is one scalar combinational module. An Icarus match on the same vectors shows that this simulator evaluated those gates the same way `frozen_guard::eval` did. It does not show that the predicate is the right policy, that the sampled bits are the real system state, that the hand-written play allow program was unnecessary, or that a board was wired to those port names.

## For agents

1. Run `frozen_guard::check` first. Pass `checked.passed` into `emit`. Do not emit after a failed check.
2. Treat `checked` as a caller statement. This crate does not re-run the check.
3. Drive `bit0` as encoding bit 0. Compare `out` with `frozen_guard::eval`.
4. Read [docs/guide.md](docs/guide.md) for the lowering and [docs/agents.md](docs/agents.md) for the call contract.

## Related crates

- [`frozen-guard`](https://crates.io/crates/frozen-guard): builds and checks the rule this crate lowers
- [`comb-check`](https://crates.io/crates/comb-check): refuses a loop in a netlist
- [`vcd-facts`](https://crates.io/crates/vcd-facts): reads what a simulator recorded
- [`const-export`](https://crates.io/crates/const-export): emits a Rust or C table instead

## License

MIT OR Apache-2.0.
