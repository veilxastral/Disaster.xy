//! Modular UI toolkit: modern buttons, toggle switches, drag-to-slide sliders, and flag bank.

pub mod flags;
pub mod theme;

use crate::assets::{HdFont, TextAlign};
use crate::gfx::{pack, Frame, SCREEN_W};

pub type Rect = (i32, i32, i32, i32);

/// Smallest touch target, in 480x270 UI units (about 7 mm on a 6.5" phone).
/// Buttons drawn smaller than this still accept touches in a slightly larger
/// box centred on them, so thumbs don't miss small arrows and chips.
pub const MIN_TOUCH: i32 = 26;

pub fn hit(r: Rect, p: (f32, f32)) -> bool {
    let (mut x, mut y, mut w, mut h) = r;
    if w > 0 && w < MIN_TOUCH {
        x -= (MIN_TOUCH - w) / 2;
        w = MIN_TOUCH;
    }
    if h > 0 && h < MIN_TOUCH {
        y -= (MIN_TOUCH - h) / 2;
        h = MIN_TOUCH;
    }
    p.0 >= x as f32 && p.0 < (x + w) as f32 && p.1 >= y as f32 && p.1 < (y + h) as f32
}

pub fn draw_btn(out: &mut Frame, font: &HdFont, r: Rect, label: &str, fill: u32, border: u32, txt_col: u32) {
    if !out.themed {
        out.ui_fill_rect(r.0, r.1, r.2, r.3, fill);
        out.ui_rect_outline(r.0, r.1, r.2, r.3, border);
        let max_h = ((r.3 as f32) * 0.48).clamp(6.0, 9.2);
        font.draw_in_rect(out, label, r, max_h, TextAlign::Center, txt_col);
        return;
    }
    // Older call sites pass raw colours; read the intent from them.
    let (br, bg, bb) = ((border & 0xFF) as i32, ((border >> 8) & 0xFF) as i32, ((border >> 16) & 0xFF) as i32);
    let bright_border = br >= 235 && bg < 150 && bb < 160;
    let style = match theme::style_from_fill(fill) {
        theme::Btn::Secondary if bright_border => theme::Btn::Selected,
        s => s,
    };
    theme::button(out, font, r, &clean_label(label), style);
}

/// Removes the ASCII arrows ("Odayı Kur ->", "<- Geri") the old labels used.
pub fn clean_label(s: &str) -> String {
    let t = s.trim();
    if t == "<" || t == ">" || t == "<<" || t == ">>" {
        return t.chars().take(1).collect();
    }
    let t = t.trim_end_matches("->").trim_end_matches(">>").trim_start_matches("<-").trim_start_matches("<<").trim();
    // "Name  >" / "< Back": a lone arrow next to words.
    let t = t.strip_suffix(" >").unwrap_or(t).strip_prefix("< ").unwrap_or(t);
    t.trim().to_string()
}

/// Modern Crimson-Obsidian pill toggle switch row (label on left, glowing toggle switch on right).
pub fn draw_toggle_row(out: &mut Frame, font: &HdFont, r: Rect, label: &str, on: bool, state_txt: &str) {
    out.ui_fill_rect(r.0, r.1, r.2, r.3, pack(20, 8, 12, 234));
    out.ui_fill_rect(r.0 + 1, r.1 + 1, (r.2 - 2).max(1), 1, pack(255, 95, 105, 42));
    out.ui_rect_outline(r.0, r.1, r.2, r.3, if on { pack(195, 44, 58, 235) } else { pack(120, 34, 46, 210) });

    let tw = 40;
    let th = (r.3 - 6).clamp(12, 18);
    let tx = r.0 + r.2 - tw - 8;
    let ty = r.1 + (r.3 - th) / 2;
    let track_col = if on { pack(38, 152, 78, 255) } else { pack(52, 22, 30, 255) };
    let border_col = if on { pack(105, 245, 145, 255) } else { pack(145, 52, 66, 240) };
    out.ui_fill_rect(tx, ty, tw, th, track_col);
    out.ui_rect_outline(tx, ty, tw, th, border_col);
    let kx = if on { tx + tw - 9 } else { tx + 9 };
    let ky = ty + th / 2;
    out.ui_fill_circle(kx, ky, (th / 2 - 2).max(4), pack(252, 242, 244, 255));

    let state_w = 42;
    font.draw_in_rect(
        out,
        state_txt,
        (tx - state_w - 4, r.1, state_w, r.3),
        7.4,
        TextAlign::Right,
        if on { pack(125, 252, 160, 255) } else { pack(195, 140, 148, 255) },
    );
    let label_w = (tx - state_w - 8 - (r.0 + 6)).max(36);
    font.draw_in_rect(out, label, (r.0 + 6, r.1, label_w, r.3), 7.8, TextAlign::Left, 0xFFFCEEEF);
}

/// Returns the interactive horizontal track rect for a drag-to-slide slider row.
pub fn drag_slider_track(r: Rect) -> Rect {
    let tw = 148.min(r.2 / 2 - 26).max(66);
    let tx = r.0 + r.2 - tw - 10;
    (tx, r.1 + 2, tw, r.3 - 4)
}

/// Maps a touch X coordinate inside (or near) a slider row to `0.0..=1.0`.
pub fn drag_slider_frac(r: Rect, px: f32) -> f32 {
    let tr = drag_slider_track(r);
    ((px - tr.0 as f32) / tr.2.max(1) as f32).clamp(0.0, 1.0)
}

/// Modern Crimson-Obsidian drag-to-slide slider row (glowing scarlet bar + gold value text).
pub fn draw_drag_slider_row(out: &mut Frame, font: &HdFont, r: Rect, label: &str, value_txt: &str, frac: f32) {
    out.ui_fill_rect(r.0, r.1, r.2, r.3, pack(20, 8, 12, 234));
    out.ui_fill_rect(r.0 + 1, r.1 + 1, (r.2 - 2).max(1), 1, pack(255, 95, 105, 42));
    out.ui_rect_outline(r.0, r.1, r.2, r.3, pack(165, 36, 52, 230));

    let tr = drag_slider_track(r);
    let bar_y = tr.1 + tr.3 / 2 - 3;
    out.ui_fill_rect(tr.0, bar_y, tr.2, 6, pack(44, 16, 24, 255));
    let fill_w = ((tr.2 as f32) * frac.clamp(0.0, 1.0)).round() as i32;
    out.ui_fill_rect(tr.0, bar_y, fill_w, 6, pack(232, 46, 66, 255));
    out.ui_rect_outline(tr.0, bar_y, tr.2, 6, pack(205, 62, 78, 230));

    let kx = tr.0 + fill_w.clamp(4, tr.2 - 4);
    let ky = bar_y + 3;
    out.ui_fill_circle(kx, ky, 6, pack(255, 244, 240, 255));
    out.ui_circle_outline(kx, ky, 6, pack(245, 72, 86, 255));

    let val_w = 46;
    font.draw_in_rect(
        out,
        value_txt,
        (tr.0 - val_w - 4, r.1, val_w, r.3),
        7.6,
        TextAlign::Right,
        pack(255, 218, 112, 255),
    );
    let label_w = (tr.0 - val_w - 8 - (r.0 + 6)).max(36);
    font.draw_in_rect(out, label, (r.0 + 6, r.1, label_w, r.3), 7.8, TextAlign::Left, 0xFFFCEEEF);
}

pub fn draw_top_bar(out: &mut Frame, font: &HdFont, back_rect: Rect, back_lbl: &str, title: &str) {
    out.ui_fill_rect(0, 0, SCREEN_W as i32, 28, pack(12, 5, 8, 242));
    out.ui_fill_rect(0, 27, SCREEN_W as i32, 2, pack(210, 34, 52, 240));
    draw_btn(out, font, back_rect, back_lbl, pack(44, 12, 18, 238), pack(215, 52, 68, 255), 0xFFFFDCE0);
    font.draw_in_rect(out, title, (70, 2, 340, 24), 10.5, TextAlign::Center, 0xFFFFF4F6);
}
