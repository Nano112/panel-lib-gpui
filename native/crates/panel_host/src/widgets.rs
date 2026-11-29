//! Renders protocol nodes into gpui elements. Shared by floating panels and docked panels; per-widget
//! state lives in [UiModel], events go to its queue as "panelId/widgetId".
use crate::{
    charts,
    model::UiModel,
    protocol::{ColumnSpec, Node, TreeNode},
    style::*,
};
use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, anchored, deferred, div, prelude::FluentBuilder as _, px, relative,
};
use gpui_component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    input::Input,
    radio::{Radio, RadioGroup},
    slider::Slider,
    switch::Switch,
    tab::{Tab, TabBar},
};
use std::time::{Duration, Instant};

pub struct Ctx {
    pub model: Entity<UiModel>,
    pub panel: String,
    pub accent: Hsla,
}

impl Ctx {
    fn full(&self, id: &str) -> String {
        format!("{}/{}", self.panel, id)
    }
}

const MONO: &str = "Menlo";

pub fn render_nodes(nodes: &[Node], ctx: &Ctx, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    nodes.iter().enumerate().map(|(i, n)| render_node(n, i, ctx, window, cx)).collect()
}

fn stack(gap: Option<f32>) -> gpui::Div {
    div().flex().flex_col().gap(px(gap.unwrap_or(8.)))
}

pub fn render_node(node: &Node, ix: usize, ctx: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let accent = ctx.accent;
    match node {
        Node::Text { s, dim, mono, size, color } => div()
            .when(*dim, |d| d.text_color(text_dim()))
            .when_some(color.as_deref().and_then(parse_hex), |d, c| d.text_color(c))
            .when(*mono, |d| d.font_family(MONO).text_size(px(12.)))
            .when_some(*size, |d, s| d.text_size(px(s)))
            .child(s.clone())
            .into_any_element(),
        Node::Heading { s } => div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(s.clone()).into_any_element(),
        Node::Tag { s, kind } => {
            let col = match kind.as_deref() {
                Some("success") => green(),
                Some("danger") => red(),
                Some("warning") => amber(),
                _ => accent,
            };
            pill(s, col)
        }
        Node::Badge { s, color } => pill(s, color_or(color, accent)),
        Node::KeyValue { k, v, color } => div()
            .flex()
            .flex_row()
            .gap(px(8.))
            .child(div().flex_1().text_color(text_dim()).child(k.clone()))
            .child(div().when_some(color.as_deref().and_then(parse_hex), |d, c| d.text_color(c)).child(v.clone()))
            .into_any_element(),
        Node::Progress { value, color, label } => {
            let col = color_or(color, accent);
            stack(Some(3.))
                .when_some(label.clone(), |d, l| {
                    d.child(
                        div()
                            .flex()
                            .flex_row()
                            .text_size(px(11.))
                            .child(div().flex_1().text_color(text_dim()).child(l))
                            .child(format!("{:.0}%", value.clamp(0., 1.) * 100.)),
                    )
                })
                .child(
                    div()
                        .h(px(6.))
                        .w_full()
                        .rounded_full()
                        .bg(surface2())
                        .child(div().h_full().w(relative(value.clamp(0., 1.))).rounded_full().bg(col)),
                )
                .into_any_element()
        }
        Node::Stat { label, value, delta, good, trend, color } => {
            let col = color_or(color, accent);
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .p(px(8.))
                .rounded(px(6.))
                .bg(surface2())
                .border_1()
                .border_color(border())
                .min_w_0()
                .child(div().text_size(px(10.)).text_color(text_dim()).child(label.to_uppercase()))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_end()
                        .gap(px(6.))
                        .child(div().text_size(px(19.)).font_weight(FontWeight::SEMIBOLD).text_color(col).child(value.clone()))
                        .when_some(delta.clone(), |d, dl| {
                            let dc = match good {
                                Some(true) => green(),
                                Some(false) => red(),
                                None => text_dim(),
                            };
                            d.child(div().text_size(px(11.)).pb(px(3.)).text_color(dc).child(dl))
                        }),
                )
                .when(trend.len() > 1, |d| d.child(charts::sparkline(trend, col, 24., true)))
                .into_any_element()
        }
        Node::Separator => div().h(px(1.)).w_full().bg(border()).into_any_element(),
        Node::Space { h } => div().h(px(*h)).into_any_element(),
        Node::Spacer => div().flex_1().into_any_element(),
        Node::Row { children, gap, justify } => {
            let kids = render_nodes(children, ctx, window, cx);
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(gap.unwrap_or(8.)))
                .map(|d| match justify.as_deref() {
                    Some("between") => d.justify_between(),
                    Some("end") => d.justify_end(),
                    Some("center") => d.justify_center(),
                    _ => d,
                })
                .children(kids)
                .into_any_element()
        }
        Node::Column { children, gap } => stack(*gap).children(render_nodes(children, ctx, window, cx)).into_any_element(),
        Node::Columns { children, gap } => {
            let kids = render_nodes(children, ctx, window, cx);
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(gap.unwrap_or(8.)))
                .children(kids.into_iter().map(|k| div().flex_1().min_w_0().child(k)))
                .into_any_element()
        }
        Node::Grid { cols, children, gap } => {
            let cols = (*cols).max(1);
            let g = gap.unwrap_or(8.);
            let mut kids = render_nodes(children, ctx, window, cx).into_iter();
            let mut rows = Vec::new();
            loop {
                let row: Vec<AnyElement> = kids.by_ref().take(cols).collect();
                if row.is_empty() {
                    break;
                }
                let pad = cols - row.len();
                rows.push(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(g))
                        .children(row.into_iter().map(|k| div().flex_1().min_w_0().child(k)))
                        .children((0..pad).map(|_| div().flex_1())),
                );
            }
            stack(Some(g)).children(rows).into_any_element()
        }
        Node::Card { title, children } => div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(10.))
            .rounded(px(8.))
            .bg(surface2().opacity(0.6))
            .border_1()
            .border_color(border())
            .when_some(title.clone(), |d, t| {
                d.child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(text_dim()).child(t.to_uppercase()))
            })
            .children(render_nodes(children, ctx, window, cx))
            .into_any_element(),
        Node::Collapsible { id, title, open, children } => {
            let key = ctx.full(id);
            let is_open = ctx.model.read(cx).open.get(&key).copied().unwrap_or(*open);
            let model = ctx.model.clone();
            let k2 = key.clone();
            stack(Some(6.))
                .child(
                    div()
                        .id(ElementId::Name(format!("{key}#hdr").into()))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.))
                        .py(px(2.))
                        .cursor_pointer()
                        .font_weight(FontWeight::MEDIUM)
                        .hover(|s| s.text_color(accent))
                        .on_click(move |_, _, cx| {
                            model.update(cx, |m, cx| {
                                m.open.insert(k2.clone(), !is_open);
                                cx.notify();
                            })
                        })
                        .child(div().w(px(10.)).text_color(text_dim()).child(if is_open { "▾" } else { "▸" }))
                        .child(title.clone()),
                )
                .when(is_open, |d| d.child(stack(None).pl(px(16.)).children(render_nodes(children, ctx, window, cx))))
                .into_any_element()
        }
        Node::Tabs { id, tabs, active } => {
            let key = ctx.full(id);
            let local = ctx.model.read(cx).tabs.get(&key).copied();
            let sel = active.or(local).unwrap_or(0).min(tabs.len().saturating_sub(1));
            let model = ctx.model.clone();
            let (k2, ev_id, events) = (key.clone(), key.clone(), ctx.model.read(cx).events.clone());
            let bar = TabBar::new(SharedString::from(format!("{key}#bar")))
                .underline()
                .small()
                .selected_index(sel)
                .children(tabs.iter().map(|t| Tab::new().label(t.label.clone())))
                .on_click(move |ix: &usize, _, cx| {
                    events.borrow_mut().push(crate::protocol::UiEvent::new("select", ev_id.clone()).with(*ix));
                    model.update(cx, |m, cx| {
                        m.tabs.insert(k2.clone(), *ix);
                        cx.notify();
                    })
                });
            let body = tabs.get(sel).map(|t| render_nodes(&t.children, ctx, window, cx)).unwrap_or_default();
            stack(Some(8.)).child(bar).children(body).into_any_element()
        }
        Node::Scroll { id, h, children } => {
            let sid = if id.is_empty() { format!("scroll{ix}") } else { id.clone() };
            div()
                .id(ElementId::Name(ctx.full(&sid).into()))
                .max_h(px(*h))
                .overflow_y_scroll()
                .child(stack(None).pr(px(6.)).children(render_nodes(children, ctx, window, cx)))
                .into_any_element()
        }
        Node::Button { id, label, variant } => {
            let full = ctx.full(id);
            let events = ctx.model.read(cx).events.clone();
            let b = Button::new(SharedString::from(full.clone())).label(label.clone()).small();
            let b = match variant.as_deref() {
                Some("primary") => b.primary(),
                Some("danger") => b.danger(),
                Some("success") => b.success(),
                Some("warning") => b.warning(),
                Some("ghost") => b.ghost(),
                Some("outline") => b.outline(),
                _ => b,
            };
            b.on_click(move |_, _, _| events.borrow_mut().push(crate::protocol::UiEvent::new("click", full.clone())))
                .into_any_element()
        }
        Node::Checkbox { id, label, checked } => {
            let full = ctx.full(id);
            let events = ctx.model.read(cx).events.clone();
            Checkbox::new(SharedString::from(full.clone()))
                .label(label.clone())
                .checked(*checked)
                .on_click(move |v: &bool, _, _| events.borrow_mut().push(crate::protocol::UiEvent::new("toggle", full.clone()).with(*v)))
                .into_any_element()
        }
        Node::Switch { id, label, on } => {
            let full = ctx.full(id);
            let events = ctx.model.read(cx).events.clone();
            Switch::new(SharedString::from(full.clone()))
                .checked(*on)
                .label(label.clone())
                .small()
                .on_click(move |v: &bool, _, _| events.borrow_mut().push(crate::protocol::UiEvent::new("toggle", full.clone()).with(*v)))
                .into_any_element()
        }
        Node::Input { id, value, placeholder } => {
            let full = ctx.full(id);
            let state = ctx.model.update(cx, |m, cx| m.input(&full, value, placeholder, window, cx));
            Input::new(&state).small().into_any_element()
        }
        Node::Slider { id, label, value, min, max, step, decimals, suffix } => {
            let full = ctx.full(id);
            let state = ctx.model.update(cx, |m, cx| m.slider(&full, *value, *min, *max, *step, window, cx));
            let shown = match decimals {
                Some(d) => format!("{:.*}", *d, value),
                None => fmt_num(*value),
            };
            stack(Some(4.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .text_size(px(12.))
                        .child(div().flex_1().text_color(text_dim()).child(label.clone().unwrap_or_default()))
                        .child(format!("{shown}{}", suffix.clone().unwrap_or_default())),
                )
                .child(Slider::new(&state))
                .into_any_element()
        }
        Node::Radio { id, options, selected, horizontal } => {
            let full = ctx.full(id);
            let events = ctx.model.read(cx).events.clone();
            let group = if *horizontal { RadioGroup::horizontal(SharedString::from(full.clone())) } else { RadioGroup::vertical(SharedString::from(full.clone())) };
            group
                .children(options.iter().enumerate().map(|(i, o)| Radio::new(SharedString::from(format!("{full}#{i}"))).label(o.clone())))
                .selected_index(*selected)
                .on_click(move |ix: &usize, _, _| events.borrow_mut().push(crate::protocol::UiEvent::new("select", full.clone()).with(*ix)))
                .into_any_element()
        }
        Node::Select { id, options, selected, placeholder } => select(ctx, id, options, *selected, placeholder, cx),
        Node::Swatches { id, colors, selected } => {
            let full = ctx.full(id);
            let events = ctx.model.read(cx).events.clone();
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(6.))
                .children(colors.iter().enumerate().map(|(i, hex)| {
                    let col = parse_hex(hex).unwrap_or(text_dim());
                    let (ev, f) = (events.clone(), full.clone());
                    div()
                        .id(ElementId::Name(format!("{full}#{i}").into()))
                        .size(px(20.))
                        .rounded(px(5.))
                        .bg(col)
                        .border_2()
                        .border_color(if *selected == Some(i) { text() } else { gpui::transparent_black() })
                        .cursor_pointer()
                        .hover(|s| s.border_color(text_dim()))
                        .on_click(move |_, _, _| ev.borrow_mut().push(crate::protocol::UiEvent::new("select", f.clone()).with(i)))
                }))
                .into_any_element()
        }
        Node::Table { id, columns, rows, selected, h, sortable } => table(ctx, id, columns, rows, *selected, *h, *sortable, cx),
        Node::Tree { id, nodes, selected } => {
            let mut out = Vec::new();
            for n in nodes {
                tree_rows(ctx, id, n, 0, selected.as_deref(), &mut out, cx);
            }
            stack(Some(1.)).children(out).into_any_element()
        }
        Node::Log { id, lines, h } => {
            let lid = if id.is_empty() { format!("log{ix}") } else { id.clone() };
            let full = ctx.full(&lid);
            let handle = ctx.model.update(cx, |m, _| m.log_scroll(&full, lines.len()));
            div()
                .id(ElementId::Name(full.into()))
                .h(px(*h))
                .w_full()
                .overflow_y_scroll()
                .track_scroll(&handle)
                .rounded(px(6.))
                .bg(gpui::black().opacity(0.35))
                .border_1()
                .border_color(border())
                .p(px(6.))
                .font_family(MONO)
                .text_size(px(11.5))
                .children(lines.iter().map(|l| {
                    let col = match l.kind.as_deref() {
                        Some("error") => red(),
                        Some("warn") => amber(),
                        Some("ok") => green(),
                        Some("dim") => text_dim(),
                        Some("accent") => accent,
                        Some(hex) if hex.starts_with('#') => parse_hex(hex).unwrap_or(text()),
                        _ => text(),
                    };
                    div().text_color(col).child(l.s.clone())
                }))
                .into_any_element()
        }
        Node::LineChart { series, h, min, max, unit, legend } => charts::line_chart(series, *h, *min, *max, unit, *legend, accent),
        Node::BarChart { bars, h, unit, horizontal } => charts::bar_chart(bars, *h, unit, *horizontal, accent),
        Node::Sparkline { values, color, h, fill } => charts::sparkline(values, color_or(color, accent), *h, *fill),
        Node::Gauge { value, min, max, label, text, color, size } => charts::gauge(*value, *min, *max, label, text, color_or(color, accent), *size),
        Node::Donut { slices, size, center, legend } => charts::donut(slices, *size, center, *legend, accent),
        Node::Heatmap { cols, rows, cells, cell, markers } => charts::heatmap(*cols, *rows, cells, *cell, markers, accent),
    }
}

fn pill(s: &str, col: Hsla) -> AnyElement {
    div()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(4.))
        .text_size(px(11.))
        .bg(col.opacity(0.18))
        .text_color(col)
        .child(s.to_string())
        .into_any_element()
}

fn select(ctx: &Ctx, id: &str, options: &[String], selected: Option<usize>, placeholder: &str, cx: &mut App) -> AnyElement {
    let full = ctx.full(id);
    let open = ctx.model.read(cx).open_select.as_deref() == Some(full.as_str());
    let current = selected.and_then(|i| options.get(i).cloned()).unwrap_or_else(|| placeholder.to_string());
    let model = ctx.model.clone();
    let f2 = full.clone();
    let trigger = div()
        .id(ElementId::Name(format!("{full}#trigger").into()))
        .h(px(26.))
        .px(px(8.))
        .flex()
        .flex_row()
        .items_center()
        .rounded(px(5.))
        .bg(surface2())
        .border_1()
        .border_color(if open { ctx.accent } else { border() })
        .cursor_pointer()
        .hover(|s| s.bg(surface3()))
        .on_click(move |_, _, cx| {
            model.update(cx, |m, cx| {
                // The outside-click handler of the open list fires first; don't reopen what it just closed.
                let just_closed = m.select_closed_at.is_some_and(|t| t.elapsed() < Duration::from_millis(250));
                if m.open_select.as_deref() == Some(f2.as_str()) {
                    m.open_select = None;
                } else if !just_closed {
                    m.open_select = Some(f2.clone());
                }
                cx.notify();
            })
        })
        .child(div().flex_1().when(selected.is_none(), |d| d.text_color(text_dim())).child(current))
        .child(div().text_color(text_dim()).child("▾"));
    let list = open.then(|| {
        let model = ctx.model.clone();
        let events = ctx.model.read(cx).events.clone();
        let accent = ctx.accent;
        let items = options.iter().enumerate().map(|(i, o)| {
            let (model, events, f) = (model.clone(), events.clone(), full.clone());
            div()
                .id(ElementId::Name(format!("{full}#opt{i}").into()))
                .px(px(10.))
                .py(px(4.))
                .flex()
                .flex_row()
                .gap(px(6.))
                .cursor_pointer()
                .hover(|s| s.bg(surface3()))
                .child(div().w(px(10.)).text_color(accent).child(if selected == Some(i) { "✓" } else { "" }))
                .child(o.clone())
                .on_click(move |_, _, cx| {
                    events.borrow_mut().push(crate::protocol::UiEvent::new("select", f.clone()).with(i));
                    model.update(cx, |m, cx| {
                        m.open_select = None;
                        cx.notify();
                    })
                })
        });
        let model = ctx.model.clone();
        deferred(
            anchored().snap_to_window_with_margin(px(8.)).child(
                div()
                    .id(ElementId::Name(format!("{full}#list").into()))
                    .occlude()
                    .mt(px(2.))
                    .min_w(px(180.))
                    .max_h(px(260.))
                    .overflow_y_scroll()
                    .py(px(4.))
                    .bg(surface())
                    .border_1()
                    .border_color(border())
                    .rounded(px(6.))
                    .shadow_lg()
                    .on_mouse_down_out(move |_, _, cx| {
                        model.update(cx, |m, cx| {
                            m.open_select = None;
                            m.select_closed_at = Some(Instant::now());
                            cx.notify();
                        })
                    })
                    .children(items),
            ),
        )
        .with_priority(3)
    });
    div().flex().flex_col().w_full().child(trigger).children(list).into_any_element()
}

fn sort_key(s: &str) -> Option<f64> {
    s.trim().trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.').parse::<f64>().ok()
}

#[allow(clippy::too_many_arguments)]
fn table(ctx: &Ctx, id: &str, columns: &[ColumnSpec], rows: &[Vec<String>], selected: Option<usize>, h: Option<f32>, sortable: bool, cx: &mut App) -> AnyElement {
    let full = ctx.full(id);
    let sort = ctx.model.read(cx).sort.get(&full).copied();
    let mut order: Vec<usize> = (0..rows.len()).collect();
    if let Some((col, asc)) = sort {
        order.sort_by(|&a, &b| {
            let (x, y) = (rows[a].get(col).map_or("", |s| s.as_str()), rows[b].get(col).map_or("", |s| s.as_str()));
            let o = match (sort_key(x), sort_key(y)) {
                (Some(p), Some(q)) => p.partial_cmp(&q).unwrap_or(std::cmp::Ordering::Equal),
                _ => x.to_lowercase().cmp(&y.to_lowercase()),
            };
            if asc { o } else { o.reverse() }
        });
    }
    let cell = |c: &ColumnSpec, s: String| {
        div()
            .map(|mut d| {
                d.style().flex_grow = Some(c.w.max(0.1));
                d
            })
            .flex_basis(relative(0.))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .map(|d| {
                let d = d.flex().flex_row();
                match c.align.as_deref() {
                    Some("right") => d.justify_end(),
                    Some("center") => d.justify_center(),
                    _ => d,
                }
            })
            .child(s)
    };
    let header = div()
        .flex()
        .flex_row()
        .gap(px(8.))
        .px(px(6.))
        .py(px(4.))
        .border_b_1()
        .border_color(border())
        .text_size(px(11.))
        .text_color(text_dim())
        .font_weight(FontWeight::MEDIUM)
        .children(columns.iter().enumerate().map(|(ci, c)| {
            let arrow = match sort {
                Some((sc, asc)) if sc == ci => if asc { " ▲" } else { " ▼" },
                _ => "",
            };
            let model = ctx.model.clone();
            let f = full.clone();
            div()
                .id(ElementId::Name(format!("{full}#h{ci}").into()))
                .map(|mut d| {
                    d.style().flex_grow = Some(c.w.max(0.1));
                    d
                })
                .flex_basis(relative(0.))
                .min_w_0()
                .map(|d| d.flex().flex_row())
                .map(|d| match c.align.as_deref() {
                    Some("right") => d.justify_end(),
                    Some("center") => d.justify_center(),
                    _ => d,
                })
                .when(sortable, |d| {
                    d.cursor_pointer().hover(|s| s.text_color(text())).on_click(move |_, _, cx| {
                        model.update(cx, |m, cx| {
                            let next = match m.sort.get(&f) {
                                Some((sc, true)) if *sc == ci => (ci, false),
                                _ => (ci, true),
                            };
                            m.sort.insert(f.clone(), next);
                            cx.notify();
                        })
                    })
                })
                .child(format!("{}{arrow}", c.label))
        }))
;
    let events = ctx.model.read(cx).events.clone();
    let accent = ctx.accent;
    let body_rows = order.iter().enumerate().map(|(n, &ri)| {
        let row = &rows[ri];
        let (ev, f) = (events.clone(), full.clone());
        div()
            .id(ElementId::Name(format!("{full}#r{ri}").into()))
            .flex()
            .flex_row()
            .gap(px(8.))
            .px(px(6.))
            .py(px(3.))
            .rounded(px(3.))
            .text_size(px(12.))
            .when(n % 2 == 1, |d| d.bg(surface2().opacity(0.5)))
            .when(selected == Some(ri), |d| d.bg(accent.opacity(0.22)))
            .hover(|s| s.bg(surface3()))
            .cursor_pointer()
            .on_click(move |_, _, _| ev.borrow_mut().push(crate::protocol::UiEvent::new("select", f.clone()).with(ri)))
            .children(columns.iter().enumerate().map(|(ci, c)| cell(c, row.get(ci).cloned().unwrap_or_default())))
    });
    let body = div()
        .id(ElementId::Name(format!("{full}#body").into()))
        .when_some(h, |d, h| d.max_h(px(h)))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .children(body_rows);
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(6.))
        .border_1()
        .border_color(border())
        .overflow_hidden()
        .child(header)
        .child(body)
        .on_mouse_down(MouseButton::Left, |_, _, _| {})
        .into_any_element()
}

fn tree_rows(ctx: &Ctx, tree_id: &str, n: &TreeNode, depth: usize, selected: Option<&str>, out: &mut Vec<AnyElement>, cx: &mut App) {
    let key = format!("{}#{}", ctx.full(tree_id), n.id);
    let has_kids = !n.children.is_empty();
    let open = ctx.model.read(cx).open.get(&key).copied().unwrap_or(depth == 0);
    let model = ctx.model.clone();
    let events = ctx.model.read(cx).events.clone();
    let (k2, full, node_id) = (key.clone(), ctx.full(tree_id), n.id.clone());
    let is_sel = selected == Some(n.id.as_str());
    out.push(
        div()
            .id(ElementId::Name(key.clone().into()))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.))
            .pl(px(4. + depth as f32 * 14.))
            .pr(px(4.))
            .py(px(2.))
            .rounded(px(4.))
            .text_size(px(12.))
            .cursor_pointer()
            .when(is_sel, |d| d.bg(ctx.accent.opacity(0.22)))
            .hover(|s| s.bg(surface3()))
            .on_click(move |_, _, cx| {
                events.borrow_mut().push(crate::protocol::UiEvent::new("select", full.clone()).with(node_id.clone()));
                if has_kids {
                    model.update(cx, |m, cx| {
                        m.open.insert(k2.clone(), !open);
                        cx.notify();
                    })
                }
            })
            .child(div().w(px(10.)).text_color(text_dim()).child(if !has_kids { "" } else if open { "▾" } else { "▸" }))
            .child(div().flex_1().child(n.label.clone()))
            .when_some(n.badge.clone(), |d, b| d.child(div().text_size(px(10.)).text_color(text_dim()).child(b)))
            .into_any_element(),
    );
    if has_kids && open {
        for c in &n.children {
            tree_rows(ctx, tree_id, c, depth + 1, selected, out, cx);
        }
    }
}
