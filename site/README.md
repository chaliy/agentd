# Static documentation

Edit the [Markdown guides](../docs) in the repository. Add new pages to
[src/pages.json](src/pages.json) and the sidebar in [astro.config.ts](astro.config.ts).
The sync script resolves relative links and adds front matter in the ignored
`src/content/docs` directory. Restart the dev server after changing a source guide.

Use Node 24, pnpm 10.33.0 and Python 3.11+ from the repository root.

```sh
just docs
pnpm --dir site run typecheck
pnpm --dir site run dev
```

Astro and Nimbus generate static files in `site/dist`. Serve that directory
at the root of https://agentd.chaliy.name with directory indexes enabled.
The CI site job uploads the verified `agentd-site` archive. Extract it at the
web root, preserving the directories and serving MP4 files as `video/mp4`.
Building and checking the site requires no hosting credentials.

The site components and build scripts adapt the
[Svit documentation site](https://github.com/everruns/svit/tree/9d8f9d0c509b278572d549f541ead904109a3039/site)
under its [MIT license](LICENSE).
