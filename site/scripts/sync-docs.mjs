import { mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { dirname, posix, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const siteRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = resolve(siteRoot, "..");
const targetDir = resolve(siteRoot, "src/content/docs");

const catalog = JSON.parse(await readFile(resolve(siteRoot, "src/pages.json"), "utf8"));
const pages = catalog.map(({ slug, ...meta }, i) => ({
  ...meta, order: i + 1, source: `docs/${slug}.md`, target: `${slug}.md`,
}));

const routeBySource = new Map(
  pages.map((page) => [posix.normalize(page.source), `/${page.target.slice(0, -3)}/`]),
);

function splitTarget(target) {
  const hashIndex = target.indexOf("#");
  return hashIndex === -1
    ? { path: target, hash: "" }
    : { path: target.slice(0, hashIndex), hash: target.slice(hashIndex) };
}
function repositoryPath(source, target) {
  return posix.normalize(posix.join(posix.dirname(source), target));
}

function rewriteImages(markdown, source) {
  return markdown.replace(/!\[([^\]]*)\]\(([^)\s]+)\)/g, (match, alt, target) => {
    if (/^(?:https?:|data:|\/)/.test(target)) return match;
    const { path, hash } = splitTarget(target);
    const resolved = repositoryPath(source, path);
    if (resolved.startsWith("docs/assets/")) {
      return `![${alt}](/docs-assets/${resolved.slice("docs/assets/".length)}${hash})`;
    }
    return `![${alt}](https://raw.githubusercontent.com/everruns/agentd/main/${resolved}${hash})`;
  });
}

function rewriteLinks(markdown, source) {
  return markdown.replace(/\]\(([^)\s]+)\)/g, (match, target) => {
    if (/^(?:https?:|mailto:|\/|#)/.test(target)) return match;
    const { path, hash } = splitTarget(target);
    const resolved = repositoryPath(source, path);
    if (resolved.startsWith("docs/assets/")) return `](/docs-assets/${resolved.slice(12)}${hash})`;
    if (resolved === "openapi.json") return "](/openapi.json)";
    const route = routeBySource.get(resolved);
    if (route) return `](${route}${hash})`;
    return `](https://github.com/everruns/agentd/blob/main/${resolved}${hash})`;
  });
}

function forSite(markdown, source) {
  return rewriteLinks(rewriteImages(markdown, source), source);
}

function frontmatter(page) {
  return [
    "---",
    `title: ${JSON.stringify(page.title)}`,
    `description: ${JSON.stringify(page.description)}`,
    "sidebar:",
    `  order: ${page.order}`,
    "---",
    "",
  ].join("\n");
}

await rm(targetDir, { recursive: true, force: true });
await mkdir(targetDir, { recursive: true });

for (const page of pages) {
  const source = await readFile(resolve(repoRoot, page.source), "utf8");
  await mkdir(dirname(resolve(targetDir, page.target)), { recursive: true });
  await writeFile(
    resolve(targetDir, page.target),
    `${frontmatter(page)}${forSite(source.replace(/^# .*\n/, ""), page.source)}`,
  );
}
