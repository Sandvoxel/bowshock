# Bowshock App Architecture

One-way Cargo workspace dependency DAG:

```
bowshock-model / bowshock-motors / bowshock-gasdynamics / bowshock-sim / bowshock-parts
                                        │
bowshock-ui  ──▶  bowshock-app-core  ──▶  { bowshock-chrome, bowshock-build, bowshock-simulate, bowshock-analyze, bowshock-parts-ui }  ──▶  bowshock (bin)
```

Screen crates never depend on each other or on `app::Message`. Shared types and pure compute live in `bowshock-app-core`; cross-screen commands travel as `Request` variants.

## Crate Map

| Crate | Responsibility |
| --- | --- |
| `bowshock-ui` | Design tokens, theme, SI/display `units`, icons, orbit `Camera`, shared `widgets/` (`modal`, `unit_input`, `accordion`, `tip`, `target`, `press_outside`). No app knowledge. |
| `bowshock-app-core` | Shared `Ctx` (`Document`, `Physics`, `Selection`/`MultiSet`, `Env`, settings/checks, `library`, `user_sites`, `recent`, `refs`, `symmetry`, `overlay`), off-thread `worker` & `dialogs`, shared wgpu 3D `render/`, `aero` & `flight` compute, `Request`/`Action<M>`. |
| `bowshock-chrome` | `chrome/` (top bar, menu bar, status strip, config menu, motor chooser, run toast), `prefs/` (Preferences modal & welcome), `print/` (PDF report & templates). |
| `bowshock-build` | `build/` (`parts_bin` + `shelf`, `inspector`, `lanes`), `viewport/` (3D canvas + `manipulate`/`assembly`/`surface` overlays), `drag` (`Drags`), `assembly`, `export/` (OBJ/STL). |
| `bowshock-simulate` | `simulate/`: flights list, launch conditions & site picker, linked plots/map/table, results accordion, 3D replay. |
| `bowshock-analyze` | `analyze/`: analytical aero/stability/flutter/structural analyses and multi-objective `optimize/` worker streams. (No CFD crate.) |
| `bowshock-parts-ui` | Optional (`parts` feature) Parts/BOM screen backed by `bowshock-parts`. |
| `bowshock` (bin) | `main.rs` CLI (`app`, `drive`, `gallery`), `app/mod.rs` (`App` lifecycle), `app/message.rs` (`Message`, global `shortcut`), `app/route/` (domain routers), `app/files/` (load/save/import/export), `app/{scale,part_menu,import,motor_fetch,bug_report}.rs`, `app/tests/`. |

## Ownership: `App` vs `Ctx` vs `Drags`

* **`App`** (`crates/bowshock/src/app/mod.rs`): owns `Ctx`, Build's `Drags` beside it, every screen's `State`, app-only runtime handles (`recovery`, `fetch_wanted`, `saving_for`, `unsaved`, `part_menu`, `scale`, `import`, `bug_report`, `active_analysis`), and runs `after_update` once per message (`Physics::sync`, `Viewport::sync`, `drag::sync_shown`, selection/symmetry/shelf validation).
* **`Ctx`** (`bowshock-app-core/src/ctx.rs`): state shared across screens — `doc: Document` (rocket, path, dirty, undo/redo, revision), `selection`, `in_hand` flag, `physics` cache, `units`, `cursor`, `mode`, `dark`, `notice`, `run`, `env`. Passed `&Ctx` to `view`/`on_key` and `&mut Ctx` to `update`.
* **`Drags`** (`bowshock-build/src/drag.rs`): Build-only carry state (`axial`, `radial`, `internal`, `lifted`, `instance`, `symmetry`, `angle_snap`, `over_bin`/`over_shelf`, and pure `Option<Rectangle>` `bin_bounds`/`shelf_bounds` published by `shelf::Probe::update` on layout change — never mutated via `Cell` in `view()`). Build screens receive `BuildCtx<'_>` (update) or `BuildRef<'_>` (view), pairing `Ctx` and `Drags`.

## Data & Message Flow

1. **Screen contract**: every area exposes `State::{new, update, view, on_key}`. `update` returns `Task<Action<Message>>` (`Action::Own(M)` or `Action::Request(Request)`).
2. **Routing (`crates/bowshock/src/app/route/`)**:
   * `route/mod.rs`: unwraps `Message::Request(r)` via `request_message(r)`, runs `intercept_modals` and `refs` pick-mode interception, dismisses menus on non-passive messages, cancels click-held carries before document commands, dispatches to domain routers, and handles Simulate/Analyze/Parts/Chrome/Run/MotorsFetched.
   * `route/files.rs`: New, Open, Save/SaveAs, Import/Export (`.ork`, `.cdx1`, 3D mesh, PDF Print), Recent, Example, Unsaved guard.
   * `route/build.rs`: pane resize, Delete (Build), Copy/Paste/Group/Ungroup, Undo/Redo, PartMenu, Scale, Rename, PartsBin, Viewport, Lanes, Inspector, GroundTests.
   * `route/window.rs`: Mode, Frame ticks, Cursor/Released (`Drags::refresh_over`), Cancel, global + active-mode `key` dispatch, Focused, Menu, OS Window controls, Prefs, Welcome, BugReport, auto-update.
3. **Mutations & Undo**: never mutate `Rocket` directly — use `ctx.doc.edit`, `ctx.doc.edit_merging` + `seal()`, or `begin_drag`/`drag_update`/`end_drag` via `bowshock_build::drag`. `Document::revision()` drives `Physics::sync` and `View::sync` automatically in `App::after_update`.
4. **Runtime plumbing**: `ctx.env` (`Env`) owns all `BOWSHOCK_*` / `$HOME` config (`Env::for_tests()` is host-isolated); `worker` runs off-thread jobs and cancellable streams; `dialogs` wraps `rfd`; `bowshock_ui::widgets::modal` provides the shared scrim/card.

## Verification & Headless Drive

* Crate unit tests: `cargo test -p bowshock-build -p bowshock` (and other `bowshock-*` crates).
* App-level integration tests live in `crates/bowshock/src/app/tests/`.
* Headless UI drive harness: `cargo run -q -p bowshock -- drive [--example] <script> [out-dir]` using `bowshock_ui::widgets::target` IDs.
