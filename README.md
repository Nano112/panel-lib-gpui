# panel-lib-gpui (prototype)

panel-lib's overlay rebuilt on [gpui](https://crates.io/crates/gpui) (Apache-2.0), rendered inside Minecraft's GL context.
See [docs/architecture.md](docs/architecture.md) for the design, verification results and the plan.

* Headless renderer/host test: `cd native && cargo run -p panel_host --bin overlay_test -- /tmp`
* Game: `cd fabric && ./gradlew runClient` (1.21.11). Press **J** to toggle the overlay.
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
