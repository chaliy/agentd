import pages from "../pages.json";

export const prerender = true;

export function GET() {
  const entries = pages.map(({ slug, title, description }) =>
    `- [${title}](https://agentd.chaliy.name/${slug}/index.md) — ${description}`
  );
  return new Response([
    "---",
    "title: agentd",
    "description: Durable agent sessions with Everruns Core.",
    "---", "", "# agentd", "", ...entries, "",
    "[Source](https://github.com/chaliy/agentd)", "",
  ].join("\n"), { headers: { "Content-Type": "text/markdown; charset=utf-8" } });
}
