import { cp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { resolve } from "node:path";

// Workers resolves assets by request path and reads _redirects at the root.
const output = resolve(import.meta.dirname, "../dist-worker");
const dist = resolve(import.meta.dirname, "../dist");
await rm(output, { recursive: true, force: true });
await mkdir(output);
await cp(dist, resolve(output, "agentd"), {
  recursive: true,
  filter: path => path !== resolve(dist, "_redirects"),
});
const redirects = await readFile(resolve(dist, "_redirects"), "utf8");
await writeFile(resolve(output, "_redirects"), redirects.replace(/(^| )\//gm, "$1/agentd/"));
