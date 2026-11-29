//! Shared palette for the overlay chrome and widgets.
use gpui::{Hsla, rgb};

pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}
pub fn surface() -> Hsla {
    let mut h = c(0x16171b);
    h.a = 0.96;
    h
}
pub fn surface2() -> Hsla {
    c(0x1f2026)
}
pub fn surface3() -> Hsla {
    c(0x272932)
}
pub fn border() -> Hsla {
    c(0x2d2f37)
}
pub fn text() -> Hsla {
    c(0xe6e7ea)
}
pub fn text_dim() -> Hsla {
    c(0x8b8f98)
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
