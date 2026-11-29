//! Palette for the overlay chrome and widgets. Each mod can theme its own panels: the palette in effect is
//! thread-local and swapped while a panel's elements are built (see [scoped]); gpui-component widgets, which read
//! their colours later, get the same palette through [crate::theme_scope::ThemeScope].
use crate::protocol::ThemeSpec;
use gpui::{Hsla, rgb};
use std::cell::Cell;

pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Palette {
    pub surface: Hsla,
    pub surface2: Hsla,
    pub surface3: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub text_dim: Hsla,
    pub accent: Hsla,
    /// Corner radius of panels (cards and controls scale from it).
    pub radius: f32,
}

impl Default for Palette {
    fn default() -> Self {
        let mut surface = c(0x16171b);
        surface.a = 0.96;
        Self {
            surface,
            surface2: c(0x1f2026),
            surface3: c(0x272932),
            border: c(0x2d2f37),
            text: c(0xe6e7ea),
            text_dim: c(0x8b8f98),
            accent: c(0x5b8def),
            radius: 8.,
        }
    }
}

/// Lightness shifted by [dl], clamped.
pub fn shift(mut h: Hsla, dl: f32) -> Hsla {
    h.l = (h.l + dl).clamp(0., 1.);
    h
}

/// Black or white, whichever reads better on [bg].
pub fn on(bg: Hsla) -> Hsla {
    if bg.l > 0.62 { c(0x15161a) } else { c(0xffffff) }
}

impl Palette {
    /// A mod's theme over the defaults. Unset surfaces are derived from [ThemeSpec::surface]: lighter steps on a
    /// dark surface, darker ones on a light surface.
    pub fn from_spec(spec: &ThemeSpec, accent: Hsla) -> Self {
        let d = Self::default();
        let col = |s: &Option<String>| s.as_deref().and_then(parse_hex);
        let mut surface = col(&spec.surface).unwrap_or(d.surface);
        if spec.surface.is_some() {
            surface.a = spec.opacity.unwrap_or(0.96);
        } else if let Some(o) = spec.opacity {
            surface.a = o;
        }
        let dark = surface.l < 0.5;
        let step = |n: f32| shift(Hsla { a: 1., ..surface }, if dark { 0.035 * n } else { -0.04 * n });
        let custom = spec.surface.is_some();
        let text = col(&spec.text).unwrap_or(if dark { d.text } else { c(0x1d1f24) });
        Self {
            surface,
            surface2: col(&spec.surface_alt).unwrap_or(if custom { step(1.) } else { d.surface2 }),
            surface3: col(&spec.surface_raised).unwrap_or(if custom { step(2.) } else { d.surface3 }),
            border: col(&spec.border).unwrap_or(if custom { step(3.2) } else { d.border }),
            text,
            text_dim: col(&spec.text_dim).unwrap_or(if dark { d.text_dim } else { Hsla { a: 0.62, ..text } }),
            accent: col(&spec.accent).unwrap_or(accent),
            radius: spec.radius.unwrap_or(d.radius),
        }
    }

    pub fn is_dark(&self) -> bool {
        self.surface.l < 0.5
    }
}

thread_local! {
    static CURRENT: Cell<Palette> = Cell::new(Palette::default());
}

pub fn current() -> Palette {
    CURRENT.with(|c| c.get())
}

/// Runs [f] with [p] as the palette (restored afterwards).
pub fn scoped<R>(p: Palette, f: impl FnOnce() -> R) -> R {
    let prev = CURRENT.with(|c| c.replace(p));
    let r = f();
    CURRENT.with(|c| c.set(prev));
    r
}

pub fn surface() -> Hsla {
    current().surface
}
pub fn surface2() -> Hsla {
    current().surface2
}
pub fn surface3() -> Hsla {
    current().surface3
}
pub fn border() -> Hsla {
    current().border
}
pub fn text() -> Hsla {
    current().text
}
pub fn text_dim() -> Hsla {
    current().text_dim
}
pub fn radius() -> f32 {
    current().radius
}
pub fn green() -> Hsla {
    c(0x3fb950)
}
pub fn red() -> Hsla {
    c(0xf85149)
}
pub fn amber() -> Hsla {
    c(0xd29922)
}

/// Default series / slice colours after the accent.
pub fn palette(i: usize, accent: Hsla) -> Hsla {
    const P: [u32; 7] = [0xf5a524, 0x3fb950, 0xa371f7, 0xf85149, 0x39c5cf, 0xff7eb6, 0x8b8f98];
    if i == 0 { accent } else { c(P[(i - 1) % P.len()]) }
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

pub fn color_or(s: &Option<String>, fallback: Hsla) -> Hsla {
    s.as_deref().and_then(parse_hex).unwrap_or(fallback)
}

/// Compact number formatting for chart labels.
pub fn fmt_num(v: f32) -> String {
    let a = v.abs();
    if a >= 10_000. {
        format!("{:.1}k", v / 1000.)
    } else if a >= 100. {
        format!("{v:.0}")
    } else if a >= 10. {
        format!("{v:.1}")
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}
