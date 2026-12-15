# The bowshock Guide

The user guide of bowshock, an [mdBook](https://rust-lang.github.io/mdBook/) (pinned to
0.5.4 in `.github/workflows/guide.yml`). Published at <https://sandvoxel.github.io/bowshock/>, one
directory per version: `/main/` is the tip of `main`, `/vX.Y.Z/` is the guide as of each release.

`main` holds only the Markdown source (`guide/src/`), the theme (`guide/theme/`) and the workflow;
the built site lives on the `gh-pages` branch.

## Preview

```sh
cargo install mdbook --version 0.5.4 --locked
mdbook serve guide --open            # http://localhost:3000, rebuilds on save
mdbook build guide                   # writes guide/book/
```

The version switcher in the menu bar only appears on the published site (it reads
`/bowshock/versions.json`).

## How versions are published

`.github/workflows/guide.yml` builds the guide and commits it to `gh-pages`:

| Trigger | Result |
| --- | --- |
| push to `main` touching `guide/**` or the workflow | publishes `/main/` |
| a GitHub release is published | builds the release tag, publishes `/<tag>/` (for example `/v0.1.0/`) |
| manual run (Actions -> Guide -> Run workflow) with inputs `ref` and `version` | builds `ref`, publishes it as `version` |

After every run the workflow regenerates `/versions.json` (releases newest first, then `main`;
the version switcher reads it) and `/index.html`, which redirects to the newest release (to
`/main/` while there is none). Existing version directories are replaced only when the same
version is published again and are never deleted. The workflow creates `gh-pages` as an orphan
branch on its first run.

## One-time GitHub setting

After the first run has created the `gh-pages` branch: Settings -> Pages -> Source:
**Deploy from a branch** -> branch `gh-pages`, folder `/ (root)`. The branch contains a
`.nojekyll` file, so Pages serves the files as they are.
