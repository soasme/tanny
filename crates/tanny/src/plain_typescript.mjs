// `tanny check --plain` of a TypeScript module (docs/plain.md): reads the
// module with TypeScript's compiler, never running it, and writes the
// Temporal IR document (temporal-typing's docs/ir.md) of what it read.
//
//   node - FRONT-END FILE [--inferred] < plain_typescript.mjs
//
// FRONT-END is temporal-typing's command, which says where its `typescript`
// is. Without --inferred the document is printed; with it, what was read of
// each model, as JSON: { model: text }.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";

const [frontEnd, file, ...flags] = process.argv.slice(process.argv.indexOf("-") + 1 || 2);

function typescript() {
  try {
    let bin = frontEnd;
    if (!bin.includes(path.sep)) {
      bin = (process.env.PATH ?? "").split(path.delimiter).map((d) => path.join(d, bin)).find((p) => fs.existsSync(p)) ?? bin;
    }
    return createRequire(fs.realpathSync(bin))("typescript");
  } catch {
    console.error("no-front-end tanny reads TypeScript with temporal-typing's front-end, and finds none: npm install temporal-typing, or name its command in TANNY_TYPESCRIPT");
    process.exit(2);
  }
}
const ts = typescript();

/** JavaScript's safe integers: a `number` past them is no longer exact. */
const SAFE = [-(2 ** 53 - 1), 2 ** 53 - 1];
const MUTATORS = new Set(["add", "delete", "clear", "set", "push", "pop", "shift", "unshift", "splice", "sort", "reverse", "fill", "copyWithin"]);
const ASSERT_MODULES = new Set(["node:assert", "assert", "node:assert/strict", "assert/strict"]);

const options = { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext, strict: true, noEmit: true, types: [], skipLibCheck: true };
const host = ts.createCompilerHost(options);
// a `declare module "m" { ... }` of the file is a stub of what the module `m` gives: a module file
// only augments a module found, so the compiler reads the stubs as the script file that declares them
const text = fs.readFileSync(file, "utf8");
const parsed = ts.createSourceFile(file, text, options.target, true);
const stubs = parsed.statements.filter((s) => ts.isModuleDeclaration(s) && ts.isStringLiteral(s.name) && s.modifiers?.some((m) => m.kind === ts.SyntaxKind.DeclareKeyword));
const stubFile = `${file}.stubs.d.ts`;
if (stubs.length > 0) {
  const read = host.getSourceFile.bind(host);
  const exists = host.fileExists.bind(host);
  host.getSourceFile = (name, ...rest) => (name === stubFile ? ts.createSourceFile(name, stubs.map((s) => s.getText(parsed)).join("\n"), ...rest) : read(name, ...rest));
  host.fileExists = (name) => name === stubFile || exists(name);
}
const program = ts.createProgram({ rootNames: stubs.length > 0 ? [file, stubFile] : [file], options, host });
const sf = program.getSourceFile(file);
const checker = program.getTypeChecker();
const stem = path.basename(file).replace(/\.[cm]?tsx?$/, "");

class Refusal extends Error {
  constructor(code, node, message) {
    super(message);
    this.code = code;
    this.node = node;
  }
}
const refuse = (code, node, message) => {
  throw new Refusal(code, node, message);
};

const place = (node) => {
  const { line, character } = sf.getLineAndCharacterOfPosition(node.getStart(sf));
  return [0, line + 1, character + 1];
};
const lineOf = (node) => place(node)[1];
const words = (node) => node.getText(sf).replace(/\s+/g, " ").replace(/;$/, "");
const skip = (e) => {
  while (ts.isParenthesizedExpression(e) || ts.isSatisfiesExpression(e) || (ts.isAsExpression(e) && e.type.getText(sf) === "const")) e = e.expression;
  return e;
};
const symbolOf = (node) => checker.getSymbolAtLocation(node);
const exported = (node) => (ts.getCombinedModifierFlags(node) & ts.ModifierFlags.Export) !== 0;
const lit = (v) => ({ k: "lit", v });
const op = (name, ...args) => ({ k: "op", op: name, args });
const arith = (name, ...args) => ({ k: "op", op: name, args, range: SAFE });

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

const isNone = (t) => (t.flags & (ts.TypeFlags.Undefined | ts.TypeFlags.Void)) !== 0;

/** What a value of the type is, for the operators that differ by it. */
function kindOf(t) {
  const f = t.flags;
  if (f & ts.TypeFlags.NumberLike) return "int";
  if (f & ts.TypeFlags.BooleanLike) return "bool";
  if (f & ts.TypeFlags.StringLike) return "str";
  if (isNone(t)) return "none";
  if (t.isUnion()) {
    const kinds = new Set(t.types.map(kindOf));
    return kinds.size === 1 ? [...kinds][0] : "other";
  }
  if (checker.isArrayType(t) || checker.isTupleType(t)) return "seq";
  const name = t.getSymbol()?.name;
  if (name === "Set" || name === "ReadonlySet") return "set";
  if (name === "Map" || name === "ReadonlyMap") return "map";
  return "other";
}
const COLLECTIONS = new Set(["seq", "set", "map"]);
/** Whether `===` compares the values of the type by value: numbers, strings, booleans and undefined. */
const byValue = (t) => (t.isUnion() ? t.types.every(byValue) : (t.flags & (ts.TypeFlags.NumberLike | ts.TypeFlags.StringLike | ts.TypeFlags.BooleanLike | ts.TypeFlags.Undefined)) !== 0);

const literalValue = (t) => {
  if (t.isStringLiteral()) return t.value;
  if (t.isNumberLiteral()) {
    if (!Number.isSafeInteger(t.value)) return undefined;
    return t.value;
  }
  if (t.flags & ts.TypeFlags.BooleanLiteral) return t.intrinsicName === "true";
  return undefined;
};

/** The IR type of a TypeScript type; one no checker can give values is refused at `node`. */
function irType(t, node) {
  const f = t.flags;
  if (f & ts.TypeFlags.Null) refuse("unsupported", node, "null is not supported; use undefined");
  if (t.isUnion()) {
    const none = t.types.filter(isNone);
    let rest = t.types.filter((m) => !isNone(m));
    const out = [];
    const bools = rest.filter((m) => m.flags & ts.TypeFlags.BooleanLiteral);
    if (bools.length === 2) {
      out.push({ t: "bool" });
      rest = rest.filter((m) => !(m.flags & ts.TypeFlags.BooleanLiteral));
    }
    const literals = rest.filter((m) => m.isLiteral() || m.flags & ts.TypeFlags.BooleanLiteral);
    if (literals.length > 0 && literals.length === rest.length) {
      const values = literals.map(literalValue);
      if (values.includes(undefined)) refuse("unsupported", node, `${checker.typeToString(t)} holds a value that is not a safe integer, a string or a boolean`);
      out.push({ t: "literal", of: values });
    } else {
      out.push(...rest.map((m) => irType(m, node)));
    }
    if (none.length > 0) out.push({ t: "none" });
    return out.length === 1 ? out[0] : { t: "union", of: out };
  }
  if (t.isLiteral() || f & ts.TypeFlags.BooleanLiteral) {
    const v = literalValue(t);
    if (v === undefined) refuse("unsupported", node, `${checker.typeToString(t)} is not a safe integer, a string or a boolean`);
    return { t: "literal", of: [v] };
  }
  if (f & ts.TypeFlags.BooleanLike) return { t: "bool" };
  if (f & ts.TypeFlags.NumberLike) return { t: "int", name: "number" };
  if (f & ts.TypeFlags.StringLike) return { t: "str" };
  if (isNone(t)) return { t: "none" };
  const args = t.flags & ts.TypeFlags.Object && t.objectFlags & ts.ObjectFlags.Reference ? checker.getTypeArguments(t) : [];
  if (checker.isTupleType(t)) {
    const elems = args.map((a) => irType(a, node));
    return { t: "seq", of: elems.length === 1 ? elems[0] : { t: "union", of: elems } };
  }
  if (checker.isArrayType(t)) return { t: "seq", of: elementType(args[0], node, "an array"), name: "Array" };
  const name = t.getSymbol()?.name;
  if (name === "Set" || name === "ReadonlySet") {
    const of = elementType(args[0], node, "a Set");
    if (!byValue(args[0])) refuse("unsupported", node, "a Set may hold numbers, strings and booleans only: it compares the rest by reference");
    return { t: "set", of, name };
  }
  if (name === "Map" || name === "ReadonlyMap") {
    const [key, value] = [elementType(args[0], node, "a Map"), elementType(args[1], node, "a Map")];
    if (!byValue(args[0])) refuse("unsupported", node, "a Map's keys may be numbers, strings and booleans only: it compares the rest by reference");
    return { t: "map", key, value, name };
  }
  return refuse("unsupported", node, `${checker.typeToString(t)} has no values a checker can give it`);
}
function elementType(t, node, what) {
  if (t === undefined || t.flags & (ts.TypeFlags.Unknown | ts.TypeFlags.Any | ts.TypeFlags.Never)) refuse("missing-type", node, `${what} says nothing of what it holds: write its type, as new Set<string>()`);
  return irType(t, node);
}

/** The values of a type, or undefined where it has too many to call with. */
function valuesOf(t) {
  if (t.isUnion()) {
    const parts = t.types.map(valuesOf);
    return parts.includes(undefined) ? undefined : [...new Set(parts.flat())];
  }
  if (isNone(t)) return [null];
  const v = literalValue(t);
  return v === undefined ? undefined : [v];
}

// ---------------------------------------------------------------------------
// What the module holds
// ---------------------------------------------------------------------------

const refusals = []; // of the file: each model carries them
const bindings = []; // { sym, name, node, value }
const functions = [];
const classes = [];
let assertSymbol;
const imported = new Map(); // symbol -> { from, q }: the module and the qualified name of what it gives

for (const s of sf.statements) {
  try {
    if (ts.isImportDeclaration(s)) {
      const from = s.moduleSpecifier.text;
      const c = s.importClause;
      if (c?.isTypeOnly) continue;
      if (c === undefined) refuse("unsupported", s, `import "${from}" runs that module at import`);
      if (ASSERT_MODULES.has(from)) {
        const local = c.name ?? (c.namedBindings && ts.isNamespaceImport(c.namedBindings) ? c.namedBindings.name : undefined);
        if (local === undefined || (c.name && c.namedBindings)) refuse("unsupported", s, `imports ${from}: assert comes as import assert from "node:assert"`);
        assertSymbol = symbolOf(local);
      } else {
        // a module tanny does not read: what it gives is called, as a library
        if (c.name) imported.set(symbolOf(c.name), { from, q: `${from}.default` });
        if (c.namedBindings && ts.isNamespaceImport(c.namedBindings)) imported.set(symbolOf(c.namedBindings.name), { from, q: from });
        for (const e of c.namedBindings && ts.isNamedImports(c.namedBindings) ? c.namedBindings.elements : []) {
          if (!e.isTypeOnly) imported.set(symbolOf(e.name), { from, q: `${from}.${(e.propertyName ?? e.name).text}` });
        }
      }
    } else if (ts.isTypeAliasDeclaration(s) || ts.isInterfaceDeclaration(s) || ts.isEmptyStatement(s) || (ts.isModuleDeclaration(s) && ts.isStringLiteral(s.name) && s.modifiers?.some((m) => m.kind === ts.SyntaxKind.DeclareKeyword))) {
      continue;
    } else if (ts.isVariableStatement(s)) {
      const flags = s.declarationList.flags;
      for (const d of s.declarationList.declarations) {
        if (!(flags & (ts.NodeFlags.Let | ts.NodeFlags.Const))) refuse("unsupported", d, "var is not supported; use let or const");
        if (!ts.isIdentifier(d.name)) refuse("unsupported", d, "a destructuring binding is not supported");
        if (d.initializer === undefined) refuse("no-init", d, `${d.name.text} has no initial value`);
        bindings.push({ sym: symbolOf(d.name), name: d.name.text, node: d, init: d.initializer });
      }
    } else if (ts.isFunctionDeclaration(s)) {
      if (s.body === undefined || s.name === undefined) refuse("unsupported", s, "a function with no body or no name is not supported");
      if (s.asteriskToken || s.modifiers?.some((m) => m.kind === ts.SyntaxKind.AsyncKeyword)) refuse("unsupported", s, "an async or generator function is not supported");
      if (s.typeParameters) refuse("unsupported", s, "a generic function is not supported");
      if (!exported(s) || s.modifiers?.some((m) => m.kind === ts.SyntaxKind.DefaultKeyword)) {
        refuse("unsupported", s, `${s.name.text} is not exported: a module's actions are its exported functions, and a helper is not read yet`);
      }
      functions.push(s);
    } else if (ts.isClassDeclaration(s)) {
      if (!exported(s) || s.name === undefined) refuse("unsupported", s, "a class that is not exported, or has no name, is not read");
      classes.push(s);
    } else {
      refuse("unsupported", s, `${ts.SyntaxKind[s.kind]} runs at import, or is not plain code`);
    }
  } catch (e) {
    if (!(e instanceof Refusal)) throw e;
    refusals.push(e);
  }
}

/** The binding a write or a receiver is of: `free` of `free -= 1`, `held` of `held.add(x)`, `this.held` of `this.held.add(x)`. */
function rootSymbol(e) {
  e = skip(e);
  if (ts.isIdentifier(e)) return symbolOf(e);
  if (ts.isPropertyAccessExpression(e)) return e.expression.kind === ts.SyntaxKind.ThisKeyword ? symbolOf(e.name) : rootSymbol(e.expression);
  if (ts.isElementAccessExpression(e)) return rootSymbol(e.expression);
  return undefined;
}

/** The symbols that a function or method writes, or changes in place. */
const written = new Map(); // symbol -> where it is first written
function writes(node) {
  const mark = (e) => {
    const s = rootSymbol(e);
    if (s && !written.has(s)) written.set(s, e);
  };
  if (ts.isBinaryExpression(node) && node.operatorToken.kind >= ts.SyntaxKind.FirstAssignment && node.operatorToken.kind <= ts.SyntaxKind.LastAssignment) mark(node.left);
  else if ((ts.isPrefixUnaryExpression(node) || ts.isPostfixUnaryExpression(node)) && [ts.SyntaxKind.PlusPlusToken, ts.SyntaxKind.MinusMinusToken].includes(node.operator)) mark(node.operand);
  else if (ts.isDeleteExpression(node)) mark(node.expression);
  else if (ts.isCallExpression(node) && ts.isPropertyAccessExpression(node.expression) && MUTATORS.has(node.expression.name.text)) mark(node.expression.expression);
  ts.forEachChild(node, writes);
}
for (const f of functions) writes(f.body);
for (const c of classes) for (const m of c.members) if (ts.isMethodDeclaration(m) && m.body) writes(m.body);

// The values the module writes out: a number, a string, a boolean, undefined,
// an array, a Set or a Map of them, or a constant that is one.
const valued = new Map();
function valueOf(e) {
  e = skip(e);
  if (ts.isNumericLiteral(e)) {
    if (!Number.isSafeInteger(Number(e.text))) refuse("unsupported", e, `${e.getText(sf)} is not an integer a checker holds`);
    return Number(e.text);
  }
  if (ts.isPrefixUnaryExpression(e) && e.operator === ts.SyntaxKind.MinusToken && ts.isNumericLiteral(e.operand)) return -valueOf(e.operand);
  if (ts.isStringLiteral(e) || ts.isNoSubstitutionTemplateLiteral(e)) return e.text;
  if (e.kind === ts.SyntaxKind.TrueKeyword) return true;
  if (e.kind === ts.SyntaxKind.FalseKeyword) return false;
  if (ts.isIdentifier(e) && e.text === "undefined") return null;
  if (ts.isArrayLiteralExpression(e)) {
    if (isCopy(e)) return { seq: itemsOf(e.elements[0].expression, ["seq", "set"]) };
    return { seq: e.elements.map((x) => valueOf(x)) };
  }
  if (isCopy(e)) {
    // structuredClone(x): a copy of whatever x holds
    const v = sourceOf(e.arguments[0]);
    return JSON.parse(JSON.stringify(v));
  }
  if (ts.isNewExpression(e) && ts.isIdentifier(e.expression) && ["Set", "Map"].includes(e.expression.text) && e.arguments?.length === 1 && ts.isIdentifier(skip(e.arguments[0]))) {
    const kind = e.expression.text.toLowerCase();
    const items = itemsOf(e.arguments[0], kind === "set" ? ["seq", "set"] : ["map"]);
    return { [kind]: kind === "set" ? dedup(items) : items };
  }
  if (ts.isNewExpression(e) && ts.isIdentifier(e.expression) && ["Set", "Map"].includes(e.expression.text)) {
    const items = e.arguments?.length ? (ts.isArrayLiteralExpression(skip(e.arguments[0])) ? skip(e.arguments[0]).elements : refuse("unsupported", e, `${e.expression.text} of something but an array written out`)) : [];
    if (e.arguments?.length > 1) refuse("unsupported", e, "too many arguments");
    if (e.expression.text === "Set") return { set: dedup(items.map((x) => valueOf(x))) };
    const entries = items.map((p) => {
      const pair = skip(p);
      if (!ts.isArrayLiteralExpression(pair) || pair.elements.length !== 2) refuse("unsupported", p, "a Map entry is [key, value]");
      return pair.elements.map((x) => valueOf(x));
    });
    // a key written twice keeps its last value, as JavaScript does
    const last = new Map(entries.map(([k, v]) => [JSON.stringify(k), [k, v]]));
    return { map: [...last.values()] };
  }
  if (ts.isIdentifier(e)) {
    const b = bindings.find((x) => x.sym === symbolOf(e));
    if (b) {
      const v = boundValue(b);
      // JavaScript shares a collection between the names bound to it
      if (v !== null && typeof v === "object") refuse("unsupported", e, `${e.text} is a collection that a second name would share: copy it with [...${e.text}], new Set(${e.text}), new Map(${e.text}) or structuredClone(${e.text})`);
      return v;
    }
  }
  return refuse("unsupported", e, `${words(e)} is not a value written out: a number, a string, a boolean, undefined, or an array, Set or Map of them`);
}
const dedup = (values) => [...new Set(values.map((v) => JSON.stringify(v)))].map((v) => JSON.parse(v));

/** `[...x]` or `structuredClone(x)`: a copy, which shares nothing with x. */
function isCopy(e) {
  if (ts.isArrayLiteralExpression(e)) return e.elements.length === 1 && ts.isSpreadElement(e.elements[0]) && ts.isIdentifier(skip(e.elements[0].expression));
  return ts.isCallExpression(e) && ts.isIdentifier(e.expression) && e.expression.text === "structuredClone" && e.arguments.length === 1 && ts.isIdentifier(skip(e.arguments[0]));
}

/** The value of the module binding x that a copy is taken of: as the module writes it out, so x may not change before the copy is taken. */
let importing = true;
function sourceOf(x) {
  x = skip(x);
  const b = ts.isIdentifier(x) ? bindings.find((y) => y.sym === symbolOf(x)) : undefined;
  if (!b) refuse("unsupported", x, `${words(x)} is not a state or a constant of this module to take a copy of`);
  if (importing && b.node.end > x.pos && !ts.findAncestor(x, ts.isClassLike)) refuse("unsupported", x, `${x.text} is declared after the copy of it`);
  if (!importing && written.has(b.sym)) refuse("unsupported", x, `${x.text} changes: a copy of it is taken at import only`);
  return boundValue(b);
}

/** The items a copy of collection x of one of these kinds holds, which are numbers, strings and booleans, as a copy of a collection of collections would share them. */
function itemsOf(x, kinds) {
  const v = sourceOf(x);
  const kind = kinds.find((k) => v !== null && typeof v === "object" && v[k] !== undefined);
  if (!kind) refuse("unsupported", x, `a copy of ${words(x)} is not of ${kinds.join(" or ")}`);
  const items = v[kind];
  if (items.flat(2).some((i) => i !== null && typeof i === "object")) refuse("unsupported", x, `a copy of ${words(x)} would share the collections it holds: use structuredClone`);
  return items;
}

function boundValue(b) {
  if (!valued.has(b)) {
    valued.set(b, undefined);
    valued.set(b, valueOf(b.init));
  }
  return valued.get(b);
}

// what the module runs at import is the values it writes out, and nothing else
for (const b of bindings) {
  try {
    boundValue(b);
  } catch (e) {
    if (!(e instanceof Refusal)) throw e;
    refusals.push(e);
  }
}
importing = false;

/** The IR type of a binding or field: its declared type, and its value's kind where that is written wider. */
function typeOfDeclared(node, name) {
  const t = checker.getTypeAtLocation(name);
  return irType(ts.isVariableDeclaration(node) || ts.isPropertyDeclaration(node) ? checker.getBaseTypeOfLiteralType(t) : t, node);
}

// ---------------------------------------------------------------------------
// Lowering: expressions and statements
// ---------------------------------------------------------------------------

/** What a body reads and writes: `vars` the state by symbol, `consts` the constants by symbol. */
class Body {
  constructor(model, action) {
    this.model = model;
    this.action = action;
    this.params = new Map();
    this.locals = new Map();
    this.taken = new Set();
  }

  typeOf(node) {
    const t = checker.getTypeAtLocation(node);
    if (t.flags & ts.TypeFlags.Never) {
      const s = symbolOf(node);
      if (s) return checker.getNonNullableType(checker.getTypeOfSymbol(s));
    }
    return t;
  }
  kind(node) {
    return kindOf(this.typeOf(node));
  }

  /** What `node` names, if a name of the state, a constant, a parameter or a local: { k, name, sym }. */
  ref(node) {
    node = skip(node);
    let sym;
    if (ts.isIdentifier(node)) sym = symbolOf(node);
    else if (ts.isPropertyAccessExpression(node) && node.expression.kind === ts.SyntaxKind.ThisKeyword && this.model.cls) sym = symbolOf(node.name);
    else return undefined;
    if (sym === undefined) return undefined;
    if (this.params.has(sym)) return { k: "param", name: this.params.get(sym), sym };
    if (this.locals.has(sym)) return { k: "local", name: this.locals.get(sym), sym };
    if (this.model.vars.has(sym)) return { k: "var", name: this.model.vars.get(sym), sym };
    if (this.model.consts.has(sym)) {
      this.model.used.add(sym);
      return { k: "const", name: this.model.consts.get(sym), sym };
    }
    if (bindings.some((b) => b.sym === sym)) refuse("unsupported", node, `${words(node)} is module state${this.model.cls ? ", which a method may not touch" : ""}`);
    return undefined;
  }

  expr(node, collection = false) {
    node = skip(node);
    if (ts.isNumericLiteral(node) || ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node) || node.kind === ts.SyntaxKind.TrueKeyword || node.kind === ts.SyntaxKind.FalseKeyword) return lit(valueOf(node));
    if (ts.isPrefixUnaryExpression(node)) {
      if (node.operator === ts.SyntaxKind.ExclamationToken) return op("not", this.boolean(node.operand));
      if (node.operator === ts.SyntaxKind.MinusToken) return ts.isNumericLiteral(node.operand) ? lit(valueOf(node)) : op("int.neg", this.int(node.operand));
    }
    const r = this.ref(node);
    if (r) {
      if (!collection && COLLECTIONS.has(this.kind(node))) refuse("unsupported", node, `${words(node)} is used as a value: a ${this.kind(node)} may be read and changed only by a method, and not shared`);
      return { k: r.k, name: r.name };
    }
    if (ts.isIdentifier(node) && node.text === "undefined") return lit(null);
    if (ts.isIdentifier(node)) refuse(symbolOf(node) ? "unsupported" : "unknown-name", node, `${node.text} is not a parameter, a local, state or a constant of this module`);
    if (ts.isNewExpression(node) || isCopy(node)) {
      const v = valueOf(node);
      return v.seq !== undefined ? { k: "seq", items: v.seq.map(lit) } : v.set !== undefined ? { k: "set", items: v.set.map(lit) } : { k: "map", entries: v.map.map((kv) => kv.map(lit)) };
    }
    if (ts.isArrayLiteralExpression(node)) return { k: "seq", items: node.elements.map((e) => this.expr(e)) };
    if (ts.isPropertyAccessExpression(node)) return this.property(node);
    if (ts.isConditionalExpression(node)) return { k: "if", cond: this.boolean(node.condition), then: this.expr(node.whenTrue), else: this.expr(node.whenFalse) };
    if (ts.isBinaryExpression(node)) return this.binary(node);
    if (ts.isCallExpression(node)) return this.call(node);
    return refuse("unsupported", node, `${ts.SyntaxKind[node.kind]} is not supported in an expression`);
  }

  /** A library call is refused for its own reasons first: where nothing says what it returns, its type is no reason. */
  resolved(node) {
    const call = skip(node);
    const of = ts.isCallExpression(call) ? this.library(call.expression) : undefined;
    if (of) this.libraryCall(call, of);
  }

  boolean(node) {
    this.resolved(node);
    if (this.kind(node) !== "bool") refuse("unsupported", node, `${words(node)} is not a boolean: JavaScript reads it as true or false by its truth, which is not read; write a comparison`);
    return this.expr(node);
  }
  int(node) {
    this.resolved(node);
    if (this.kind(node) !== "int") refuse("unsupported", node, `${words(node)} is not a number`);
    return this.expr(node);
  }

  property(node) {
    const name = node.name.text;
    const recv = node.expression;
    if (recv.kind === ts.SyntaxKind.ThisKeyword) refuse("unsupported", node, `${name} is not a field of this class that a method may use`);
    const kind = this.kind(recv);
    if (name === "size" && kind === "set") return op("set.card", this.expr(recv, true));
    if (name === "size" && kind === "map") return op("map.len", this.expr(recv, true));
    if (name === "length" && kind === "seq") return op("seq.len", this.expr(recv, true));
    return refuse("unsupported", node, `${words(node)} is not supported`);
  }

  binary(node) {
    const t = node.operatorToken.kind;
    const K = ts.SyntaxKind;
    const [l, r] = [node.left, node.right];
    switch (t) {
      case K.AmpersandAmpersandToken:
        return op("and", this.boolean(l), this.boolean(r));
      case K.BarBarToken:
        return op("or", this.boolean(l), this.boolean(r));
      case K.EqualsEqualsEqualsToken:
      case K.ExclamationEqualsEqualsToken: {
        if (!byValue(this.typeOf(l)) || !byValue(this.typeOf(r))) refuse("unsupported", node, "=== compares an array, Set or Map by reference, which is not read");
        return op(t === K.EqualsEqualsEqualsToken ? "eq" : "ne", this.expr(l), this.expr(r));
      }
      case K.LessThanToken:
        return op("int.lt", this.int(l), this.int(r));
      case K.LessThanEqualsToken:
        return op("int.le", this.int(l), this.int(r));
      case K.GreaterThanToken:
        return op("int.gt", this.int(l), this.int(r));
      case K.GreaterThanEqualsToken:
        return op("int.ge", this.int(l), this.int(r));
      case K.PlusToken:
        return arith("int.add", this.int(l), this.int(r));
      case K.MinusToken:
        return arith("int.sub", this.int(l), this.int(r));
      case K.AsteriskToken:
        return arith("int.mul", this.int(l), this.int(r));
      case K.PercentToken: {
        const d = skip(r);
        if (!ts.isNumericLiteral(d) || Number(d.text) === 0) refuse("unsupported", node, "% is read with a divisor that is a number written out, and not 0");
        return op("int.rem_trunc", this.int(l), this.int(r));
      }
      default:
        return refuse("unsupported", node, `${node.operatorToken.getText(sf)} is not supported`);
    }
  }

  /** The module and the qualified name of the library function `e` names, as `{ from: "node:path", q: "node:path.join" }`. */
  library(e) {
    e = skip(e);
    if (ts.isIdentifier(e)) return imported.get(symbolOf(e));
    const of = ts.isPropertyAccessExpression(e) ? this.library(e.expression) : undefined;
    return of && { from: of.from, q: `${of.q}.${e.name.text}` };
  }

  /** A call to code tanny does not read: any value of its result, when it changes nothing. */
  libraryCall(node, { from, q }) {
    const sig = checker.getResolvedSignature(node);
    const ret = sig?.declaration && checker.getReturnTypeOfSignature(sig);
    if (!ret || ret.flags & (ts.TypeFlags.Any | ts.TypeFlags.Unknown)) {
      refuse("unsupported", node, `${q} is not read, and nothing says what it returns or changes: declare it above its import, as declare module "${from}" { export function f(x: number): boolean; }`);
    }
    const declared = sig.declaration.getSourceFile();
    if (!declared.isDeclarationFile && declared !== sf) {
      refuse("unsupported", node, `${q} is code of your own in ${path.basename(declared.fileName)}, which is not read yet: declare it above its import, as declare module "${from}" { export function f(x: number): boolean; }`);
    }
    const params = sig.declaration.parameters;
    if (params.some((p) => p.questionToken || p.dotDotDotToken || p.initializer) || params.length !== node.arguments.length) {
      refuse("bad-arity", node, `${q} is called with the ${params.length} arguments it declares, and none optional or rest`);
    }
    node.arguments.forEach((a, i) => {
      const t = checker.getTypeAtLocation(params[i].type ?? params[i]);
      if (!byValue(checker.getTypeAtLocation(a)) || !byValue(t)) refuse("unsupported", a, `${words(a)} is given to ${q}, which may change a list, Set or Map it is given`);
    });
    const values = valuesOf(ret);
    if (values === undefined) {
      refuse("missing-domain", node, `${q} returns ${checker.typeToString(ret)}, which has no values to choose from: declare it as 0 | 1 | 2, or boolean`);
    }
    const args = node.arguments.map((a) => this.expr(a));
    const fn = { name: q.split(".").pop(), qualname: q, params: params.map((p) => ({ name: p.name.text, type: irType(checker.getTypeAtLocation(p.type ?? p), p), wheres: [] })), returns: irType(ret, node), return_wheres: [], requires: [], ensures: [], body: null, opaque: true, at: place(sig.declaration) };
    const from_ = `${path.basename(declared.fileName)} line ${declared.getLineAndCharacterOfPosition(sig.declaration.getStart()).line + 1}`;
    this.model.library.set(q, { fn, values, at: place(node), from: from_ });
    return { k: "apply", function: q, args };
  }

  call(node) {
    const of = this.library(node.expression);
    if (of !== undefined) return this.libraryCall(node, of);
    const f = skip(node.expression);
    if (ts.isPropertyAccessExpression(f)) {
      const name = f.name.text;
      const recv = f.expression;
      if (ts.isIdentifier(recv) && recv.text === "Math" && !symbolOf(recv)?.declarations?.some((d) => d.getSourceFile() === sf)) {
        if (name === "abs" && node.arguments.length === 1) return op("int.abs", this.int(node.arguments[0]));
        if ((name === "min" || name === "max") && node.arguments.length === 2) return op(`int.${name}`, ...node.arguments.map((a) => this.int(a)));
      } else if (recv.kind !== ts.SyntaxKind.ThisKeyword) {
        const kind = this.kind(recv);
        const args = node.arguments;
        if (kind === "set" && name === "has" && args.length === 1) return op("set.contains", this.expr(recv, true), this.expr(args[0]));
        if (kind === "map" && name === "has" && args.length === 1) return op("map.has", this.expr(recv, true), this.expr(args[0]));
        if (kind === "map" && name === "get" && args.length === 1) return op("map.get_or", this.expr(recv, true), this.expr(args[0]), lit(null));
        if (kind === "seq" && name === "includes" && args.length === 1) return op("seq.contains", this.expr(recv, true), this.expr(args[0]));
      }
    }
    return refuse("unsupported", node, `the call ${words(node)} is not supported here`);
  }

  // ---- statements

  /** The variable a write is to, and whether it holds a collection. */
  target(node) {
    const r = this.ref(node);
    if (r === undefined || (r.k !== "var" && r.k !== "local")) refuse("unsupported", node, `${words(node)} is not state or a local that this function may assign`);
    return r;
  }

  block(node) {
    return ts.isBlock(node) ? node.statements.flatMap((s) => this.stmt(s)) : this.stmt(node);
  }

  stmt(node) {
    if (ts.isEmptyStatement(node)) return [];
    if (ts.isBlock(node)) return this.block(node);
    if (ts.isReturnStatement(node)) {
      if (node.expression) refuse("unsupported", node, "an action that returns a value is not supported");
      return [{ k: "return" }];
    }
    if (ts.isThrowStatement(node)) return [{ k: "assert", cond: lit(false), at: place(node) }];
    if (ts.isIfStatement(node)) {
      return [{ k: "if", cond: this.boolean(node.expression), then: this.block(node.thenStatement), else: node.elseStatement ? this.block(node.elseStatement) : [] }];
    }
    if (ts.isVariableStatement(node)) return node.declarationList.declarations.flatMap((d) => this.local(d));
    if (ts.isExpressionStatement(node)) return this.effect(skip(node.expression), node);
    return refuse("unsupported", node, `${ts.SyntaxKind[node.kind]} is not supported in a body`);
  }

  local(d) {
    if (!ts.isIdentifier(d.name) || d.initializer === undefined) refuse("unsupported", d, "a local is declared with a name and an initial value");
    const sym = symbolOf(d.name);
    if (COLLECTIONS.has(this.kind(d.name))) refuse("unsupported", d, `a local ${d.name.text} would hold a collection that the state shares`);
    const value = this.expr(d.initializer);
    let name = d.name.text;
    while (this.taken.has(name)) name += "'";
    this.taken.add(name);
    this.locals.set(sym, name);
    return [{ k: "assign", local: name, value }];
  }

  effect(e, node) {
    if (ts.isBinaryExpression(e)) {
      const K = ts.SyntaxKind;
      const t = e.operatorToken.kind;
      if (t === K.EqualsToken) {
        const to = this.target(e.left);
        const fresh = ts.isArrayLiteralExpression(skip(e.right)) || ts.isNewExpression(skip(e.right)) || isCopy(skip(e.right));
        if (COLLECTIONS.has(this.kind(e.left)) && !fresh) refuse("unsupported", node, `${words(e.right)} would be shared with ${words(e.left)}: assign a collection written out`);
        return [{ k: "assign", [to.k]: to.name, value: this.expr(e.right) }];
      }
      const compound = { [K.PlusEqualsToken]: "int.add", [K.MinusEqualsToken]: "int.sub", [K.AsteriskEqualsToken]: "int.mul" }[t];
      if (compound) {
        const to = this.target(e.left);
        return [{ k: "assign", [to.k]: to.name, value: arith(compound, this.int(e.left), this.int(e.right)) }];
      }
    }
    if ((ts.isPrefixUnaryExpression(e) || ts.isPostfixUnaryExpression(e)) && [ts.SyntaxKind.PlusPlusToken, ts.SyntaxKind.MinusMinusToken].includes(e.operator)) {
      const to = this.target(e.operand);
      return [{ k: "assign", [to.k]: to.name, value: arith(e.operator === ts.SyntaxKind.PlusPlusToken ? "int.add" : "int.sub", this.int(e.operand), lit(1)) }];
    }
    if (ts.isCallExpression(e)) {
      const f = skip(e.expression);
      const of = this.library(f);
      if (of) refuse("unsupported", node, `${of.q} is called for its effect, which is not read: a call to code tanny does not read gives a value`);
      if (ts.isIdentifier(f) && assertSymbol && symbolOf(f) === assertSymbol) return this.asserted(e, node);
      if (ts.isPropertyAccessExpression(f)) {
        const name = f.name.text;
        if (ts.isIdentifier(f.expression) && assertSymbol && symbolOf(f.expression) === assertSymbol && name === "ok") return this.asserted(e, node);
        const kind = this.kind(f.expression);
        if (COLLECTIONS.has(kind) && MUTATORS.has(name)) return this.mutation(e, f, kind, name, node);
      }
    }
    return refuse("unsupported", node, `the statement ${words(node)} is not supported`);
  }

  asserted(e, node) {
    if (e.arguments.length !== 1) refuse("bad-arity", node, "assert takes a condition, and no message: a message is not read");
    return [{ k: "assert", cond: this.boolean(e.arguments[0]), at: place(node) }];
  }

  /** `held.add(x)`: the variable now holds the collection the method makes of it. */
  mutation(e, f, kind, name, node) {
    const to = this.ref(f.expression);
    if (to === undefined || to.k !== "var") refuse("unsupported", node, `${words(f.expression)} is not state that this function may change`);
    const self = { k: "var", name: to.name };
    const args = e.arguments.map((a) => this.expr(a));
    const [empty] = { set: [{ k: "set", items: [] }], map: [{ k: "map", entries: [] }], seq: [{ k: "seq", items: [] }] }[kind];
    const assign = (value) => [{ k: "assign", var: to.name, value }];
    const arity = (n) => args.length === n || refuse("bad-arity", node, `${name} takes ${n} argument${n === 1 ? "" : "s"}`);
    if (name === "clear" && arity(0)) return assign(empty);
    if (kind === "set" && name === "add" && arity(1)) return assign(op("set.insert", self, args[0]));
    if (kind === "set" && name === "delete" && arity(1)) return assign(op("set.discard", self, args[0]));
    if (kind === "map" && name === "set" && arity(2)) return assign(op("map.put", self, ...args));
    if (kind === "map" && name === "delete" && arity(1)) return assign(op("map.remove", self, args[0]));
    if (kind === "seq" && name === "push" && arity(1)) return assign(op("seq.append", self, args[0]));
    // pop of an empty array is undefined, and no failure
    if (kind === "seq" && name === "pop" && arity(0)) return [{ k: "if", cond: op("int.gt", op("seq.len", self), lit(0)), then: assign(op("seq.drop_last", self)), else: [] }];
    return refuse("unsupported", node, `${words(node)} is not supported: ${name} of ${kind === "seq" ? "an array" : kind === "set" ? "a Set" : "a Map"}`);
  }
}

const assigned = (stmts) =>
  stmts.flatMap((s) => (s.k === "assign" && s.var !== undefined ? [s.var] : s.k === "if" ? assigned([...s.then, ...s.else]) : []));

// ---------------------------------------------------------------------------
// A model: the module's functions, or a class
// ---------------------------------------------------------------------------

const valueText = (v) => (v === null ? "undefined" : typeof v === "object" ? JSON.stringify(v) : JSON.stringify(v));
const shown = (vs) => `{${vs.map(valueText).join(", ")}}`;

/** The values of a parameter that the function's first guard gives: `if (!USERS.includes(who)) return`. */
function guarded(fn, param, model) {
  let test;
  const first = fn.body.statements[0];
  if (first && ts.isIfStatement(first) && !first.elseStatement) {
    const s = ts.isBlock(first.thenStatement) ? first.thenStatement.statements : [first.thenStatement];
    if (s.length === 1 && ts.isReturnStatement(s[0]) && !s[0].expression) test = skip(first.expression);
  }
  while (test && ts.isBinaryExpression(test) && test.operatorToken.kind === ts.SyntaxKind.BarBarToken) test = skip(test.left);
  if (!test || !ts.isPrefixUnaryExpression(test) || test.operator !== ts.SyntaxKind.ExclamationToken) return undefined;
  const call = skip(test.operand);
  if (!ts.isCallExpression(call) || !ts.isPropertyAccessExpression(call.expression) || call.arguments.length !== 1) return undefined;
  const [over, name, arg] = [skip(call.expression.expression), call.expression.name.text, skip(call.arguments[0])];
  if (!(name === "includes" || name === "has") || !ts.isIdentifier(arg) || symbolOf(arg) !== symbolOf(param.name) || !ts.isIdentifier(over)) return undefined;
  const sym = symbolOf(over);
  const b = bindings.find((x) => x.sym === sym) ?? model.fieldBinding(sym);
  if (!b) return undefined;
  if (written.has(sym)) return { written: b.name, at: written.get(sym) };
  const v = boundValue(b);
  const items = v?.seq ?? v?.set;
  const kinds = new Set(items?.map((x) => typeof x));
  if (!items || kinds.size !== 1 || !(kinds.has("number") || kinds.has("string"))) return undefined;
  return { values: [...new Set(items)], at: first, over: b.name };
}

class Model {
  constructor(name, cls) {
    this.name = name;
    this.cls = cls;
    this.vars = new Map(); // symbol -> name
    this.consts = new Map();
    this.used = new Set();
    this.fields = []; // { sym, name, node, init }
    this.actions = [];
    this.library = new Map(); // qualified name -> { fn, values, at } of each library function it calls
    this.info = { constants: [], states: [], actions: [] };
  }
  fieldBinding(sym) {
    return this.fields.find((b) => b.sym === sym);
  }
}

function build(model, members, refused) {
  const diagnostics = [];
  const doc = { spec: undefined, model: undefined };
  const fail = (e) => {
    diagnostics.push({ code: e.code, severity: "error", at: place(e.node), message: e.message });
  };
  try {
    for (const r of refused) throw r;
    const spec = { name: model.name, qualname: `${stem}.${model.name}`, at: place(model.cls ?? sf.statements[0] ?? sf), constants: [], variables: [], init: [], clauses: [], operators: [], actions: [], refinements: [] };
    const domains = [];
    const constants = [];
    const info = model.info;

    // state and constants
    const holders = model.cls ? model.fields : bindings;
    for (const b of holders) {
      if (model.cls) {
        // a field is state where a method writes it
        if (written.has(b.sym)) model.vars.set(b.sym, b.name);
        else model.consts.set(b.sym, b.name);
      } else if (written.has(b.sym)) model.vars.set(b.sym, b.name);
      else model.consts.set(b.sym, b.name);
    }
    if (model.cls) {
      for (const b of bindings) if (!written.has(b.sym)) model.consts.set(b.sym, b.name);
      const clash = [...model.fields.map((f) => f.name)].find((n) => bindings.some((b) => b.name === n));
      if (clash) refuse("unsupported", model.cls, `${clash} is a field and a module constant`);
    }
    for (const b of holders) {
      const value = boundValue(b);
      const type = typeOfDeclared(b.node, b.node.name);
      if (model.vars.has(b.sym)) {
        spec.variables.push({ name: b.name, type, ghost: false, wheres: [], at: place(b.node) });
        spec.init.push({ expr: op("eq", { k: "var", name: b.name }, lit(value)), at: place(b.node) });
        info.states.push(`state ${b.name} = ${words(b.init)}`);
      }
    }
    const holding = () => [...holders, ...(model.cls ? bindings : [])].filter((b) => model.consts.has(b.sym));

    for (const f of members) {
      const action = { name: f.name.text, params: [], returns: { t: "none" }, return_wheres: [], requires: [], pred: null, ensures: [], frame: [], body: [], at: place(f.name) };
      const body = new Body(model, action);
      const shows = { sig: [], domains: [] };
      for (const p of f.parameters) {
        if (!ts.isIdentifier(p.name) || p.initializer || p.questionToken || p.dotDotDotToken) refuse("unsupported", p, "a parameter is a name, with no default, no ? and no ...");
        if (p.type === undefined) refuse("missing-type", p, `${f.name.text}.${p.name.text} has no type: write it, as ${p.name.text}: string`);
        const t = checker.getTypeAtLocation(p.type);
        const type = irType(t, p);
        const sym = symbolOf(p.name);
        body.params.set(sym, p.name.text);
        body.taken.add(p.name.text);
        action.params.push({ name: p.name.text, type, wheres: [] });
        let values = valuesOf(t);
        let from = values && `the hint ${p.type.getText(sf)}`;
        let why = "";
        if (values === undefined) {
          const g = guarded(f, p, model);
          const kind = kindOf(t);
          if (g?.written) why = ` ${g.written} in its guard is state, written at ${file}:${lineOf(g.at)}.`;
          else if (g && g.values.every((v) => (kind === "int" ? typeof v === "number" : typeof v === "string"))) {
            values = g.values;
            from = `the guard at line ${lineOf(g.at)}`;
          }
        }
        if (values === undefined) {
          const guard = kindOf(t) === "int" ? "if (![1, 2].includes(n)) return" : 'if (!["a", "b"].includes(s)) return';
          refuse("missing-domain", f.name, `${f.name.text}.${p.name.text} has no domain: ${checker.typeToString(t)} has no values to call with.${why} Type it as ${p.name.text}: ${kindOf(t) === "int" ? "1 | 2" : '"a" | "b"'}, or begin ${f.name.text} with \`${guard}\``);
        }
        domains.push([`${model.name}.${f.name.text}.${p.name.text}`, values]);
        shows.sig.push(`${p.name.text}: ${p.type.getText(sf)}`);
        shows.domains.push(`${p.name.text} in ${shown(values)}, from ${from}`);
      }
      action.body = f.body.statements.flatMap((s) => body.stmt(s));
      action.frame = [...new Set(assigned(action.body))];
      spec.actions.push(action);
      info.actions.push({ f, shows, body: f.body.statements });
    }
    if (spec.actions.length === 0) refuse("no-actions", model.cls ?? sf.statements[0] ?? sf, `${model.name} has no exported function to call`);

    for (const b of holding()) {
      // a constant the model reads is one the spec declares
      if (![...model.used].includes(b.sym) && !(model.cls && model.fields.includes(b))) continue;
      const type = typeOfDeclared(b.node, b.node.name);
      spec.constants.push({ name: b.name, type, wheres: [], at: place(b.node), default: boundValue(b) });
      constants.push([b.name, boundValue(b)]);
      info.constants.push(`constant ${b.name} = ${words(b.init)}`);
    }
    doc.spec = spec;
    doc.model = {
      name: model.name,
      at: spec.at,
      spec: spec.qualname,
      contract: null,
      constants,
      domains,
      actions: spec.actions.map((a) => a.name),
      invariants: [],
      properties: [],
      symmetry: [],
      state_constraint: null,
      action_constraint: null,
      check_deadlock: false,
      by_contract: [...model.library.values()].map((l) => ({ function: l.fn.qualname, domains: [["return", l.values]] })),
      diagnostics: [],
    };
  } catch (e) {
    if (!(e instanceof Refusal)) throw e;
    fail(e);
    doc.model = { name: model.name, at: place(model.cls ?? sf.statements[0] ?? sf), spec: null, contract: null, constants: [], domains: [], actions: [], invariants: [], properties: [], symmetry: [], state_constraint: null, action_constraint: null, check_deadlock: false, diagnostics: [] };
  }
  return { ...doc, diagnostics };
}

// ---------------------------------------------------------------------------
// The document
// ---------------------------------------------------------------------------

const out = { temporal_ir: 0, language: "typescript", files: [file], specs: [], functions: [], models: [], diagnostics: [] };
const inferred = {};

const syntax = program.getSyntacticDiagnostics(sf);
if (syntax.length > 0) {
  for (const d of syntax) {
    const { line, character } = sf.getLineAndCharacterOfPosition(d.start ?? 0);
    out.diagnostics.push({ code: "syntax-error", severity: "error", at: [0, line + 1, character + 1], message: ts.flattenDiagnosticMessageText(d.messageText, "\n") });
  }
} else {
  const built = [];
  if (functions.length > 0 || classes.length === 0) {
    const m = new Model(stem, undefined);
    built.push([m, build(m, functions, refusals)]);
  }
  for (const c of classes) {
    const m = new Model(c.name.text, c);
    const fails = [...refusals];
    const members = [];
    const fields = [];
    try {
      if (c.heritageClauses || c.typeParameters || ts.getDecorators(c)?.length) refuse("unsupported", c, "a class with a base, type parameters or decorators is not supported");
      for (const mem of c.members) {
        const mods = ts.getCombinedModifierFlags(mem);
        if (ts.isPropertyDeclaration(mem)) {
          if (mods & ts.ModifierFlags.Static) refuse("unsupported", mem, "a static field is not supported");
          if (!ts.isIdentifier(mem.name)) refuse("unsupported", mem, "a field named by a computed or private name is not supported");
          if (mem.initializer === undefined) refuse("no-init", mem, `${mem.name.text} has no initial value: write it where it is declared`);
          fields.push({ sym: symbolOf(mem.name), name: mem.name.text, node: mem, init: mem.initializer });
        } else if (ts.isMethodDeclaration(mem)) {
          if (mods & (ts.ModifierFlags.Private | ts.ModifierFlags.Protected | ts.ModifierFlags.Static) || !ts.isIdentifier(mem.name) || !mem.body || mem.asteriskToken || mem.typeParameters || mem.modifiers?.some((x) => x.kind === ts.SyntaxKind.AsyncKeyword)) {
            refuse("unsupported", mem, "a method is public, with a name and a body, and not async: a private method is a helper, which is not read yet");
          }
          members.push(mem);
        } else if (ts.isSemicolonClassElement(mem)) {
          continue;
        } else {
          refuse("unsupported", mem, `${ts.SyntaxKind[mem.kind]} of a class is not supported: a field with its initial value, and public methods`);
        }
      }
    } catch (e) {
      if (!(e instanceof Refusal)) throw e;
      fails.push(e);
    }
    m.fields = fields;
    built.push([m, build(m, members, fails)]);
  }
  for (const [m, b] of built) {
    const at = out.diagnostics.length;
    out.diagnostics.push(...b.diagnostics);
    b.model.diagnostics = b.diagnostics.map((_, i) => at + i);
    for (const l of m.library.values()) if (!out.functions.some((f) => f.qualname === l.fn.qualname)) out.functions.push(l.fn);
    if (b.spec) out.specs.push(b.spec);
    out.models.push(b.model);
    if (b.spec) {
      let text = `${file}::${m.name} infers\n`;
      for (const line of [...m.info.constants, ...m.info.states]) text += `  ${line}\n`;
      for (const { f, shows, body } of m.info.actions) {
        text += `  action ${f.name.text}(${shows.sig.join(", ")}) at line ${lineOf(f.name)}\n`;
        for (const d of shows.domains) text += `    ${d}\n`;
        // the guards open the function: each an `if` that only returns or throws
        for (const s of body) {
          const only = ts.isIfStatement(s) && !s.elseStatement ? (ts.isBlock(s.thenStatement) ? s.thenStatement.statements : [s.thenStatement]) : [];
          const how = only.length === 1 ? (ts.isReturnStatement(only[0]) && !only[0].expression ? "return" : ts.isThrowStatement(only[0]) ? "throw" : undefined) : undefined;
          if (!how) break;
          text += `    guard line ${lineOf(s)}: ${how} if ${words(s.expression)}\n`;
        }
        const changes = (stmts) => {
          for (const s of stmts) {
            if (ts.isIfStatement(s)) {
              changes([s.thenStatement, ...(s.elseStatement ? [s.elseStatement] : [])].flatMap((x) => (ts.isBlock(x) ? [...x.statements] : [x])));
            } else if (ts.isBlock(s)) {
              changes(s.statements);
            } else if (ts.isExpressionStatement(s)) {
              const writing = [];
              const w = (n) => {
                if (ts.isBinaryExpression(n) && n.operatorToken.kind >= ts.SyntaxKind.FirstAssignment && n.operatorToken.kind <= ts.SyntaxKind.LastAssignment) writing.push(n.left);
                else if ((ts.isPrefixUnaryExpression(n) || ts.isPostfixUnaryExpression(n)) && [ts.SyntaxKind.PlusPlusToken, ts.SyntaxKind.MinusMinusToken].includes(n.operator)) writing.push(n.operand);
                else if (ts.isCallExpression(n) && ts.isPropertyAccessExpression(n.expression) && MUTATORS.has(n.expression.name.text)) writing.push(n.expression.expression);
                ts.forEachChild(n, w);
              };
              w(s.expression);
              if (writing.some((x) => m.vars.has(rootSymbol(x)))) text += `    update line ${lineOf(s)}: ${words(s)}\n`;
            }
          }
        };
        changes(body);
      }
      for (const { fn, values, from: declared } of m.library.values()) text += `  call ${fn.qualname} gives one of ${shown(values)}, from its declaration in ${declared}, trusted not to raise\n`;
      inferred[m.name] = text;
    }
  }
}

console.log(flags.includes("--inferred") ? JSON.stringify(inferred) : JSON.stringify(out));
process.exitCode = out.diagnostics.some((d) => d.severity === "error") ? 1 : 0;
