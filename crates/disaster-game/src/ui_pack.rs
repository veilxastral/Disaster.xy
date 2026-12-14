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
    pub eaquel_logo: Option<Image>,
    pub lobby_icon_frame: Option<Image>,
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
    pub ico_fps_badge: Option<Image>,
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
            .map(|i| load_opt(io, &format!("ui/ach_icons/ach_{:02}.png", i)))
            .collect();
        let shop_icons = (1..=20)
            .map(|i| load_opt(io, &format!("ui/shop_icons/icon_{:02}.png", i)))
            .collect();
        Self {
            tpl_chars: load_opt(io, "ui/ui_tpl_chars.png"),
            tpl_shop: load_opt(io, "ui/ui_tpl_shop.png"),
            shop_tab_on: load_opt(io, "ui/ui_shop_tab_on.png"),
            char_slot_sel: load_opt(io, "ui/ui_char_slot_sel.png"),
            eaquel_logo: load_opt(io, "ui/ui_eaquel_logo.png"),
            lobby_icon_frame: load_opt(io, "ui/lobby_icon_frame.png"),
            ico_mode_online: load_opt(io, "ui/ico_mode_online.png"),
            ico_mode_offline: load_opt(io, "ui/ico_mode_offline.png"),
            ico_opt_off: [
                load_opt(io, "ui/ico_tab_audio_off.png"),
                load_opt(io, "ui/ico_tab_video_off.png"),
                load_opt(io, "ui/ico_tab_ctrl_off.png"),
                load_opt(io, "ui/ico_tab_sys_off.png"),
            ],
            ico_opt_on: [
                load_opt(io, "ui/ico_tab_audio_on.png"),
                load_opt(io, "ui/ico_tab_video_on.png"),
                load_opt(io, "ui/ico_tab_ctrl_on.png"),
                load_opt(io, "ui/ico_tab_sys_on.png"),
            ],
            ico_about_off: [
                load_opt(io, "ui/ico_about_info_off.png"),
                load_opt(io, "ui/ico_about_howto_off.png"),
                load_opt(io, "ui/ico_about_credits_off.png"),
                load_opt(io, "ui/ico_about_notes_off.png"),
            ],
            ico_about_on: [
                load_opt(io, "ui/ico_about_info_on.png"),
                load_opt(io, "ui/ico_about_howto_on.png"),
                load_opt(io, "ui/ico_about_credits_on.png"),
                load_opt(io, "ui/ico_about_notes_on.png"),
            ],
            ico_music: load_opt(io, "ui/ico_row_music.png"),
            ico_sfx: load_opt(io, "ui/ico_row_sfx.png"),
            ico_chat: load_opt(io, "ui/ico_row_chat.png"),
            ico_quality: load_opt(io, "ui/ico_row_quality.png"),
            ico_fps: load_opt(io, "ui/ico_row_fps.png"),
            ico_bright: load_opt(io, "ui/ico_row_bright.png"),
            ico_shake: load_opt(io, "ui/ico_row_shake.png"),
            ico_ctrltype: load_opt(io, "ui/ico_row_ctrltype.png"),
            ico_sens: load_opt(io, "ui/ico_row_sens.png"),
            ico_edit: load_opt(io, "ui/ico_row_edit.png"),
            ico_globe: load_opt(io, "ui/ico_row_globe.png"),
            ico_fps_badge: load_opt(io, "ui/ico_row_fps_badge.png"),
            ico_save: load_opt(io, "ui/ico_row_save.png"),
            ico_trash: load_opt(io, "ui/ico_row_trash.png"),
            ico_crown: load_opt(io, "ui/ico_row_crown.png"),
            ico_heart: load_opt(io, "ui/ico_row_heart.png"),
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

    /// Unified edge-to-edge full-screen crimson header (`y=0..29`), compact ruby back button
    /// at `(8, 4, 34, 21)`, centered title, and optional top-right status/action pill.
    pub fn draw_fullscreen_header(
        out: &mut Frame,
        font: &HdFont,
        title: &str,
        right_pill: Option<(&str, u32)>,
    ) {
        out.ui_fill_rect(0, 0, SCREEN_W as i32, 29, pack(14, 4, 8, 245));
        out.ui_fill_rect(0, 0, SCREEN_W as i32, 1, pack(115, 22, 34, 210));
        out.ui_fill_rect(0, 28, SCREEN_W as i32, 1, pack(225, 48, 66, 245));

        // Compact Ruby Back Button `(8, 4, 34, 21)` with razor-sharp pixel arrow
        let bk: Rect = (8, 4, 34, 21);
        out.ui_fill_rect(bk.0, bk.1, bk.2, bk.3, pack(168, 22, 38, 248));
        out.ui_fill_rect(bk.0 + 1, bk.1 + 1, bk.2 - 2, 2, pack(255, 114, 128, 220));
        out.ui_rect_outline(bk.0, bk.1, bk.2, bk.3, pack(255, 92, 108, 255));
        // Left-pointing crisp white arrow (`x=17..33, y=9..20`)
        let cy = 14;
        out.ui_fill_rect(22, cy - 1, 10, 3, 0xFFFFFFFF);
        out.ui_fill_rect(19, cy - 2, 3, 5, 0xFFFFFFFF);
        out.ui_fill_rect(17, cy - 1, 2, 3, 0xFFFFFFFF);
        out.ui_fill_rect(21, cy - 4, 2, 9, 0xFFFFFFFF);
        out.ui_fill_rect(23, cy - 5, 2, 2, 0xFFFFFFFF);
        out.ui_fill_rect(23, cy + 4, 2, 2, 0xFFFFFFFF);

        let title_r: Rect = if right_pill.is_some() {
            (54, 4, 308, 21)
        } else {
            (54, 4, 372, 21)
        };
        font.draw_in_rect(
            out,
            title,
            title_r,
            12.2,
            TextAlign::Center,
            pack(255, 242, 246, 255),
        );

        if let Some((rtxt, accent)) = right_pill {
            let pr: Rect = (368, 5, 104, 19);
            out.ui_fill_rect(pr.0, pr.1, pr.2, pr.3, pack(24, 8, 13, 246));
            out.ui_rect_outline(pr.0, pr.1, pr.2, pr.3, accent);
            font.draw_in_rect(out, rtxt, (pr.0 + 4, pr.1 + 2, pr.2 - 8, pr.3 - 4), 8.0, TextAlign::Center, accent);
        }
    }

    /// Clean dark crimson glass card container with bright top edge accent and crisp outline.
    pub fn draw_crimson_panel(out: &mut Frame, r: Rect, accent: u32) {
        out.ui_fill_rect(r.0, r.1, r.2, r.3, pack(16, 5, 9, 232));
        out.ui_fill_rect(r.0 + 1, r.1 + 1, (r.2 - 2).max(1), 2, accent);
        out.ui_rect_outline(r.0, r.1, r.2, r.3, accent);
    }

    /// Clean checkbox control for full-screen room/match options.
    pub fn draw_checkbox(out: &mut Frame, font: &HdFont, r: Rect, checked: bool, label: &str) {
        out.ui_fill_rect(r.0, r.1, r.2, r.3, if checked { pack(24, 44, 32, 238) } else { pack(28, 9, 15, 234) });
        out.ui_rect_outline(r.0, r.1, r.2, r.3, if checked { pack(95, 240, 155, 245) } else { pack(158, 38, 54, 225) });
        let bx = r.0 + 6;
        let by = r.1 + (r.3 - 12) / 2;
        out.ui_fill_rect(bx, by, 12, 12, pack(12, 4, 7, 248));
        out.ui_rect_outline(bx, by, 12, 12, if checked { pack(110, 255, 170, 255) } else { pack(195, 58, 72, 235) });
        if checked {
            out.ui_fill_rect(bx + 3, by + 3, 6, 6, pack(105, 245, 158, 255));
        }
        font.draw_in_rect(
            out,
            label,
            (bx + 17, r.1 + 2, (r.2 - 26).max(20), r.3 - 4),
            7.8,
            TextAlign::Left,
            if checked { 0xFFFFFFFF } else { 0xFFFFDCE2 },
        );
    }

    /// Draws the framed row backdrop + optional extracted pixel icon + crisp HD label.
    pub fn draw_row_frame(
        out: &mut Frame,
        font: &HdFont,
        r: Rect,
        icon: &Option<Image>,
        label: &str,
    ) {
        out.ui_fill_rect(r.0, r.1, r.2, r.3, pack(28, 8, 14, 238));
        out.ui_rect_outline(r.0, r.1, r.2, r.3, pack(170, 42, 58, 230));
        out.ui_fill_rect(r.0 + 1, r.1 + 1, r.2 - 2, 1, pack(96, 24, 38, 180));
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
        font.draw_in_rect(out, label, (tx, r.1 + 2, label_w, r.3 - 4), 8.4, TextAlign::Left, 0xFFFFF4F6);
    }

    /// Segmented LED slider (`|||||||||| [glow knob] 80%`) using vibrant cyan/crimson tones (no yellow!).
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
        let f = frac.clamp(0.0, 1.0);
        out.ui_fill_rect(x, y, w, 13, pack(14, 4, 7, 246));
        out.ui_rect_outline(x, y, w, 13, pack(185, 48, 66, 240));
        let pct_box_w = 34;
        let bar_x = x + 3;
        let bar_w = (w - 40).max(20);
        let segs = (bar_w / 5).max(4);
        let active_segs = (f * segs as f32).round() as i32;
        for i in 0..segs {
            let sx = bar_x + i * 5;
            if sx + 3 > bar_x + bar_w {
                break;
            }
            let col = if i < active_segs {
                let t = i as f32 / segs.max(1) as f32;
                if is_cyan {
                    pack(54, (175.0 + 60.0 * t) as u8, 245, 255)
                } else {
                    pack(245, (48.0 + 62.0 * t) as u8, (64.0 + 48.0 * t) as u8, 255)
                }
            } else {
                pack(44, 15, 22, 240)
            };
            out.ui_fill_rect(sx, y + 3, 3, 7, col);
        }
        let max_kx = bar_x + (bar_w - 8).max(0);
        let kx = (bar_x + ((bar_w - 8).max(0) as f32 * f).round() as i32).min(max_kx);
        out.ui_fill_rect(kx - 1, y - 1, 10, 15, if is_cyan { pack(95, 228, 255, 165) } else { pack(255, 118, 136, 175) });
        out.ui_fill_rect(kx, y, 8, 13, pack(255, 250, 252, 255));
        out.ui_rect_outline(kx, y, 8, 13, if is_cyan { pack(80, 220, 255, 255) } else { pack(255, 86, 104, 255) });
        font.draw_in_rect(
            out,
            pct_text,
            (x + w - pct_box_w - 2, y + 1, pct_box_w, 11),
            6.8,
            TextAlign::Right,
            if is_cyan { pack(185, 244, 255, 255) } else { pack(255, 214, 222, 255) },
        );
    }

    /// Beveled `< [VALUE] >` pixel stepper with crisp HD centering.
    pub fn draw_pixel_stepper(out: &mut Frame, font: &HdFont, x: i32, y: i32, w: i32, value: &str) {
        let h = 16;
        out.ui_fill_rect(x, y, 16, h, pack(175, 24, 42, 250));
        out.ui_fill_rect(x + 1, y + 1, 14, 2, pack(255, 108, 120, 220));
        out.ui_rect_outline(x, y, 16, h, pack(255, 88, 102, 255));
        font.draw_in_rect(out, "<", (x, y, 16, h), 8.2, TextAlign::Center, 0xFFFFFFFF);
        let vx = x + 19;
        let vw = (w - 38).max(32);
        out.ui_fill_rect(vx, y, vw, h, pack(16, 5, 9, 248));
        out.ui_rect_outline(vx, y, vw, h, pack(185, 46, 64, 240));
        font.draw_in_rect(out, value, (vx + 2, y + 1, vw - 4, h - 2), 7.8, TextAlign::Center, 0xFFFFFFFF);
        let rx = x + w - 16;
        out.ui_fill_rect(rx, y, 16, h, pack(175, 24, 42, 250));
        out.ui_fill_rect(rx + 1, y + 1, 14, 2, pack(255, 108, 120, 220));
        out.ui_rect_outline(rx, y, 16, h, pack(255, 88, 102, 255));
        font.draw_in_rect(out, ">", (rx, y, 16, h), 8.2, TextAlign::Center, 0xFFFFFFFF);
    }

    /// Glowing pill toggle (`AÇIK [■]` / `[■] KAPALI`) with crisp HD text.
    pub fn draw_pixel_toggle(out: &mut Frame, font: &HdFont, x: i32, y: i32, on: bool, text: &str) {
        let (w, h) = (56, 16);
        let fill = if on { pack(24, 118, 68, 248) } else { pack(52, 14, 22, 245) };
        let bd = if on { pack(108, 255, 168, 255) } else { pack(185, 48, 64, 240) };
        out.ui_fill_rect(x, y, w, h, fill);
        out.ui_rect_outline(x, y, w, h, bd);
        if on {
            out.ui_fill_rect(x + w - 14, y + 2, 12, h - 4, pack(220, 255, 238, 255));
            out.ui_rect_outline(x + w - 14, y + 2, 12, h - 4, pack(110, 255, 170, 255));
            font.draw_in_rect(out, text, (x + 2, y + 1, w - 18, h - 2), 7.0, TextAlign::Center, 0xFFFFFFFF);
        } else {
            out.ui_fill_rect(x + 2, y + 2, 12, h - 4, pack(135, 92, 102, 255));
            out.ui_rect_outline(x + 2, y + 2, 12, h - 4, pack(185, 125, 138, 240));
            font.draw_in_rect(out, text, (x + 15, y + 1, w - 17, h - 2), 6.8, TextAlign::Center, pack(255, 155, 165, 255));
        }
    }
}
