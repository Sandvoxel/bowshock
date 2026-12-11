# Changelog fragments

Each change that a user of Bowshock would notice gets its own file in this folder, so that branches never edit the same lines of
`CHANGELOG.md`. Do not add unreleased changes to `CHANGELOG.md`: a release folds these files in (and deletes them).

## Add a fragment

1. Run `cargo xtask changelog new`. It asks for the category, the area, a slug (the file name) and the entry. Or give them:
   `cargo xtask changelog new --category added --area simulate --slug wind-profile --entry "Added a power-law wind profile."`
2. For more than one line, edit `changelog.d/<slug>.md`.
3. `cargo xtask changelog preview <slug>` shows how it will read; `cargo xtask changelog preview` shows the whole unreleased section.
4. Commit the fragment with the change. CI runs `cargo xtask changelog check`.

## Format

A fragment starts with TOML front matter between `+++` lines; the entry follows.

| Key | Required | Value |
|---|---|---|
| `category` | yes | the section of the changelog (list below) |
| `area` | yes, except for `major` | the part of Bowshock the change belongs to (list below) |
| `pr` | no | a pull request number, `123`, or a list, `[123, 456]` |
| `author` | no | a GitHub user name without `@`, or a list |

Categories, in the order they appear: `major`, `added`, `changes`, `accuracy` (the aerodynamic or flight model: anything that moves a
prediction), `bug-fixes`, `performance`, `packaging`, `documentation`, `internal`.

Areas: `general`, `build`, `simulate`, `analyze`, `aero`, `flight`, `motors`, `files`, `cfd`, `installers`.

### A normal change

```markdown
+++
category = "added"
area = "simulate"
+++

Added a power-law wind profile.
```

Do not start the entry with a list bullet or add a credit line: the tool adds both.

### A major change

No `area`; the entry starts with a `####` heading and says what users have to do.

```markdown
+++
category = "major"
+++

#### Files are saved in format 2.0

Files from Bowshock 0.1 still open. Files saved now do not open in Bowshock 0.1: update both machines.
```
