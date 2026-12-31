//! Lower a checked `frozen-guard` Boolean expression to scalar Verilog-2005.
//!
//! `emit` refuses unless the caller marks the expression as checked. That
//! flag is a caller statement. This crate does not run `frozen_guard::check`.
//! The emitted module uses one scalar `input wire` per bit, one
//! `output wire out`, and `assign` gates. Bit 0 is the least significant
//! bit of the encoding, matching `frozen_guard::eval`.
//!
//! ```
//! use frozen_guard::Expr;
//! use guard_verilog::emit;
//!
//! let expr = Expr::and(Expr::bit(0), Expr::negate(Expr::bit(1)));
//! let verilog = emit("allow_pair", &expr, 2, true).unwrap();
//! assert!(verilog.contains("module allow_pair"));
//! assert!(verilog.contains("input wire bit0"));
//! assert!(verilog.contains("output wire out"));
//! assert!(emit("allow_pair", &expr, 2, false).is_err());
//! ```

#![forbid(unsafe_code)]

use frozen_guard::{max_bit, Expr};

/// Verilog-2005 reserved identifiers, plus `logic`.
///
/// Icarus Verilog 12.0 on this Thor rejects every name in this list as a
/// module name, including under `-g2005`. `design` and `logic` are included
/// because that Icarus rejects them as identifiers.
const RESERVED: &[&str] = &[
    "always",
    "and",
    "assign",
    "automatic",
    "begin",
    "buf",
    "bufif0",
    "bufif1",
    "case",
    "casex",
    "casez",
    "cell",
    "cmos",
    "config",
    "deassign",
    "default",
    "defparam",
    "design",
    "disable",
    "edge",
    "else",
    "end",
    "endcase",
    "endconfig",
    "endfunction",
    "endgenerate",
    "endmodule",
    "endprimitive",
    "endspecify",
    "endtable",
    "endtask",
    "event",
    "for",
    "force",
    "forever",
    "fork",
    "function",
    "generate",
    "genvar",
    "highz0",
    "highz1",
    "if",
    "ifnone",
    "incdir",
    "include",
    "initial",
    "inout",
    "input",
    "instance",
    "integer",
    "join",
    "large",
    "liblist",
    "library",
    "localparam",
    "logic",
    "macromodule",
    "medium",
    "module",
    "nand",
    "negedge",
    "nmos",
    "nor",
    "noshowcancelled",
    "not",
    "notif0",
    "notif1",
    "or",
    "output",
    "parameter",
    "pmos",
    "posedge",
    "primitive",
    "pull0",
    "pull1",
    "pulldown",
    "pullup",
    "pulsestyle_ondetect",
    "pulsestyle_onevent",
    "rcmos",
    "real",
    "realtime",
    "reg",
    "release",
    "repeat",
    "rnmos",
    "rpmos",
    "rtran",
    "rtranif0",
    "rtranif1",
    "scalared",
    "showcancelled",
    "signed",
    "small",
    "specify",
    "specparam",
    "strong0",
    "strong1",
    "supply0",
    "supply1",
    "table",
    "task",
    "time",
    "tran",
    "tranif0",
    "tranif1",
    "tri",
    "tri0",
    "tri1",
    "triand",
    "trior",
    "trireg",
    "unsigned",
    "use",
    "vectored",
    "wait",
    "wand",
    "weak0",
    "weak1",
    "while",
    "wire",
    "wor",
    "xnor",
    "xor",
];

/// Lower a checked Boolean expression to one scalar Verilog-2005 module.
///
/// `checked` must be true. `bits` must be in `1..=16`. `module` must be a
/// simple identifier and must not be a Verilog reserved name, including
/// `design` and `logic`. Every bit named by `expr` must be below `bits`.
///
/// Ports are `bit0` .. `bit{bits-1}` and `out`. Bit 0 is the least
/// significant bit. The crate does not re-run `frozen_guard::check`.
pub fn emit(module: &str, expr: &Expr, bits: u8, checked: bool) -> Result<String, String> {
    if !checked {
        return Err("refusing emit: expression is not checked".into());
    }
    if bits == 0 || bits > 16 {
        return Err("bits must be in 1..=16".into());
    }
    check_module_name(module)?;
    if let Some(index) = max_bit(expr) {
        if index >= bits {
            return Err(format!("bit {index} is outside width {bits}"));
        }
    }

    let mut lower = Lower {
        next: 0,
        decls: Vec::new(),
        assigns: Vec::new(),
    };
    let root = lower.node(expr);

    let mut out = String::new();
    out.push_str(&format!("module {module} (\n"));
    for index in 0..bits {
        out.push_str(&format!("    input wire bit{index},\n"));
    }
    out.push_str("    output wire out\n");
    out.push_str(");\n");
    for decl in &lower.decls {
        out.push_str(decl);
        out.push('\n');
    }
    for assign in &lower.assigns {
        out.push_str(assign);
        out.push('\n');
    }
    out.push_str(&format!("    assign out = {root};\n"));
    out.push_str("endmodule\n");
    Ok(out)
}

fn check_module_name(module: &str) -> Result<(), String> {
    let mut bytes = module.bytes();
    let Some(first) = bytes.next() else {
        return Err("module name must be a simple identifier".into());
    };
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return Err("module name must be a simple identifier".into());
    }
    if !bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err("module name must be a simple identifier".into());
    }
    if reserved(module) {
        return Err(format!(
            "module name {module} is a Verilog reserved identifier"
        ));
    }
    Ok(())
}

fn reserved(name: &str) -> bool {
    RESERVED.binary_search(&name).is_ok()
}

struct Lower {
    next: u32,
    decls: Vec<String>,
    assigns: Vec<String>,
}

impl Lower {
    fn fresh(&mut self) -> String {
        let name = format!("w{}", self.next);
        self.next += 1;
        self.decls.push(format!("    wire {name};"));
        name
    }

    fn node(&mut self, expr: &Expr) -> String {
        match expr {
            Expr::Bit(index) => format!("bit{index}"),
            Expr::Not(inner) => {
                let src = self.node(inner);
                let wire = self.fresh();
                self.assigns.push(format!("    assign {wire} = ~{src};"));
                wire
            }
            Expr::And(left, right) => {
                let a = self.node(left);
                let b = self.node(right);
                let wire = self.fresh();
                self.assigns.push(format!("    assign {wire} = {a} & {b};"));
                wire
            }
            Expr::Or(left, right) => {
                let a = self.node(left);
                let b = self.node(right);
                let wire = self.fresh();
                self.assigns.push(format!("    assign {wire} = {a} | {b};"));
                wire
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frozen_guard::{check, eval};

    fn play_allow() -> Expr {
        // bit0 request, bit1 fix_ok, bit2 depth_ok, bit3 fault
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
    fn reserved_module_names_are_refused() {
        let expr = Expr::bit(0);
        for name in ["design", "logic", "module", "wire", "assign"] {
            let err = emit(name, &expr, 1, true).unwrap_err();
            assert_eq!(
                err,
                format!("module name {name} is a Verilog reserved identifier")
            );
        }
    }

    #[test]
    fn illegal_module_name_is_refused() {
        let expr = Expr::bit(0);
        assert_eq!(
            emit("1allow", &expr, 1, true).unwrap_err(),
            "module name must be a simple identifier"
        );
        assert_eq!(
            emit("", &expr, 1, true).unwrap_err(),
            "module name must be a simple identifier"
        );
    }

    #[test]
    fn bit_outside_width_is_refused() {
        let err = emit("allow", &Expr::bit(4), 4, true).unwrap_err();
        assert_eq!(err, "bit 4 is outside width 4");
    }

    #[test]
    fn play_allow_emits_scalar_ports_and_assigns() {
        let checked = check(&play_allow(), 4, play_oracle).unwrap();
        assert!(checked.passed);
        let verilog = emit("allow", &play_allow(), 4, checked.passed).unwrap();
        assert!(verilog.starts_with("module allow ("));
        assert!(verilog.contains("input wire bit0"));
        assert!(verilog.contains("input wire bit1"));
        assert!(verilog.contains("input wire bit2"));
        assert!(verilog.contains("input wire bit3"));
        assert!(verilog.contains("output wire out"));
        assert!(verilog.contains("assign "));
        assert!(!verilog.contains("reg "));
        assert!(!verilog.contains("always"));
        assert!(!verilog.contains("["));
        assert!(eval(&play_allow(), 7));
        assert!(!eval(&play_allow(), 15));
    }

    #[test]
    fn reserved_list_is_sorted_for_binary_search() {
        let mut sorted = RESERVED.to_vec();
        sorted.sort_unstable();
        assert_eq!(RESERVED, sorted.as_slice());
        assert!(reserved("design"));
        assert!(reserved("logic"));
        assert!(!reserved("allow"));
        assert!(!reserved("out"));
        assert!(!reserved("bit0"));
    }
}
