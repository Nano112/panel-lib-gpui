# panel-lib on GPUI: architecture, feasibility, plan

**Verdict: feasible, and a working vertical slice runs in Minecraft 1.21.11 today.** gpui (Apache-2.0) draws
panel-lib's overlay inside Minecraft's own GL context. Input routing follows panel-lib's rules (pass-through, game
focus, Escape order). The slice is verified end-to-end in a real client by `scripts/verify_ingame.py` (21/21
checks, three consecutive runs) through MC-Inspector. No Zed GPL crates are used: only `gpui` 0.2.2 and
`gpui-component` 0.5.1, both Apache-2.0.

## Options considered

| Option | Verdict |
|---|---|
| (a) Native transparent GPUI window over MC, synced to its bounds | Rejected. Focus fights with MC, no cross-process child windows on macOS, breaks with fullscreen and Spaces, cursor pass-through is per-OS, and MC 26.3 moves windowing to SDL3. |
| (b1) Offscreen GPUI (Metal/Vulkan/D3D) shared with MC's GL (IOSurface / DXGI-WGL / DMA-BUF) | Works, but needs one interop path per OS, cross-API sync and an extra copy. |
| (b2) Offscreen GPUI + RGBA upload | Simple but costs a CPU readback every frame. |
| **(c) In-process "embedded platform": gpui renders its `Scene` straight into MC's framebuffer** | **Chosen.** One GL renderer covers macOS, Linux and Windows. No interop, no second window, input comes from MC's own handlers (so it works with GLFW or SDL3). |

## How it works

```
Kotlin mod (Fabric)                          Rust cdylib panel_host (JNI)
─────────────────────────────────────────    ──────────────────────────────────────────────
PanelLibGpuiApi (registerMod/panel/menu…)    host.rs   EmbeddedApp + window + Root(Overlay)
Ui builder → JSON tree (sent only if changed) ─► overlay.rs  toolbar · menus · panels · modal
Registry.dispatch ◄─ events "panel/widget" ──    protocol.rs UiTree / UiEvent (serde)
Overlay.render() @ RenderSystem.flipFrame HEAD ─► frame(): pump gpui tasks → draw Scene into FBO 0
InputRouter (Mouse/Keyboard mixins) ──────────► mouse/key/text → gpui PlatformInput
  wantsMouse / wantsKeyboard ◄─────────────────  occluding-hitbox test / focused text input
```

* **gpui fork** (`native/vendor/gpui`): purely additive `platform/embedded` module. It contains a host-pumped
  dispatcher (main-thread queue, worker pool, timers), a virtual `PlatformWindow`, and an OpenGL 3.2 core /
  GLSL 150 port of gpui's shaders: quads (gradients, dashed borders), shadows, underlines, mono/poly sprites,
  and MSAA paths. It saves and restores all GL state around each draw. Text uses CoreText on macOS and
  cosmic-text on Linux.
* **Pass-through rule:** a click goes to the UI only if an *occluding* hitbox (`.occlude()`) contains the cursor.
  Every UI surface occludes, and the empty game area has no occluding hitbox. A press on the game area enters
  game focus, exactly as panel-lib does.
* **Lifecycle** (ported from panel-lib `Overlay.kt`):
  * visible = open ∨ any panel open ∨ modal ∨ `frameHook.keepsOverlayOpen`; hidden while a vanilla Screen
    is open; focused = visible ∧ ¬gameFocus;
  * Escape order: leave game focus → modal → top panel (z-order comes from gpui) → hide overlay;
  * mouse-look and `grabMouse` are cancelled while focused; a release is consumed only if its press was;
  * scroll passes through except over UI; keys pass through unless a text input is focused.
* **JVM boundary:** JNI (`jni` 0.21) from `bridge/Native.java`. Panama FFM is final only from Java 22, and the
  1.21.x targets run on Java 21. Every call happens on the render thread, panics are caught at the boundary
  and disable the overlay, and the native library is extracted from the jar
  (`natives/<os>-<arch>/`, built by the Gradle `cargoBuild` task).

## Verification

* `native/…/bin/overlay_test.rs` (headless CGL) drives the real host and checks 15 behaviours:
  * render and pass-through;
  * drag, close, menu;
  * gpui-component Button, Checkbox and Input;
  * typing, Backspace, Cmd+A;
  * blur.
* `scripts/verify_ingame.py` drives a live 1.21.11 client through MC-Inspector and checks 21 behaviours:
  * keybind, menu, panel;
  * drag, widgets, typing (keys don't leak to MC);
  * scroll pass-through and capture;
  * modal, game focus with real mouse grab, the Escape chain.
* Run 3× consecutively: 21/21 each time. Screenshots are in `docs/verification/`.
* Also checked manually through MC-Inspector:
  * menu-driven accent re-theming;
  * z-order raise on click;
  * hover cursors (I-beam on inputs, hand on `cursor_pointer` elements);
  * coexisting with ImGui panel-lib 0.1.5, which MC-Inspector bundles. Both can be open; their draw order is
    undefined because both draw at flipFrame HEAD.
* **MC-Inspector upgrade** (local branch `feat/synthetic-input-isolation` in a separate worktree, not pushed).
  While injected input is recent and the cursor is free, real OS cursor moves are dropped. Without this, a human's
  idle cursor over the window, which GLFW reports on every poll on macOS, overwrote the injected position
  between `mouse_move` and the click.

## Vulkan / future Minecraft renderers

Only two parts of the stack are tied to OpenGL:
1. `gl_renderer.rs` + `gl_atlas.rs` + `shaders.glsl` (~1.3k lines), which turn a gpui `Scene` into draw calls;
2. the present hook (`RenderSystem.flipFrame`, or `GlSurface.present` on 26.2).

gpui, the embedded platform, layout, text, input routing, JNI and the Kotlin API don't depend on the graphics
API. Moving to a Vulkan Minecraft therefore means swapping the scene renderer, not rebuilding. I haven't been able
to test against a Vulkan-backed MC build: none is in the local Loom caches, and panel-lib doesn't reference one
yet. The recommended order:

1. **Blaze3D backend (recommended).** Render the gpui `Scene` through MC's own `GpuDevice` / `RenderPass` /
   `RenderPipeline` abstraction from Kotlin. Rust packs the same instance data it packs today; Kotlin uploads it
   to a `GpuBuffer` and draws with pipelines built from our shaders (MC compiles GLSL for whichever backend is
   active). Advantages:
   * works unchanged on MC's OpenGL and Vulkan backends;
   * MC owns synchronisation;
   * no native graphics handles cross JNI.
   The atlas becomes a `GpuTexture`. Cost: shaders move to MC's pipeline/uniform conventions, and the drawing
   code is versioned with Stonecutter like panel-lib already is.
2. **Native Vulkan backend.** Adopt MC's `VkDevice`/queue, record our own command buffer into the swapchain image
   before present, and synchronise with semaphores. Fastest, but tied to MC's internal Vulkan objects and their
   churn.
3. **Fallback.** Rasterise on the CPU and upload one RGBA texture via Blaze3D. Simplest, but slower.

To keep that swap cheap, the next step puts `GlRenderer` behind a small `SceneRenderer` trait.

## Implementation plan (from slice to panel-lib replacement)

1. **Renderer abstraction:** a `SceneRenderer` trait with the GL backend; prototype the Blaze3D backend on 26.x.
2. **Version matrix:** add Stonecutter (1.21.8 → 26.3), `GlSurface` present for 26.2+, and SDL3 input for 26.3.
   Per-target natives come from CI on macOS arm64/x64, Linux x64 and Windows x64.
3. **Windows text:** add a DirectWrite text system to the fork (the embedded platform currently falls back to no
   text there). Validate Linux with cosmic-text.
4. **Full API parity:** `rawPanel`, `registerIcons`, a structured `setTheme` (tokens → gpui-component theme),
   `drainTypedChars`, `markSyntheticInput`, config `panellib.json`, persisted panel layout, and a clipboard
   through `EmbeddedHost` (GLFW/SDL).
5. **Dock + embedded game:** a gpui-component `Dock` with the game as a pass-through dock panel, reusing
   panel-lib's `GameViewport` resize-spoofing and blit.
6. **Faster protocol:** replace the per-change JSON tree with a compact binary op buffer, diffed by widget id,
   and allow Rust-side custom components (charts, trees, tables, virtual lists) registered by id.
7. **Compatibility:** an Axiom/editor-ownership suspend, a Sodium/Iris present path, and IME composition.
8. **Migration:** ship as panel-lib 0.2 behind a config flag (`renderer: imgui|gpui`) until parity.

## Repo map

* `native/vendor/gpui`: gpui 0.2.2 plus `src/platform/embedded/*` (Apache-2.0, see LICENSE-APACHE)
* `native/crates/panel_host`: host, overlay, protocol, JNI, headless tests
* `fabric/`: Fabric mod `panellib_gpui` (1.21.11). Run with `./gradlew runClient`; J toggles the overlay.
* `scripts/mci.py`, `scripts/verify_ingame.py`: MC-Inspector client and the in-game verification suite
