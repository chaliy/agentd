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

The README and site share the Ghost Daemon icons at the repository root.
The links in `site/public/` publish the original SVG, PNG and ICO files.
`just docs` checks the built files against those originals.

The site components and build scripts adapt the
[Svit documentation site](https://github.com/everruns/svit/tree/9d8f9d0c509b278572d549f541ead904109a3039/site)
under its [MIT license](LICENSE).

## Cloudflare Workers Builds

The [Worker configuration](wrangler.jsonc) serves only the files in `dist/`
at `agentd.chaliy.name`. Cloudflare handles directory indexes, the static
404 page, DNS and TLS. The agentd daemon runs separately.

In the Cloudflare account that manages the active `chaliy.name` zone,
open Workers & Pages and import the Git repository as a Worker.
Give the Cloudflare Workers and Pages GitHub app access to `chaliy/agentd`.

| Setting | Value |
| --- | --- |
| Worker name | `agentd-site` |
| Repository and production branch | `chaliy/agentd` on `main` |
| Root directory | `/site` |
| Build command | `pnpm run build` |
| Deploy command | `pnpm exec wrangler deploy` |
| Build environment | `NODE_VERSION=24`, `PNPM_VERSION=10.33.0` |
| Non-production branch builds | Disabled |
| Build watch paths | Leave unrestricted so edits in `docs/` trigger builds |

Check the hostname for an existing DNS record before deploying. A conflicting
CNAME must be resolved before Cloudflare can attach the custom domain.
Do not add a GitHub Pages CNAME. The first deployment creates the domain
binding. Verify the homepage, `/quickstart/` and `/llms.txt` over HTTPS.

For a local check, run the following from `site/`.

```sh
pnpm install --frozen-lockfile
pnpm run deploy --dry-run
pnpm run preview:cf
```

The dry run checks types, builds the guides and validates the Worker package
without publishing. For a one-off production deploy in an authenticated
environment, run `pnpm run deploy` from `site/`. Workers Builds handles
subsequent pushes after the Git integration is connected.
