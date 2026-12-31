# guard-verilog guide

## Why gate emission is a separate crate

`frozen-guard` checks a Boolean predicate on every encoding. Its agent contract lists emitting C or Verilog as out of scope. `const-export` emits a table, not gates. `prolog-hdl` derives gates from a hand-written Prolog program. Play currently writes that allow program by hand and then asks Icarus to compare 16 encodings. The check, the table export, and the gate emission are three jobs. `guard-verilog` is the gate emission.

## What `emit` requires

`emit(module, expr, bits, checked)` returns Verilog text or an error.

- `checked` must be true. The error is `refusing emit: expression is not checked`.
- `bits` must be in `1..=16`. The error is `bits must be in 1..=16`.
- `module` must be a simple identifier and must not be a Verilog reserved name. Reserved names include `design` and `logic`, which Icarus Verilog 12.0 rejects as identifiers.
- Every bit named by `expr` must be below `bits`.

The crate does not call `frozen_guard::check`. A caller that passes `checked = true` after a failed check can still emit. The battle tests pass `checked.passed` after a real check.

## Lowering

Each `Expr::Bit(i)` becomes the port `bit{i}`. Each `Not`, `And`, and `Or` becomes an internal wire and an `assign` with `~`, `&`, or `|`. The root net is assigned to `out`.

Unused bits in `0..bits` are still declared as inputs. The play allow expression uses bits 0 through 3, so the module has `bit0` request, `bit1` fix_ok, `bit2` depth_ok, and `bit3` fault.

The emitted subset is scalar Verilog-2005: `module`, `input wire`, `output wire`, `wire`, `assign`, and `endmodule`. There is no clock, no reset, and no vector.

## Play allow expression

Play `allow_expr` in `edge-crates/play/src/main.rs` is:

```text
(bit0 AND bit1) AND (bit2 AND NOT bit3)
```

The oracle is `request && fix_ok && depth_ok && !fault`. Encoding 7 (`0b0111`) is the only encoding of 0..15 where that oracle is true.

## Icarus falsification

Compile the emitted file with `iverilog -g2005`. A testbench that drives all 16 encodings and prints `encoding out` can be compared line by line with `frozen_guard::eval`. The first disagreement is the encoding to record. A match on those 16 lines is a simulator comparison, not a board measurement.

## What a pass leaves unproved

A matching simulation shows that Icarus evaluated the emitted gates the same way the frozen expression evaluated those encodings. It does not show that the predicate is the right policy, that sampled bits are real system state, or that a board was wired to `bit0`..`bit3` and `out`.
