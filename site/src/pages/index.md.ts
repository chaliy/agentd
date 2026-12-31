import pages from "../pages.json";

export const prerender = true;

export function GET() {
  const entries = pages.map(({ slug, title, description }) =>
    `- [${title}](https://everruns.com/agentd/${slug}/index.md) — ${description}`
  );
  return new Response([
    "---",
    "title: agentd",
    "description: Postgres for agents. Run agents over HTTP and keep conversations, files and execution history on your own server.",
    "---", "", "# agentd", "", "Postgres for agents. Run agents over HTTP and keep conversations, files and execution history on your own server.", "", ...entries, "",
    "[Source](https://github.com/everruns/agentd)", "",
  ].join("\n"), { headers: { "Content-Type": "text/markdown; charset=utf-8" } });
}
