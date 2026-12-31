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

After building, run `python3 site/check_layout.py` with Playwright for Python
and Chromium or Chrome installed. It checks code wrapping across the site
and copies the Compose example at three viewport sizes.

Astro and Nimbus generate static files in `site/dist`
and stage them under `site/dist-worker/agentd/` for https://everruns.com/agentd/.
The CI site job uploads the verified `agentd-site` archive. Extract it at the
web root, preserving the directories.
Building and checking the site requires no hosting credentials.

The README and site share the Ghost Daemon icons at the repository root.
The links in `site/public/` publish the original SVG, PNG and ICO files.
`just docs` checks the built files against those originals.

The site components and build scripts adapt the
[Svit documentation site](https://github.com/everruns/svit/tree/9d8f9d0c509b278572d549f541ead904109a3039/site)
under its [MIT license](LICENSE).

## Shared Everruns navigation

The landing site publishes the header, Projects menu, footer and their styles
and behavior at `https://everruns.com/site-chrome/`. Like the Everruns docs,
agentd embeds a reviewed snapshot so a build can run independently.

From `site/`, run `pnpm run sync-chrome --check` to detect changes and
`pnpm run sync-chrome` to refresh. Review the diff in `src/site-chrome/`,
including the JavaScript, before committing. Keep local adjustments in
`src/styles/site-frame.css` and `src/lib/site-navigation.ts`. Run `just docs`
and `python3 site/check_layout.py` from the repository root to test global
links, both mobile menus, the sticky agentd toolbar and the desktop dropdown.

## Publishing to Cloudflare

Choose one publisher for the `agentd-site` Worker. A successful build or
Wrangler dry run alone does not publish the site. Compare
`https://everruns.com/agentd/revision.txt` with `git rev-parse origin/main`
to identify the production build.

### GitHub Actions

Use this path when the Worker has no active Git build trigger. In
[Actions settings](https://github.com/everruns/agentd/settings/secrets/actions)
set the repository variable `CLOUDFLARE_ACCOUNT_ID` for the account that owns
`everruns.com` and the repository secret `CLOUDFLARE_API_TOKEN`. Scope the token
to that account with Workers Scripts edit and to `everruns.com` with Zone read and Workers Routes edit. Alternatively, configure
`DOPPLER_TOKEN` for a config containing those two Cloudflare values. The
publish step reads only those keys when no direct API token is configured.
Keep credentials out of the checkout.

Run [CI](https://github.com/everruns/agentd/actions/workflows/ci.yml) on
`main` once after configuration. Later pushes to `main` publish the checked
build and compare the live revision and OpenAPI file with the local assets.
Pull requests only build and validate. With no token, Actions leaves publishing
to Cloudflare and records that fact in the job summary.

### Cloudflare Workers Builds

The [Worker configuration](wrangler.jsonc) serves `dist-worker/` on the
existing proxied Everruns domain. The exact `/agentd` and `/agentd/*` routes
override the landing page only for this section. Removing those routes
restores the underlying product page. The agentd daemon runs separately.

A [separate Worker](legacy/redirect.mjs) on `agentd.chaliy.name` redirects
old links to the same path and query on the new host. It needs access to
`chaliy.name` only. Deploy it once from `site/` after verifying the new site
with `pnpm exec wrangler deploy --config legacy/wrangler.jsonc`. Changes to
the site content do not require redeploying the redirect.

In the Cloudflare account that manages the active `everruns.com` zone,
open Workers & Pages and import the Git repository as a Worker.
Give the Cloudflare Workers and Pages GitHub app access to `everruns/agentd`.

| Setting | Value |
| --- | --- |
| Worker name | `agentd-site` |
| Repository and production branch | `everruns/agentd` on `main` |
| Root directory | `/site` |
| Build command | `pnpm run build` |
| Deploy command | `pnpm exec wrangler deploy` |
| Build environment | `NODE_VERSION=24`, `PNPM_VERSION=10.33.0` |
| Non-production branch builds | Disabled |
| Build watch paths | Leave unrestricted so edits in `docs/` trigger builds |

Keep the apex DNS and landing Worker unchanged. Verify `/agentd/`,
`/agentd/quickstart/` and `/agentd/llms.txt` over HTTPS.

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
