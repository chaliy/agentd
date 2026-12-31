import { defineConfig } from "astro/config";
import icon from "astro-icon";
import tailwindcss from "@tailwindcss/vite";
import nimbus, { defineConfig as defineNimbusConfig } from "@cloudflare/nimbus-docs";
import { tableScroll } from "@cloudflare/nimbus-docs/markdown";
import type { HastPluginInput } from "@cloudflare/nimbus-docs/types";

const mermaidCodeBlocks: HastPluginInput = {
  name: "agentd:mermaid-code-blocks",
  element: {
    filter: ["figure"],
    visit(node, context) {
      const language = node.properties?.dataNbLang ?? node.properties?.["data-nb-lang"];
      if (language === "mermaid") {
        context.setProperty(node, "dataMermaidDiagram", "");
      }
    },
  },
};

const nimbusConfig = defineNimbusConfig({
  site: "https://everruns.com",
  title: "agentd",
  description: "Postgres for agents. Run agents over HTTP and keep conversations, files and execution history on your own server.",
  locale: "en",
  homeLabel: "agentd",
  github: "https://github.com/everruns/agentd",
  editPattern: null,
  sidebar: {
    items: [
      { label: "Get started", collapsed: false, items: ["install", "quickstart", "app"] },
      { label: "Build", collapsed: false, items: ["agents", "tools", "models", "sessions", "customers", "clients"] },
      { label: "Examples", collapsed: false, items: ["examples/helpdesk", "examples/client-tools", "examples/coding-agent", "examples/controller"] },
      { label: "Operate", collapsed: false, items: ["production", "kubernetes", "operations", "fsd"] },
      { label: "Reference", collapsed: false, items: ["cli", "api"] },
      { label: "Design", collapsed: false, items: ["concepts", "architecture", "physical", "extensibility"] },
    ],
  },
  head: [
    { tag: "meta", attrs: { name: "theme-color", content: "#0a1636" } },
  ],
});
export default defineConfig({
  output: "static",
  base: "/agentd/",
  markdown: {
    shikiConfig: {
      // Keep dual-theme token colors in the HTML when Nimbus' generated
      // class registry is unavailable during a static build.
      defaultColor: "light-dark()",
    },
  },
  vite: {
    plugins: [tailwindcss()],
  },
  prefetch: {
    prefetchAll: true,
    defaultStrategy: "hover",
  },
  integrations: [
    icon(),
    nimbus(nimbusConfig, {
      rules: {
        "nimbus/frontmatter-shape": "error",
        "nimbus/internal-link": "error",
      },
      markdown: {
        hastPlugins: [tableScroll(), mermaidCodeBlocks],
      },
    }),
  ],
});
