# Bowshock app architecture

The app is a Cargo workspace slice of seven crates under `crates/`, so an edit recompiles only its own crate and the binary: `bowshock-ui` (the UI kit),
`bowshock-app-core` (the state of the open rocket every screen shares and the shared 3D renderer), four screen crates (`bowshock-chrome`,
`bowshock-simulate`, `bowshock-analyze`, `bowshock-build`) and `bowshock` (the binary: the router, the CLI, the drive harness). One `App`
(`crates/bowshock/src/app/mod.rs`) owns one shared context, `Ctx` (`bowshock-app-core`), the Build screen's carry state `Drags` beside it, and one
state struct per area. A single top-level `app::Message` (`app/message.rs`) wraps each area's own `Message`. Screens never name it: they
return their own message or a `Request` (see "The module contract"). Modules work in parallel by owning their own file(s) and never needing to
touch `app/mod.rs`.

In the map, the first column is the crate (`ui`, `app-core`, `chrome`, `simulate`, `analyze`, `build` are `crates/bowshock-<name>/src/`; `bin`
is `crates/bowshock/src/`) and a path inside its `src/`.

```
bin main.rs                     CLI (app / `<file>` / drive / gallery / import / icons) and the `app()` builder only; `drive.rs` the headless drive harness, `gallery.rs` the widget gallery, `plot_demo.rs` its plot showcase, `platform.rs` per-OS icon / console glue
bin app/mod.rs                  App lifecycle (new, launch, update, after_update, view, subscription); re-exports app-core's modules as `app::{ctx, document, physics, ..}`
bin app/message.rs              Message, KeyPress, the global keyboard map (`shortcut`)
bin app/route.rs                message routing (a screen's `Action` is lifted by `lift`; `Message::Request(r)` goes first, as `request_message(r)`), modal interception (`intercept_modals`), key dispatch; builds the `BuildCtx` for Build
bin app/files/mod.rs             New / Open / Save / Save As / the built-in example, unsaved-changes guard; `.ork` import, which first registers the thrust curves stored in the file (`use_embedded_curves`) so they never reach the ThrustCurve lookup
bin app/import.rs               File > Import assemblies… and its window
bin app/scale.rs                the Scale overlay: multiply the whole rocket or the selected parts by one factor, one undo step
bin app/part_menu.rs            the part context menu (right-click a part in the viewport or a lanes bar) and its actions
bin app/motor_fetch.rs          after a load (`Ctx::fetch_wanted`, `load_ticket`), looks up motors the database cannot resolve on ThrustCurve.org (one worker task; exactly-one-match rule; `Env::fetch_motors` gates it) and adds them via `add_downloaded`
bin app/tests/                  `App`-level tests (`App::update`, the whole-screen suites; also the screens' tests that need an `App`, named `<screen>_<file>.rs`)
app-core ctx.rs                 Ctx, Mode, Selection, Pending
app-core request.rs             `Request` (what a screen asks of another screen or the app) and `Action<M>` (a screen's task output: `Own(M)` or `Request(Request)`)
app-core run_report.rs          RunReport: ticketed worker ownership and outcomes for the last run; hiding the toast or switching to Simulate does not stop the run
app-core env.rs                 Env: centralized BOWSHOCK_* / $HOME config plus `animate` / `freeze_flash` (`Env::from_process`, `Env::for_tests`)
app-core worker.rs              offload, perform, StreamHandle, spawn_stream, spawn_iter: off-thread work and cancellable streams
app-core dialogs.rs             every rfd file dialog; BOWSHOCK_EXPORT_FILE override in `save_file`
app-core selection_set.rs       PickMode, MultiSet<Id>: primary + extras + range anchor, shared by `Ctx`'s part multi-selection (`selected_parts`, `toggle_part`) and simulate
app-core document.rs            Document: the rocket + path + dirty + undo/redo (every mutation goes through it)
app-core checks.rs              every warning and verdict as data (`Id`: label, note, locked, threshold) and `Checks`, the user's switches and thresholds (Preferences > Checks, kept in settings); `Checks::limits` feeds `bowshock_sim::from_model::warnings_with`, the rest is read by build's `inspector/health.rs`, simulate's `results.rs` + `flight.rs` and the motor chooser; `Physics::set_checks` re-judges the health list and the flight's issues
app-core physics.rs             cached balance (mass, CG, CP, margin), warnings, stages, motor db (bowshock-sim / -motors)
app-core health.rs              Flight (flutter margin, descent rates, optimum delay, joint loads), `fly`, `issues`, `delay_tip`: what a default flight says about the document
app-core flutter.rs             fin flutter estimate per fin set (`stocks`, `FlutterAnalysis`) shared by Analyze and the inspector's health chip
app-core aero.rs                Analyze's compute: `Analysis`, `Method`, `Conditions`, `Request`, `compute`, `jobs`, `Output`
app-core flight.rs              Simulate's launch conditions (`Spec`, `MotorChoice`) and the simulation input built from them (`prepare`, `prepare_rocket`, `launch_of`)
app-core flash.rs               timing of the one-time confirmation flash after an edit
app-core menu.rs                `TopMenu`, `PrefsSection`, `ExportKind`: the menu, Preferences page and export dialog a `Request` names
app-core files_name.rs          `file_name`: a path's last component for a toast
app-core live.rs                which status-strip readouts change under a drag or a merged edit (`Ctx::changing`)
app-core symmetry.rs            `SymmetryUi` (`ctx.symmetry`): the clicked copy of the selected group and a pending rejoin
app-core refs.rs                references between fields: the pick mode (`refs::Ui`), parsing and labels; the menu that picks one is `build/inspector/refs_menu.rs`
app-core overlay.rs             the state `Ctx` holds for the part context menu, the Scale overlay and the Import window (their views and actions are in the binary)
app-core recent.rs              the recently opened or saved documents (File menu)
app-core library.rs             the assemblies library: a folder of `.bowasm` files
app-core user_sites.rs         the user's launch sites: `~/.config/bowshock/sites.toml` (`BOWSHOCK_SITES_FILE`), `[[site]]` tables read at start and when the Site picker opens; `UserSites::save` adds a site or overwrites the place of the one of that name (the Site picker's `Replace` and `Update`); an unreadable file is no sites and is never written over
app-core settings.rs            the user's settings file (units, theme, checks)
app-core render/                The 3D renderer the Build viewport and the Simulate replay share : `mesh.rs` (`Mesh::from_rocket`, `Marks`, the held-part `Free`/`Carried`/`Ghost` data; a bay coupler also draws its `Rocket::bay_pieces` and a bulkhead its `Rocket::bulkhead_pieces`: discs (a ring's hole through disc and cap), caps, a cup's sides, rods and U-bolt/eyebolt wire, off the axis on a ring, bounded with their part), `held.rs` (`Origin`, how a picked-up part lands, stand-in rockets), `pods.rs` (`Pose`, the pod copies' mesh), `radial.rs` + `solids.rs` (radial parts' and solids' vertices), `scene.rs` (`Scene`, `shader::Program<Nav>`, `InsideView`, `Environment`, `GroundImagery`), `dynamic.rs` (rope and cloth geometry), `pipeline.rs` (wgpu passes) with the `*.wgsl` shaders next to it, `capture.rs` (one-shot offscreen render at a chosen pixel size for image export: `Capture` request, read back in `Primitive::prepare`, pixels returned on a oneshot channel). `scene::Nav` is the camera-navigation message the scene publishes; the viewport maps it to its `Message`, the replay to `ReplayMsg::Nav`.
ui ui.rs                        shared UI helpers: `label`, `mm`; re-exports the unit readouts from `units`
ui camera.rs                    the orbit `Camera` the viewport, and the replay use
build drag.rs                   shared drags (parts bin -> viewport, grab, move) + delete, built on Document's drag support. The carry state `Drags` is not in `Ctx`: the app holds it beside `ctx` and the Build screen gets both as `build::BuildCtx` (update) or `build::BuildRef` (view); `Ctx::in_hand` and `Ctx::preview` tell the rest of the app what it needs of it after every message (`drag::sync_shown`). `end_carry(ctx, Gesture, Over)` is the one decision point for what a release or a click does to a part in hand, in drag and drop and in click to place (`ctx.click_to_place`): every overlay, the lanes, the bin and the window root report to it; a part dropped on the bin (`Drags::over_bin`, set by the bin) is deleted through the same `delete_parts` Delete uses, or discarded if it came from the bin
build assembly.rs               assemblies placed from the shelf or library: `start_assembly`, `grab_instance`, landing an instance
chrome chrome/                  top bar (title = the rename path, one Run control), status strip (Config, Phase on a staged rocket, Mass, Stability; error and warning chips), config menu, Run menu, motor chooser (State + Message)
chrome chrome/menu_bar.rs       the File / Edit / View menu bar: labels, the dropdown overlay and each menu's rows as data (`TopMenu` is app-core's, held in `Ctx::menu`; the app's `Message::Menu`); the bar's x positions are shared constants with `top_bar.rs`
chrome chrome/run_toast.rs      run progress and outcomes under the top bar away from Simulate; Open Simulate reveals a flight from that run, and Run reads `Running…` while flights are pending
build build/mod.rs              Build screen composition (pane_grid) only; `build::Message` (a pane's message, mapped by the app's `build_message`), `BuildCtx` (update) / `BuildRef` (view): `Ctx` plus the carry state
build build/parts_bin.rs        parts bin (its tiles are `data/builder/items.toml`, read once by `parts_bin/tiles.rs`: the tiles the code places itself are tied to it by name, `BAY_NAME`, `BULKHEAD_NAME`, `COUPLER_NAME` ("Coupler", also found as "tube coupler"), `POD_NAME`; the built-in presets are `data/presets/*.json`, listed by this crate's `build.rs` for `presets.rs`); `items::make_avionics_bay` (switch band + one bay coupler, `Bay::default_for`) and `make_nose_bay` (a bay coupler alone with `BayPreset::Aft` at a nose joint: sized to the joint, or inside the nose's shoulder when it has one) are the bay's two drops; one `Bulkhead / ring` tile makes the disc part (`BULKHEAD_NAME`, found by search as "centering ring", "bulkhead" and "e-bay"), which lands flush inside a coupler's end near it (`items::coupler_end_landing`) and steps there by itself
build build/inspector.rs        inspector; `inspector/bay.rs` is a bay coupler's `Bay` section (presets, reach, each end open or closed with its thickness, step, cap and hardware, rods; `BayEdit` is one `set_bay` undo step), `inspector/disc.rs` a bulkhead's one `Disc` section (Hole: Auto / Solid / Custom, Cup: Auto / Plain / Custom with its depth, Stepped: Auto / On / Off with the cap's thickness, Hardware and its face; `DiscEdit` is one undo step) and a plain coupler's `Make avionics bay`; a new bay is not grouped, so it stays editable
build build/lanes.rs + lanes/  Station Lanes: `scene` (bars, sub-rows, stages, mass), `geometry` (stations <-> px, ruler, hit tests), `edit`
                                  (move / resize / landing / snap on the Rocket), `canvas` (drawing + mouse), `menu` ("Add here…").
                                  The lanes always fit the whole rocket (zoom/pan by hand, reset returns); they do not follow the viewport camera.
                                  The Build screen is a pane_grid of parts bin | viewport | Station Lanes (an upright column, default `lanes::DEFAULT_W`) | inspector.
build viewport/                 3D viewport (View = state, Message) + overlays (assembly, surface); draws with app-core's `render/`
build viewport/manipulate/      selection / handle overlay: `mod` (state, Edit), `query` (hit tests, drag math), `paint` (labels, shapes), `program` (canvas::Program), `draw` (overlay painters)
build export/                   File > Export > 3D model… (State + Message, modal dialog); `mesh_export.rs` writes OBJ / binary STL (mm) from the shared render mesh.
chrome print/                   File > Print / export PDF…: `pdf.rs` (PDF 1.4 writer, Helvetica core fonts), `templates.rs` (full-size fin / ring / bulkhead / wrap / marking templates, tiling; a bulkhead's disc and cap and a bay's plugs and caps are templates with the ring hole and the rod and bolt holes), `report.rs` (parts list with a bay's closures, rods and hardware under its coupler and a bulkhead's cap and hardware under it, design report); built on a worker thread.
chrome prefs/                   Edit > Preferences… (top bar Preferences button, ⌘, / Ctrl+,): the modal window, a section list and a page each: `appearance.rs` (theme), `editor.rs` (how parts are placed: drag and drop or click to place), `checks.rs` (every check: on/off, threshold, Reset; link to the per-rocket stability limits), `units.rs` (unit set select and per-quantity rows), `storage.rs` (files and caches, sizes measured off-thread, Open folder / Clear). Every control applies at once through `Ctx::{set_dark, set_click_to_place, set_units, save_settings}` and is kept in app-core's `settings.rs`; the app intercepts all other messages while it is open (`route.rs`).
simulate simulate/mod.rs        Simulate screen: flights list and conditions on the left (`left.rs`, `picker.rs` source picker, `sites.rs` launch sites, read from the `data/sites` files by `build.rs`; the Site picker in `left.rs` searches them and the user's own sites, and lists a rocket's own site under `In this rocket`; `sites::resolve` decides which one a flight shows: a flight stores a `SiteCopy` of its site in `Conditions::site`, and a list never moves a flight), events strip and linked plots in the centre (`plots.rs`, `layout.rs`, `channels.rs`, `map.rs` the Map view, `table.rs` the Table view), the results accordion on the right (`results.rs`; a dropped stage is its own section and a `Landing by body` table lists the landings). `format.rs` flight-only formatting; `keys.rs` modifier keys for the Flights list; `phases.rs` the per-phase breakdown; `replay.rs`, `rig.rs`, `ropesim.rs` the 3D replay; `ejection.rs` joint loads; `forecast.rs`, `imagery.rs`, `terrain.rs` site data;. A staged flight's dropped stages are flown as `bowshock_sim::Branch`es (`flight/branch.rs`), drawn dashed in `plots.rs`.
analyze analyze/mod.rs          Analyze screen
ui widgets/                     shared widgets (a screen never edits them); `modal.rs` (modal card + `scrim`), `unit_input/` (the unit field: `builder`, `logic`, `widget`, `cells`); the revamp set: `accordion.rs` (`Accordion` state + `Message`, `Section`: numbered heads, one open per key, remembered), `tip.rs` (`Tip`: hover tip drawn into a canvas `Frame` clamped in given bounds, or wrapped round a widget; `place`), `disclosure.rs` (`advanced`, `disclosure`, `Disclosed` state), `empty.rs` (`empty`: one message, one optional action), `info.rs` (`Infos` state + `Message`: the `i` popover), `issue_chip.rs` (`issue_chip`, `Issue<C>`: hover lists, click selects the cause); `target.rs` (drive targets: `mark`, `id`, `over`, `KINDS`; see Drive targets)
ui units.rs                     unit set (UnitSystem), all SI/display formatting (`readout`, `with_unit`, `bare`, `len`, `len_unit`, `num_scaled`, `with_unit_scaled`, `signed`), expression parsing
```

## The module contract

Dependencies run one way; no crate names one to its right or beside it:

```
bowshock-ui  ->  bowshock-app-core  ->  { bowshock-chrome, bowshock-simulate, bowshock-analyze, bowshock-build }  ->  bowshock (bin)
```

* **`bowshock-ui`**: tokens, theme, units, logo, icons, widgets, `ui`, the orbit camera. Knows nothing of the app.
* **`bowshock-app-core`**: `Ctx` and the state it holds, the document and physics, settings and checks, the analyses' compute,
  the shared 3D renderer, `Request` / `Action`. Knows no screen and not `app::Message`.
* **The four screen crates never depend on each other.** `chrome` = `chrome/`, `prefs/`, `print/`; `simulate` = `simulate/`;
  `analyze` = `analyze/`; `build` = `build/`, `viewport/`, `export/`, `drag.rs`, `assembly.rs`.
* **`bowshock`** (the binary) composes them: the router, `app::Message`, the commands that need several screens, `drive`, `gallery`.

An item a screen needs from another screen is not the other screen's: move it down to `bowshock-app-core` (a type, a constant, a
pure function). An action on another screen is a `Request` variant. `cargo tree -p bowshock-analyze -e normal` must show no other
screen crate.

Every area (`parts_bin`, `viewport`, `lanes`, `inspector`, `simulate`, `analyze`, `chrome`) has the same shape:

```rust
pub enum Message { .. }                 // Debug + Clone; the area's own messages, plus `Request(Request)` if its view asks for something outside it
pub struct State { .. }                 // viewport's is `View`
impl State {
    pub fn new() -> Self;
    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Task<Action<Message>>;   // Build's areas take `&mut BuildCtx<'_>`
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message>;                  // Build's take `BuildRef<'a>`; own `Message` only
    pub fn on_key(&self, key: &keyboard::Key, mods: keyboard::Modifiers, ctx: &Ctx) -> Option<Message>;
}
```

`simulate` and `analyze` also have `tick(now)` / `animating()` (frame ticks), `viewport::View` has `sync(BuildRef)`, `tick`,
`animating`, `fit`.

`app::Message` has a variant for each area: `PartsBin(..)`, `Viewport(..)`, `Lanes(..)`, `Inspector(..)`,
`Simulate(..)`, `Analyze(..)`, `Chrome(..)`. **To add a message, add a variant to your own `Message` and handle it in your
own `update`.** Nothing in `app/mod.rs` changes. If your view needs a message from another area (e.g. the lanes select a part
the inspector shows), do not send it: put the effect in shared state (`ctx.selection`, `ctx.doc`; for the Build panes also the carry state in `BuildCtx::drag`) and every area
sees it on its next `view`. If you really need to trigger another area's behaviour or an app command, ask the app:

```rust
// bowshock-app-core/src/request.rs
pub enum Request { Mode(Mode), Undo, ShowAnalysis(Analysis), ViewportFocus(PartId), PrefsOpen(PrefsSection), .. }  // one variant per target
pub enum Action<M> { Own(M), Request(Request) }                      // a screen's task output
```

* From `update`, return `Task::done(Action::Request(Request::X))`; a task that finishes with the screen's own message is
  `.map(Action::Own)`. A view that needs one emits its own `Message::Request(Request::X)`, and `update` answers
  `Message::Request(r) => Task::done(Action::Request(r))`.
* The router (`app/route.rs`) lifts a screen's actions with `lift(Message::X)` (`Own` -> the app's variant for that screen,
  `Request` -> `Message::Request`) and routes `Message::Request(r)` first, as `request_message(r)`: exactly the `app::Message` the
  request stands for. A new request is a variant in `request.rs` and one arm in `request_message`; a payload type must live in
  app-core or below.
* `build::view` emits `build::Message` (a pane's message); the app maps it to its own variants with `build_message`.

Features: `test-support` (every library with test-only accessors, such as `Ctx::new` and `Ctx::select_parts`; the app enables it
in its dev-dependencies).

`view` borrows `ctx` for the element's lifetime (`'a`), so it can hand out `&'a str` / `&'a [T]` slices of document data
without cloning. Anything computed in `view` (a formatted `String`) is owned by the widget.

### Keyboard

One place: `app::shortcut` (`app/message.rs`) (global: Esc, F5, F2, Delete, Ctrl/Cmd+Z/Shift+Z/Y/N/O/S/Shift+S/E/L) and then, for keys that no
widget handled (`!captured`, so typing in a text field never triggers a shortcut), the active mode's areas are asked in order
via `on_key`. Add your shortcut in your own `on_key`; return your own `Message`. Build asks: parts bin, viewport, lanes,
inspector. Simulate and Analyze ask their one area. Modifier-free plain-character shortcuts must check
`modifiers.is_empty()` (Shift-only if intended): the global map already owns the command-key combinations.

## `Ctx`: the shared state

(`bowshock-app-core/src/ctx.rs`.)

```rust
pub struct Ctx {
    pub doc: Document,          // the open document: rocket(), edit*(), undo/redo, path, dirty, revision
    pub selection: Selection,   // None | Part(PartId) | Separation(stage)  (any part class: axial, radial group, internal)
    pub in_hand: bool,          // a part is in hand (the carry state itself is `bowshock_build::drag::Drags`, held beside `ctx` by the app and read by the Build screen through `BuildCtx` / `BuildRef`)
    pub physics: Physics,       // balance(), issues(), stages(), motors(), phase()
    pub units: UnitSystem,      // the display unit set: one unit per Family (Preferences > Units), kept in app-core's `settings.rs` (user config, not the rocket); format with bowshock_ui::units::{with_unit, bare, readout, len, len_unit} (also re-exported by `bowshock_ui::ui`)
    pub cursor: Option<Point>,  // window coordinates, app-wide
    pub mode: Mode,             // Build | Simulate | Analyze
    pub dark: bool,             // ctx.tokens() gives the design tokens of the current theme
    pub compare_configs: bool,  // "Compare all in lanes"
    pub notice: Option<(String, Instant)>,  // ctx.notify("text") shows it in the status strip for 3 s
    pub camera_fit: bool,       // set true to ask the viewport to frame the rocket once its mesh is current
    pub env: env::Env,          // runtime config read once from the process (BOWSHOCK_* vars, animate, freeze_flash)
}
```

`Ctx` is passed `&Ctx` to `view`/`on_key` and `&mut Ctx` to `update`. The app calls `Physics::sync` (recompute when the
document's revision or the phase changed), `View::sync` (rebuild the mesh) and drops a selection that no longer exists after
every message, so **an area never refreshes physics or the mesh by hand**.

## Editing the rocket and undo

Never mutate a `Rocket` directly. Everything goes through `ctx.doc`:

```rust
ctx.doc.edit("Resize fin", |r| r.set_radial(id, kind, count));      // one undo step (recorded only if something changed)
ctx.doc.edit_merging("Edit root chord", "root_chord:42", |r| ..);    // consecutive calls with the same key = ONE step
ctx.doc.seal();                                                      // end the merge run
```

* Scrubbing a field or dragging a handle sends many messages: use `edit_merging` with a key naming the thing being edited
  (`"resize:{id}"`), and call `ctx.doc.seal()` when the interaction ends (`viewport::Message::EditEnd` does it for handles; the
  app also seals on every mouse release). A run that ends exactly where it began leaves no step.
* A drag that takes parts out of the rocket and puts them back uses `begin_drag(label)` / `drag_update(|r| ..)` /
  `end_drag(commit)` through `bowshock_build::drag` (`start_axial`, `start_radial`, `grab`, `finish_axial`, `finish_radial`, `cancel`). A
  cancelled drag restores the **whole** pre-drag rocket (materials, finishes, overrides, internals, motors in every
  configuration). Add new drag kinds (e.g. an internal part in the lanes) as a field of `Drags` plus a start/finish pair in
  `bowshock-build/src/drag.rs`.
* Undo/redo (Ctrl/Cmd+Z, Ctrl/Cmd+Shift+Z, Ctrl+Y), dirty flag, the file name and the dirty square in the top bar,
  New/Open/Save/Save As (`.bowshock` is binary: `BOWSHOCK` magic, a `u16` version, then deflated CBOR; `Rocket::to_bytes` /
  `from_bytes`, layout and evolution rules in `bowshock-model/src/format.rs`) all live in app-core's `document.rs` and
  the binary's `app/files/`. `Document::revision()` increases on every change including live drag updates, undo and redo; derived data
  is stale when its revision differs.
* Configurations are part of the rocket: switching, adding, renaming, deleting a configuration are `ctx.doc.edit(..)` calls
  (see `chrome/mod.rs`, `chrome/config_picker/`), so they undo. Editing one in place is the motor chooser's edit mode
  (`Picker::edit`, opened by `chrome::Message::EditConfig`): it writes only the slots whose motor or delay changed, keeping the
  configuration's id, name, timing and ballast.

## Selection

`ctx.selection` is app-level and shared by the viewport, lanes and inspector. Set it directly
(`ctx.selection = Selection::Part(id)`); it is validated after every message. `Selection::Separation(n)` is the separation of
stage `n` from the stage ahead (`Stage::index` of the stage below the joint, from 1; the lower stage separates). The joint is
the rocket's own: `Rocket::separation_joints(n)` lists the eligible ones and `set_separation_joint(n, joint)` moves it (inspector
select = one `Move separation` step; the diamond in the viewport and the line in Station Lanes drag it through
`bowshock_build::drag::{move_separation, finish_separation}`, the document's drag support, so Esc restores it). While a part is being
carried by a drag it is out of the rocket but
stays selected.

**Multi-selection** (`Ctx::{toggle_part, select_one, selected_parts}`, on app-core's `selection_set.rs` `MultiSet<PartId>`; Simulate's flight selection uses `MultiSet<FlightId>`): `ctx.selection` stays one value, `Selection::Part(primary)`; the parts selected with it live
in a private list tied to that primary, read with `ctx.selected_parts()` (primary first) / `ctx.is_multi()`. Shift-click and
Cmd/Ctrl-click in the viewport (`viewport::Message::Toggle`) and in Station Lanes (`lanes::Message::Toggle`) call
`ctx.toggle_part(id)`; a plain click calls `ctx.select_one(..)`; Esc (no drag open) or an empty click clears. Anything that sets
`ctx.selection` directly makes a single selection, because the extras are void unless the selection is still their primary
(validated after every message, like the rest of the selection). With several parts selected the viewport draws brackets on every
one and a single `N PARTS` tag and **no handles** (a handle edits one part's dimension; the kit has no multi-handle gesture), the
lanes bracket every selected bar, the inspector (`build/inspector/multi.rs`) shows only the fields all of them share (the same
`Dim`, material kind, finish, mass override; a mixed value is empty with a `—` placeholder, `UnitInput::mixed`) and a typed value
sets every part as one undo step and Delete removes all of them as one step.

## Status strip while dragging (app-core `live.rs`)

A handle drag, a lane move/resize, a carried part or a scrubbed field is *live* while the document's drag or merged-edit run is
open (`Document::editing_live`, closed by the release). The balance before the first change is the baseline; each readout of the
strip whose value differs from it (`ctx.changing()`: MASS and the margin) is drawn `ink` at weight 600 (`status::readout_live` and friends) until the
release.

## Symmetry groups (design/components/Symmetry)

A radial group is one `RadialPart` (shared kind, start angle, count). Copies are lettered A, B, C (`bowshock_model::instance_letter`)
and a copy can loosen single fields from the group: `RadialPart::overrides` lists `(copy, RadialField, value)`
(`Rocket::unlink_field`, `relink_field`, `relink_copy`, `set_instance_dim`). **Everything that needs a copy's values reads
`RadialPart::effective(copy)` / `Rocket::effective_params(id, copy)` (the spec's `effective_params`), never the group's own**:
the mesh, picking, handles, `Rocket::component_mass` and `bowshock_sim::from_model` (copies with equal effective values fly
as one `FinSet`, so a canted fin B makes a set of two and a set of one) all do. Changing the count drops the overrides
(`set_radial`), so the inspector asks first. `Rocket::detach_radial` / `split_all_radial` freeze the effective values into the free
parts; `rejoin_radial(part, group, Winner)` merges a free part back (group's or part's settings win). Documents without
overrides serialise exactly as before (the list is skipped when empty), so there is no format-version bump.

`ctx.symmetry` (app-core `symmetry.rs`) is the view state the three surfaces share: `instance` (the clicked copy of the selected group,
set by a viewport click or the header letter; read with `copy_in(rocket, id)`) and `rejoin` (a free part and the group it is about
to join; set by the inspector's *Rejoin group* or by dropping the part's bar on the group's bar in the lanes, answered in the
inspector bar). Both are validated after every message. The inspector's symmetry UI is `build/inspector/symmetry.rs`
(`Link`, `linked`, `bar`): right-click a field of a group for *Unlink for this fin* / *Relink field*, link icons after the fields
once the group has overrides, the confirmation before a count change, and the rejoin choice.

## Bulkheads (model `bulkhead.rs`, `bay.rs`)

One internal kind, `InternalKind::Bulkhead(Bulkhead)`, is the solid bulkhead, the centering ring, the cup over a motor mount and the stepped closure of a coupler's end.
Its settings are `hole` (`Hole`: Auto is the outer diameter of the inner tube passing through it, else solid; Solid; Custom), `disc`
(`Disc`: thickness, `Stepped` Auto / On / Off, cap thickness, `Hardware` None / U-bolt / Eyebolt), `face` (Fore / Aft: where the hardware
stands), `cup` (`Cup`: Auto / Off / Depth) and an outer diameter that follows the bore (auto). An avionics bay's ends reuse `Disc`: a `BayEnd` is `closed` plus a `Disc`.
`Rocket::bulkhead_step` resolves the step: Auto is a cap at the coupler's outer diameter when the disc sits flush inside a coupler's end
(the disc then fills the coupler's bore), On steps it anywhere, Off never. `Rocket::bulkhead_cup` resolves the cup the same way (resolved
from the geometry, nothing stored): a disc whose aft face is on the fore end of a motor mount in its own tube is a one-piece plug, a solid
top as wide as the tube's bore plus sides (`PieceKind::Wall`, an annulus from the bore in to the mount's outer diameter) that reach `depth`
aft of it, one mount diameter unless `Cup::Depth` says otherwise (`Dim::CupDepth`, limited to the mount's length); both diameters follow the
tubes, and `Cup::Off` keeps a plain disc there. The top is solid whatever `hole` says, a cup's hardware is always on its fore face on the
axis, and its shaft and nut reach aft into the mount (`Rocket::cup_intrusion`): `MotorMount::blocked` carries it and `MotorMount::room` is the
longest motor the mount takes, which the motor-fit checks (design warnings, the motor picker) read. `Rocket::bulkhead_pieces` (and `Bay::pieces`, through
`Rocket::bay_pieces`) is the one list of solids (`Piece`: disc, cap, a cup's sides, rod, U-bolt, eyebolt; hardware is on the axis of a solid disc and off it,
in the middle of the width, on a ring): mass, the mesh, the lanes, the Print templates and Parts mode read it. The part's name follows the
result (`Rocket::part_label`: "Cup" on a mount, "Centering ring" with a hole, "Bulkhead" without), so a display name is always read through the rocket.
A cap and the hardware are sourced under `bay_closure_id` and `bay_fitting_id` of their bulkhead, as a bay's closures and fittings are. A cup
is one part in Parts mode (`NeedKind::Cup`: made, an unpriced `MADE_VENDOR` line, not a flat part), one row in the parts list with its sides under
it, and one template (its top, with a note of its sides); the viewport picks its sides as the cup (`mesh::cup_wall_shape`).

## Pods / strap-ons (model `pod.rs`, viewport `pods.rs`, render `pods.rs`)

A pod set is a `RadialPart` of kind `RadialKind::Pod { gap, body }` (count, angle, offset like fins; always on a core part, pods do not
nest). Its `PodBody` holds its own axial stack and the radial / internal parts on and in it, all in the one id space, so every id-taking
`Rocket` method works for a part inside a pod (it runs on `Rocket::pod_rocket`, the pod as a small rocket, and writes back).
`Rocket::parts()/radials()/internals()/stations()/index_of()` are **core only**; use `ids()`, `pods()`, `pod_of(id)`, `pod_frame(pod)`.
Mass includes every copy (parallel axis about the core axis); `bowshock-sim` flies each copy as an extra body (see `from_model.rs`).
The viewport looks at a pod copy through `pods::in_frame(&Camera, Pose)` (`Pose` is `render::pods::Pose`), a camera in the pod's own coordinates, so picking, handles,
brackets and the fin-landing surface reuse the core's code on the pod's small rocket; the mesh (`render::pods::append`) carries the pod's own mesh by the pose.
Grabbing any part of a pod carries the whole pod; the `POD ×N` tag under a selected pod part selects the set. Not supported: detaching
copies, nested pods, motors in pods.

## Physics

`ctx.physics` is a cache, current when `view` runs: `balance()` (mass, length, ref diameter, CG, CP, margin, CNα for the phase
on show at liftoff, `None` for an empty rocket), `issues()` (non-`Ok` warnings, each with an optional `part` to
select), `stages()`, `is_staged()`, `phase()`, `config_margin(id)`, `mounts_of_stage(rocket, stage)`, `motors()`
(the `MotorDb`: the bundled ThrustCurve.org catalogue, cached downloads `<motorId>.motor` and the user's `.eng` / `.rse` files from
`ctx.env.motors_dir`), `motor_origin(index)`, `add_downloaded(motor)`, `add_embedded(motor)` (a curve stored in an imported `.ork`), `gauge()` (animated margin gauge). Phase is a view
setting (`Phase::Full` or `Phase::UpperFrom(k)`), set from the status strip.

Motors are identified by `Motor::id` (`tc:<ThrustCurve motorId>` or `eng:<curve hash>`), and a configuration's `MotorRef`
carries that id, so two curves with one designation stay two motors. Look motors up with `from_model::find_motor` (id first,
then designation and maker) and make references with `from_model::motor_ref`; never match on the designation alone.

An OpenRocket 26.xx `.ork` stores user-defined curves as `thrustcurves/<digest>.rse` in its ZIP and names each motor by `<digest>`;
`ork::import` returns them raw (`embedded_curves`, `motor_digests`; the model crate has no motor parser). On import,
`files::use_embedded_curves` takes every referenced `(designation, maker, digest)` the database cannot resolve and has a stored curve,
parses it with `bowshock_motors::parse_rse`, and adds its first engine under the *design's* name (`Motor::renamed`: one digest under
three names is three motors, ids `eng:<hash of name + data>`) through `Physics::add_embedded`: a `File`-origin (USER) motor kept as
`<designation>-<hash>.eng` in the motors directory, so the saved document's `MotorRef` id resolves next session. The imported
references get those ids, and the load-time ThrustCurve lookup (`motor_fetch`) then finds nothing missing for them.

## Overlays and the viewport

The viewport pane is `viewport::View::view`; overlays (`assembly` for axial drags, `surface` for radial drags,
`manipulate` for selection/handles) are canvases that report to `viewport::Message` (`SnapNode`, `Surface`, `DropAxial`,
`DropRadial`, `Hover`, `Select`, `Grab`, `Edit`); `View::update` turns them into document edits
and drag calls. Camera messages (`Orbit`, `Pan`, `Zoom`, `Fit`, `Snap`, `Home`, `Roll`, `Tick`) are the same enum. The mesh
(`View::sync`) rebuilds from `ctx.doc.revision()`, hover, selection and the drag ghosts.

A part picked up from the rocket (`Drag::origin`) is out of the document while carried, with its radial and internal parts held in
`assembly::Origin` (motors: from `Document::drag_base`). Its ghost is the part landed by the same call a drop uses
(`assembly::land_carried`) with the part and all it carries drawn in the ghost state (`Marks::ghost` = `mesh::Ghost`, its
`carried`), so fins, rings and the loaded motor appear as they will. With no target (`Marks::free`) the same ghost, alone as a
small rocket (`assembly::free_rocket`), follows the cursor on the plane through the rocket's axis that faces the camera. A part
from the bin has no `origin`: its ghost is the bare part.

Handle edits (DirectEdit, Snapping): the model lists every part's handles (`Rocket::handle_specs`), reads and writes a dimension
(`Rocket::dim`, `clamp_dim`, `set_dim`, the same calls the Inspector uses) and offers snap targets (`Rocket::snap_targets`).
`viewport/handles.rs` places the handles for the camera, `viewport/snap.rs` picks the catching target, and `manipulate`
drives one drag as `Edit::Begin`, `Dim`/`Vertex`..., `End` (one undo step; `Cancel` restores). `BOWSHOCK_DRIVE_MODIFIERS`
(`shift`, `alt`, `ctrl`) holds modifiers for drive scripts (`scripts/directedit-snap.drive`).

## Runtime plumbing (app-core `env.rs`, `worker.rs`, `dialogs.rs`; ui `widgets/modal.rs`)

* `ctx.env` (`Env`) is the one place that reads `BOWSHOCK_*` variables and `$HOME` fallbacks (read once at launch;
  `Env::for_tests()` touches nothing on the host). It also carries `animate` and `freeze_flash`; nothing else holds global
  animation flags. Read config from `ctx.env`, never `std::env`.
* `worker` (app-core): `offload` / `perform` run one closure on a thread; `spawn_stream` / `spawn_iter` return a `Task` plus a
  `StreamHandle` (serial, `request_cancel`, `abort`) for cancellable beat + worker streams (optimiser).
* `dialogs` (app-core) wraps every `rfd` file dialog (`pick_file`, `pick_files`, `save_file`, `pick_bytes`, `pick_named_text`);
  `save_file` honours `ctx.env.export_file` so headless runs skip the dialog. Screens never import `rfd`.
* `bowshock_ui::widgets::modal::modal` is the one dimmed-scrim card (export, print, scale, unsaved changes); `widgets::modal::scrim` is the bare
  scrim. `App::intercept_modals` (in `app/route.rs`) owns Enter/Escape while one is open.

## Chrome (top bar, status strip, config menu, motor chooser)

`chrome::top_bar(ctx)` and `chrome::status_strip(&chrome_state, ctx)` return `Element<chrome::Message>` (the app maps it); menus and the chooser
are `chrome::State::overlay(ctx)`. The strip formats everything with `ctx.units`. Chrome-only state (open menu, rename
buffer, chooser, what the chooser remembers between openings) is `chrome::State`; its messages are `chrome::Message`.

The strip has three values, one home each: CONFIG (opens the menu), MASS and STAB (the gauge and the margin); a staged rocket has the
PHASE switch right after CONFIG whatever is selected. CG and CP are the markers on the rocket and in the lanes; their numbers (and the
margin, and what the numbers are measured at) are the tooltip of the STAB cell. Error, warning, and import-note chips open a
scrollable list; each issue that names a part has its own Show in Build action. File-operation errors stay visible until
dismissed or resolved; ordinary notices expire. The top-bar title is the one place to rename the rocket (an inline field
on `Rocket::name`; typing is one undo step); the Run button is the one Run control (see `top_bar.rs`), with a caret only when the Run
menu has a row (two or more flights in Simulate, or two or more configurations outside Analyze). Each flight uses its own motor and launch conditions.

The motor chooser is the module `chrome/config_picker/` (`Picker`, `Message`, `Outcome`, `Effect`): `mod.rs` holds the state,
`update` and the document edits (add, apply in place, save as copy); `view.rs` is the modal (about 80 % of the window, within a
900 × 600 minimum), `filters.rs` / `table.rs` / `detail.rs` its three regions, `quick.rs` the background flights. While it is
open `App::intercept_modals` lets only the clock, the cursor and its own messages through and `App::key` sends every key to it
(`Message::Key`). `Picker::update` returns an `Outcome` (`Stay` / `Close`) and collects the work it wants in `Effect`s that
`chrome::State` turns into tasks after each message (`take_effects`): the ThrustCurve.org search and download
(`config_picker::search`, `download`, on worker threads; `$BOWSHOCK_THRUSTCURVE_API` points the client elsewhere), the file
dialog, focus and scroll operations, and the **quick flights**. A quick flight (`quick::fly`, `bowshock_sim::simulate_summary`) is
one candidate motor in the stage's mount of a copy of the rocket (plugged, so its apogee does not depend on the delay), flown in
batches of a few motors per worker thread for the rows on screen first; answers are cached by (document revision, mount, motor,
digest of the other mounts' picks) in `quick::Cache`, which `chrome::State` keeps across openings (`Session`, with the motors
used lately).

## Bundled data (`data/`, the `bowshock-data` submodule)

Everything the app bundles is text you can edit and diff; no `.bin` is committed. A build packs or embeds it:

* `data/motors/<maker>/<designation>.eng` + `.toml` (one RASP file and one sidecar per motor, with the ThrustCurve listing and the
  shops' `[[offers]]`) and `SOURCE.toml`: `bowshock-motors/build.rs` packs them with the crate's own `raw.rs` / `store.rs` into
  `$OUT_DIR/thrustcurve.bin`, which `MotorDb::bundled()` embeds.
* `data/parts/<vendor>.jsonl` (the catalog pipeline's rows, sorted by id) and `SOURCE.toml`: `bowshock-parts/build.rs` packs them
  into `$OUT_DIR/parts.bin` for `Catalog::bundled()`. Motor rows of the pipeline are not parts: they are the motors' offers.
* `data/builder/items.toml`: the parts bin's tiles (`build/parts_bin/tiles.rs`), compiled in with `include_str!` and parsed once.
* `data/presets/*.json`: the built-in presets, every file in the folder (`bowshock-build/build.rs` lists them).

A build script reruns when anything in its folder changes, so editing a file rebuilds only that crate; a malformed file fails the
build with its path and line. Commands: `tc_catalog` (refreshes `data/motors` from ThrustCurve.org, keeping the offers), the `catalogue_audit`
example of `bowshock-motors` (which curves disagree with their listing, written to `data/motors/AUDIT.md`),
`split_catalog <catalog.json> data` (the parts pipeline's output → `data/parts` and the motor offers), `pack_motors` /
`pack_parts` (write the packed `.bin` to a path). See `data/README.md`.

## Tests and the drive harness

Logic is tested on the types in each crate (`cargo test -p bowshock-<crate>`: document, physics, drag, picker); tests that need a whole `App` (`App::update`, the screens' view tests) are the binary's, in `app/tests/`. UI is exercised headless:

```
cargo run -q -p bowshock -- drive [--example] <script> [out-dir]
```

`--example` loads the built-in example rocket (`assets/examples/hpr_l1_cert.bowshock`, kept in step with the model by
`app::files::tests::example_is_current`; regenerate with `BOWSHOCK_WRITE_EXAMPLE=1 cargo test -p bowshock example_is_current`).
Script syntax (including named targets) is in `drive.rs`; `scripts/shell.drive` exercises the chrome. A drive script cannot press shortcuts with
modifiers, so click the top-bar buttons or use `--example`.

### Drive targets

A script presses a *name*, not a pixel, wherever text cannot say what a thing is. `bowshock-ui/src/widgets/target.rs` is the one mechanism: a target
is a widget `Id` that the emulator finds the way it finds any widget (`click #id`), read only by the harness.

* **Singleton**: wrap the widget with `target::mark(content, Id::new("shell-view"))` (or give a `container` the id). Current ones:
  `#shell-view`, `#snap-step` (viewport toolbar), `#compare-menu`, `#export-menu` (Analyze triggers), `#inspector-more`,
  `#inspector-pencil` (Inspector header), `#run-menu` (top-bar Run caret). Text fields keep their own ids (`#parts-search`).
* **Family**: an id `kind:name` (`target::id(KIND, name)`), written in a script as `click tile "Nose cone"`; the kinds are listed in
  `target::KINDS` and parsed by `drive.rs`. `tile` (parts-bin tiles and motor / preset rows, by the name of their hover tip), `rail` (the bin's category buttons), `lane` (Station Lanes bars), `section` (an accordion head by its title, `click section "Geometry"`), `shelf` / `library` (a saved assembly's tile in the shelf's This rocket / Library list, by name).
* **Canvas items** have no widget to carry an id. `target::over(canvas, |size| targets)` wraps one and reports a rectangle per item
  from the same geometry the canvas draws (`Lanes::drive_targets`: a bar's name without its count, `#n` for the n-th of a name,
  `:fore` / `:aft` for a resize edge, each at a spot that a press lands on that bar). A new canvas with named items does the same.

Add a target when a new control has no text of its own; name it for what the user would call it, never for where it is. A target a
screen does not show fails the instruction like a missing text does (`failed.png`).
