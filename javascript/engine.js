// One run of tanny's command line in this thread: a fresh instance of the
// module, on files in memory, its standard output read back.

import createTanny from "./tanny.mjs";

export async function runTanny(module, args, files) {
  const out = [];
  const err = [];
  const t = await createTanny({
    noInitialRun: true,
    instantiateWasm: (imports, done) => {
      WebAssembly.instantiate(module, imports).then((i) => done(i, module));
      return {};
    },
    print: (line) => out.push(line),
    printErr: (line) => err.push(line),
  });
  t.FS.mkdir("/work");
  for (const [path, text] of Object.entries(files)) {
    const parts = path.split("/");
    for (let i = 1; i < parts.length; i++) {
      const dir = "/work/" + parts.slice(0, i).join("/");
      if (!t.FS.analyzePath(dir).exists) t.FS.mkdir(dir);
    }
    t.FS.writeFile("/work/" + path, text);
  }
  t.FS.chdir("/work");
  let status;
  try {
    status = t.callMain(args);
  } catch (e) {
    if (e instanceof RangeError) throw new Error("tanny: the thread's stack ran out");
    if (e?.name !== "ExitStatus") throw e;
    status = e.status;
  }
  return { status, stdout: out.join("\n"), stderr: err.join("\n") };
}
