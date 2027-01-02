//! The LLVM IR that the Blood compiler writes, read as far as tanny reads it.

use super::*;

// ---- the compiler's IR

#[derive(Clone, Debug)]
pub(super) enum Operand {
    Reg(String),
    Int(i128),
}

#[derive(Clone, Debug)]
pub(super) enum Inst {
    Alloca {
        dst: String,
    },
    Store {
        bits: u32,
        val: Operand,
        ptr: Operand,
        atomic: bool,
    },
    Load {
        dst: String,
        bits: u32,
        ptr: Operand,
        atomic: bool,
    },
    /// `fetch_add`, `fetch_sub` and the like: read, write, and the old value
    Rmw {
        dst: String,
        op: String,
        bits: u32,
        ptr: Operand,
        val: Operand,
    },
    Gep {
        dst: String,
        base: Operand,
        offset: i64,
    },
    Bin {
        dst: String,
        op: String,
        wraps: bool,
        bits: u32,
        a: Operand,
        b: Operand,
    },
    Icmp {
        dst: String,
        pred: String,
        a: Operand,
        b: Operand,
    },
    Cast {
        dst: String,
        kind: String,
        to: u32,
        val: Operand,
    },
    Select {
        dst: String,
        cond: Operand,
        a: Operand,
        b: Operand,
    },
    Overflow {
        dst: String,
        op: String,
        bits: u32,
        a: Operand,
        b: Operand,
    },
    Extract {
        dst: String,
        src: Operand,
        index: usize,
    },
    Trap {
        name: String,
        site: i64,
    },
    Call {
        dst: Option<String>,
        callee: String,
        args: Vec<(String, Operand)>,
    },
    Phi {
        dst: String,
        incoming: Vec<(Operand, String)>,
    },
    Br(String),
    CondBr {
        cond: Operand,
        yes: String,
        no: String,
    },
    Switch {
        val: Operand,
        default: String,
        cases: Vec<(i128, String)>,
    },
    Ret(Option<Operand>),
    Unreachable,
}

/// The value, the default and the cases of a `switch` that is being read.
pub(super) type Switch = (Operand, String, Vec<(i128, String)>);

/// What a `phi` takes from each predecessor.
pub(super) type Incoming = Vec<(Operand, String)>;

pub(super) struct Block {
    pub(super) label: String,
    pub(super) insts: Vec<Inst>,
}

pub(super) struct Func {
    /// `ns.name`
    pub(super) name: String,
    /// each parameter's type, as `i64` or `ptr`, and its `dereferenceable` size
    pub(super) params: Vec<(String, Option<i64>)>,
    pub(super) blocks: Vec<Block>,
    /// what keeps tanny from reading a line of it
    pub(super) bad: Option<String>,
}

pub(super) fn bits_of(ty: &str) -> Option<u32> {
    ty.strip_prefix('i')?.parse().ok()
}

pub(super) fn operand(tok: &str) -> Operand {
    match tok.strip_prefix('%') {
        Some(r) => Operand::Reg(r.to_string()),
        None => Operand::Int(match tok {
            "true" => 1,
            "false" | "null" | "zeroinitializer" | "undef" | "poison" => 0,
            n => n.parse().unwrap_or(0),
        }),
    }
}

/// The instruction on a line, without its metadata.
pub(super) fn parse_inst(line: &str, func: &str) -> Result<Option<Inst>> {
    let line = line.split(", !").next().unwrap_or(line).trim();
    let (dst, body) = match line.split_once(" = ") {
        Some((d, b)) if d.starts_with('%') => (Some(d[1..].to_string()), b),
        _ => (None, line),
    };
    let mut toks: Vec<&str> = body.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).collect();
    let atomic = toks.get(1) == Some(&"atomic") && matches!(toks[0], "load" | "store");
    if atomic {
        toks.remove(1);
    }
    let Some(&opcode) = toks.first() else { return Ok(None) };
    let need = |what: &str| -> Result<String> {
        dst.clone().ok_or_else(|| Refusal {
            code: "internal",
            message: format!("{what} has no result in {func}: {line}"),
            file: String::new(),
            line: 1,
        })
    };
    let bad = || -> Result<Option<Inst>> {
        unsupported(format!(
            "{func} uses something tanny does not read yet: tanny reads integers, booleans, enums of plain variants and the state struct, not collections, strings or other structs"
        ))
    };
    Ok(Some(match opcode {
        "alloca" => {
            let ty = toks.get(1).copied().unwrap_or("");
            match (bits_of(ty), ty) {
                (Some(_), _) => Inst::Alloca { dst: need("alloca")? },
                (None, "{}") => Inst::Alloca { dst: need("alloca")? },
                _ => return bad(),
            }
        }
        "store" => match (bits_of(toks[1]), toks.get(3)) {
            (Some(bits), Some(&"ptr")) => Inst::Store { bits, val: operand(toks[2]), ptr: operand(toks[4]), atomic },
            _ if toks[1] == "{}" => return Ok(None),
            _ => return bad(),
        },
        "load" => match bits_of(toks[1]) {
            Some(bits) if toks[2] == "ptr" => Inst::Load { dst: need("load")?, bits, ptr: operand(toks[3]), atomic },
            _ if toks[1] == "{}" => return Ok(None),
            _ => return bad(),
        },
        "atomicrmw" => match (toks.get(2), toks.get(4).and_then(|t| bits_of(t))) {
            (Some(&"ptr"), Some(bits)) => {
                Inst::Rmw { dst: need("atomicrmw")?, op: toks[1].to_string(), bits, ptr: operand(toks[3]), val: operand(toks[5]) }
            }
            _ => return bad(),
        },
        "getelementptr" => match toks.as_slice() {
            ["getelementptr", "inbounds", "i8", "ptr", base, "i64", off] => {
                Inst::Gep { dst: need("getelementptr")?, base: operand(base), offset: off.parse().unwrap_or(0) }
            }
            _ => return bad(),
        },
        "add" | "sub" | "mul" | "udiv" | "urem" | "and" | "or" | "xor" | "shl" | "lshr" => {
            let at = toks.iter().position(|t| bits_of(t).is_some()).unwrap_or(1);
            let wraps = !toks[1..at].iter().any(|f| *f == "nuw" || *f == "nsw");
            Inst::Bin {
                dst: need(opcode)?,
                op: opcode.to_string(),
                wraps,
                bits: bits_of(toks[at]).unwrap_or(0),
                a: operand(toks[at + 1]),
                b: operand(toks[at + 2]),
            }
        }
        "icmp" => Inst::Icmp { dst: need("icmp")?, pred: toks[1].to_string(), a: operand(toks[3]), b: operand(toks[4]) },
        "zext" | "trunc" => match (bits_of(toks[1]), toks.get(3), toks.get(4).and_then(|t| bits_of(t))) {
            (Some(_), Some(&"to"), Some(to)) => Inst::Cast { dst: need(opcode)?, kind: opcode.to_string(), to, val: operand(toks[2]) },
            _ => return bad(),
        },
        "select" => Inst::Select { dst: need("select")?, cond: operand(toks[2]), a: operand(toks[4]), b: operand(toks[6]) },
        "extractvalue" => Inst::Extract {
            dst: need("extractvalue")?,
            src: operand(toks[toks.len() - 2]),
            index: toks[toks.len() - 1].parse().unwrap_or(0),
        },
        "phi" => {
            let mut incoming = Vec::new();
            for seg in body.split('[').skip(1) {
                let inner = seg.split(']').next().unwrap_or("");
                let mut p = inner.split(',').map(str::trim);
                if let (Some(v), Some(l)) = (p.next(), p.next()) {
                    incoming.push((operand(v), l.trim_start_matches('%').to_string()));
                }
            }
            Inst::Phi { dst: need("phi")?, incoming }
        }
        "br" => match toks.as_slice() {
            ["br", "label", l] => Inst::Br(l[1..].to_string()),
            ["br", "i1", c, "label", y, "label", n] => Inst::CondBr { cond: operand(c), yes: y[1..].to_string(), no: n[1..].to_string() },
            _ => return bad(),
        },
        "ret" => match toks.as_slice() {
            ["ret", "void"] => Inst::Ret(None),
            ["ret", ty, v] if bits_of(ty).is_some() => Inst::Ret(Some(operand(v))),
            _ => return bad(),
        },
        "unreachable" => Inst::Unreachable,
        "call" | "tail" | "musttail" => {
            let Some(at) = body.find('@') else { return bad() };
            let rest = &body[at + 1..];
            let (callee, args) = rest.split_once('(').unwrap_or((rest, ""));
            let args = args.rsplit_once(')').map_or(args, |a| a.0);
            let callee = callee.to_string();
            // which caller or callee a contract blames, for the message of the trap that follows
            if callee == "__blood_blame" {
                return Ok(None);
            }
            if let Some(name) = callee.strip_prefix("__blood_trap_") {
                let site = args
                    .split("_fn_")
                    .nth(1)
                    .and_then(|s| s.rsplit('_').next())
                    .and_then(|n| n.trim_end_matches(')').parse().ok())
                    .unwrap_or(-1);
                return Ok(Some(Inst::Trap { name: name.to_string(), site }));
            }
            if let Some(op) = callee.strip_prefix("llvm.").and_then(|c| c.split('.').next()).filter(|_| callee.contains(".with.overflow."))
            {
                let a: Vec<&str> = args.split(',').map(str::trim).collect();
                let bits = a.first().and_then(|x| x.split_whitespace().next()).and_then(bits_of).unwrap_or(0);
                let val = |i: usize| operand(a.get(i).and_then(|x| x.split_whitespace().last()).unwrap_or("0"));
                return Ok(Some(Inst::Overflow { dst: need("overflow")?, op: op.to_string(), bits, a: val(0), b: val(1) }));
            }
            if callee.starts_with("llvm.") {
                return bad();
            }
            let parsed = top_level(args)
                .into_iter()
                .filter(|a| !a.is_empty())
                .map(|a| {
                    let mut t = a.split_whitespace();
                    let ty = t.next().unwrap_or("").to_string();
                    (ty, operand(a.split_whitespace().last().unwrap_or("0")))
                })
                .collect();
            Inst::Call { dst, callee, args: parsed }
        }
        _ => return bad(),
    }))
}

/// Each user function of the package in a shard of IR.
pub(super) fn parse_functions(text: &str, prefix: &str, out: &mut HashMap<String, Func>) -> Result<()> {
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if !line.starts_with("define ") {
            continue;
        }
        let Some(at) = line.find(&format!("@{prefix}")) else { continue };
        let sym_end = line[at..].find('(').map_or(line.len(), |i| at + i);
        let symbol = &line[at + 1..sym_end];
        let head = symbol.strip_prefix(prefix).unwrap_or(symbol);
        let name = head.rsplit_once('$').map_or(head, |(n, _)| n).to_string();
        let mut depth = 0;
        let close = line[sym_end..]
            .char_indices()
            .find_map(|(i, c)| {
                depth += i32::from(c == '(') - i32::from(c == ')');
                (depth == 0).then_some(sym_end + i)
            })
            .unwrap_or(line.len());
        let mut params = Vec::new();
        for p in top_level(&line[sym_end + 1..close]) {
            let ty = p.split_whitespace().next().unwrap_or("").to_string();
            let deref = p.split("dereferenceable(").nth(1).and_then(|r| r.split(')').next()).and_then(|n| n.parse().ok());
            params.push((ty, deref));
        }
        let mut blocks: Vec<Block> = Vec::new();
        let mut bad = None;
        let mut switch: Option<Switch> = None;
        for l in lines.by_ref() {
            let t = l.trim();
            if t == "}" {
                break;
            }
            if let Some((val, default, cases)) = &mut switch {
                if t.starts_with(']') {
                    let done = Inst::Switch { val: val.clone(), default: default.clone(), cases: cases.clone() };
                    blocks.last_mut().expect("a block").insts.push(done);
                    switch = None;
                } else {
                    let tk: Vec<&str> = t.split(|c: char| c.is_whitespace() || c == ',').filter(|x| !x.is_empty()).collect();
                    if let [_, n, "label", l] = tk.as_slice() {
                        cases.push((n.parse().unwrap_or(0), l[1..].to_string()));
                    }
                }
                continue;
            }
            if let Some(label) = t.strip_suffix(':').filter(|l| !l.contains(' ')) {
                blocks.push(Block { label: label.to_string(), insts: Vec::new() });
                continue;
            }
            if t.starts_with("switch ") {
                let tk: Vec<&str> = t.split(|c: char| c.is_whitespace() || c == ',').filter(|x| !x.is_empty()).collect();
                if let ["switch", _, v, "label", d, ..] = tk.as_slice() {
                    switch = Some((operand(v), d[1..].to_string(), Vec::new()));
                }
                continue;
            }
            if t.is_empty() {
                continue;
            }
            if t.contains(" cmpxchg ") {
                // its result is a pair that the compiler keeps in a struct: say what it is, not what it is in
                bad = Some(format!(
                    "{name} uses compare_exchange, which tanny does not read yet: it reads load, store, fetch_add, fetch_sub and swap of an atomic"
                ));
            }
            match parse_inst(t, &name) {
                Ok(Some(i)) => blocks.last_mut().map(|b| b.insts.push(i)).unwrap_or_default(),
                Ok(None) => {}
                Err(r) => bad = bad.or(Some(r.message)),
            }
        }
        out.insert(symbol.to_string(), Func { name, params, blocks, bad });
    }
    Ok(())
}

/// The byte a function that sets one field stores it at.
pub(super) fn probe_offset(func: &Func) -> Option<i64> {
    let mut at: HashMap<&str, i64> = HashMap::from([("arg_0", 0)]);
    for i in func.blocks.iter().flat_map(|b| &b.insts) {
        match i {
            Inst::Gep { dst, base: Operand::Reg(r), offset } if at.contains_key(r.as_str()) => {
                at.insert(dst, at[r.as_str()] + offset);
            }
            Inst::Store { ptr: Operand::Reg(r), .. } if at.contains_key(r.as_str()) => return Some(at[r.as_str()]),
            _ => {}
        }
    }
    None
}
