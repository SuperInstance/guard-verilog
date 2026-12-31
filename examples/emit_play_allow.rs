//! Emit the play allow module. The caller writes the Verilog and runs Icarus.

use frozen_guard::{check, Expr};
use guard_verilog::emit;

fn play_allow() -> Expr {
    Expr::and(
        Expr::and(Expr::bit(0), Expr::bit(1)),
        Expr::and(Expr::bit(2), Expr::negate(Expr::bit(3))),
    )
}

fn play_oracle(encoding: u32) -> bool {
    let request = encoding & 1 != 0;
    let fix_ok = encoding & 2 != 0;
    let depth_ok = encoding & 4 != 0;
    let fault = encoding & 8 != 0;
    request && fix_ok && depth_ok && !fault
}

fn main() {
    let expr = play_allow();
    let checked = check(&expr, 4, play_oracle).expect("check play allow");
    if !checked.passed {
        eprintln!("play allow check failed: {:?}", checked.counterexample);
        std::process::exit(1);
    }
    match emit("allow", &expr, 4, checked.passed) {
        Ok(verilog) => print!("{verilog}"),
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    }
}
