# Headless UI Drive Scripts

These `.drive` scripts are a **protected regression contract** for Bowshock's UI.

## Freeze Policy

- **Do NOT edit or delete existing `.drive` scripts** unless an intentional, reviewed UX change requires updating the contract.
- **NEVER weaken a script** (removing `expect` assertions, loosening steps, or deleting scripts) to silence a failing check. Fix the underlying regression instead.
- All changes under `crates/bowshock/scripts/**` require review from `@Sandvoxel` (see `.github/CODEOWNERS`).
- New UI areas should add concise, deterministic `.drive` scripts (at `viewport 1280x800` unless testing compact/tall layouts) and wire them into the `smoke` job in `.github/workflows/ci.yml`.
