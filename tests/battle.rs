use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use frozen_guard::{check, eval, Expr};
use guard_verilog::emit;

fn play_allow() -> Expr {
    // Recovered from edge-crates/play/src/main.rs allow_expr:
    // bit0 request, bit1 fix_ok, bit2 depth_ok, bit3 fault.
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

fn work_dir(label: &str) -> PathBuf {
    let root = env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target"));
    let dir = root.join("battle").join(label);
    fs::create_dir_all(&dir).expect("battle work dir");
    dir
}

fn compile_g2005(verilog_path: &PathBuf, sim_path: &Path, extra: Option<&PathBuf>) {
    let mut cmd = Command::new("/usr/bin/iverilog");
    cmd.args(["-g2005", "-o", sim_path.to_str().unwrap()]);
    if let Some(tb) = extra {
        cmd.arg(tb);
    }
    cmd.arg(verilog_path);
    let output = cmd.output().expect("run iverilog");
    assert!(
        output.status.success(),
        "iverilog -g2005 failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn unchecked_emit_is_refused() {
    let err = emit("allow", &play_allow(), 4, false).unwrap_err();
    assert_eq!(err, "refusing emit: expression is not checked");
}

#[test]
fn bits_zero_and_seventeen_are_refused() {
    let expr = Expr::bit(0);
    assert_eq!(
        emit("allow", &expr, 0, true).unwrap_err(),
        "bits must be in 1..=16"
    );
    assert_eq!(
        emit("allow", &expr, 17, true).unwrap_err(),
        "bits must be in 1..=16"
    );
}

#[test]
fn reserved_module_name_is_refused() {
    let expr = Expr::bit(0);
    assert_eq!(
        emit("design", &expr, 1, true).unwrap_err(),
        "module name design is a Verilog reserved identifier"
    );
    assert_eq!(
        emit("logic", &expr, 1, true).unwrap_err(),
        "module name logic is a Verilog reserved identifier"
    );
}

#[test]
fn checked_expression_compiles_with_iverilog_g2005() {
    let expr = Expr::or(Expr::bit(0), Expr::negate(Expr::bit(1)));
    let checked = check(&expr, 2, |encoding| encoding & 1 != 0 || encoding & 2 == 0).unwrap();
    assert!(checked.passed);
    let verilog = emit("or_pair", &expr, 2, checked.passed).expect("emit");
    let dir = work_dir("or_pair");
    let src = dir.join("or_pair.v");
    let sim = dir.join("or_pair.vvp");
    fs::write(&src, &verilog).unwrap();
    compile_g2005(&src, &sim, None);
}

#[test]
fn play_allow_sixteen_encodings_match_frozen_guard() {
    let expr = play_allow();
    let checked = check(&expr, 4, play_oracle).unwrap();
    assert!(checked.passed);
    assert_eq!(checked.vectors, 16);
    let verilog = emit("allow", &expr, 4, checked.passed).expect("emit play allow");

    let dir = work_dir("play_allow");
    let src = dir.join("allow.v");
    let tb = dir.join("allow_tb.v");
    let sim = dir.join("allow.vvp");
    fs::write(&src, &verilog).unwrap();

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
    fs::write(&tb, bench).unwrap();

    compile_g2005(&src, &sim, Some(&tb));
    let run = Command::new("/usr/bin/vvp")
        .arg(&sim)
        .output()
        .expect("run vvp");
    assert!(
        run.status.success(),
        "vvp failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let text = String::from_utf8_lossy(&run.stdout);
    fs::write(dir.join("sim.out"), text.as_bytes()).unwrap();

    let mut seen = 0u32;
    let mut allow_encodings = Vec::new();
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
        let expect = eval(&expr, enc);
        assert_eq!(got, expect, "encoding {enc}: Icarus {got} oracle {expect}");
        assert_eq!(
            got,
            play_oracle(enc),
            "encoding {enc} disagrees with play oracle"
        );
        if got {
            allow_encodings.push(enc);
        }
    }
    assert_eq!(seen, 16, "expected 16 simulation lines, saw {seen}: {text}");
    assert_eq!(
        allow_encodings,
        vec![7],
        "encoding 7 is the only play allow encoding"
    );
}

#[test]
fn or_and_not_match_on_all_four_encodings() {
    let expr = Expr::or(Expr::negate(Expr::bit(0)), Expr::bit(1));
    let checked = check(&expr, 2, |encoding| encoding & 1 == 0 || encoding & 2 != 0).unwrap();
    assert!(checked.passed);
    let verilog = emit("or_not", &expr, 2, true).unwrap();
    let dir = work_dir("or_not");
    let src = dir.join("or_not.v");
    let tb = dir.join("or_not_tb.v");
    let sim = dir.join("or_not.vvp");
    fs::write(&src, verilog).unwrap();
    fs::write(
        &tb,
        "module or_not_tb;\n  reg bit0, bit1;\n  wire out;\n  or_not dut(.bit0(bit0), .bit1(bit1), .out(out));\n  initial begin\n    bit0=0; bit1=0; #1; $display(\"%0d %0d\", 0, out);\n    bit0=1; bit1=0; #1; $display(\"%0d %0d\", 1, out);\n    bit0=0; bit1=1; #1; $display(\"%0d %0d\", 2, out);\n    bit0=1; bit1=1; #1; $display(\"%0d %0d\", 3, out);\n    $finish;\n  end\nendmodule\n",
    )
    .unwrap();
    compile_g2005(&src, &sim, Some(&tb));
    let run = Command::new("/usr/bin/vvp").arg(&sim).output().unwrap();
    assert!(run.status.success());
    let text = String::from_utf8_lossy(&run.stdout);
    let mut seen = 0;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(enc) = parts.next().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let Some(bit) = parts.next().and_then(|s| s.parse::<u8>().ok()) else {
            continue;
        };
        seen += 1;
        assert_eq!(bit == 1, eval(&expr, enc), "encoding {enc}");
    }
    assert_eq!(seen, 4);
}
