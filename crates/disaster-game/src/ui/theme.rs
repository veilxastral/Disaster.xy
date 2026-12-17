//! One design language for every menu.
//!
//! The menus were drawn over time with hundreds of hand-picked colours,
//! thirty text sizes and three button styles. This module holds the small set
//! of tokens everything now resolves to, plus the shared widgets (buttons,
//! segmented choices, steppers, fields) the screens use.
//!
//! Colours that screens still pass directly are snapped to the nearest token
//! by `fill`, `line` and `text`, which the frame and font call for every UI
//! rectangle and string. So older drawing code follows the theme too.

use super::Rect;
use crate::assets::{HdFont, TextAlign};
use crate::gfx::Frame;

/// RGBA in the frame's byte order (red in the low byte), usable in consts.
pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16) | ((a as u32) << 24)
}

// ── Colour tokens ──────────────────────────────────────────────────────────
pub const BG: u32 = rgba(10, 8, 11, 255);
pub const SURFACE: u32 = rgba(22, 18, 24, 236);
pub const SURFACE_HI: u32 = rgba(36, 29, 38, 244);
pub const LINE: u32 = rgba(255, 255, 255, 34);
pub const LINE_STRONG: u32 = rgba(255, 255, 255, 70);
pub const PRIMARY: u32 = rgba(214, 38, 62, 255);
pub const PRIMARY_DEEP: u32 = rgba(118, 22, 38, 250);
pub const PRIMARY_HI: u32 = rgba(255, 96, 116, 255);
pub const ACCENT: u32 = rgba(255, 200, 84, 255);
pub const POSITIVE: u32 = rgba(62, 190, 116, 255);
pub const POSITIVE_DEEP: u32 = rgba(26, 84, 54, 248);
pub const INFO: u32 = rgba(120, 206, 255, 255);
pub const INFO_DEEP: u32 = rgba(22, 64, 104, 248);
pub const TEXT: u32 = rgba(246, 240, 242, 255);
pub const TEXT_DIM: u32 = rgba(186, 172, 178, 255);
pub const TEXT_MUTED: u32 = rgba(124, 110, 117, 255);

// ── Type scale (logical cap heights) ───────────────────────────────────────
pub const T_TITLE: f32 = 13.0;
pub const T_HEAD: f32 = 10.5;
pub const T_BODY: f32 = 8.6;
pub const T_SMALL: f32 = 7.4;
/// Text never shrinks below this to fit; it is shortened with "…" instead.
pub const T_MIN: f32 = 6.2;

/// Snaps a requested size to the type scale. Very large display sizes
/// (logo, countdown) are left alone.
pub fn snap_size(h: f32) -> f32 {
    if h >= 18.0 {
        h
    } else if h >= 11.4 {
        T_TITLE
    } else if h >= 9.5 {
        T_HEAD
    } else if h >= 8.0 {
        T_BODY
    } else {
        T_SMALL
    }
}

#[inline]
fn chans(c: u32) -> (i32, i32, i32, u32) {
    ((c & 0xFF) as i32, ((c >> 8) & 0xFF) as i32, ((c >> 16) & 0xFF) as i32, c >> 24)
}

#[inline]
pub fn with_alpha(c: u32, a: u32) -> u32 {
    (c & 0x00FF_FFFF) | (a.min(255) << 24)
}

#[derive(Clone, Copy, PartialEq)]
enum Hue {
    Neutral,
    Red,
    Gold,
    Green,
    Blue,
    Purple,
}

fn classify(r: i32, g: i32, b: i32) -> (Hue, i32) {
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    if mx <= 0 {
        return (Hue::Neutral, 0);
    }
    let sat = (mx - mn) * 100 / mx;
    if sat < 28 || mx - mn < 24 {
        return (Hue::Neutral, mx);
    }
    let hue = if r >= g && r >= b {
        if g > b + (r - b) / 3 {
            Hue::Gold
        } else if b > g + 50 && b * 100 / r.max(1) > 70 {
            Hue::Purple
        } else {
            Hue::Red
        }
    } else if g >= r && g >= b {
        if b > r + 30 && b * 100 / g.max(1) > 80 {
            Hue::Blue
        } else if r > b + 30 && r * 100 / g.max(1) > 80 {
            Hue::Gold
        } else {
            Hue::Green
        }
    } else if r > g + 40 {
        Hue::Purple
    } else {
        Hue::Blue
    };
    (hue, mx)
}

/// Graphite neutral at the colour's brightness: removes the red cast every
/// dark panel had, so the crimson accents read as accents.
fn neutral_dark(r: i32, g: i32, b: i32) -> (u8, u8, u8) {
    let l = ((r * 30 + g * 50 + b * 20) / 100).clamp(0, 255);
    let l = (l + 6).min(90);
    ((l + 3).min(255) as u8, l as u8, (l + 5).min(255) as u8)
}

/// Snaps a fill colour to the theme.
pub fn fill(c: u32) -> u32 {
    let (r, g, b, a) = chans(c);
    let (hue, mx) = classify(r, g, b);
    match hue {
        _ if mx < 72 => {
            let (nr, ng, nb) = neutral_dark(r, g, b);
            rgba(nr, ng, nb, a as u8)
        }
        Hue::Neutral => {
            if mx >= 200 {
                with_alpha(TEXT, a)
            } else {
                let v = mx.clamp(60, 200) as u8;
                rgba(v, v.saturating_sub(4), v, a as u8)
            }
        }
        Hue::Red => {
            if mx < 140 {
                with_alpha(PRIMARY_DEEP, a)
            } else if r > 240 && g > 80 {
                with_alpha(PRIMARY_HI, a)
            } else {
                with_alpha(PRIMARY, a)
            }
        }
        Hue::Gold => with_alpha(ACCENT, a),
        Hue::Green => {
            if mx < 130 {
                with_alpha(POSITIVE_DEEP, a)
            } else {
                with_alpha(POSITIVE, a)
            }
        }
        Hue::Blue => {
            if mx < 130 {
                with_alpha(INFO_DEEP, a)
            } else {
                with_alpha(INFO, a)
            }
        }
        Hue::Purple => c,
    }
}

/// Snaps an outline colour. Plain red borders, which every box had, become
/// a faint hairline; only bright red (a selected item) stays red.
pub fn line(c: u32) -> u32 {
    let (r, g, b, a) = chans(c);
    let (hue, mx) = classify(r, g, b);
    match hue {
        _ if mx < 110 => with_alpha(LINE, (LINE >> 24) * a / 255),
        Hue::Red => {
            if mx >= 245 && a >= 245 {
                PRIMARY_HI
            } else {
                with_alpha(LINE, (LINE >> 24) * a / 255)
            }
        }
        Hue::Neutral => {
            if mx >= 235 {
                with_alpha(LINE_STRONG, (LINE_STRONG >> 24).max(a / 2))
            } else {
                with_alpha(LINE, (LINE >> 24) * a / 255)
            }
        }
        Hue::Gold => with_alpha(ACCENT, a),
        Hue::Green => with_alpha(POSITIVE, a),
        Hue::Blue => with_alpha(INFO, a),
        Hue::Purple => c,
    }
}

/// Snaps a text colour: near-white tints become one white, pale pinks one
/// secondary grey, and the bright hues their token.
pub fn text(c: u32) -> u32 {
    let (r, g, b, a) = chans(c);
    let (hue, mx) = classify(r, g, b);
    match hue {
        // Dark text sits on a bright chip or button: keep it.
        _ if mx < 90 => c,
        Hue::Neutral => {
            if mx >= 215 {
                with_alpha(TEXT, a)
            } else if mx >= 140 {
                with_alpha(TEXT_DIM, a)
            } else {
                with_alpha(TEXT_MUTED, a)
            }
        }
        Hue::Red => {
            // Pale pink labels read as secondary text.
            if g >= 140 && b >= 140 {
                with_alpha(TEXT_DIM, a)
            } else {
                with_alpha(PRIMARY_HI, a)
            }
        }
        Hue::Gold => with_alpha(ACCENT, a),
        Hue::Green => with_alpha(rgba(110, 226, 156, 255), a),
        Hue::Blue => with_alpha(INFO, a),
        Hue::Purple => c,
    }
}

// ── Widgets ────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    /// The one main action on a screen.
    Primary,
    /// Everything else.
    Secondary,
    /// A chosen option in a group (segment, tab, chip).
    Selected,
    /// Destructive: delete, reset, quit.
    Danger,
    /// Shown but not usable right now.
    Disabled,
}

/// Draws a "‹" or "›" chevron centred in `r`.
fn chevron(out: &mut Frame, r: Rect, right: bool, col: u32) {
    let cx = r.0 + r.2 / 2;
    let cy = r.1 + r.3 / 2;
    let h = (r.3 / 3).clamp(3, 7);
    for i in 0..=h {
        let dx = if right { i - h / 2 } else { h / 2 - i };
        let w = 2;
        out.ui_fill_rect_raw(cx + dx - 1, cy - h + i, w, 1, col);
        out.ui_fill_rect_raw(cx + dx - 1, cy + h - i, w, 1, col);
    }
}

pub fn button(out: &mut Frame, font: &HdFont, r: Rect, label: &str, style: Btn) {
    let (bg, bd, fg) = match style {
        Btn::Primary => (PRIMARY, 0, TEXT),
        Btn::Secondary => (SURFACE_HI, LINE, TEXT),
        Btn::Selected => (PRIMARY_DEEP, PRIMARY_HI, TEXT),
        Btn::Danger => (SURFACE_HI, with_alpha(PRIMARY_HI, 150), PRIMARY_HI),
        Btn::Disabled => (with_alpha(SURFACE_HI, 150), with_alpha(LINE, 20), TEXT_MUTED),
    };
    out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, bg);
    if style == Btn::Primary {
        // A soft lighter top half gives the main button some depth.
        out.ui_fill_rect_raw(r.0, r.1, r.2, r.3 / 2, rgba(255, 255, 255, 18));
    }
    if bd != 0 {
        out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, bd);
    }
    match label {
        "<" | ">" => chevron(out, r, label == ">", fg),
        _ => {
            let size = if r.3 >= 30 { T_HEAD } else if r.3 >= 18 { T_BODY } else { T_SMALL };
            font.draw_in_rect(out, label, (r.0 + 3, r.1, r.2 - 6, r.3), size, TextAlign::Center, fg);
        }
    }
}

/// Picks a style for older call sites that pass raw colours: a bright,
/// saturated fill was meant as the main action, anything dark is secondary.
pub fn style_from_fill(fill: u32) -> Btn {
    let (r, g, b, _) = chans(fill);
    let (hue, mx) = classify(r, g, b);
    if hue != Hue::Neutral && mx >= 120 {
        Btn::Primary
    } else {
        Btn::Secondary
    }
}

/// A row of options where one is chosen.
pub fn segmented(out: &mut Frame, font: &HdFont, r: Rect, labels: &[&str], selected: usize) {
    let n = labels.len().max(1) as i32;
    out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, SURFACE);
    out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, LINE);
    for (i, l) in labels.iter().enumerate() {
        let sr = segment_rect(r, labels.len(), i);
        if i == selected {
            out.ui_fill_rect_raw(sr.0 + 2, sr.1 + 2, sr.2 - 4, sr.3 - 4, PRIMARY);
        }
        let fg = if i == selected { TEXT } else { TEXT_DIM };
        let size = if r.3 >= 22 { T_BODY } else { T_SMALL };
        font.draw_in_rect(out, l, (sr.0 + 2, sr.1, sr.2 - 4, sr.3), size, TextAlign::Center, fg);
        let _ = n;
    }
}

pub fn segment_rect(r: Rect, n: usize, i: usize) -> Rect {
    let n = n.max(1) as i32;
    let w = r.2 / n;
    let x = r.0 + w * i as i32;
    let w = if i as i32 == n - 1 { r.0 + r.2 - x } else { w };
    (x, r.1, w, r.3)
}

/// Which segment a touch landed on, if any.
pub fn segment_hit(r: Rect, n: usize, p: (f32, f32)) -> Option<usize> {
    if !super::hit(r, p) {
        return None;
    }
    let rel = ((p.0 - r.0 as f32) / r.2.max(1) as f32).clamp(0.0, 0.999);
    Some(((rel * n as f32) as usize).min(n.saturating_sub(1)))
}

/// `[ − ]  value  [ + ]` in one rounded control.
pub fn stepper(out: &mut Frame, font: &HdFont, r: Rect, value: &str) {
    out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, SURFACE);
    out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, LINE);
    let (m, p) = (stepper_minus(r), stepper_plus(r));
    out.ui_fill_rect_raw(m.0 + 2, m.1 + 2, m.2 - 4, m.3 - 4, SURFACE_HI);
    out.ui_fill_rect_raw(p.0 + 2, p.1 + 2, p.2 - 4, p.3 - 4, SURFACE_HI);
    font.draw_in_rect(out, "-", m, T_HEAD, TextAlign::Center, TEXT);
    font.draw_in_rect(out, "+", p, T_HEAD, TextAlign::Center, TEXT);
    font.draw_in_rect(out, value, (m.0 + m.2, r.1, r.2 - m.2 - p.2, r.3), T_BODY, TextAlign::Center, TEXT);
}

pub fn stepper_minus(r: Rect) -> Rect {
    (r.0, r.1, r.3.max(22), r.3)
}

pub fn stepper_plus(r: Rect) -> Rect {
    let w = r.3.max(22);
    (r.0 + r.2 - w, r.1, w, r.3)
}

/// A tappable text field. `placeholder` draws the text dimmed.
pub fn field(out: &mut Frame, font: &HdFont, r: Rect, value: &str, placeholder: bool) {
    out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, rgba(8, 6, 9, 236));
    out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, LINE_STRONG);
    font.draw_in_rect(
        out,
        value,
        (r.0 + 6, r.1, r.2 - 12, r.3),
        T_BODY,
        TextAlign::Left,
        if placeholder { TEXT_MUTED } else { TEXT },
    );
}

/// A settings-style row: dim surface, label on the left. Controls go on the right.
pub fn row(out: &mut Frame, font: &HdFont, r: Rect, label: &str, label_w: i32) {
    out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, SURFACE);
    font.draw_in_rect(out, label, (r.0 + 8, r.1, label_w, r.3), T_BODY, TextAlign::Left, TEXT_DIM);
}

/// A card container.
pub fn panel(out: &mut Frame, r: Rect) {
    out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, SURFACE);
    out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, LINE);
}

/// Small caption above a group of controls.
pub fn caption(out: &mut Frame, font: &HdFont, r: Rect, s: &str) {
    font.draw_in_rect(out, s, r, T_SMALL, TextAlign::Left, TEXT_MUTED);
}

/// Upper-cases a title; in Turkish i → İ and ı → I.
pub fn upper(s: &str, is_tr: bool) -> String {
    if !is_tr {
        return s.to_uppercase();
    }
    s.chars()
        .map(|c| match c {
            'i' => "İ".to_string(),
            'ı' => "I".to_string(),
            _ => c.to_uppercase().collect(),
        })
        .collect()
}
