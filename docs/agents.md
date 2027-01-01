# guard-verilog agent contract

## Call

- `emit(module, &expr, bits, checked) -> Result<String, String>`

`expr` is a `frozen_guard::Expr`. Build it with `Expr::bit`, `Expr::negate`, `Expr::and`, and `Expr::or`.

## Success

`Ok(verilog)` is one Verilog-2005 module. Ports are `input wire bit0` .. `input wire bit{bits-1}` and `output wire out`. Combinational work is `assign` of `~`, `&`, and `|` onto scalar wires. Bit 0 is the least significant bit.

## Failure

| Result | Meaning |
|---|---|
| `refusing emit: expression is not checked` | `checked` is false |
| `bits must be in 1..=16` | width is 0 or greater than 16 |
| `module name must be a simple identifier` | empty name, or a name that is not ASCII letter/`_` then letters, digits, `_` |
| `module name ... is a Verilog reserved identifier` | reserved Verilog-2005 name, including `design` and `logic` |
| `bit N is outside width B` | the expression names a bit at or above `bits` |

On any error, emit no Verilog.

## Invariants

- `emit` does not run `frozen_guard::check`. The `checked` flag stays a caller statement.
- A failed check must not be passed as `checked = true`.
- Only scalar `input wire` / `output wire` / `assign` gates are emitted.
- `design` and `logic` are refused as module names.
- The crate does not compile Icarus, does not open a board, and does not claim the predicate is the right policy.

## Out of scope

Running the oracle, packing a table, emitting C, deriving a Prolog proof, simulating Verilog, sampling pins, and any claim that a matching Icarus run is a board measurement.

## Does not prove

A successful emit does not prove that the predicate is the right policy, that the sampled bits are the real system state, or that a board was wired to those port names.
