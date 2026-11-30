// tanny in WebAssembly: its command line, Manyan linked in, run in a worker
// on Python files in memory. The verdicts are `tanny check --json`'s.

const node = typeof process === "object" && process.versions?.node;
const NodeWorker = node ? (await import("node:worker_threads")).Worker : null;
const WORKER = new URL("./worker.js", import.meta.url);
const STACK_MB = 64; // Manyan recurses as deep as the values it checks

let compiled;

async function load() {
  compiled ??= (async () => {
    const url = new URL("./tanny.wasm", import.meta.url);
    if (node) return WebAssembly.compile(await (await import("node:fs/promises")).readFile(url));
    const res = await fetch(url);
    if (!res.ok) throw new Error(`failed to load ${url}: HTTP ${res.status}`);
    return WebAssembly.compile(await res.arrayBuffer()); // whatever type the server gives it
  })();
  return compiled;
}

/** Run `tanny ...args` on `files` ({path: text}) in a worker of its own. */
export async function run(args, files, { signal } = {}) {
  const module = await load();
  signal?.throwIfAborted();
  const worker = node
    ? new NodeWorker(WORKER, { resourceLimits: { stackSizeMb: STACK_MB } })
    : new Worker(WORKER, { type: "module" });
  const on = (event, fn) => (node ? worker.on(event, fn) : worker.addEventListener(event, (e) => fn(e.data ?? e)));
  try {
    return await new Promise((resolve, reject) => {
      signal?.addEventListener("abort", () => reject(signal.reason), { once: true });
      on("message", (r) => (r.error ? reject(new Error(r.error)) : resolve(r)));
      on("error", (e) => reject(e instanceof Error ? e : new Error(e.message ?? String(e))));
      if (node) worker.on("exit", (code) => reject(new Error(`tanny's worker exited with ${code}`)));
      worker.postMessage({ module, args, files });
    });
  } finally {
    worker.terminate();
  }
}

async function json(args, files, options) {
  const r = await run(args, files, options);
  try {
    return JSON.parse(r.stdout);
  } catch {
    throw new Error(`tanny ${args[0]} (status ${r.status}): ${r.stderr || r.stdout}`);
  }
}

/**
 * The TLA+ of each Model in a Python file, as `tanny translate --json`:
 * `{unread_errors, models: [{model, error, modules, cfg, files}]}`.
 */
export async function translate(source, { file = "lesson.py", signal } = {}) {
  const t = await json(["translate", "--json", file], { [file]: source }, { signal });
  const models = t.models.map((m) =>
    m.error ? m : { ...m, files: { "Py.tla": t.prelude, ...Object.fromEntries(m.modules.map(([n, s]) => [`${n}.tla`, s])), "Main.cfg": m.cfg } },
  );
  return { unread_errors: t.unread, models };
}

/**
 * A verdict for each Model in a Python file, as `tanny check --json`, with
 * the file's translation: `{unread_errors, diagnostics, models, verdicts}`.
 */
export async function check(source, { file = "lesson.py", signal } = {}) {
  const translated = await translate(source, { file, signal });
  const c = await json(["check", "--json", file], { [file]: source }, { signal });
  return { ...translated, diagnostics: c.diagnostics, verdicts: c.verdicts };
}
