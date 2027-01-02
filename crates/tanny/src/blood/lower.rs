//! The IR of a function as statements of a Temporal IR document: one machine of blocks for an action, or for a task.

use super::*;

// ---- tasks

/// The names of the locals that a statement writes or an expression reads.
pub(super) fn locals(v: &Json, out: &mut BTreeSet<String>) {
    match v {
        Json::Object(m) => {
            match (m.get("k").and_then(Json::as_str), m.get("name").or(m.get("local"))) {
                (Some("local"), Some(Json::String(n))) | (Some("assign"), Some(Json::String(n))) if m.get("var").is_none() => {
                    out.insert(n.clone());
                }
                _ => {}
            }
            m.values().for_each(|x| locals(x, out));
        }
        Json::Array(xs) => xs.iter().for_each(|x| locals(x, out)),
        _ => {}
    }
}

/// The statement with each local a variable of the task, and each `reset` the locals cleared.
pub(super) fn to_vars(v: Json, prefix: &str, all: &[String], bools: &HashSet<String>) -> Json {
    match v {
        Json::Array(items) => Json::Array(
            items
                .into_iter()
                .flat_map(|i| {
                    if i["k"] == "reset" {
                        all.iter()
                            .filter(|n| *n != "pc")
                            .map(|n| {
                                let clear = if bools.contains(n) { json!(false) } else { json!(0) };
                                json!({"k": "assign", "var": format!("{prefix}{n}"), "value": lit(clear)})
                            })
                            .collect()
                    } else {
                        vec![to_vars(i, prefix, all, bools)]
                    }
                })
                .collect(),
        ),
        Json::Object(mut m) => {
            match m.get("k").and_then(Json::as_str) {
                Some("local") => return json!({"k": "var", "name": format!("{prefix}{}", m["name"].as_str().unwrap_or(""))}),
                Some("assign") if m.get("local").is_some_and(|l| !l.is_null()) => {
                    let name = m.remove("local").and_then(|n| n.as_str().map(str::to_string)).unwrap_or_default();
                    m.insert("var".into(), json!(format!("{prefix}{name}")));
                }
                _ => {}
            }
            Json::Object(m.into_iter().map(|(k, x)| (k, to_vars(x, prefix, all, bools))).collect())
        }
        other => other,
    }
}

/// The state variables a statement writes.
pub(super) fn written(v: &Json, out: &mut BTreeSet<String>) {
    match v {
        Json::Object(m) => {
            if let (Some("assign"), Some(Json::String(n))) = (m.get("k").and_then(Json::as_str), m.get("var")) {
                out.insert(n.clone());
            }
            m.values().for_each(|x| written(x, out));
        }
        Json::Array(xs) => xs.iter().for_each(|x| written(x, out)),
        _ => {}
    }
}

/// An action of a task that returns nothing.
pub(super) fn action_doc(name: &str, list: &[Domain], requires: Vec<Json>, body: Vec<Json>, at: [usize; 3]) -> Json {
    let mut frame = BTreeSet::new();
    body.iter().for_each(|s| written(s, &mut frame));
    json!({
        "name": name,
        "params": list.iter().map(|d| json!({"name": d.param.name, "type": d.ty, "wheres": []})).collect::<Vec<_>>(),
        "returns": {"t": "none", "name": "()"}, "return_wheres": [], "requires": requires, "pred": null, "ensures": [],
        "frame": frame, "body": body, "at": at
    })
}

// ---- from the IR to statements

pub(super) struct Lowered {
    pub(super) frame: Vec<String>,
    pub(super) stmts: Vec<Json>,
}

#[derive(Clone, Debug)]
pub(super) enum Ptr {
    State(i64),
    Slot(String, i64),
    /// a value that is only read: an enum the action is called with
    Cell(Json),
}

#[derive(Clone, Debug)]
pub(super) enum Val {
    Int(Json),
    Bool(Json),
    Ptr(Ptr),
    Pair(Json, Json),
}

/// Where a call returns to.
#[derive(Clone)]
pub(super) enum Back {
    /// the end of an action that is one step
    Action(Option<bool>),
    /// the end of a task's call: it is idle again
    Task,
    Call {
        local: Option<String>,
        next: usize,
    },
}

pub(super) struct Lowering<'a> {
    pub(super) funcs: &'a HashMap<String, Func>,
    pub(super) sigs: &'a [Sig],
    pub(super) fields: &'a [Field],
    pub(super) source: &'a Source,
    pub(super) shown: &'a Reader,
    /// the statements of each block of the machine
    pub(super) blocks: Vec<Vec<Json>>,
    pub(super) frame: BTreeMap<String, ()>,
    pub(super) stack: Vec<String>,
    pub(super) instances: usize,
    /// whether the functions are tasks: each atomic operation ends a step
    pub(super) tasks: bool,
    /// the locals that hold a boolean
    pub(super) bools: HashSet<String>,
}

pub(super) fn lit(v: Json) -> Json {
    json!({"k": "lit", "v": v})
}

pub(super) fn op(name: &str, args: Vec<Json>) -> Json {
    json!({"k": "op", "op": name, "args": args})
}

pub(super) fn local(name: &str) -> Json {
    json!({"k": "local", "name": name})
}

pub(super) fn assign(name: &str, value: Json) -> Json {
    json!({"k": "assign", "local": name, "value": value})
}

pub(super) fn if_expr(cond: Json, then: Json, otherwise: Json) -> Json {
    json!({"k": "if", "cond": cond, "then": then, "else": otherwise})
}

/// `2^bits`.
/// The number of each variant, as its tag is in memory.
pub(super) fn tags(of: Json, variants: &[String]) -> Json {
    let arms: Vec<Json> = variants.iter().enumerate().map(|(i, v)| json!({"tag": v, "binds": [], "body": lit(json!(i))})).collect();
    json!({"k": "case", "of": of, "arms": arms, "else": null})
}

pub(super) fn modulus(bits: u32) -> Json {
    lit(json!(1i64 << bits.min(31)))
}

pub(super) fn wrapped(e: Json, bits: u32) -> Json {
    op("int.mod_floor", vec![e, modulus(bits)])
}

impl Lowering<'_> {
    /// A refusal, at the function it is about.
    pub(super) fn located(&self, a: &Sig, mut r: Refusal) -> Refusal {
        if r.file.is_empty() {
            r.file = self.shown.display(&a.file);
            r.line = self.source.line_of(&a.file, &format!("fn {}(", a.short()));
        }
        r
    }

    pub(super) fn function(&self, a: &Sig) -> Result<&'_ Func> {
        self.funcs.iter().find(|(_, f)| f.name == a.name).map(|(_, f)| f).ok_or_else(|| {
            self.located(
                a,
                Refusal {
                    code: "internal",
                    message: format!("the compiler's IR has no function {}", a.name),
                    file: String::new(),
                    line: 1,
                },
            )
        })
    }

    /// What an action is called with: the state, and each parameter as `param` says.
    pub(super) fn args_of(&self, a: &Sig, func: &Func, param: &dyn Fn(&Sig, &Param) -> Json) -> Vec<Val> {
        let mut args = vec![Val::Ptr(Ptr::State(0))];
        for (i, p) in a.params.iter().enumerate().skip(1) {
            let v = param(a, p);
            // a value of an enum that is not Copy is lent by a pointer
            let lent = func.params.get(i).is_some_and(|(ty, _)| ty == "ptr");
            args.push(match self.shown.enum_variants(a.namespace(), &p.ty) {
                Some(vs) if lent => Val::Ptr(Ptr::Cell(tags(v, &vs))),
                Some(vs) => Val::Int(tags(v, &vs)),
                None if p.ty == "bool" => Val::Bool(v),
                None => Val::Int(v),
            });
        }
        args
    }

    pub(super) fn action(&mut self, a: &Sig) -> Result<Lowered> {
        self.blocks.clear();
        self.frame.clear();
        self.stack.clear();
        self.instances = 0;
        let funcs = self.funcs;
        let func = funcs.values().find(|f| f.name == a.name).ok_or_else(|| self.function(a).err().unwrap())?;
        let args = self.args_of(a, func, &|_, p| json!({"k": "param", "name": p.name}));
        let entry = self.instance(func, args, Back::Action(a.ret.as_ref().map(|t| t == "bool"))).map_err(|r| self.located(a, r))?;
        let mut stmts = vec![assign("pc", lit(json!(entry)))];
        let mut chain: Vec<Json> = Vec::new();
        for (id, b) in std::mem::take(&mut self.blocks).into_iter().enumerate().rev() {
            let test = op("eq", vec![local("pc"), lit(json!(id))]);
            chain = vec![json!({"k": "if", "cond": test, "then": b, "else": chain})];
        }
        let line = self.declared(&a.name).1;
        stmts.push(json!({"k": "while", "cond": lit(json!(true)), "body": chain, "at": [0, line, 0]}));
        Ok(Lowered { frame: self.frame.keys().cloned().collect(), stmts })
    }

    /// The machine of one task: the blocks of every action, and where each starts. Block 0 is idle.
    pub(super) fn task(&mut self, actions: &[Sig], arg: &dyn Fn(&Sig, &Param) -> Json) -> Result<(Vec<usize>, Vec<Vec<Json>>)> {
        self.blocks.clear();
        self.bools.clear();
        self.stack.clear();
        self.instances = 0;
        self.new_block();
        let funcs = self.funcs;
        let mut entries = Vec::new();
        for a in actions {
            let func = funcs.values().find(|f| f.name == a.name).ok_or_else(|| self.function(a).err().unwrap())?;
            let args = self.args_of(a, func, arg);
            entries.push(self.instance(func, args, Back::Task).map_err(|r| self.located(a, r))?);
        }
        Ok((entries, std::mem::take(&mut self.blocks)))
    }

    pub(super) fn new_block(&mut self) -> usize {
        self.blocks.push(Vec::new());
        self.blocks.len() - 1
    }

    /// The declaration of a function: its file, and the line it is on.
    pub(super) fn declared(&self, func: &str) -> (String, usize) {
        let file = self.sigs.iter().find(|s| s.name == func).map(|s| s.file.clone()).unwrap_or_default();
        let line = self.source.line_of(&file, &format!("fn {}(", func.rsplit('.').next().unwrap_or("")));
        (file, line)
    }

    /// The function's blocks as blocks of the machine; the id of its first.
    pub(super) fn instance(&mut self, func: &Func, args: Vec<Val>, back: Back) -> Result<usize> {
        if self.stack.contains(&func.name) {
            return unsupported(format!("{} calls itself: tanny reads calls by inlining them, and a recursion never ends", func.name));
        }
        if let Some(why) = &func.bad {
            return unsupported(why);
        }
        self.stack.push(func.name.clone());
        let funcs = self.funcs;
        let inst = self.instances;
        self.instances += 1;
        let ids: HashMap<&str, usize> = func.blocks.iter().map(|b| (b.label.as_str(), self.new_block())).collect();
        let name = |r: &str| format!("i{inst}_{}", r.replace(['.', '$'], "_"));
        let (file, decl_line) = self.declared(&func.name);
        let mut vals: HashMap<String, Val> = HashMap::new();
        for (i, v) in args.into_iter().enumerate() {
            vals.insert(format!("arg_{i}"), v);
        }
        // what each register is is known before a block is read: a block may read a register of one after it
        for i in func.blocks.iter().flat_map(|b| &b.insts) {
            let kind = match i {
                Inst::Alloca { dst, .. } => {
                    vals.insert(dst.clone(), Val::Ptr(Ptr::Slot(name(dst), 0)));
                    continue;
                }
                Inst::Icmp { dst, .. } => (dst, true),
                Inst::Bin { dst, bits: 1, .. } => (dst, true),
                Inst::Cast { dst, to: 1, .. } => (dst, true),
                Inst::Extract { dst, index: 1, .. } => (dst, true),
                Inst::Overflow { dst, .. } => {
                    let n = name(dst);
                    self.bools.insert(format!("{n}_f"));
                    vals.insert(dst.clone(), Val::Pair(local(&format!("{n}_v")), local(&format!("{n}_f"))));
                    continue;
                }
                Inst::Bin { dst, .. }
                | Inst::Cast { dst, .. }
                | Inst::Extract { dst, .. }
                | Inst::Load { dst, .. }
                | Inst::Rmw { dst, .. }
                | Inst::Select { dst, .. }
                | Inst::Phi { dst, .. } => (dst, false),
                Inst::Call { dst: Some(dst), .. } => (dst, false),
                _ => continue,
            };
            let l = local(&name(kind.0));
            if kind.1 {
                self.bools.insert(name(kind.0));
            }
            vals.insert(kind.0.clone(), if kind.1 { Val::Bool(l) } else { Val::Int(l) });
        }
        loop {
            let mut grew = false;
            for i in func.blocks.iter().flat_map(|b| &b.insts) {
                let Inst::Gep { dst, base: Operand::Reg(r), offset } = i else { continue };
                let (Some(Val::Ptr(p)), false) = (vals.get(r).cloned(), vals.contains_key(dst)) else { continue };
                let moved = match p {
                    Ptr::State(o) => Ptr::State(o + offset),
                    Ptr::Slot(s, o) => Ptr::Slot(s, o + offset),
                    Ptr::Cell(_) => continue,
                };
                vals.insert(dst.clone(), Val::Ptr(moved));
                grew = true;
            }
            if !grew {
                break;
            }
        }
        // the phis of each block, which a predecessor assigns where it jumps to the block
        let mut phis: HashMap<&str, Vec<(&str, &Incoming)>> = HashMap::new();
        for b in &func.blocks {
            for i in &b.insts {
                if let Inst::Phi { dst, incoming } = i {
                    phis.entry(b.label.as_str()).or_default().push((dst.as_str(), incoming));
                }
            }
        }
        let entry = ids[func.blocks[0].label.as_str()];
        let read = |o: &Operand| -> Result<Val> {
            match o {
                Operand::Int(n) => Ok(Val::Int(lit(json!(*n as i64)))),
                Operand::Reg(r) => vals.get(r).cloned().ok_or_else(|| Refusal {
                    code: "internal",
                    message: format!("{r} is read before it is written in {}", func.name),
                    file: String::new(),
                    line: 1,
                }),
            }
        };
        let int = |o: &Operand| -> Result<Json> {
            Ok(match read(o)? {
                Val::Int(e) => e,
                Val::Bool(e) => if_expr(e, lit(json!(1)), lit(json!(0))),
                _ => return unsupported(format!("{} computes with a value tanny does not read", func.name)),
            })
        };
        let boolean = |o: &Operand| -> Result<Json> {
            Ok(match read(o)? {
                Val::Bool(e) => e,
                Val::Int(e) => match e.get("v") {
                    Some(v) => lit(json!(*v != json!(0))),
                    None => op("ne", vec![e, lit(json!(0))]),
                },
                _ => return unsupported(format!("{} computes with a value tanny does not read", func.name)),
            })
        };
        let jump = |to: &str, from: &str, stmts: &mut Vec<Json>| -> Result<()> {
            // the phis of the target take the value of this predecessor: all read before any is written
            let mut moves = Vec::new();
            for (dst, incoming) in phis.get(to).into_iter().flatten() {
                if let Some((v, _)) = incoming.iter().find(|(_, l)| l == from) {
                    moves.push((name(dst), int(v)?));
                }
            }
            for (k, (_, e)) in moves.iter().enumerate() {
                stmts.push(assign(&format!("phi_{inst}_{k}"), e.clone()));
            }
            for (k, (n, _)) in moves.iter().enumerate() {
                stmts.push(assign(n, local(&format!("phi_{inst}_{k}"))));
            }
            stmts.push(assign("pc", lit(json!(ids[to]))));
            Ok(())
        };
        for block in &func.blocks {
            let mut at = ids[block.label.as_str()];
            for i in &block.insts {
                let mut stmts: Vec<Json> = Vec::new();
                // in a task, the step ends after an atomic operation
                let mut yields = false;
                let mut define = |dst: &String, v: Val| match v {
                    Val::Int(e) | Val::Bool(e) => stmts.push(assign(&name(dst), e)),
                    Val::Pair(a, b) => {
                        stmts.push(assign(&format!("{}_v", name(dst)), a));
                        stmts.push(assign(&format!("{}_f", name(dst)), b));
                    }
                    Val::Ptr(_) => {}
                };
                match i {
                    Inst::Alloca { .. } | Inst::Phi { .. } => {}
                    Inst::Gep { dst, .. } if vals.contains_key(dst) => {}
                    Inst::Gep { .. } => return unsupported(format!("{} computes a pointer that tanny cannot follow", func.name)),
                    Inst::Store { bits, val, ptr, atomic } => {
                        let Val::Ptr(p) = read(ptr)? else {
                            return unsupported(format!("{} stores through a computed pointer", func.name));
                        };
                        match p {
                            Ptr::State(o) => {
                                let (var, kind, variants) =
                                    self.field(o, *bits, &func.name).map(|f| (f.name.clone(), f.kind, f.variants.clone()))?;
                                let e = match variants {
                                    Some(vs) => {
                                        // the tag is a number; the state holds the variant
                                        let tag = int(val)?;
                                        let last = vs.len() - 1;
                                        vs.iter().enumerate().rev().fold(variant(&vs[last]), |rest, (i, v)| {
                                            if i == last {
                                                rest
                                            } else {
                                                if_expr(op("eq", vec![tag.clone(), lit(json!(i))]), variant(v), rest)
                                            }
                                        })
                                    }
                                    None if kind == Scalar::Bool => boolean(val)?,
                                    None => int(val)?,
                                };
                                self.frame.insert(var.clone(), ());
                                stmts.push(json!({"k": "assign", "var": var, "value": e}));
                                yields = *atomic && self.tasks;
                            }
                            Ptr::Slot(s, o) => stmts.push(assign(&format!("{s}_{o}"), int(val)?)),
                            Ptr::Cell(_) => return unsupported(format!("{} writes an argument it was called with", func.name)),
                        }
                    }
                    Inst::Load { dst, bits, ptr, atomic } => {
                        let Val::Ptr(p) = read(ptr)? else { return unsupported(format!("{} loads through a computed pointer", func.name)) };
                        let v = match p {
                            Ptr::State(o) => {
                                yields = *atomic && self.tasks;
                                let f = self.field(o, *bits, &func.name)?;
                                let var = json!({"k": "var", "name": f.name});
                                match &f.variants {
                                    Some(vs) => tags(var, vs),
                                    None if f.kind == Scalar::Bool => if_expr(var, lit(json!(1)), lit(json!(0))),
                                    None => var,
                                }
                            }
                            Ptr::Slot(s, o) => local(&format!("{s}_{o}")),
                            Ptr::Cell(e) => e,
                        };
                        define(dst, Val::Int(v));
                    }
                    Inst::Rmw { dst, op: o, bits, ptr, val } => {
                        let Val::Ptr(Ptr::State(off)) = read(ptr)? else {
                            return unsupported(format!("{} updates an atomic that is not a field of the state", func.name));
                        };
                        let (var, kind) = self.field(off, *bits, &func.name).map(|f| (f.name.clone(), f.kind))?;
                        let old = json!({"k": "var", "name": var});
                        let (old_int, v) =
                            (if kind == Scalar::Bool { if_expr(old.clone(), lit(json!(1)), lit(json!(0))) } else { old }, int(val)?);
                        let max = lit(json!(if *bits >= 31 { i32::MAX as i64 } else { (1i64 << bits) - 1 }));
                        let (wraps, new) = match o.as_str() {
                            "add" => (
                                op("int.gt", vec![old_int.clone(), op("int.sub", vec![max, v.clone()])]),
                                op("int.add", vec![old_int.clone(), v]),
                            ),
                            "sub" => (op("int.lt", vec![old_int.clone(), v.clone()]), op("int.sub", vec![old_int.clone(), v])),
                            "xchg" => (lit(json!(false)), v),
                            p => {
                                return unsupported(format!(
                                    "{} uses the atomic operation `{p}`: tanny reads fetch_add, fetch_sub and swap",
                                    func.name
                                ));
                            }
                        };
                        define(dst, Val::Int(old_int));
                        let at_line = self.declared(&func.name).1;
                        stmts.push(json!({"k": "if", "cond": wraps, "then": [{"k": "fail", "message": "atomic operation wraps", "at": [0, at_line, 0]}], "else": []}));
                        let stored = if kind == Scalar::Bool { op("ne", vec![new, lit(json!(0))]) } else { new };
                        self.frame.insert(var.clone(), ());
                        stmts.push(json!({"k": "assign", "var": var, "value": stored}));
                        yields = self.tasks;
                    }
                    Inst::Bin { dst, op: o, wraps, bits, a, b } => {
                        let v = match (o.as_str(), *bits) {
                            ("and", 1) | ("or", 1) => Val::Bool(op(o, vec![boolean(a)?, boolean(b)?])),
                            ("xor", 1) => Val::Bool(op("ne", vec![boolean(a)?, boolean(b)?])),
                            ("add" | "sub" | "mul", _) => {
                                let e = op(&format!("int.{o}"), vec![int(a)?, int(b)?]);
                                // nuw and nsw are the compiler's proof that it does not wrap
                                if *wraps && *bits >= 31 {
                                    return unsupported(format!("{} wraps a {bits}-bit number, which TLC cannot hold", func.name));
                                }
                                Val::Int(if *wraps { wrapped(e, *bits) } else { e })
                            }
                            ("udiv", _) => Val::Int(op("int.div_floor", vec![int(a)?, int(b)?])),
                            ("urem", _) => Val::Int(op("int.mod_floor", vec![int(a)?, int(b)?])),
                            _ => return unsupported(format!("{} uses the bit operation `{o}`, which tanny does not read", func.name)),
                        };
                        define(dst, v);
                    }
                    Inst::Icmp { dst, pred, a, b } => {
                        let (x, y) = (int(a)?, int(b)?);
                        let e = match pred.as_str() {
                            "eq" => op("eq", vec![x, y]),
                            "ne" => op("ne", vec![x, y]),
                            "ult" => op("int.lt", vec![x, y]),
                            "ule" => op("int.le", vec![x, y]),
                            "ugt" => op("int.gt", vec![x, y]),
                            "uge" => op("int.ge", vec![x, y]),
                            p => return unsupported(format!("{} compares with `{p}`: tanny reads unsigned integers", func.name)),
                        };
                        define(dst, Val::Bool(e));
                    }
                    Inst::Cast { dst, kind, to, val, .. } => {
                        let v = match (kind.as_str(), *to) {
                            ("zext", _) => Val::Int(int(val)?),
                            ("trunc", 1) => Val::Bool(boolean(val)?),
                            _ => Val::Int(wrapped(int(val)?, *to)),
                        };
                        define(dst, v);
                    }
                    Inst::Select { dst, cond, a, b } => define(dst, Val::Int(if_expr(boolean(cond)?, int(a)?, int(b)?))),
                    Inst::Overflow { dst, op: o, bits, a, b } => {
                        // a number past 2^31 - 1 is more than TLC holds: it is taken as an overflow
                        let max = lit(json!(if *bits >= 31 { i32::MAX as i64 } else { (1i64 << bits) - 1 }));
                        let (x, y) = (int(a)?, int(b)?);
                        let (flag, raw) = match o.as_str() {
                            "uadd" => (op("int.gt", vec![x.clone(), op("int.sub", vec![max, y.clone()])]), op("int.add", vec![x, y])),
                            "usub" => (op("int.lt", vec![x.clone(), y.clone()]), op("int.sub", vec![x, y])),
                            "umul" => (
                                if_expr(
                                    op("eq", vec![x.clone(), lit(json!(0))]),
                                    lit(json!(false)),
                                    op("int.gt", vec![y.clone(), op("int.div_floor", vec![max, x.clone()])]),
                                ),
                                op("int.mul", vec![x, y]),
                            ),
                            p => {
                                return unsupported(format!(
                                    "{} uses the checked operation `{p}`: tanny reads unsigned integers",
                                    func.name
                                ));
                            }
                        };
                        // the value is read only where the flag is not set: the trap follows
                        define(dst, Val::Pair(if_expr(flag.clone(), lit(json!(0)), raw), flag));
                    }
                    Inst::Extract { dst, src, index } => {
                        let Val::Pair(v, f) = read(src)? else {
                            return unsupported(format!("{} reads a field of a value tanny does not read", func.name));
                        };
                        define(dst, if *index == 0 { Val::Int(v) } else { Val::Bool(f) });
                    }
                    Inst::Trap { name: trap, site } => {
                        if trap == "assertion_failed" {
                            let mut sites: Vec<i64> = func
                                .blocks
                                .iter()
                                .flat_map(|b| &b.insts)
                                .filter_map(|i| {
                                    if let Inst::Trap { name, site } = i { (name == "assertion_failed").then_some(*site) } else { None }
                                })
                                .collect();
                            sites.sort();
                            let lines = self.source.asserts(&file, decl_line);
                            let line = Some(&lines)
                                .filter(|l| l.len() == sites.len())
                                .and_then(|l| sites.iter().position(|s| s == site).map(|k| l[k]))
                                .unwrap_or(decl_line);
                            stmts.push(json!({"k": "assert", "cond": lit(json!(false)), "at": [0, line, 0]}));
                        } else if trap == "requires_violation" && self.stack.len() == 1 {
                            // the precondition of an action is the caller's: a call that breaks it is not made
                            stmts.push(json!({"k": "refuse", "at": [0, decl_line, 0]}));
                        } else {
                            stmts.push(json!({"k": "fail", "message": trap.replace('_', " "), "at": [0, decl_line, 0]}));
                        }
                    }
                    Inst::Call { dst, callee, args } => {
                        let Some(target) = funcs.get(callee) else {
                            let shown = callee.strip_prefix("blood$").unwrap_or(callee).rsplit_once('$').map_or(callee.as_str(), |x| x.0);
                            return unsupported(format!(
                                "{} calls {shown}: tanny reads no standard library, effect or concurrency construct yet",
                                func.name
                            ));
                        };
                        let given = args.iter().map(|(_, a)| read(a)).collect::<Result<Vec<_>>>()?;
                        let next = self.new_block();
                        let entry = self.instance(target, given, Back::Call { local: dst.as_ref().map(|d| name(d)), next })?;
                        stmts.push(assign("pc", lit(json!(entry))));
                        self.blocks[at].extend(stmts);
                        at = next;
                        continue;
                    }
                    Inst::Br(to) => jump(to, &block.label, &mut stmts)?,
                    Inst::CondBr { cond, yes, no } => {
                        let (mut t, mut f) = (Vec::new(), Vec::new());
                        jump(yes, &block.label, &mut t)?;
                        jump(no, &block.label, &mut f)?;
                        stmts.push(json!({"k": "if", "cond": boolean(cond)?, "then": t, "else": f}));
                    }
                    Inst::Switch { val, default, cases } => {
                        let v = int(val)?;
                        let mut chain = Vec::new();
                        jump(default, &block.label, &mut chain)?;
                        for (n, to) in cases.iter().rev() {
                            let mut t = Vec::new();
                            jump(to, &block.label, &mut t)?;
                            chain = vec![
                                json!({"k": "if", "cond": op("eq", vec![v.clone(), lit(json!(*n as i64))]), "then": t, "else": chain}),
                            ];
                        }
                        stmts.extend(chain);
                    }
                    Inst::Ret(v) => match &back {
                        Back::Action(Some(is_bool)) => {
                            let e = match v {
                                Some(v) if *is_bool => boolean(v)?,
                                Some(v) => int(v)?,
                                None => return unsupported(format!("{} returns no value", func.name)),
                            };
                            stmts.push(json!({"k": "return", "value": e}));
                        }
                        Back::Action(None) => stmts.push(json!({"k": "return", "value": null})),
                        Back::Task => {
                            stmts.push(json!({"k": "reset"}));
                            stmts.push(assign("pc", lit(json!(0))));
                            stmts.push(json!({"k": "return", "value": null}));
                        }
                        Back::Call { local: l, next } => {
                            if let (Some(l), Some(v)) = (l, v) {
                                stmts.push(assign(l, int(v)?));
                            }
                            stmts.push(assign("pc", lit(json!(*next))));
                        }
                    },
                    Inst::Unreachable => {}
                }
                self.blocks[at].extend(stmts);
                if yields {
                    let next = self.new_block();
                    self.blocks[at].push(assign("pc", lit(json!(next))));
                    self.blocks[at].push(json!({"k": "return", "value": null}));
                    at = next;
                }
            }
        }
        self.stack.pop();
        Ok(entry)
    }

    pub(super) fn field(&self, offset: i64, bits: u32, func: &str) -> Result<&Field> {
        let width = if bits == 1 { 8 } else { i64::from(bits) };
        match self.fields.iter().find(|f| f.offset == offset) {
            Some(f) if f.kind.size() * 8 == width => Ok(f),
            _ => unsupported(format!(
                "{func} reads {bits} bits at byte {offset} of the state, which is no field: tanny reads the compiler's layout, in the order the fields are written"
            )),
        }
    }
}
