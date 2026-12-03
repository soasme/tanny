// tanny in WebAssembly gives what tanny gives: for each example and
// regression, the same verdicts and the same TLA+ as the native binary.
// Usage: node test.mjs path/to/tanny

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { check } from "./index.js";

const native = path.resolve(process.argv[2] ?? "../target/release/tanny");
const ROOT = path.resolve(import.meta.dirname, "..");
const DIRS = ["tests/temporal-typing/examples", "tests/regress"];

function tanny(args, cwd) {
  try {
    return JSON.parse(execFileSync(native, args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }));
  } catch (e) {
    return JSON.parse(e.stdout); // a FAIL or ERROR exits nonzero
  }
}

let models = 0;
for (const dir of DIRS) {
  for (const name of fs.readdirSync(path.join(ROOT, dir)).filter((f) => f.endsWith(".py")).sort()) {
    // the file alone, as WebAssembly has it: no module beside it to import
    const cwd = fs.mkdtempSync(path.join(os.tmpdir(), "tanny-"));
    fs.copyFileSync(path.join(ROOT, dir, name), path.join(cwd, name));
    const got = await check(fs.readFileSync(path.join(cwd, name), "utf8"), { file: name });
    const want = tanny(["check", "--json", name], cwd);
    const t = tanny(["translate", "--json", name], cwd);
    assert.deepEqual(got.verdicts, want.verdicts, `${dir}/${name}: verdicts`);
    assert.deepEqual(got.diagnostics, want.diagnostics, `${dir}/${name}: diagnostics`);
    assert.deepEqual(got.unread_errors, t.unread, `${dir}/${name}: unread`);
    assert.deepEqual(
      got.models.map(({ model, error, modules, cfg }) => ({ model, error, modules, cfg })),
      t.models.map(({ model, error, modules, cfg }) => ({ model, error, modules, cfg })),
      `${dir}/${name}: translation`,
    );
    fs.rmSync(cwd, { recursive: true });
    models += got.verdicts.length;
    console.log(`ok ${dir}/${name}: ${got.verdicts.map((v) => `${v.model} ${v.verdict}`).join(", ")}`);
  }
}
console.log(`${models} models, the same as tanny's`);
