//! Host: owns the embedded gpui app + overlay window and translates GLFW-style input into gpui events.
//! Everything runs on the thread that owns the GL context (Minecraft's render thread).
use crate::{
    assets::Assets,
    overlay::{Events, Overlay},
    protocol::UiTree,
};
use gpui::{
    AnyWindowHandle, AppContext as _, Bounds, CursorStyle, Entity, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point, ScrollDelta,
    ScrollWheelEvent, Size, TouchPhase, WindowBackgroundAppearance, WindowBounds, WindowOptions,
    embedded::{EmbeddedApp, EmbeddedHost},
    point, px, size,
};
use gpui_component::{Root, Theme, ThemeMode};
use std::{cell::RefCell, ffi::c_void, rc::Rc, time::{Duration, Instant}};

struct HostServices;
impl EmbeddedHost for HostServices {}

pub struct Host {
    app: EmbeddedApp,
    window: AnyWindowHandle,
    overlay: Entity<Overlay>,
    events: Events,
    viewport: (Size<Pixels>, f32),
    mouse: Point<Pixels>,
    pressed: Option<MouseButton>,
    modifiers: Modifiers,
    last_click: Option<(Instant, Point<Pixels>, MouseButton, usize)>,
    last_tree_json: String,
    pub frames: u64,
}

fn mods(bits: i32) -> Modifiers {
    Modifiers {
        shift: bits & 1 != 0,
        control: bits & 2 != 0,
        alt: bits & 4 != 0,
        platform: bits & 8 != 0,
        function: false,
    }
}

fn button(b: i32) -> Option<MouseButton> {
    match b {
        0 => Some(MouseButton::Left),
        1 => Some(MouseButton::Right),
        2 => Some(MouseButton::Middle),
        _ => None,
    }
}

/// GLFW key code -> (gpui key name, printable).
fn key_name(k: i32) -> Option<(String, bool)> {
    let named = |s: &str| Some((s.to_string(), false));
    match k {
        32 => Some(("space".into(), true)),
        39 => Some(("'".into(), true)),
        44 => Some((",".into(), true)),
        45 => Some(("-".into(), true)),
        46 => Some((".".into(), true)),
        47 => Some(("/".into(), true)),
        48..=57 => Some((((b'0' + (k - 48) as u8) as char).to_string(), true)),
        59 => Some((";".into(), true)),
        61 => Some(("=".into(), true)),
        65..=90 => Some((((b'a' + (k - 65) as u8) as char).to_string(), true)),
        91 => Some(("[".into(), true)),
        92 => Some(("\\".into(), true)),
        93 => Some(("]".into(), true)),
        96 => Some(("\u{60}".into(), true)),
        256 => named("escape"),
        257 | 335 => named("enter"),
        258 => named("tab"),
        259 => named("backspace"),
        260 => named("insert"),
        261 => named("delete"),
        262 => named("right"),
        263 => named("left"),
        264 => named("down"),
        265 => named("up"),
        266 => named("pageup"),
        267 => named("pagedown"),
        268 => named("home"),
        269 => named("end"),
        290..=301 => Some((format!("f{}", k - 289), false)),
        _ => None,
    }
}

impl Host {
    /// # Safety
    /// A GL 3.2+ core context must be current on this thread, and stay current for every later call.
    pub unsafe fn new(loader: &mut dyn FnMut(&str) -> *const c_void, logical: Size<Pixels>, scale: f32) -> anyhow::Result<Self> {
        let app = unsafe { EmbeddedApp::new(Rc::new(HostServices), Assets, loader) };
        app.set_default_viewport(logical, scale);
        let events: Events = Rc::new(RefCell::new(Vec::new()));
        let overlay_slot: Rc<RefCell<Option<Entity<Overlay>>>> = Rc::default();
        let window = app.update(|cx| -> anyhow::Result<AnyWindowHandle> {
            gpui_component::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            {
                let theme = Theme::global_mut(cx);
                theme.font_size = px(13.);
                // Root paints the theme background over the whole window; keep the game visible.
                theme.colors.background = gpui::transparent_black();
            }
            let events = events.clone();
            let slot = overlay_slot.clone();
            let handle = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds { origin: point(px(0.), px(0.)), size: logical })),
                    titlebar: None,
                    focus: true,
                    window_background: WindowBackgroundAppearance::Transparent,
                    ..Default::default()
                },
                move |window, cx| {
                    let overlay = cx.new(|_| Overlay::new(events));
                    *slot.borrow_mut() = Some(overlay.clone());
                    cx.new(|cx| Root::new(overlay, window, cx))
                },
            )?;
            Ok(handle.into())
        })?;
        let overlay = overlay_slot.borrow_mut().take().ok_or_else(|| anyhow::anyhow!("overlay view not created"))?;
        app.set_active(window, true);
        log::info!(target: "panel_host", "gpui overlay ready ({}x{} @{scale})", f32::from(logical.width), f32::from(logical.height));
        Ok(Self {
            app,
            window,
            overlay,
            events,
            viewport: (logical, scale),
            mouse: point(px(-1.), px(-1.)),
            pressed: None,
            modifiers: Modifiers::default(),
            last_click: None,
            last_tree_json: String::new(),
            frames: 0,
        })
    }

    pub fn set_tree_json(&mut self, json: &str) -> anyhow::Result<()> {
        if json == self.last_tree_json {
            return Ok(());
        }
        let tree: UiTree = serde_json::from_str(json)?;
        self.last_tree_json = json.to_string();
        let overlay = self.overlay.clone();
        self.app.update(|cx| overlay.update(cx, |o, cx| o.set_tree(tree, cx)));
        Ok(())
    }

    pub fn drain_events_json(&mut self) -> Option<String> {
        let evs: Vec<_> = self.events.borrow_mut().drain(..).collect();
        if evs.is_empty() { None } else { serde_json::to_string(&evs).ok() }
    }

    /// Pump gpui's main-thread queue and draw (or re-present) the overlay into the bound framebuffer.
    pub fn frame(&mut self, w: f32, h: f32, scale: f32) {
        let logical = size(px(w), px(h));
        if (logical, scale) != self.viewport {
            self.viewport = (logical, scale);
            self.app.set_viewport(self.window, logical, scale);
        }
        self.app.pump(Duration::from_millis(4));
        self.app.frame(self.window, false);
        self.frames += 1;
    }

    fn dispatch(&mut self, input: PlatformInput) -> bool {
        self.app.dispatch_input(self.window, input)
    }

    pub fn mouse_move(&mut self, x: f32, y: f32) {
        self.mouse = point(px(x), px(y));
        let ev = MouseMoveEvent { position: self.mouse, pressed_button: self.pressed, modifiers: self.modifiers };
        self.dispatch(PlatformInput::MouseMove(ev));
    }

    pub fn mouse_button(&mut self, b: i32, pressed: bool, mod_bits: i32) -> bool {
        let Some(button) = button(b) else { return false };
        self.modifiers = mods(mod_bits);
        if pressed {
            let now = Instant::now();
            let count = match self.last_click {
                Some((t, p, lb, n))
                    if lb == button
                        && now.duration_since(t) < Duration::from_millis(450)
                        && f32::from(p.x - self.mouse.x).abs() < 4.
                        && f32::from(p.y - self.mouse.y).abs() < 4. => n + 1,
                _ => 1,
            };
            self.last_click = Some((now, self.mouse, button, count));
            self.pressed = Some(button);
            self.dispatch(PlatformInput::MouseDown(MouseDownEvent {
                button,
                position: self.mouse,
                modifiers: self.modifiers,
                click_count: count,
                first_mouse: false,
            }))
        } else {
            let count = self.last_click.map_or(1, |c| c.3);
            self.pressed = None;
            self.dispatch(PlatformInput::MouseUp(MouseUpEvent { button, position: self.mouse, modifiers: self.modifiers, click_count: count }))
        }
    }

    pub fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        self.dispatch(PlatformInput::ScrollWheel(ScrollWheelEvent {
            position: self.mouse,
            delta: ScrollDelta::Lines(point(dx, dy)),
            modifiers: self.modifiers,
            touch_phase: TouchPhase::Moved,
        }))
    }

    /// action: 0 release, 1 press, 2 repeat (GLFW).
    pub fn key(&mut self, key: i32, action: i32, mod_bits: i32) -> bool {
        self.modifiers = mods(mod_bits);
        let Some((name, printable)) = key_name(key) else { return false };
        // Plain printable keys arrive as characters (text input); only send them as keystrokes with a
        // command modifier, so bindings like secondary-a / ctrl-c work without double-typing.
        let m = self.modifiers;
        if printable && !(m.control || m.alt || m.platform) {
            return false;
        }
        let keystroke = Keystroke { modifiers: m, key: name, key_char: None };
        if action == 0 {
            self.dispatch(PlatformInput::KeyUp(KeyUpEvent { keystroke }))
        } else {
            self.dispatch(PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held: action == 2 }))
        }
    }

    pub fn text(&mut self, s: &str) -> bool {
        self.app.insert_text(self.window, s)
    }

    pub fn wants_mouse(&self, x: f32, y: f32) -> bool {
        self.app.blocks_mouse_at(self.window, point(px(x), px(y))) || self.overlay_dragging()
    }

    fn overlay_dragging(&self) -> bool {
        let o = self.overlay.clone();
        self.app.update(|cx| o.read(cx).drag.is_some())
    }

    pub fn wants_keyboard(&self) -> bool {
        self.app.wants_text_input(self.window)
    }

    pub fn cursor(&self) -> i32 {
        match self.app.cursor_style() {
            CursorStyle::IBeam | CursorStyle::IBeamCursorForVerticalLayout => 1,
            CursorStyle::PointingHand => 2,
            CursorStyle::ResizeLeftRight | CursorStyle::ResizeColumn | CursorStyle::ResizeLeft | CursorStyle::ResizeRight => 3,
            CursorStyle::ResizeUpDown | CursorStyle::ResizeRow | CursorStyle::ResizeUp | CursorStyle::ResizeDown => 4,
            CursorStyle::Crosshair => 5,
            _ => 0,
        }
    }

    /// Drop keyboard focus (called when the player clicks into the game).
    pub fn blur(&mut self) {
        let w = self.window;
        self.app.update(|cx| {
            let _ = w.update(cx, |_, window, _| window.blur());
        });
        self.pressed = None;
    }

    pub fn debug_hitboxes(&self) -> Vec<String> {
        self.app.debug_hitboxes(self.window).into_iter().map(|(id, b)| format!("{id:?} {b:?}")).collect()
    }

    pub fn top_panel(&self) -> Option<String> {
        let o = self.overlay.clone();
        self.app.update(|cx| o.read(cx).top_panel())
    }

    pub fn debug_json(&self) -> String {
        let o = self.overlay.clone();
        let (positions, order, menu, drag) = self.app.update(|cx| {
            let o = o.read(cx);
            let pos: serde_json::Map<String, serde_json::Value> =
                o.positions.iter().map(|(k, v)| (k.clone(), serde_json::json!([f32::from(v.x), f32::from(v.y)]))).collect();
            (pos, o.order.clone(), o.open_menu.clone(), o.drag.as_ref().map(|d| d.0.clone()))
        });
        serde_json::json!({
            "frames": self.frames,
            "viewport": [f32::from(self.viewport.0.width), f32::from(self.viewport.0.height), self.viewport.1],
            "mouse": [f32::from(self.mouse.x), f32::from(self.mouse.y)],
            "wantsMouseAtCursor": self.wants_mouse(f32::from(self.mouse.x), f32::from(self.mouse.y)),
            "wantsKeyboard": self.wants_keyboard(),
            "cursor": self.cursor(),
            "positions": positions,
            "order": order,
            "openMenu": menu,
            "dragging": drag,
        })
        .to_string()
    }

    pub fn shutdown(self) {
        self.app.shutdown();
    }
}
