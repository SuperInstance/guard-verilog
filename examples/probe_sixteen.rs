//! Emit the play allow module, simulate 16 encodings in Icarus, compare to frozen-guard.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use frozen_guard::{check, eval, Expr};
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
    let out_dir = PathBuf::from(env::args().nth(1).unwrap_or_else(|| {
        std::env::temp_dir()
            .join("guard-verilog-probe")
            .display()
            .to_string()
    }));
    fs::create_dir_all(&out_dir).expect("probe dir");

    println!(
        "refusal unchecked: {:?}",
        emit("allow", &play_allow(), 4, false)
    );
    println!(
        "refusal bits 0: {:?}",
        emit("allow", &Expr::bit(0), 0, true)
    );
    println!(
        "refusal bits 17: {:?}",
        emit("allow", &Expr::bit(0), 17, true)
    );
    println!(
        "refusal design: {:?}",
        emit("design", &Expr::bit(0), 1, true)
    );
    println!("refusal logic: {:?}", emit("logic", &Expr::bit(0), 1, true));

    let expr = play_allow();
    let checked = check(&expr, 4, play_oracle).expect("check");
    println!(
        "frozen-guard check: passed={} vectors={}",
        checked.passed, checked.vectors
    );
    let verilog = emit("allow", &expr, 4, checked.passed).expect("emit");
    let src = out_dir.join("allow.v");
    fs::write(&src, &verilog).expect("write allow.v");
    println!("wrote {}", src.display());
    print!("{verilog}");

    let tb = out_dir.join("allow_tb.v");
    let mut bench = String::from(
        "`timescale 1ns/1ps\nmodule allow_tb;\n  reg bit0, bit1, bit2, bit3;\n  wire out;\n  allow dut(.bit0(bit0), .bit1(bit1), .bit2(bit2), .bit3(bit3), .out(out));\n  initial begin\n",
    );
    for encoding in 0..16u32 {
        let b0 = encoding & 1;
        let b1 = (encoding >> 1) & 1;
        let b2 = (encoding >> 2) & 1;
        let b3 = (encoding >> 3) & 1;
        bench.push_str(&format!(
            "    bit0={b0}; bit1={b1}; bit2={b2}; bit3={b3}; #1;\n    $display(\"%0d %0d\", {encoding}, out);\n"
        ));
    }
    bench.push_str("    $finish;\n  end\nendmodule\n");
    fs::write(&tb, bench).expect("write tb");

    let compile_only = Command::new("/usr/bin/iverilog")
        .args([
            "-g2005",
            "-o",
            out_dir.join("allow_g2005.vvp").to_str().unwrap(),
            src.to_str().unwrap(),
        ])
        .output()
        .expect("iverilog -g2005 module");
    println!(
        "iverilog -g2005 module: success={} stderr={}",
        compile_only.status.success(),
        String::from_utf8_lossy(&compile_only.stderr).trim()
    );
    if !compile_only.status.success() {
        std::process::exit(1);
    }

    let sim = out_dir.join("allow_sim.vvp");
    let compile = Command::new("/usr/bin/iverilog")
        .args([
            "-g2005",
            "-o",
            sim.to_str().unwrap(),
            tb.to_str().unwrap(),
            src.to_str().unwrap(),
        ])
        .output()
        .expect("iverilog tb");
    if !compile.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&compile.stderr));
        std::process::exit(1);
    }
    let run = Command::new("/usr/bin/vvp")
        .arg(&sim)
        .output()
        .expect("vvp");
    let text = String::from_utf8_lossy(&run.stdout).into_owned();
    fs::write(out_dir.join("sim.out"), &text).expect("write sim.out");
    print!("{text}");

    let mut matches = 0u32;
    let mut first_disagreement: Option<String> = None;
    let mut seen = 0u32;
    let mut table = String::from("encoding icarus frozen_guard play_oracle match\n");
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(enc) = parts.next().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let Some(bit) = parts.next().and_then(|s| s.parse::<u8>().ok()) else {
            continue;
        };
        seen += 1;
        let got = bit == 1;
        let oracle = eval(&expr, enc);
        let play = play_oracle(enc);
        let ok = got == oracle && oracle == play;
        if ok {
            matches += 1;
        } else if first_disagreement.is_none() {
            first_disagreement = Some(format!(
                "encoding {enc}: icarus={got} frozen_guard={oracle} play_oracle={play}"
            ));
        }
        table.push_str(&format!(
            "{enc} {} {} {} {}\n",
            bit,
            u8::from(oracle),
            u8::from(play),
            if ok { "yes" } else { "NO" }
        ));
    }
    fs::write(out_dir.join("compare.txt"), &table).expect("write compare");
    print!("{table}");
    println!("seen={seen} matches={matches}");
    match first_disagreement {
        Some(msg) => {
            println!("first disagreement: {msg}");
            std::process::exit(1);
        }
        None => println!("first disagreement: none"),
    }
    if seen != 16 {
        eprintln!("expected 16 lines, saw {seen}");
        std::process::exit(1);
    }
}
