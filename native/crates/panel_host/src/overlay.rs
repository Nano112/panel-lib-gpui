//! The overlay root view: toolbar with per-mod menus, floating draggable panels, confirm modal.
//! Everything that should capture the mouse is marked .occlude(), so it has a hitbox; the empty game
//! area has none, which is how the host decides to pass input through to Minecraft.
use crate::protocol::{MenuSpec, ModalSpec, Node, PanelSpec, UiEvent, UiTree};
use gpui::{
    AnyElement, App, AppContext as _, Context, DispatchPhase, Entity, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window, canvas, deferred, div, hsla, point,
    prelude::FluentBuilder as _, px, relative, rgb,
};
use gpui_component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    input::{Input, InputEvent, InputState},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub type Events = Rc<RefCell<Vec<UiEvent>>>;

pub const TOOLBAR_H: f32 = 30.;

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}
fn surface() -> Hsla {
    let mut h = c(0x16171b);
    h.a = 0.97;
    h
}
fn surface2() -> Hsla {
    c(0x1f2026)
}
fn border() -> Hsla {
    c(0x2d2f37)
}
fn text() -> Hsla {
    c(0xe6e7ea)
}
fn text_dim() -> Hsla {
    c(0x8b8f98)
}

pub fn parse_hex(s: &str) -> Option<Hsla> {
    let s = s.trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(match s.len() {
        6 => c(v),
        8 => gpui::rgba(v).into(),
        _ => return None,
    })
}

struct InputSlot {
    state: Entity<InputState>,
    last_tree_value: String,
    _sub: Subscription,
}

pub struct Overlay {
    pub tree: UiTree,
    events: Events,
    pub positions: HashMap<String, Point<Pixels>>,
    pub order: Vec<String>,
    pub drag: Option<(String, Point<Pixels>)>,
    pub open_menu: Option<String>,
    inputs: HashMap<String, InputSlot>,
    spawned: usize,
}

impl Overlay {
    pub fn new(events: Events) -> Self {
        Self {
            tree: UiTree::default(),
            events,
            positions: HashMap::new(),
            order: Vec::new(),
            drag: None,
            open_menu: None,
            inputs: HashMap::new(),
            spawned: 0,
        }
    }

    pub fn set_tree(&mut self, tree: UiTree, cx: &mut Context<Self>) {
        if self.tree != tree {
            self.tree = tree;
            cx.notify();
        }
    }

    fn emit(&self, e: UiEvent) {
        self.events.borrow_mut().push(e);
    }

    fn raise(&mut self, id: &str) {
        if let Some(i) = self.order.iter().position(|x| x == id) {
            let v = self.order.remove(i);
            self.order.push(v);
        }
    }

    /// Topmost panel first (for Escape → close top panel).
    pub fn top_panel(&self) -> Option<String> {
        self.order.last().cloned()
    }

    fn sync_panels(&mut self, viewport: gpui::Size<Pixels>) {
        let ids: Vec<String> = self.tree.panels.iter().map(|p| p.id.clone()).collect();
        self.order.retain(|id| ids.contains(id));
        for id in &ids {
            if !self.order.contains(id) {
                self.order.push(id.clone());
                if !self.positions.contains_key(id) {
                    let n = self.spawned as f32;
                    self.spawned += 1;
                    self.positions.insert(id.clone(), point(px(48. + 36. * (n % 8.)), px(TOOLBAR_H + 24. + 36. * (n % 8.))));
                }
            }
        }
        // Keep panels reachable after a resize.
        for p in &self.tree.panels {
            if let Some(pos) = self.positions.get_mut(&p.id) {
                *pos = clamp_pos(*pos, p.w, viewport);
            }
        }
        if let Some(m) = &self.open_menu {
            if !self.tree.menus.iter().any(|x| &x.id == m) {
                self.open_menu = None;
            }
        }
    }

    fn input_state(&mut self, full: &str, value: &str, placeholder: &str, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(slot) = self.inputs.get_mut(full) {
            if slot.last_tree_value != value {
                slot.last_tree_value = value.to_string();
                if slot.state.read(cx).value().as_ref() != value {
                    let v = value.to_string();
                    slot.state.update(cx, |s, cx| s.set_value(v, window, cx));
                }
            }
            return slot.state.clone();
        }
        let (ph, v) = (placeholder.to_string(), value.to_string());
        let state = cx.new(|cx| InputState::new(window, cx).placeholder(ph).default_value(v));
        let events = self.events.clone();
        let id = full.to_string();
        let sub = cx.subscribe_in(&state, window, move |_, state: &Entity<InputState>, e: &InputEvent, _, cx| match e {
            InputEvent::Change => {
                let v = state.read(cx).value().to_string();
                events.borrow_mut().push(UiEvent::new("change", id.clone()).with(v));
            }
            InputEvent::PressEnter { .. } => {
                let v = state.read(cx).value().to_string();
                events.borrow_mut().push(UiEvent::new("submit", id.clone()).with(v));
            }
            _ => {}
        });
        self.inputs.insert(full.to_string(), InputSlot { state: state.clone(), last_tree_value: value.to_string(), _sub: sub });
        state
    }

    fn render_node(&mut self, panel: &str, node: &Node, accent: Hsla, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match node {
            Node::Text { s, dim } => div().when(*dim, |d| d.text_color(text_dim())).child(s.clone()).into_any_element(),
            Node::Heading { s } => div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(s.clone()).into_any_element(),
            Node::Button { id, label, variant } => {
                let full = format!("{panel}/{id}");
                let events = self.events.clone();
                let b = Button::new(SharedString::from(full.clone())).label(label.clone()).small();
                let b = match variant.as_deref() {
                    Some("primary") => b.primary(),
                    Some("danger") => b.danger(),
                    Some("success") => b.success(),
                    Some("warning") => b.warning(),
                    _ => b,
                };
                b.on_click(move |_, _, _| events.borrow_mut().push(UiEvent::new("click", full.clone())))
                    .into_any_element()
            }
            Node::Checkbox { id, label, checked } => {
                let full = format!("{panel}/{id}");
                let events = self.events.clone();
                Checkbox::new(SharedString::from(full.clone()))
                    .label(label.clone())
                    .checked(*checked)
                    .on_click(move |v: &bool, _, _| events.borrow_mut().push(UiEvent::new("toggle", full.clone()).with(*v)))
                    .into_any_element()
            }
            Node::Input { id, value, placeholder } => {
                let full = format!("{panel}/{id}");
                let state = self.input_state(&full, value, placeholder, window, cx);
                Input::new(&state).small().into_any_element()
            }
            Node::Progress { value } => div()
                .h(px(6.))
                .w_full()
                .rounded_full()
                .bg(surface2())
                .child(div().h_full().w(relative(value.clamp(0., 1.))).rounded_full().bg(accent))
                .into_any_element(),
            Node::Tag { s, kind } => {
                let col = match kind.as_deref() {
                    Some("success") => c(0x3fb950),
                    Some("danger") => c(0xf85149),
                    Some("warning") => c(0xd29922),
                    _ => accent,
                };
                div()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded(px(4.))
                    .text_size(px(11.))
                    .bg(col.opacity(0.18))
                    .text_color(col)
                    .child(s.clone())
                    .into_any_element()
            }
            Node::KeyValue { k, v } => div()
                .flex()
                .flex_row()
                .child(div().flex_1().text_color(text_dim()).child(k.clone()))
                .child(div().child(v.clone()))
                .into_any_element(),
            Node::Row { children } => {
                let mut kids = Vec::with_capacity(children.len());
                for ch in children {
                    kids.push(self.render_node(panel, ch, accent, window, cx));
                }
                div().flex().flex_row().items_center().gap(px(8.)).children(kids).into_any_element()
            }
            Node::Separator => div().h(px(1.)).w_full().bg(border()).into_any_element(),
        }
    }

    fn render_panel(&mut self, p: &PanelSpec, accent: Hsla, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let pos = self.positions[&p.id];
        let id = p.id.clone();
        let mut body = Vec::with_capacity(p.body.len());
        for n in &p.body {
            body.push(self.render_node(&id, n, accent, window, cx));
        }
        let dragging = self.drag.as_ref().is_some_and(|(d, _)| d == &id);
        div()
            .id(SharedString::from(format!("panel:{id}")))
            .absolute()
            .left(pos.x)
            .top(pos.y)
            .w(px(p.w))
            .occlude()
            .bg(surface())
            .border_1()
            .border_color(if dragging { accent } else { border() })
            .rounded(px(8.))
            .shadow_lg()
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, cx.listener({
                let id = id.clone();
                move |this, _: &MouseDownEvent, _, cx| {
                    this.raise(&id);
                    cx.notify();
                }
            }))
            .child(
                div()
                    .id(SharedString::from(format!("panel-title:{id}")))
                    .h(px(30.))
                    .px(px(10.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .bg(surface2())
                    .border_b_1()
                    .border_color(border())
                    .on_mouse_down(MouseButton::Left, cx.listener({
                        let id = id.clone();
                        move |this, ev: &MouseDownEvent, _, cx| {
                            let pos = this.positions[&id];
                            this.drag = Some((id.clone(), ev.position - pos));
                            this.raise(&id);
                            cx.notify();
                        }
                    }))
                    .child(div().w(px(3.)).h(px(14.)).mr(px(8.)).rounded(px(2.)).bg(accent))
                    .child(div().flex_1().font_weight(FontWeight::MEDIUM).child(p.title.clone()))
                    .child(
                        div()
                            .id(SharedString::from(format!("panel-close:{id}")))
                            .size(px(20.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.))
                            .cursor_pointer()
                            .text_color(text_dim())
                            .hover(|s| s.bg(c(0x3a3d46)).text_color(text()))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener({
                                let id = id.clone();
                                move |this, _, _, _| this.emit(UiEvent::new("close", id.clone()))
                            }))
                            .child("✕"),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(format!("panel-body:{id}")))
                    .p(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .max_h(px(p.h))
                    .overflow_y_scroll()
                    .children(body),
            )
            .into_any_element()
    }

    fn render_menu(&self, m: &MenuSpec, cx: &mut Context<Self>) -> AnyElement {
        let items = m.items.iter().enumerate().map(|(i, it)| {
            if it.separator {
                return div().h(px(1.)).my(px(4.)).bg(border()).into_any_element();
            }
            let id = it.id.clone();
            div()
                .id(SharedString::from(format!("menu-item:{}:{i}", m.id)))
                .px(px(10.))
                .py(px(4.))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.))
                .child(div().w(px(12.)).child(if it.checked == Some(true) { "✓" } else { "" }))
                .child(it.label.clone())
                .when(!it.enabled, |d| d.text_color(text_dim()))
                .when(it.enabled, |d| {
                    d.cursor_pointer().hover(|s| s.bg(surface2())).on_click(cx.listener(move |this, _, _, cx| {
                        this.emit(UiEvent::new("menu", id.clone()));
                        this.open_menu = None;
                        cx.notify();
                    }))
                })
                .into_any_element()
        });
        div()
            .id(SharedString::from(format!("menu:{}", m.id)))
            .absolute()
            .top(px(TOOLBAR_H - 4.))
            .left_0()
            .min_w(px(210.))
            .occlude()
            .bg(surface())
            .border_1()
            .border_color(border())
            .rounded(px(6.))
            .shadow_lg()
            .py(px(4.))
            .flex()
            .flex_col()
            .children(items)
            .into_any_element()
    }

    fn render_toolbar(&self, accent: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let menus = self.tree.menus.iter().map(|m| {
            let open = self.open_menu.as_deref() == Some(m.id.as_str());
            let id = m.id.clone();
            div()
                .relative()
                .child(
                    div()
                        .id(SharedString::from(format!("menu-button:{}", m.id)))
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(4.))
                        .cursor_pointer()
                        .hover(|s| s.bg(surface2()))
                        .when(open, |d| d.bg(surface2()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_menu = if this.open_menu.as_deref() == Some(id.as_str()) { None } else { Some(id.clone()) };
                            cx.notify();
                        }))
                        .child(m.title.clone()),
                )
                .when(open, |d| d.child(deferred(self.render_menu(m, cx)).with_priority(2)))
        });
        div()
            .id("toolbar")
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(TOOLBAR_H))
            .occlude()
            .bg(surface())
            .border_b_1()
            .border_color(border())
            .flex()
            .flex_row()
            .items_center()
            .px(px(8.))
            .gap(px(2.))
            .child(div().text_color(accent).font_weight(FontWeight::SEMIBOLD).mr(px(10.)).child("panel-lib"))
            .children(menus)
            .child(div().flex_1())
            .when_some(self.tree.status.clone(), |d, s| d.child(div().text_color(text_dim()).text_size(px(12.)).child(s)))
            .into_any_element()
    }

    fn render_modal(&self, m: &ModalSpec, cx: &mut Context<Self>) -> AnyElement {
        let (yes_id, no_id) = (m.id.clone(), m.id.clone());
        let confirm = Button::new("modal-confirm").label(m.confirm.clone()).small();
        let confirm = if m.danger { confirm.danger() } else { confirm.primary() };
        div()
            .id("modal-scrim")
            .absolute()
            .size_full()
            .occlude()
            .bg(hsla(0., 0., 0., 0.55))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(380.))
                    .bg(surface())
                    .border_1()
                    .border_color(border())
                    .rounded(px(10.))
                    .shadow_lg()
                    .p(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(m.title.clone()))
                    .child(div().text_color(text_dim()).child(m.message.clone()))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(px(8.))
                            .child(Button::new("modal-cancel").label(m.cancel.clone()).small().on_click(cx.listener(
                                move |this, _, _, _| this.emit(UiEvent::new("modal", no_id.clone()).with(false)),
                            )))
                            .child(confirm.on_click(cx.listener(move |this, _, _, _| {
                                this.emit(UiEvent::new("modal", yes_id.clone()).with(true))
                            }))),
                    ),
            )
            .into_any_element()
    }
}

fn clamp_pos(p: Point<Pixels>, w: f32, vp: gpui::Size<Pixels>) -> Point<Pixels> {
    let max_x = (f32::from(vp.width) - 60.).max(0.);
    let max_y = (f32::from(vp.height) - 30.).max(TOOLBAR_H);
    point(px(f32::from(p.x).clamp(60. - w, max_x)), px(f32::from(p.y).clamp(TOOLBAR_H, max_y)))
}

impl Render for Overlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        self.sync_panels(viewport);
        let accent = self.tree.accent.as_deref().and_then(parse_hex).unwrap_or(c(0x5b8def));
        let order = self.order.clone();
        let mut panels = Vec::with_capacity(order.len());
        for id in &order {
            if let Some(p) = self.tree.panels.iter().find(|p| &p.id == id).cloned() {
                panels.push(self.render_panel(&p, accent, window, cx));
            }
        }
        let toolbar = self.render_toolbar(accent, cx);
        let modal = self.tree.modal.clone().map(|m| self.render_modal(&m, cx));
        let entity = cx.entity();
        div()
            .size_full()
            .relative()
            .text_color(text())
            .text_size(px(13.))
            .child(toolbar)
            .children(panels)
            .children(modal)
            // Window-level drag tracking: no hitbox, so it never blocks pass-through.
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let e = entity.clone();
                        window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _, cx: &mut App| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            e.update(cx, |this, cx| {
                                if let Some((id, off)) = this.drag.clone() {
                                    let w = this.tree.panels.iter().find(|p| p.id == id).map_or(320., |p| p.w);
                                    this.positions.insert(id, clamp_pos(ev.position - off, w, viewport));
                                    cx.notify();
                                }
                            });
                        });
                        let e = entity.clone();
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx: &mut App| {
                            if phase == DispatchPhase::Bubble {
                                e.update(cx, |this, cx| {
                                    if this.drag.take().is_some() {
                                        cx.notify();
                                    }
                                });
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
    }
}
