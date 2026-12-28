# agentd

Standalone Rust agent runtime and CLI built on Everruns Core. Keep the package,
library and executable named `agentd`. Check for closer instructions in the
subtree you edit.

## Where guidance lives

| Start here | What it owns |
| --- | --- |
| [Knowledge index](knowledge/index.md) | Durable design intent, constraints, contracts and evidence |
| [Knowledge maintenance contract](knowledge/knowledge-contract.md) | OKF v0.2 layout and update rules |
| [Contributing](CONTRIBUTING.md) and [justfile](justfile) | Development commands and release process |
| [Verifier guide](verifiers/README.md) | What each check proves and where its coverage ends |
| [README](README.md) and [docs](docs/) | Product introduction, runnable examples and user instructions |

## Knowledge and documentation

Read the index first. Follow the relevant domain links before changing behavior.
Update affected concepts in the same change as a durable decision, guarantee,
constraint, threat, test strategy or operational change. Record the rationale
near the code that enforces it. Link to the source of truth for implementation
details. Keep plans, task status and raw test output outside the bundle.

Maintain the immediate directory index when adding, renaming or removing a
concept. Update [the log](knowledge/log.md) for significant changes. Run
`just check-okf`. Keep public pages self-contained and link to contributor
material from the contributing guide.

## Working agreements

- Keep changes small, runnable and testable. Reproduce bugs with a failing
  regression test when practical. For concurrency bugs preserve the seed,
  ordering and violated invariant.
- Respect the [upstream boundary](knowledge/foundations/upstream.md). Keep
  hosted policy and the fleet testkit upstream. Pin framework crates together.
  Preserve older protocol fixtures and review durable format changes.
- Keep session authorization separate from routing. Review the
  [threat model](knowledge/security/threat-model.md) when changing trust
  boundaries. Never commit credentials or customer data.
- Test examples against a real daemon. Label simulated replies explicitly,
  keep paid integrations opt-in and report which paths were exercised.
  Distinguish upstream measurements from standalone guarantees.
- Run focused tests while iterating and `just check` before committing.
  Use [the verification strategy](knowledge/operations/testing.md) to select
  additional checks. Run `just docs` for public guide and site changes.
- Use Conventional Commits. Use `chore` for knowledge and guidance alone.
  Keep each commit coherent. Deliver directly to `main` once CI is green unless
  review is requested. Keep dependency updates separate from feature work.

## Definition of done

A change is done when every surface it affects is updated in the same change
and `main` is green with it. Check each one:

- **Docs**: [docs](docs/), the [README](README.md) and [site](site/README.md)
  match the new behavior.
- **CLI**: new or changed capabilities are reachable from the `agentd` command,
  with accurate help, output and errors.
- **Public skill**: [skills/agentd](skills/agentd/SKILL.md) and its references
  teach the current commands and API.
- **Knowledge**: affected concepts, indexes and the log are current.

If a surface needs no update, say so when you report the work.

## Keep main green

Never push to `main` until CI is fully green on the exact commit you will push.

1. Base normal changes on the latest `origin/main`. Push to a `verify/<topic>`
   branch to run CI without a PR. For other branches, open a pull request
   or run `gh workflow run ci.yml --ref <branch>`.
2. Also run each workflow in [.github/workflows](.github/workflows/) whose `push`
   paths match your change. Some have no pull request trigger and otherwise
   run only after the change reaches `main`. Skip `blood.yml`: it checks one
   example, so its run on `main` is enough.
3. Wait for every job to pass. Pending, cancelled or failed is not green.
4. Fast-forward `main` to the tested commit. If `main` moves, rebase and
   repeat the checks. History rewrites require the exception below.
5. Watch the runs on `main` until they pass. If `main` is red, fixing or
   reverting the cause comes before any other work.

## Rewriting main

Only rewrite `main` with explicit human approval for that specific rewrite.
Record the current remote SHA and preserve it on a recovery branch. Run CI
on the exact replacement commit and review the diff against the saved SHA.
Push with `--force-with-lease=refs/heads/main:<saved-sha>` only. If the lease
fails, stop and review the new work before retrying. Never use plain `--force`.

## Commit and PR metadata

Omit coding-agent attribution, generated-by footers and session links from
commit messages and PR descriptions. Preserve human authorship and credit.
