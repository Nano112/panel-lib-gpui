//! Gives gpui-component widgets (buttons, inputs, sliders...) a mod's palette. They read the global [Theme] while
//! laying out and painting, after our element tree is built, so the global is swapped for the duration of each
//! phase of the wrapped subtree.
use crate::style::{Palette, on, shift};
use gpui::{App, AnyElement, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Window, px};
use gpui_component::Theme;

pub struct ThemeScope {
    child: AnyElement,
    theme: Theme,
}

impl ThemeScope {
    pub fn new(child: AnyElement, p: &Palette, cx: &App) -> Self {
        let mut t = Theme::global(cx).clone();
        apply(&mut t, p);
        Self { child, theme: t }
    }

    fn with<R>(&mut self, cx: &mut App, f: impl FnOnce(&mut AnyElement, &mut App) -> R) -> R {
        std::mem::swap(Theme::global_mut(cx), &mut self.theme);
        let r = f(&mut self.child, cx);
        std::mem::swap(Theme::global_mut(cx), &mut self.theme);
        r
    }
}

fn apply(t: &mut Theme, p: &Palette) {
    let dark = p.is_dark();
    let hover = if dark { 0.05 } else { -0.05 };
    let k = &mut t.colors;
    k.primary = p.accent;
    k.primary_hover = shift(p.accent, 0.06);
    k.primary_active = shift(p.accent, -0.06);
    k.primary_foreground = on(p.accent);
    k.ring = p.accent;
    k.link = p.accent;
    k.selection = p.accent.opacity(0.35);
    k.slider_bar = p.accent;
    k.slider_thumb = on(p.accent);
    k.progress_bar = p.accent;
    k.list_active = p.accent.opacity(0.18);
    k.list_active_border = p.accent;
    k.table_active = p.accent.opacity(0.2);
    k.border = p.border;
    k.input = p.border;
    k.foreground = p.text;
    k.muted = p.surface2;
    k.muted_foreground = p.text_dim;
    k.secondary = p.surface3;
    k.secondary_hover = shift(p.surface3, hover);
    k.secondary_active = shift(p.surface3, hover * 2.);
    k.secondary_foreground = p.text;
    k.accent = p.surface3;
    k.accent_foreground = p.text;
    k.list_hover = p.surface3;
    k.popover = gpui::Hsla { a: 1., ..p.surface2 };
    k.popover_foreground = p.text;
    k.tab_bar = p.surface2;
    k.tab_active = p.surface;
    k.tab_active_foreground = p.text;
    k.tab_foreground = p.text_dim;
    k.caret = p.text;
    k.background = gpui::Hsla { a: 1., ..p.surface };
    k.switch = if dark { shift(p.surface3, 0.1) } else { shift(p.surface3, -0.12) };
    k.switch_thumb = gpui::white();
    t.radius = px((p.radius * 0.75).max(0.));
    t.radius_lg = px(p.radius);
}

impl IntoElement for ThemeScope {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for ThemeScope {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        (self.with(cx, |c, cx| c.request_layout(window, cx)), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        self.with(cx, |c, cx| {
            c.prepaint(window, cx);
        });
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        self.with(cx, |c, cx| c.paint(window, cx));
    }
}
