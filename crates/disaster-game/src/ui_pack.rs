use crate::assets::{AssetIo, HdFont, TextAlign};
use crate::gfx::{pack, Blit, Frame, Image, SCREEN_W};
use crate::ui::Rect;

fn load_opt(io: &dyn AssetIo, path: &str) -> Option<Image> {
    io.read(path).ok().and_then(|b| Image::decode_png(&b).ok())
}

/// Complete 960x540 HD Crimson Chains UI pack: fullscreen helpers, custom glossy 75-icon pack,
/// Shop/Char templates, Mode emblems, and extracted pixel icons.
pub struct UiPack {
    // Full-screen templates kept where artist artwork has specific scenes (Shop & Character Select)
    pub tpl_chars: Option<Image>,
    pub tpl_shop: Option<Image>,
    // Reusable chrome & logos
    pub shop_tab_on: Option<Image>,
    pub char_slot_sel: Option<Image>,
    pub game_icon: Option<Image>,
    pub ico_mode_online: Option<Image>,
    pub ico_mode_offline: Option<Image>,
    // Options tab icons (off / on)
    pub ico_opt_off: [Option<Image>; 4],
    pub ico_opt_on: [Option<Image>; 4],
    // Bilgi / About tab icons (off / on)
    pub ico_about_off: [Option<Image>; 4],
    pub ico_about_on: [Option<Image>; 4],
    // Row pixel icons
    pub ico_music: Option<Image>,
    pub ico_sfx: Option<Image>,
    pub ico_chat: Option<Image>,
    pub ico_quality: Option<Image>,
    pub ico_fps: Option<Image>,
    pub ico_bright: Option<Image>,
    pub ico_shake: Option<Image>,
    pub ico_ctrltype: Option<Image>,
    pub ico_sens: Option<Image>,
    pub ico_edit: Option<Image>,
    pub ico_globe: Option<Image>,
    pub ico_save: Option<Image>,
    pub ico_trash: Option<Image>,
    pub ico_crown: Option<Image>,
    pub ico_heart: Option<Image>,
    // Custom 75-icon glossy sprite sheet packs (`ach_icons/ach_01..55.png`, `shop_icons/icon_01..20.png`)
    pub ach_icons: Vec<Option<Image>>,
    pub shop_icons: Vec<Option<Image>>,
}

impl UiPack {
    pub fn load(io: &dyn AssetIo) -> Self {
        let ach_icons = (1..=55)
            .map(|i| load_opt(io, &format!("sprites/ui/ach_icons/ach_{:02}.png", i)))
            .collect();
        let shop_icons = (1..=20)
            .map(|i| load_opt(io, &format!("sprites/ui/shop_icons/icon_{:02}.png", i)))
            .collect();
        Self {
            tpl_chars: load_opt(io, "sprites/ui/ui_tpl_chars.png"),
            tpl_shop: load_opt(io, "sprites/ui/ui_tpl_shop.png"),
            shop_tab_on: load_opt(io, "sprites/ui/ui_shop_tab_on.png"),
            char_slot_sel: load_opt(io, "sprites/ui/ui_char_slot_sel.png"),
            game_icon: load_opt(io, "sprites/ui/game_icon.png"),
            ico_mode_online: load_opt(io, "sprites/ui/ico_mode_online.png"),
            ico_mode_offline: load_opt(io, "sprites/ui/ico_mode_offline.png"),
            ico_opt_off: [
                load_opt(io, "sprites/ui/ico_tab_audio_off.png"),
                load_opt(io, "sprites/ui/ico_tab_video_off.png"),
                load_opt(io, "sprites/ui/ico_tab_ctrl_off.png"),
                load_opt(io, "sprites/ui/ico_tab_sys_off.png"),
            ],
            ico_opt_on: [
                load_opt(io, "sprites/ui/ico_tab_audio_on.png"),
                load_opt(io, "sprites/ui/ico_tab_video_on.png"),
                load_opt(io, "sprites/ui/ico_tab_ctrl_on.png"),
                load_opt(io, "sprites/ui/ico_tab_sys_on.png"),
            ],
            ico_about_off: [
                load_opt(io, "sprites/ui/ico_about_info_off.png"),
                load_opt(io, "sprites/ui/ico_about_howto_off.png"),
                load_opt(io, "sprites/ui/ico_about_credits_off.png"),
                load_opt(io, "sprites/ui/ico_about_notes_off.png"),
            ],
            ico_about_on: [
                load_opt(io, "sprites/ui/ico_about_info_on.png"),
                load_opt(io, "sprites/ui/ico_about_howto_on.png"),
                load_opt(io, "sprites/ui/ico_about_credits_on.png"),
                load_opt(io, "sprites/ui/ico_about_notes_on.png"),
            ],
            ico_music: load_opt(io, "sprites/ui/ico_row_music.png"),
            ico_sfx: load_opt(io, "sprites/ui/ico_row_sfx.png"),
            ico_chat: load_opt(io, "sprites/ui/ico_row_chat.png"),
            ico_quality: load_opt(io, "sprites/ui/ico_row_quality.png"),
            ico_fps: load_opt(io, "sprites/ui/ico_row_fps.png"),
            ico_bright: load_opt(io, "sprites/ui/ico_row_bright.png"),
            ico_shake: load_opt(io, "sprites/ui/ico_row_shake.png"),
            ico_ctrltype: load_opt(io, "sprites/ui/ico_row_ctrltype.png"),
            ico_sens: load_opt(io, "sprites/ui/ico_row_sens.png"),
            ico_edit: load_opt(io, "sprites/ui/ico_row_edit.png"),
            ico_globe: load_opt(io, "sprites/ui/ico_row_globe.png"),
            ico_save: load_opt(io, "sprites/ui/ico_row_save.png"),
            ico_trash: load_opt(io, "sprites/ui/ico_row_trash.png"),
            ico_crown: load_opt(io, "sprites/ui/ico_row_crown.png"),
            ico_heart: load_opt(io, "sprites/ui/ico_row_heart.png"),
            ach_icons,
            shop_icons,
        }
    }

    pub fn blit_full(out: &mut Frame, img: &Option<Image>) -> bool {
        if let Some(im) = img {
            let b = Blit {
                sx: 0,
                sy: 0,
                sw: im.w as i32,
                sh: im.h as i32,
                dx: 0.0,
                dy: 0.0,
                xs: out.w as f32 / im.w.max(1) as f32,
                ys: out.h as f32 / im.h.max(1) as f32,
                alpha: 255,
                tint: 0xFFFFFFFF,
            };
            if out.w == im.w && out.h == im.h {
                out.blit(im, &b);
            } else {
                out.blit_bilinear(im, &b);
            }
            true
        } else {
            false
        }
    }

    /// Blits a 2x HD UI-pack asset at logical `480x270` coordinates `(x, y)` onto `out`.
    pub fn blit_at(out: &mut Frame, img: &Option<Image>, x: f32, y: f32) {
        if let Some(im) = img {
            let us = out.ui_scale() as f32;
            let sc = us * 0.5;
            let b = Blit {
                sx: 0,
                sy: 0,
                sw: im.w as i32,
                sh: im.h as i32,
                dx: x * us,
                dy: y * us,
                xs: sc,
                ys: sc,
                alpha: 255,
                tint: 0xFFFFFFFF,
            };
            if (sc - 1.0).abs() < 0.01 {
                out.blit(im, &b);
            } else {
                out.blit_bilinear(im, &b);
            }
        }
    }

    /// Blits a 2x HD UI-pack asset scaled by `sc` at logical `480x270` coordinates `(x, y)`.
    pub fn blit_scaled(out: &mut Frame, img: &Option<Image>, x: f32, y: f32, sc: f32, alpha: u32) {
        if let Some(im) = img {
            let us = out.ui_scale() as f32;
            let eff_sc = sc * us * 0.5;
            let b = Blit {
                sx: 0,
                sy: 0,
                sw: im.w as i32,
                sh: im.h as i32,
                dx: x * us,
                dy: y * us,
                xs: eff_sc,
                ys: eff_sc,
                alpha,
                tint: 0xFFFFFFFF,
            };
            if (eff_sc - 1.0).abs() < 0.01 {
                out.blit(im, &b);
            } else {
                out.blit_bilinear(im, &b);
            }
        }
    }

    /// Fits an arbitrary-resolution PNG smoothly inside logical rectangle `r` using bilinear filtering.
    pub fn blit_fit_rect(out: &mut Frame, img: &Option<Image>, r: Rect) -> bool {
        Self::blit_fit_rect_alpha(out, img, r, 255)
    }

    /// Fits an arbitrary-resolution PNG inside logical rectangle `r` with custom opacity `0..=255`.
    pub fn blit_fit_rect_alpha(out: &mut Frame, img: &Option<Image>, r: Rect, alpha: u32) -> bool {
        let Some(im) = img else { return false };
        if im.w == 0 || im.h == 0 || r.2 <= 0 || r.3 <= 0 {
            return false;
        }
        let us = out.ui_scale() as f32;
        let pw = r.2 as f32 * us;
        let ph = r.3 as f32 * us;
        let sc = (pw / im.w as f32).min(ph / im.h as f32);
        let dw = im.w as f32 * sc;
        let dh = im.h as f32 * sc;
        let dx = r.0 as f32 * us + (pw - dw) * 0.5;
        let dy = r.1 as f32 * us + (ph - dh) * 0.5;
        out.blit_bilinear(
            im,
            &Blit {
                sx: 0,
                sy: 0,
                sw: im.w as i32,
                sh: im.h as i32,
                dx,
                dy,
                xs: sc,
                ys: sc,
                alpha,
                tint: 0xFFFFFFFF,
            },
        );
        true
    }

    /// Screen header: one back button style, a centred title and an optional
    /// small status chip on the right.
    pub fn draw_fullscreen_header(
        out: &mut Frame,
        font: &HdFont,
        title: &str,
        right_pill: Option<(&str, u32)>,
    ) {
        use crate::ui::theme as t;
        out.ui_fill_rect_raw(0, 0, SCREEN_W as i32, 30, t::rgba(12, 10, 13, 236));
        out.ui_fill_rect_raw(0, 29, SCREEN_W as i32, 1, t::LINE);

        // Back: a rounded square with a chevron, same on every screen.
        let bk: Rect = (8, 4, 34, 22);
        t::button(out, font, bk, "<", t::Btn::Secondary);

        let title_r: Rect = if right_pill.is_some() { (54, 4, 300, 22) } else { (54, 4, 372, 22) };
        font.draw_in_rect(out, title, title_r, t::T_TITLE, TextAlign::Center, t::TEXT);

        if let Some((rtxt, accent)) = right_pill {
            let w = (font.measure_logical(rtxt, t::T_SMALL) as i32 + 18).clamp(40, 112);
            let pr: Rect = (472 - w, 7, w, 16);
            out.ui_fill_rect_raw(pr.0, pr.1, pr.2, pr.3, t::SURFACE_HI);
            font.draw_in_rect(out, rtxt, (pr.0 + 4, pr.1, pr.2 - 8, pr.3), t::T_SMALL, TextAlign::Center, accent);
        }
    }

    /// Card container. `accent` only tints a thin bar at the top when it is bright.
    pub fn draw_crimson_panel(out: &mut Frame, r: Rect, accent: u32) {
        use crate::ui::theme as t;
        out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, t::SURFACE);
        out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, t::LINE);
        let _ = accent;
    }

    /// A rule row: label on the left, an on/off switch on the right.
    pub fn draw_checkbox(out: &mut Frame, font: &HdFont, r: Rect, checked: bool, label: &str) {
        use crate::ui::theme as t;
        out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, t::SURFACE);
        let (sw, sh) = (26, 14);
        let sx = r.0 + r.2 - sw - 6;
        let sy = r.1 + (r.3 - sh) / 2;
        Self::switch(out, sx, sy, sw, sh, checked);
        font.draw_in_rect(
            out,
            label,
            (r.0 + 6, r.1, (sx - r.0 - 10).max(20), r.3),
            t::T_BODY,
            TextAlign::Left,
            if checked { t::TEXT } else { t::TEXT_DIM },
        );
    }

    /// iOS-style switch.
    pub fn switch(out: &mut Frame, x: i32, y: i32, w: i32, h: i32, on: bool) {
        use crate::ui::theme as t;
        let s = out.ui_scale();
        let track = if on { t::PRIMARY } else { t::rgba(64, 56, 66, 255) };
        // Fully rounded track: draw it as a pill from circles and a body.
        let r = h / 2;
        out.ui_fill_circle(x + r, y + r, r, track);
        out.ui_fill_circle(x + w - r, y + r, r, track);
        out.fill_rect((x + r) * s, y * s, (w - 2 * r) * s, h * s, track);
        let kx = if on { x + w - r } else { x + r };
        out.ui_fill_circle(kx, y + r, (r - 2).max(2), t::TEXT);
    }

    /// Draws the framed row backdrop + optional extracted pixel icon + crisp HD label.
    pub fn draw_row_frame(
        out: &mut Frame,
        font: &HdFont,
        r: Rect,
        icon: &Option<Image>,
        label: &str,
    ) {
        out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, crate::ui::theme::SURFACE);
        let tx = if let Some(im) = icon {
            let log_h = (im.h as f32 * 0.5).round() as i32;
            let iy = r.1 + (r.3 - log_h) / 2;
            Self::blit_at(out, icon, (r.0 + 5) as f32, iy as f32);
            r.0 + 27
        } else {
            r.0 + 9
        };
        let label_end = if r.2 >= 220 { r.0 + (r.2 - 142).max(120) } else { r.0 + r.2 - 4 };
        let label_w = (label_end - tx).max(40);
        font.draw_in_rect(out, label, (tx, r.1, label_w, r.3), crate::ui::theme::T_BODY, TextAlign::Left, crate::ui::theme::TEXT);
    }

    /// Slider: thin track, filled part in the accent colour, round knob, value on the right.
    pub fn draw_led_slider(
        out: &mut Frame,
        font: &HdFont,
        x: i32,
        y: i32,
        w: i32,
        frac: f32,
        pct_text: &str,
        is_cyan: bool,
    ) {
        use crate::ui::theme as t;
        let f = frac.clamp(0.0, 1.0);
        let pct_box_w = 34;
        let bar_x = x + 7;
        // Leave room so the knob at 100% never touches the value text.
        let bar_w = (w - 48 - 7).max(20);
        let cy = y + 6;
        let acc = if is_cyan { t::INFO } else { t::PRIMARY };
        out.ui_fill_rect_raw(bar_x, cy - 1, bar_w, 3, t::rgba(70, 62, 72, 255));
        let fw = (bar_w as f32 * f).round() as i32;
        if fw > 0 {
            out.ui_fill_rect_raw(bar_x, cy - 1, fw, 3, acc);
        }
        out.ui_fill_circle(bar_x + fw, cy + 0, 6, t::TEXT);
        out.ui_fill_circle(bar_x + fw, cy + 0, 2, acc);
        font.draw_in_rect(
            out,
            pct_text,
            (x + w - pct_box_w - 2, y - 1, pct_box_w, 15),
            t::T_SMALL,
            TextAlign::Right,
            t::TEXT,
        );
    }

    /// `‹ value ›` choice control.
    pub fn draw_pixel_stepper(out: &mut Frame, font: &HdFont, x: i32, y: i32, w: i32, value: &str) {
        use crate::ui::theme as t;
        let h = 16;
        out.ui_fill_rect_raw(x, y, w, h, t::SURFACE_HI);
        t::button(out, font, (x, y, 16, h), "<", t::Btn::Secondary);
        t::button(out, font, (x + w - 16, y, 16, h), ">", t::Btn::Secondary);
        font.draw_in_rect(out, value, (x + 18, y, (w - 36).max(32), h), t::T_BODY, TextAlign::Center, t::TEXT);
    }

    /// On/off switch with its state word beside it.
    pub fn draw_pixel_toggle(out: &mut Frame, font: &HdFont, x: i32, y: i32, on: bool, text: &str) {
        use crate::ui::theme as t;
        let (w, h) = (56, 16);
        Self::switch(out, x + w - 28, y + 1, 28, h - 2, on);
        // State label sits left of the switch; give it room for "Kapalı" / "Off".
        font.draw_in_rect(out, text, (x - 24, y, w + 24 - 32, h), t::T_SMALL, TextAlign::Right, if on { t::TEXT } else { t::TEXT_MUTED });
    }
}
