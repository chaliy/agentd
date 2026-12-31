import { execFile as execFileCallback } from "node:child_process";
import { copyFile, cp, readdir, readFile, rename, rm, stat, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { promisify } from "node:util";

const dist = resolve(import.meta.dirname, "../dist");
const repo = resolve(import.meta.dirname, "../..");
const execFile = promisify(execFileCallback);

// The skill's relative links resolve from /skill.md when its folders sit beside it.
const skill = resolve(repo, "skills/agentd");
await copyFile(resolve(skill, "SKILL.md"), resolve(dist, "skill.md"));
for (const folder of ["references", "scripts"]) {
  await cp(resolve(skill, folder), resolve(dist, folder), {
    recursive: true,
    filter: (path) => !path.includes("__pycache__"),
  });
}
await rename(resolve(dist, "sitemap-0.xml"), resolve(dist, "sitemap.xml"));
await rm(resolve(dist, "sitemap-index.xml"));

const pages = JSON.parse(await readFile(resolve(repo, "site/src/pages.json"), "utf8"));
const sourceByRoute = new Map(pages.map(({ slug }) => [`/${slug}/`, `docs/${slug}.md`]));
sourceByRoute.set("/", "site/src/pages/index.astro");

async function lastModified(source) {
  const { stdout: status } = await execFile("git", ["status", "--porcelain", "--", source], {
    cwd: repo,
  });
  if (!status.trim()) {
    const { stdout: committed } = await execFile(
      "git",
      ["log", "-1", "--format=%cI", "--", source],
      { cwd: repo },
    );
    if (committed.trim()) return committed.trim().slice(0, 10);
  }

  return (await stat(resolve(repo, source))).mtime.toISOString().slice(0, 10);
}

const sitemapPath = resolve(dist, "sitemap.xml");
let sitemap = await readFile(sitemapPath, "utf8");
for (const match of [...sitemap.matchAll(/<url><loc>([^<]+)<\/loc><\/url>/g)]) {
  const pathname = new URL(match[1]).pathname.replace(/^\/agentd\//, "/");
  const source = sourceByRoute.get(pathname);
  if (!source) continue;
  const modified = await lastModified(source);
  sitemap = sitemap.replace(
    match[0],
    `<url><loc>${match[1]}</loc><lastmod>${modified}</lastmod></url>`,
  );
}
await writeFile(sitemapPath, sitemap);

// Astro prefixes bundled assets. Nimbus emits root-relative navigation and
// document alternates, including in the Markdown and LLM exports. Prefix
// only paths owned by this build, leaving everruns.com/docs/ untouched.
const local = new Set(await readdir(dist));
function mountLinks(source) {
  return source.replace(
    /(https:\/\/everruns\.com|(?:href|src)="|\]\()\/(?!\/)([^/\s"'<>)?#]*)/g,
    (match, prefix, first) => !first || local.has(first)
      ? prefix + "/agentd/" + first
      : match,
  );
}

async function rewriteLinks(directory) {
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const path = resolve(directory, entry.name);
    if (entry.isDirectory()) {
      await rewriteLinks(path);
    } else if (/\.(?:html|mdx?|txt)$/.test(entry.name)) {
      const source = await readFile(path, "utf8");
      // The shared header and footer own links on the entire Everruns site.
      const parts = source.split(/(<(?:header|footer) class="er-chrome [^>]*>[\s\S]*?<\/(?:header|footer)>)/);
      await writeFile(path, parts.map((part, i) => i % 2 ? part :
        mountLinks(part.replaceAll("/sitemap-index.xml", "/sitemap.xml"))).join(""));
    }
  }
}

await rewriteLinks(dist);

// Both Workers Builds and GitHub Actions check out the source before building.
const { stdout: revision } = await execFile("git", ["rev-parse", "HEAD"], { cwd: repo });
await writeFile(resolve(dist, "revision.txt"), revision.trim() + "\n");
