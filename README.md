# panel-lib-gpui (prototype)

panel-lib's overlay rebuilt on [gpui](https://crates.io/crates/gpui) (Apache-2.0), rendered inside Minecraft's GL context.
See [docs/architecture.md](docs/architecture.md) for the design, verification results and the plan.

* Headless renderer/host test: `cd native && cargo run -p panel_host --bin overlay_test -- /tmp`
* Minecraft versions: 1.21.8, 1.21.9, 1.21.10, 1.21.11, 26.1, 26.2 and 26.3 (Stonecutter; sources are kept in
  1.21.11 form and `Compat.kt` holds the per-version calls).
* 26.3's Vulkan backend: gpui still renders with OpenGL, in a hidden SDL window's context of its own; the frame is read
  back, uploaded and blended onto Minecraft's main render target before the swapchain blit (`OffscreenOverlay.kt`,
  `FrameMixin`). The read-back and upload only happen on frames where gpui painted a new scene; docked, the game frame
  is copied into a window-size composite next to the panels, which Minecraft blits instead of its own frame.
  `scripts/perf.py` compares fps per client (closed, floating, docked).
  `--graphicsBackend vulkan` forces it (the options.txt setting is reset after a crashed start).
* Game: `cd fabric && ./gradlew :<version>:runClient` (`./gradlew runClient` runs the active version, 1.21.11).
  Press **J** to toggle the overlay. `-PquickPlayWorld=<save>` loads a world at launch. Each version has its own run
  folder in `fabric/run/<version>`.
* All versions: `./gradlew buildAllVersions`, `./gradlew publishAllToMavenLocal`.
* Dev test driver (any version, no MC-Inspector needed): `-PgpuiDriver=<file>` makes the client run commands
  appended to that file (`key`, `text`, `click`, `open`, `shot`, `screen`, `button`, `state`; see `DevDriver.kt`).
* All versions at once: `scripts/smoke.py` starts one client per version in parallel (MC-Inspector's `fleet.py`),
  drives the demo panel on each with the test driver and checks the reported state; screenshots land in
  `build/smoke/`. 26.3 runs twice, with OpenGL and with Vulkan (`--no-vulkan` skips the second). `scripts/remote-smoke.sh [host]` syncs this checkout to a Linux machine, runs it there and copies
  the screenshots back (`FLEET_REPO=<mc-inspector checkout>` syncs its fleet scripts too). On Linux the native library builds as `libpanel_host.so`.
  Input goes through Minecraft's own handlers, so the per-version input translation is exercised.
* In-game verification (needs MC-Inspector ≥ 0.1.2 with synthetic-input isolation in `fabric/libs`):
  `/usr/bin/python3 scripts/verify_ingame.py`

## Dashboards, docking and primitives

* **Docking:** panels float, dock left/right/bottom, group as tabs, and split, using the vendored gpui-component
  `DockArea` (`native/vendor/gpui-component`, Apache-2.0). Drag a tab between docks, or onto the game to
  float it. Drag a floating panel's title to a screen edge to dock it. Floating panels have a dock button and
  docked panels have a float button. API: `ModHandle.panel(..., dock = Dock.RIGHT)`, `PanelHandle.dock(...)`,
  `PanelLibGpuiApi.applyLayout(Layout(...))`.
* **Game viewport as a panel:** while anything is docked, Minecraft renders at the size of the dock's centre and
  is blitted into it (`Viewport.kt`). Docks sit beside the world instead of covering it, and the HUD and crosshair
  stay inside the viewport. Vanilla screens get the full window back.
* **Primitives (`Ui` builder):**
  * text, heading, tag, badge, key/value, progress, stat tile with sparkline;
  * row, column, columns, grid, card, collapsible, tabs, scroll;
  * button, checkbox, switch, input, slider, radio, select, swatches;
  * sortable table, tree, log;
  * line, bar, sparkline, gauge, donut and heatmap charts.
* **Images and icons:** `image(tex = glId, ...)` draws any GL texture from Minecraft's context (schematic previews,
  avatars, offscreen renders; `flip` for framebuffer targets, `opaque` to ignore alpha) and `interactiveImage` reports drags
  and wheel steps. Font Awesome glyphs (`Icons.*`) work inside any label, and the UI font is Inter (both bundled; licences in
  `native/crates/panel_host/assets/fonts`). Also: `clickable` cards, `box`, `tooltip`, disabled / selected / tooltip
  buttons, multiline and masked inputs.
* **Using it from another mod:** `cd fabric && ./gradlew publishAllToMavenLocal`, then
  `modImplementation` (`implementation` on 26.x) + `include("dev.harrison:panel-lib-gpui-mc<minecraft version>:<version>")`
  and a `panellib_gpui` entrypoint.
  The demo menus only load in this project's own `runClient` (`-Dpanellib.gpui.demos=true`).
* **Demo:** the *Dashboards* menu has performance, player, minimap, entities, world-controls and console panels,
  plus a widget gallery. Its *Dashboard layout* preset docks them all.
* **Headless render of any tree:**
  `native/target/release/gallery tree.json out.png [commands.jsonl] [WxH]`.

## Hot reload

* **Native (Rust):** `./gradlew runClient` passes `-Dpanellib.gpui.devNative=<cargo output>`. Run
  `cargo build --release -p panel_host --lib` and the running game swaps in the new library within about a second.
  `DevReload.kt` exports the dock layout, shuts the old host down, loads a fresh copy (its `JNI_OnLoad`
  re-binds `Native`'s methods) and restores the layout. Kotlin state is untouched. The old image stays mapped.
  gpui's Objective-C class registration is patched to reuse already-registered classes.
* **Kotlin:** run the client in debug from IntelliJ and use *Reload changed classes* (method bodies, or
  structural changes on JetBrains Runtime with enhanced class redefinition).
