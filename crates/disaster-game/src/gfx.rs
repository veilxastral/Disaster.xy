//! Software renderer primitives: decoded images, the 480x270 framebuffer and blitting.
//!
//! Pixel format is `0xAABBGGRR` (little-endian RGBA bytes), which matches
//! `WINDOW_FORMAT_RGBA_8888` on Android and PNG output on desktop.

use serde::{Deserialize, Serialize};
use std::io::Cursor;

pub const SCREEN_W: usize = 480;
pub const SCREEN_H: usize = 270;
pub const UI_W: usize = 960;
pub const UI_H: usize = 540;
pub const UI_SCALE: i32 = 2;

/// User-selectable graphics quality controlling Android OpenGL ES scaling shader,
/// color vibrance, and atmospheric map effects (Heat Haze / Underwater).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum GraphicsQuality {
    /// Pure GL_NEAREST pixel scaling, zero post-FX (maximum FPS & battery on older devices).
    Low = 0,
    /// Sharp-Bilinear pixel-perfect anti-aliased scaling, clean native colors (no dark vignette).
    Medium = 1,
    /// Sharp-Bilinear + Crisp Vibrance (+10% sat & clean contrast) + Map Shaders (Heat Haze / Underwater).
    High = 2,
    /// Sharp-Bilinear + Ultra Vibrance (+16% sat & micro-crisp edge pop) + Full Map Shaders.
    Ultra = 3,
}

impl Default for GraphicsQuality {
    fn default() -> Self {
        Self::High
    }
}

impl GraphicsQuality {
    pub fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Low,
        }
    }

    pub fn label(self, is_tr: bool) -> &'static str {
        match (self, is_tr) {
            (Self::Low, true) => "Düşük",
            (Self::Medium, true) => "Orta",
            (Self::High, true) => "Yüksek",
            (Self::Ultra, true) => "Ultra",
            (Self::Low, false) => "Low",
            (Self::Medium, false) => "Medium",
            (Self::High, false) => "High",
            (Self::Ultra, false) => "Ultra",
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Clone)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

impl Image {
    pub fn decode_png(bytes: &[u8]) -> Result<Image, String> {
        let mut dec = png::Decoder::new(Cursor::new(bytes));
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = dec.read_info().map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        let (w, h) = (info.width as usize, info.height as usize);
        let src = &buf[..info.buffer_size()];
        let mut px = Vec::with_capacity(w * h);
        match info.color_type {
            png::ColorType::Rgba => {
                for c in src.chunks_exact(4) {
                    px.push(pack(c[0], c[1], c[2], c[3]));
                }
            }
            png::ColorType::Rgb => {
                for c in src.chunks_exact(3) {
                    px.push(pack(c[0], c[1], c[2], 255));
                }
            }
            png::ColorType::GrayscaleAlpha => {
                for c in src.chunks_exact(2) {
                    px.push(pack(c[0], c[0], c[0], c[1]));
                }
            }
            png::ColorType::Grayscale => {
                for &c in src {
                    px.push(pack(c, c, c, 255));
                }
            }
            png::ColorType::Indexed => return Err("indexed png not expanded".into()),
        }
        Ok(Image { w, h, px })
    }
}

#[inline]
pub fn pack(r: u8, g: u8, b: u8, a: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16) | ((a as u32) << 24)
}

/// Draw parameters for one blit.
#[derive(Clone, Copy)]
pub struct Blit {
    /// Source rectangle inside the image.
    pub sx: i32,
    pub sy: i32,
    pub sw: i32,
    pub sh: i32,
    /// Destination top-left corner (screen space, may be fractional through rounding done by caller).
    pub dx: f32,
    pub dy: f32,
    /// Scale; negative values mirror around the destination corner extent.
    pub xs: f32,
    pub ys: f32,
    /// 0..=255 global alpha.
    pub alpha: u32,
    /// Colour multiplier (0xAABBGGRR, only RGB used). 0xFFFFFFFF = none.
    pub tint: u32,
}

pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
    /// When true (the default), every `ui_*` rectangle is snapped to the
    /// shared colour tokens in `ui::theme` and gets softly rounded corners.
    pub themed: bool,
    /// World scale: when above 1 the frame has `k` physical pixels per logical
    /// pixel and every drawing call takes logical (480x270) coordinates, so a
    /// match can be drawn sharper without changing any game code.
    pub k: i32,
}

impl Frame {
    pub fn new() -> Frame {
        Frame { w: SCREEN_W, h: SCREEN_H, px: vec![0xFF000000; SCREEN_W * SCREEN_H], themed: true, k: 1 }
    }

    pub fn new_sized(w: usize, h: usize) -> Frame {
        Frame { w, h, px: vec![0xFF000000; w * h], themed: true, k: 1 }
    }

    /// Logical size (what drawing code sees).
    #[inline]
    pub fn lw(&self) -> usize {
        self.w / self.k.max(1) as usize
    }
    #[inline]
    pub fn lh(&self) -> usize {
        self.h / self.k.max(1) as usize
    }

    #[inline]
    fn kb(&self, b: &Blit) -> Blit {
        let k = self.k as f32;
        Blit { dx: b.dx * k, dy: b.dy * k, xs: b.xs * k, ys: b.ys * k, ..*b }
    }

    pub fn ensure_size(&mut self, w: usize, h: usize) {
        if self.w != w || self.h != h {
            self.w = w;
            self.h = h;
            self.px.resize(w * h, 0xFF000000);
        }
    }

    #[inline]
    pub fn ui_scale(&self) -> i32 {
        ((self.w / SCREEN_W) as i32 / self.k.max(1)).max(1)
    }

    /// Copies `src` (a frame at world scale 1) into this frame enlarged by `self.k`.
    pub fn upscale_from(&mut self, src: &Frame) {
        let k = self.k.max(1) as usize;
        let w = self.w.min(src.w * k);
        let h = self.h.min(src.h * k);
        for sy in 0..(h / k) {
            let srow = &src.px[sy * src.w..sy * src.w + w / k];
            let d0 = sy * k * self.w;
            {
                let drow = &mut self.px[d0..d0 + w];
                for (i, &p) in srow.iter().enumerate() {
                    for j in 0..k {
                        drow[i * k + j] = p;
                    }
                }
            }
            for r in 1..k {
                self.px.copy_within(d0..d0 + w, d0 + r * self.w);
            }
        }
    }

    pub fn clear(&mut self, c: u32) {
        self.px.iter_mut().for_each(|p| *p = c);
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let k = self.k;
        if k > 1 {
            return self.fill_rect_px(x * k, y * k, w * k, h * k, c);
        }
        self.fill_rect_px(x, y, w, h, c)
    }

    /// `fill_rect` in physical pixels, whatever the world scale.
    fn fill_rect_px(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w as i32);
        let y1 = (y + h).min(self.h as i32);
        let a = (c >> 24) & 0xFF;
        for yy in y0..y1 {
            let row = yy as usize * self.w;
            for xx in x0..x1 {
                let d = &mut self.px[row + xx as usize];
                *d = if a == 255 { c | 0xFF000000 } else { blend(*d, c, a) };
            }
        }
    }

    pub fn rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.fill_rect(x, y, w, 1, c);
        self.fill_rect(x, y + h - 1, w, 1, c);
        self.fill_rect(x, y, 1, h, c);
        self.fill_rect(x + w - 1, y, 1, h, c);
    }

    /// Corner radius (logical px) the theme gives a rectangle, or 0 for square.
    /// Rectangles that touch the screen edge (backgrounds, bars) stay square.
    fn ui_radius(&self, x: i32, y: i32, w: i32, h: i32) -> i32 {
        let lw = (self.w as i32) / (self.ui_scale() * self.k.max(1));
        let lh = (self.h as i32) / (self.ui_scale() * self.k.max(1));
        if x <= 0 || y <= 0 || x + w >= lw || y + h >= lh {
            return 0;
        }
        let m = w.min(h);
        if m >= 12 {
            3
        } else if m >= 8 {
            2
        } else {
            0
        }
    }

    /// Fills a rectangle in physical px with corners cut to radius `r` (physical).
    fn fill_rounded_px(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        let k = self.k.max(1);
        let (x, y, w, h, r) = (x * k, y * k, w * k, h * k, r * k);
        if r <= 0 {
            self.fill_rect_px(x, y, w, h, c);
            return;
        }
        let a = (c >> 24) & 0xFF;
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w as i32);
        let y1 = (y + h).min(self.h as i32);
        let rf = r as f32;
        for yy in y0..y1 {
            let row = yy as usize * self.w;
            let dy = if yy < y + r {
                (y + r) as f32 - (yy as f32 + 0.5)
            } else if yy >= y + h - r {
                (yy as f32 + 0.5) - (y + h - r) as f32
            } else {
                -1.0
            };
            for xx in x0..x1 {
                let mut aa = a;
                if dy > 0.0 {
                    let dx = if xx < x + r {
                        (x + r) as f32 - (xx as f32 + 0.5)
                    } else if xx >= x + w - r {
                        (xx as f32 + 0.5) - (x + w - r) as f32
                    } else {
                        -1.0
                    };
                    if dx > 0.0 {
                        let d = (dx * dx + dy * dy).sqrt();
                        if d >= rf + 0.5 {
                            continue;
                        }
                        if d > rf - 0.5 {
                            aa = (a as f32 * (rf + 0.5 - d)) as u32;
                        }
                    }
                }
                let d = &mut self.px[row + xx as usize];
                *d = if aa >= 255 { c | 0xFF000000 } else if aa == 0 { *d } else { blend(*d, c, aa) };
            }
        }
    }

    /// Outline of thickness `t` (physical) with rounded corners of radius `r`.
    fn outline_rounded_px(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, t: i32, c: u32) {
        let k = self.k.max(1);
        let (x, y, w, h, r, t) = (x * k, y * k, w * k, h * k, r * k, t * k);
        if r <= 0 {
            self.fill_rect_px(x, y, w, t, c);
            self.fill_rect_px(x, y + h - t, w, t, c);
            self.fill_rect_px(x, y + t, t, h - 2 * t, c);
            self.fill_rect_px(x + w - t, y + t, t, h - 2 * t, c);
            return;
        }
        self.fill_rect_px(x + r, y, w - 2 * r, t, c);
        self.fill_rect_px(x + r, y + h - t, w - 2 * r, t, c);
        self.fill_rect_px(x, y + r, t, h - 2 * r, c);
        self.fill_rect_px(x + w - t, y + r, t, h - 2 * r, c);
        let a = (c >> 24) & 0xFF;
        let rf = r as f32;
        let inner = (r - t) as f32;
        let corners = [(x, y, x + r, y + r), (x + w - r, y, x + w - r, y + r), (x, y + h - r, x + r, y + h - r), (x + w - r, y + h - r, x + w - r, y + h - r)];
        for (bx, by, cx, cy) in corners {
            for yy in by.max(0)..(by + r).min(self.h as i32) {
                for xx in bx.max(0)..(bx + r).min(self.w as i32) {
                    let dx = (xx as f32 + 0.5) - cx as f32;
                    let dy = (yy as f32 + 0.5) - cy as f32;
                    let d = (dx * dx + dy * dy).sqrt();
                    let cov = ((rf + 0.5 - d).min(d - inner + 0.5)).clamp(0.0, 1.0);
                    if cov <= 0.0 {
                        continue;
                    }
                    let aa = (a as f32 * cov) as u32;
                    let p = &mut self.px[yy as usize * self.w + xx as usize];
                    *p = if aa >= 255 { c | 0xFF000000 } else { blend(*p, c, aa) };
                }
            }
        }
    }

    /// Themed UI rectangle in 480x270 logical units.
    pub fn ui_fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if !self.themed {
            return self.ui_fill_rect_raw(x, y, w, h, c);
        }
        let a = c >> 24;
        // Old-style highlight strips along the top of buttons and panels.
        if h <= 2 && w > 6 && a <= 64 {
            return;
        }
        let c = crate::ui::theme::fill(c);
        let s = self.ui_scale();
        let r = self.ui_radius(x, y, w, h) * s;
        self.fill_rounded_px(x * s, y * s, w * s, h * s, r, c);
    }

    /// Themed UI outline in 480x270 logical units.
    pub fn ui_rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if !self.themed {
            return self.ui_rect_outline_raw(x, y, w, h, c);
        }
        let c = crate::ui::theme::line(c);
        let s = self.ui_scale();
        let r = self.ui_radius(x, y, w, h) * s;
        // Quiet hairlines are one physical pixel; strong (selected) lines stay full width.
        let t = if (c >> 24) >= 200 { s } else { (s / 2).max(1) };
        self.outline_rounded_px(x * s, y * s, w * s, h * s, r, t, c);
    }

    /// UI rectangle in the exact colour given (still rounded where the theme rounds).
    pub fn ui_fill_rect_raw(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let s = self.ui_scale();
        let r = if self.themed { self.ui_radius(x, y, w, h) * s } else { 0 };
        self.fill_rounded_px(x * s, y * s, w * s, h * s, r, c);
    }

    /// UI outline in the exact colour given.
    pub fn ui_rect_outline_raw(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let s = self.ui_scale();
        let r = if self.themed { self.ui_radius(x, y, w, h) * s } else { 0 };
        self.outline_rounded_px(x * s, y * s, w * s, h * s, r, s, c);
    }

    #[inline]
    pub fn ui_fill_circle(&mut self, cx: i32, cy: i32, r: i32, c: u32) {
        let s = self.ui_scale();
        self.fill_circle(cx * s, cy * s, r * s, c);
    }

    #[inline]
    pub fn ui_circle_outline(&mut self, cx: i32, cy: i32, r: i32, c: u32) {
        let s = self.ui_scale();
        if s == 1 {
            self.circle_outline(cx, cy, r, c);
        } else {
            let a = (c >> 24) & 0xFF;
            if a == 0 || r <= 1 {
                return;
            }
            let pr = r * s;
            let r_out2 = pr * pr;
            let r_in2 = (pr - 2 * s).max(0) * (pr - 2 * s).max(0);
            let pcx = cx * s;
            let pcy = cy * s;
            let y0 = (pcy - pr).max(0);
            let y1 = (pcy + pr).min(self.h as i32 - 1);
            let x0 = (pcx - pr).max(0);
            let x1 = (pcx + pr).min(self.w as i32 - 1);
            for yy in y0..=y1 {
                let dy = yy - pcy;
                let row = yy as usize * self.w;
                for xx in x0..=x1 {
                    let dx = xx - pcx;
                    let d2 = dx * dx + dy * dy;
                    if d2 <= r_out2 && d2 >= r_in2 {
                        let d = &mut self.px[row + xx as usize];
                        *d = if a == 255 { c | 0xFF000000 } else { blend(*d, c, a) };
                    }
                }
            }
        }
    }

    #[inline]
    pub fn ui_draw_caution_lock_overlay(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let s = self.ui_scale();
        if s == 1 {
            self.draw_caution_lock_overlay(x, y, w, h);
            return;
        }
        let px = x * s;
        let py = y * s;
        let pw = w * s;
        let ph = h * s;
        let x0 = px.max(0);
        let y0 = py.max(0);
        let x1 = (px + pw).min(self.w as i32);
        let y1 = (py + ph).min(self.h as i32);
        let stripe_col = pack(210, 150, 20, 72);
        let dark_col = pack(12, 8, 16, 110);
        let step = 8 * s;
        for yy in y0..y1 {
            let row = yy as usize * self.w;
            for xx in x0..x1 {
                let band = ((xx - px + yy - py) / step) & 1;
                let c = if band == 0 { stripe_col } else { dark_col };
                let d = &mut self.px[row + xx as usize];
                *d = blend(*d, c, (c >> 24) & 0xFF);
            }
        }
        let cx = x + w / 2;
        let cy = y + h / 2;
        self.ui_fill_circle(cx, cy, 15, pack(16, 12, 22, 225));
        self.ui_circle_outline(cx, cy, 15, pack(235, 175, 45, 255));
        let metal = pack(220, 225, 235, 255);
        self.ui_fill_rect(cx - 5, cy - 10, 10, 2, metal);
        self.ui_fill_rect(cx - 6, cy - 9, 2, 7, metal);
        self.ui_fill_rect(cx + 4, cy - 9, 2, 7, metal);
        let gold = pack(240, 180, 40, 255);
        let gold_dk = pack(170, 110, 20, 255);
        self.ui_fill_rect(cx - 8, cy - 2, 16, 11, gold);
        self.ui_rect_outline(cx - 8, cy - 2, 16, 11, gold_dk);
        let dark = pack(24, 16, 12, 255);
        self.ui_fill_rect(cx - 1, cy + 1, 2, 2, dark);
        self.ui_fill_rect(cx - 1, cy + 3, 2, 4, dark);
    }

    /// Nearest-neighbour textured quad blit with alpha-test + blend.
    pub fn blit(&mut self, img: &Image, b: &Blit) {
        self.blit_core(img, b, 0);
    }

    /// Shared nearest-neighbour blit. Source columns are looked up once per
    /// blit (not once per pixel) and the per-pixel maths has no division, so
    /// big map chunks stay cheap on phones (64-bit division is a library call
    /// on 32-bit ARM).
    fn blit_core(&mut self, img: &Image, b: &Blit, skin: u8) {
        let scaled;
        let b = if self.k > 1 {
            scaled = self.kb(b);
            &scaled
        } else {
            b
        };
        if b.sw <= 0 || b.sh <= 0 || b.xs == 0.0 || b.ys == 0.0 || img.w == 0 || img.h == 0 {
            return;
        }
        let dw = (b.sw as f32 * b.xs.abs()).round() as i32;
        let dh = (b.sh as f32 * b.ys.abs()).round() as i32;
        if dw <= 0 || dh <= 0 {
            return;
        }
        let dx0 = b.dx.round() as i32;
        let dy0 = b.dy.round() as i32;
        // For mirrored sprites the visual extent grows to the left of dx.
        let (left, right) = (dx0, dx0 + dw);
        let (top, bottom) = (dy0, dy0 + dh);
        let cx0 = left.max(0);
        let cx1 = right.min(self.w as i32);
        let cy0 = top.max(0);
        let cy1 = bottom.min(self.h as i32);
        if cx0 >= cx1 || cy0 >= cy1 {
            return;
        }
        let flip_x = b.xs < 0.0;
        let flip_y = b.ys < 0.0;
        let (tr, tg, tb) = (b.tint & 0xFF, (b.tint >> 8) & 0xFF, (b.tint >> 16) & 0xFF);
        let use_tint = (b.tint & 0x00FFFFFF) != 0x00FFFFFF;
        let galpha = b.alpha.min(255);
        let plain = !use_tint && galpha >= 255 && skin == 0;
        let iw = img.w;
        let img_px = &img.px[..];
        COL_LUT.with(|lut| {
            let mut lut = lut.borrow_mut();
            lut.clear();
            for x in cx0..cx1 {
                let mut u = ((x - left) as i64 * b.sw as i64 / dw as i64) as i32;
                if flip_x {
                    u = b.sw - 1 - u;
                }
                lut.push(((b.sx + u).max(0) as usize).min(iw - 1) as u32);
            }
            let w = self.w;
            // When a sprite is enlarged, the next screen row often reads the same
            // source row; if that row was fully opaque, the result is the same and
            // can be copied instead of drawn again (cheap at a world scale of 2).
            let mut prev: Option<(usize, usize)> = None;
            for y in cy0..cy1 {
                let mut v = ((y - top) as i64 * b.sh as i64 / dh as i64) as i32;
                if flip_y {
                    v = b.sh - 1 - v;
                }
                let srow = ((b.sy + v).max(0) as usize).min(img.h - 1) * iw;
                let drow = y as usize * w + cx0 as usize;
                if plain {
                    if let Some((psrow, pdrow)) = prev {
                        if psrow == srow {
                            self.px.copy_within(pdrow..pdrow + lut.len(), drow);
                            continue;
                        }
                    }
                    let src = &img_px[srow..srow + iw];
                    let dst = &mut self.px[drow..drow + lut.len()];
                    let mut opaque = true;
                    for (d, &u) in dst.iter_mut().zip(lut.iter()) {
                        let s = src[u as usize];
                        let a = s >> 24;
                        if a == 0 {
                            opaque = false;
                            continue;
                        }
                        if a == 255 {
                            *d = s;
                        } else {
                            opaque = false;
                            *d = blend(*d, s, a);
                        }
                    }
                    prev = if opaque { Some((srow, drow)) } else { None };
                    continue;
                }
                let src = &img_px[srow..srow + iw];
                let dst = &mut self.px[drow..drow + lut.len()];
                for (d, &u) in dst.iter_mut().zip(lut.iter()) {
                    let mut s = src[u as usize];
                    let mut a = s >> 24;
                    if a == 0 {
                        continue;
                    }
                    if skin != 0 {
                        s = remap_skin_pixel(s, skin);
                    }
                    if use_tint {
                        let r = div255((s & 0xFF) * tr);
                        let g = div255(((s >> 8) & 0xFF) * tg);
                        let bl = div255(((s >> 16) & 0xFF) * tb);
                        s = r | (g << 8) | (bl << 16) | (a << 24);
                    }
                    if galpha < 255 {
                        a = div255(a * galpha);
                        if a == 0 {
                            continue;
                        }
                    }
                    *d = if a == 255 { s } else { blend(*d, s, a) };
                }
            }
        });
    }

    /// Bilinear textured quad blit for crisp 960x540 HD typography & anti-aliased UI icons.
    pub fn blit_bilinear(&mut self, img: &Image, b: &Blit) {
        let (lw, lh) = (self.lw() as i32, self.lh() as i32);
        self.blit_bilinear_clipped(img, b, (0, 0, lw, lh));
    }

    /// Bilinear textured quad blit constrained to pixel clip rectangle `(x0, y0, x1, y1)`.
    pub fn blit_bilinear_clipped(&mut self, img: &Image, b: &Blit, clip: (i32, i32, i32, i32)) {
        let scaled;
        let (b, clip) = if self.k > 1 {
            let k = self.k;
            scaled = self.kb(b);
            (&scaled, (clip.0 * k, clip.1 * k, clip.2.saturating_mul(k), clip.3.saturating_mul(k)))
        } else {
            (b, clip)
        };
        if b.sw <= 0 || b.sh <= 0 || b.xs == 0.0 || b.ys == 0.0 || img.w == 0 || img.h == 0 {
            return;
        }
        let dw = (b.sw as f32 * b.xs.abs()).max(1.0);
        let dh = (b.sh as f32 * b.ys.abs()).max(1.0);
        let dx0 = b.dx;
        let dy0 = b.dy;
        let left = dx0.floor() as i32;
        let top = dy0.floor() as i32;
        let right = (dx0 + dw).ceil() as i32;
        let bottom = (dy0 + dh).ceil() as i32;
        let cx0 = left.max(clip.0).max(0);
        let cx1 = right.min(clip.2).min(self.w as i32);
        let cy0 = top.max(clip.1).max(0);
        let cy1 = bottom.min(clip.3).min(self.h as i32);
        if cx0 >= cx1 || cy0 >= cy1 {
            return;
        }
        let flip_x = b.xs < 0.0;
        let flip_y = b.ys < 0.0;
        let (tr, tg, tb) = (b.tint & 0xFF, (b.tint >> 8) & 0xFF, (b.tint >> 16) & 0xFF);
        let use_tint = (b.tint & 0x00FFFFFF) != 0x00FFFFFF;
        let sw_max = (b.sw - 1).max(0) as f32;
        let sh_max = (b.sh - 1).max(0) as f32;
        let inv_dw = b.sw as f32 / dw;
        let inv_dh = b.sh as f32 / dh;

        for y in cy0..cy1 {
            let mut vf = ((y as f32 + 0.5 - dy0) * inv_dh) - 0.5;
            if flip_y {
                vf = sw_max * 0.0 + sh_max - vf;
            }
            let vf = vf.clamp(0.0, sh_max);
            let iy0 = vf.floor() as i32;
            let iy1 = (iy0 + 1).min(b.sh - 1);
            let fy = ((vf - iy0 as f32) * 256.0).round() as u32;
            let sy0 = ((b.sy + iy0) as usize).min(img.h - 1) * img.w;
            let sy1 = ((b.sy + iy1) as usize).min(img.h - 1) * img.w;
            let wy0 = 256 - fy;
            let wy1 = fy;
            let drow = y as usize * self.w;

            for x in cx0..cx1 {
                let mut uf = ((x as f32 + 0.5 - dx0) * inv_dw) - 0.5;
                if flip_x {
                    uf = sw_max - uf;
                }
                let uf = uf.clamp(0.0, sw_max);
                let ix0 = uf.floor() as i32;
                let ix1 = (ix0 + 1).min(b.sw - 1);
                let fx = ((uf - ix0 as f32) * 256.0).round() as u32;
                let sx0 = ((b.sx + ix0) as usize).min(img.w - 1);
                let sx1 = ((b.sx + ix1) as usize).min(img.w - 1);
                let wx0 = 256 - fx;
                let wx1 = fx;

                let p00 = img.px[sy0 + sx0];
                let p10 = img.px[sy0 + sx1];
                let p01 = img.px[sy1 + sx0];
                let p11 = img.px[sy1 + sx1];

                let a00 = (p00 >> 24) & 0xFF;
                let a10 = (p10 >> 24) & 0xFF;
                let a01 = (p01 >> 24) & 0xFF;
                let a11 = (p11 >> 24) & 0xFF;
                if (a00 | a10 | a01 | a11) == 0 {
                    continue;
                }

                let w00 = wx0 * wy0;
                let w10 = wx1 * wy0;
                let w01 = wx0 * wy1;
                let w11 = wx1 * wy1;

                let wa00 = a00 * w00;
                let wa10 = a10 * w10;
                let wa01 = a01 * w01;
                let wa11 = a11 * w11;
                let pa = wa00 + wa10 + wa01 + wa11;
                let pma = (pa + 32768) >> 16;
                if pma == 0 {
                    continue;
                }
                let eff_a = if b.alpha < 255 { (pma * b.alpha) / 255 } else { pma };
                if eff_a == 0 {
                    continue;
                }

                let pr = (p00 & 0xFF) * wa00 + (p10 & 0xFF) * wa10 + (p01 & 0xFF) * wa01 + (p11 & 0xFF) * wa11;
                let pg = ((p00 >> 8) & 0xFF) * wa00
                    + ((p10 >> 8) & 0xFF) * wa10
                    + ((p01 >> 8) & 0xFF) * wa01
                    + ((p11 >> 8) & 0xFF) * wa11;
                let pb = ((p00 >> 16) & 0xFF) * wa00
                    + ((p10 >> 16) & 0xFF) * wa10
                    + ((p01 >> 16) & 0xFF) * wa01
                    + ((p11 >> 16) & 0xFF) * wa11;

                let mut sr = (pr / pa).min(255);
                let mut sg = (pg / pa).min(255);
                let mut sb = (pb / pa).min(255);
                if use_tint {
                    sr = (sr * tr) / 255;
                    sg = (sg * tg) / 255;
                    sb = (sb * tb) / 255;
                }
                let src_px = sr | (sg << 8) | (sb << 16) | (eff_a << 24);
                let d = &mut self.px[drow + x as usize];
                *d = if eff_a >= 255 { src_px | 0xFF000000 } else { blend(*d, src_px, eff_a) };
            }
        }
    }

    /// Additive-blended textured quad blit (saturating RGB add scaled by alpha).
    /// Used for luminous animated Particle Auras in the Shop and in-game!
    pub fn blit_additive(&mut self, img: &Image, b: &Blit) {
        let scaled;
        let b = if self.k > 1 {
            scaled = self.kb(b);
            &scaled
        } else {
            b
        };
        if b.sw <= 0 || b.sh <= 0 || b.xs == 0.0 || b.ys == 0.0 {
            return;
        }
        let dw = (b.sw as f32 * b.xs.abs()).round() as i32;
        let dh = (b.sh as f32 * b.ys.abs()).round() as i32;
        if dw <= 0 || dh <= 0 {
            return;
        }
        let dx0 = b.dx.round() as i32;
        let dy0 = b.dy.round() as i32;
        let (left, right) = (dx0, dx0 + dw);
        let (top, bottom) = (dy0, dy0 + dh);
        let cx0 = left.max(0);
        let cx1 = right.min(self.w as i32);
        let cy0 = top.max(0);
        let cy1 = bottom.min(self.h as i32);
        if cx0 >= cx1 || cy0 >= cy1 {
            return;
        }
        let flip_x = b.xs < 0.0;
        let flip_y = b.ys < 0.0;
        let (tr, tg, tb) = (b.tint & 0xFF, (b.tint >> 8) & 0xFF, (b.tint >> 16) & 0xFF);
        let use_tint = (b.tint & 0x00FFFFFF) != 0x00FFFFFF;
        let iw = img.w;
        COL_LUT.with(|lut| {
            let mut lut = lut.borrow_mut();
            lut.clear();
            for x in cx0..cx1 {
                let mut u = ((x - left) as i64 * b.sw as i64 / dw as i64) as i32;
                if flip_x {
                    u = b.sw - 1 - u;
                }
                lut.push(((b.sx + u).max(0) as usize).min(iw - 1) as u32);
            }
            for y in cy0..cy1 {
                let mut v = ((y - top) as i64 * b.sh as i64 / dh as i64) as i32;
                if flip_y {
                    v = b.sh - 1 - v;
                }
                let srow = ((b.sy + v).max(0) as usize).min(img.h - 1) * iw;
                let drow = y as usize * self.w + cx0 as usize;
                for (i, &u) in lut.iter().enumerate() {
                    let s = img.px[srow + u as usize];
                    let mut a = (s >> 24) & 0xFF;
                    if a == 0 {
                        continue;
                    }
                    if b.alpha < 255 {
                        a = div255(a * b.alpha);
                        if a == 0 {
                            continue;
                        }
                    }
                    let mut sr = s & 0xFF;
                    let mut sg = (s >> 8) & 0xFF;
                    let mut sb = (s >> 16) & 0xFF;
                    if use_tint {
                        sr = div255(sr * tr);
                        sg = div255(sg * tg);
                        sb = div255(sb * tb);
                    }
                    let d = &mut self.px[drow + i];
                    let dr = (*d & 0xFF) + div255(sr * a);
                    let dg = ((*d >> 8) & 0xFF) + div255(sg * a);
                    let db = ((*d >> 16) & 0xFF) + div255(sb * a);
                    *d = dr.min(255) | (dg.min(255) << 8) | (db.min(255) << 16) | 0xFF000000;
                }
            }
        });
    }

    /// Invert colours (port of `post_inverse.wgsl`).
    pub fn post_inverse(&mut self) {
        for p in self.px.iter_mut() {
            *p = (*p & 0xFF000000) | (!*p & 0x00FFFFFF);
        }
    }

    pub fn fill_circle(&mut self, cx: i32, cy: i32, r: i32, c: u32) {
        let k = self.k.max(1);
        let (cx, cy, r) = (cx * k, cy * k, r * k);
        let a = (c >> 24) & 0xFF;
        if a == 0 || r <= 0 {
            return;
        }
        let r2 = r * r;
        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(self.h as i32 - 1);
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(self.w as i32 - 1);
        for yy in y0..=y1 {
            let dy = yy - cy;
            let row = yy as usize * self.w;
            for xx in x0..=x1 {
                let dx = xx - cx;
                if dx * dx + dy * dy <= r2 {
                    let d = &mut self.px[row + xx as usize];
                    *d = if a == 255 { c | 0xFF000000 } else { blend(*d, c, a) };
                }
            }
        }
    }

    pub fn circle_outline(&mut self, cx: i32, cy: i32, r: i32, c: u32) {
        let a = (c >> 24) & 0xFF;
        if a == 0 || r <= 1 {
            return;
        }
        let k = self.k.max(1);
        let (cx, cy, r) = (cx * k, cy * k, r * k);
        let r_out2 = r * r;
        let r_in2 = (r - 2 * k).max(0) * (r - 2 * k).max(0);
        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(self.h as i32 - 1);
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(self.w as i32 - 1);
        for yy in y0..=y1 {
            let dy = yy - cy;
            let row = yy as usize * self.w;
            for xx in x0..=x1 {
                let dx = xx - cx;
                let d2 = dx * dx + dy * dy;
                if d2 <= r_out2 && d2 >= r_in2 {
                    let d = &mut self.px[row + xx as usize];
                    *d = if a == 255 { c | 0xFF000000 } else { blend(*d, c, a) };
                }
            }
        }
    }

    /// Draws diagonal caution stripes + centered pixel-art padlock over a locked card.
    pub fn draw_caution_lock_overlay(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let k = self.k.max(1);
        let (lx, ly, lw, lh) = (x, y, w, h);
        let (x, y, w, h) = (x * k, y * k, w * k, h * k);
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w as i32);
        let y1 = (y + h).min(self.h as i32);
        // Diagonal dark-amber/red hazard stripes matching Disaster.xy aesthetic
        let stripe_col = pack(210, 150, 20, 72);
        let dark_col = pack(12, 8, 16, 110);
        for yy in y0..y1 {
            let row = yy as usize * self.w;
            for xx in x0..x1 {
                let band = ((xx - x + yy - y) / (8 * k)) & 1;
                let c = if band == 0 { stripe_col } else { dark_col };
                let d = &mut self.px[row + xx as usize];
                *d = blend(*d, c, (c >> 24) & 0xFF);
            }
        }
        // Centered padlock badge
        let cx = lx + lw / 2;
        let cy = ly + lh / 2;
        self.fill_circle(cx, cy, 15, pack(16, 12, 22, 225));
        self.circle_outline(cx, cy, 15, pack(235, 175, 45, 255));
        // Shackle (arch)
        let metal = pack(220, 225, 235, 255);
        self.fill_rect(cx - 5, cy - 10, 10, 2, metal);
        self.fill_rect(cx - 6, cy - 9, 2, 7, metal);
        self.fill_rect(cx + 4, cy - 9, 2, 7, metal);
        // Lock body
        let gold = pack(240, 180, 40, 255);
        let gold_dk = pack(170, 110, 20, 255);
        self.fill_rect(cx - 8, cy - 2, 16, 11, gold);
        self.rect_outline(cx - 8, cy - 2, 16, 11, gold_dk);
        // Keyhole
        let dark = pack(24, 16, 12, 255);
        self.fill_rect(cx - 1, cy + 1, 2, 2, dark);
        self.fill_rect(cx - 1, cy + 3, 2, 4, dark);
    }

    /// Custom modern Offline Gamepad icon (drawn cleanly on Offline mode card).
    pub fn draw_offline_gamepad_icon(&mut self, cx: i32, cy: i32) {
        self.fill_circle(cx, cy, 26, pack(16, 40, 30, 220));
        self.circle_outline(cx, cy, 26, pack(95, 240, 145, 255));
        let body = pack(220, 240, 232, 255);
        let dark = pack(24, 34, 32, 255);
        // Gamepad handles & center body
        self.fill_circle(cx - 12, cy + 3, 9, body);
        self.fill_circle(cx + 12, cy + 3, 9, body);
        self.fill_rect(cx - 12, cy - 6, 24, 14, body);
        // Left D-Pad on controller
        self.fill_rect(cx - 14, cy - 2, 8, 2, dark);
        self.fill_rect(cx - 11, cy - 5, 2, 8, dark);
        // Right action buttons
        self.fill_circle(cx + 12, cy - 3, 2, pack(50, 210, 110, 255));
        self.fill_circle(cx + 16, cy + 1, 2, pack(235, 80, 90, 255));
        self.fill_circle(cx + 8, cy + 1, 2, pack(80, 165, 255, 255));
        self.fill_circle(cx + 12, cy + 5, 2, pack(245, 200, 60, 255));
    }

    /// Crisp visual D-Pad preview icon for Options control selector.
    pub fn draw_dpad_preview(&mut self, cx: i32, cy: i32, active: bool) {
        let c = if active { pack(120, 235, 165, 255) } else { pack(160, 170, 195, 220) };
        self.fill_rect(cx - 12, cy - 4, 24, 8, c);
        self.fill_rect(cx - 4, cy - 12, 8, 24, c);
        self.fill_rect(cx - 2, cy - 2, 4, 4, pack(22, 24, 38, 255));
    }

    /// Crisp visual Analog Joystick preview icon for Options control selector.
    pub fn draw_joystick_preview(&mut self, cx: i32, cy: i32, active: bool) {
        let ring = if active { pack(120, 235, 165, 255) } else { pack(150, 165, 195, 220) };
        let knob = if active { pack(95, 195, 255, 255) } else { pack(120, 130, 160, 220) };
        self.circle_outline(cx, cy, 13, ring);
        self.fill_circle(cx + 3, cy - 2, 6, knob);
    }

    /// High-contrast top-left in-game Menu/Pause button.
    pub fn draw_ingame_menu_btn(&mut self, x: i32, y: i32, pressed: bool) {
        let bg = if pressed { pack(70, 95, 165, 235) } else { pack(18, 20, 34, 215) };
        let bd = if pressed { pack(255, 255, 255, 255) } else { pack(185, 205, 255, 240) };
        self.fill_rect(x, y, 26, 22, bg);
        self.rect_outline(x, y, 26, 22, bd);
        // Crisp 3-bar hamburger / menu icon
        let bar = pack(245, 248, 255, 255);
        self.fill_rect(x + 6, y + 5, 14, 2, bar);
        self.fill_rect(x + 6, y + 10, 14, 2, bar);
        self.fill_rect(x + 6, y + 15, 14, 2, bar);
    }

    /// Nearest-neighbour textured quad blit with optional real-time character skin palette remap.
    pub fn blit_skinned(&mut self, img: &Image, b: &Blit, skin: u8) {
        self.blit_core(img, b, skin);
    }

    /// Clean danger/hit edge overlay WITHOUT permanent dark vignette that dulls normal colors.
    pub fn post_modern_fx(&mut self, danger: f32, hit_flash: f32) {
        let danger_boost = (danger.clamp(0.0, 1.0) * 44.0) as i32;
        let flash = (hit_flash.clamp(0.0, 1.0) * 58.0) as i32;
        if danger_boost <= 0 && flash <= 0 {
            return;
        }
        let w = self.w;
        let h = self.h;
        // Distances in logical pixels so the edge glow is the same at any world scale.
        let k = self.k.max(1);
        let hw = (w as i32 / k) / 2;
        let hh = (h as i32 / k) / 2;
        let inv_hh2 = (256 << 8) / (hh * hh).max(1);
        let inv_hw2 = (256 << 8) / (hw * hw).max(1);
        for y in 0..h {
            let dy = y as i32 / k - hh;
            let dy_n = (dy * dy * inv_hh2) >> 8;
            let row = y * w;
            for x in 0..w {
                let dx = x as i32 / k - hw;
                let dx_n = (dx * dx * inv_hw2) >> 8;
                let dist = (dx_n + dy_n).min(512);
                let p = self.px[row + x];
                let edge_red = (dist * danger_boost) >> 9;
                let r = ((p & 0xFF) as i32 + edge_red + flash).min(255) as u32;
                let g = (((p >> 8) & 0xFF) as i32 + (flash >> 2)).min(255) as u32;
                let b = (((p >> 16) & 0xFF) as i32 + (flash >> 2)).min(255) as u32;
                self.px[row + x] = r | (g << 8) | (b << 16) | 0xFF000000;
            }
        }
    }

    /// Crisp color vibrance boost for High/Ultra quality (preserves pure blacks & whites).
    pub fn post_vibrance(&mut self, boost_fp: i32) {
        // boost_fp: 256 = 1.0x (identity), 282 = +10% (High), 298 = +16% (Ultra)
        if boost_fp <= 256 {
            return;
        }
        for p in self.px.iter_mut() {
            let r = (*p & 0xFF) as i32;
            let g = ((*p >> 8) & 0xFF) as i32;
            let b = ((*p >> 16) & 0xFF) as i32;
            let mx = r.max(g).max(b);
            let mn = r.min(g).min(b);
            if mx - mn < 12 {
                continue;
            }
            let luma = (r * 77 + g * 150 + b * 29) >> 8;
            let nr = (luma + (((r - luma) * boost_fp) >> 8)).clamp(0, 255) as u32;
            let ng = (luma + (((g - luma) * boost_fp) >> 8)).clamp(0, 255) as u32;
            let nb = (luma + (((b - luma) * boost_fp) >> 8)).clamp(0, 255) as u32;
            *p = nr | (ng << 8) | (nb << 16) | 0xFF000000;
        }
    }

    /// Subtle Volcano Valley atmospheric heat-haze horizontal wave (mirrors `_filter_heathaze_shader`).
    pub fn post_heat_haze(&mut self, tick: u32) {
        let w = self.w;
        let h = self.h;
        let mut row_tmp = vec![0u32; w];
        let phase = tick as f32 * 0.14;
        for y in (h / 3)..h {
            let amp = if y > (h * 2) / 3 { 1.35 } else { 0.75 };
            let k = self.k.max(1) as f32;
            let shift = (((y as f32 / k) * 0.22 + phase).sin() * amp * k).round() as i32;
            if shift == 0 {
                continue;
            }
            let row = y * w;
            row_tmp.copy_from_slice(&self.px[row..row + w]);
            for x in 0..w {
                let sx = (x as i32 + shift).clamp(0, w as i32 - 1) as usize;
                self.px[row + x] = row_tmp[sx];
            }
        }
    }

    /// Subtle Green Hill underwater refraction shimmer below `water_screen_y` (`_filter_underwater_shader`).
    pub fn post_underwater(&mut self, water_screen_y: i32, tick: u32) {
        let kk = self.k.max(1);
        let y0 = (water_screen_y * kk).clamp(0, self.h as i32) as usize;
        if y0 >= self.h {
            return;
        }
        let w = self.w;
        let mut row_tmp = vec![0u32; w];
        let phase = tick as f32 * 0.12;
        for y in y0..self.h {
            let shift = (((y as f32 / kk as f32) * 0.25 + phase).sin() * 1.4 * kk as f32).round() as i32;
            let row = y * w;
            row_tmp.copy_from_slice(&self.px[row..row + w]);
            for x in 0..w {
                let sx = (x as i32 + shift).clamp(0, w as i32 - 1) as usize;
                let p = row_tmp[sx];
                // Subtle cool cyan-blue underwater caustics tint without muddying colors
                let r = (((p & 0xFF) * 232) >> 8).min(255);
                let g = ((((p >> 8) & 0xFF) * 246) >> 8).min(255);
                let b = ((((p >> 16) & 0xFF) + 14).min(255)) as u32;
                self.px[row + x] = r | (g << 8) | (b << 16) | 0xFF000000;
            }
        }
    }

    /// Applies user Display Brightness setting (50..=150%; 100 = identity no-op).
    pub fn apply_brightness(&mut self, pct: u8) {
        let p = pct.clamp(50, 150) as u32;
        if p == 100 {
            return;
        }
        let mul = (p * 256) / 100;
        for px in self.px.iter_mut() {
            let r = (((*px & 0xFF) * mul) >> 8).min(255);
            let g = ((((*px >> 8) & 0xFF) * mul) >> 8).min(255);
            let b = ((((*px >> 16) & 0xFF) * mul) >> 8).min(255);
            *px = r | (g << 8) | (b << 16) | 0xFF000000;
        }
    }

    pub fn to_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, self.w as u32, self.h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let mut bytes = Vec::with_capacity(self.px.len() * 4);
            for p in &self.px {
                bytes.extend_from_slice(&p.to_le_bytes());
            }
            w.write_image_data(&bytes).unwrap();
        }
        out
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn blend(d: u32, s: u32, a: u32) -> u32 {
    let ia = 255 - a;
    let r = div255((s & 0xFF) * a + (d & 0xFF) * ia);
    let g = div255(((s >> 8) & 0xFF) * a + ((d >> 8) & 0xFF) * ia);
    let b = div255(((s >> 16) & 0xFF) * a + ((d >> 16) & 0xFF) * ia);
    r | (g << 8) | (b << 16) | 0xFF000000
}

/// Exact `v / 255` for `v <= 255 * 255` without a hardware divide.
#[inline(always)]
pub fn div255(v: u32) -> u32 {
    (v + 1 + (v >> 8)) >> 8
}

thread_local! {
    static COL_LUT: std::cell::RefCell<Vec<u32>> = std::cell::RefCell::new(Vec::with_capacity(1024));
}

/// Real-time 9-palette character skin remapper (equivalent to v1.1.0 `shd_colour`).
/// Preserves pure black outlines, pure white gloves/eyes, and soft neutral greys while
/// shifting chromatic body/fur/quill colors cleanly for every Survivor & EXE.
#[inline]
pub fn remap_skin_pixel(px: u32, skin: u8) -> u32 {
    if skin == 0 {
        return px;
    }
    let r = (px & 0xFF) as i32;
    let g = ((px >> 8) & 0xFF) as i32;
    let b = ((px >> 16) & 0xFF) as i32;
    let a = px & 0xFF000000;
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let chroma = mx - mn;
    // Keep pure black outlines, white gloves/eyes, and near-grey highlights crisp
    if chroma < 24 || mx < 28 {
        return px;
    }
    // Preserve warm peach/tan skin tones (high R, medium-high G, moderate B) on most skins
    let is_peach = r > 175 && g > 115 && b > 65 && (r - b) < 125 && r > g && g > b;
    let (nr, ng, nb) = match skin {
        1 => {
            // Classic (16-bit Genesis high-contrast vivid shift)
            let l = (r * 77 + g * 150 + b * 29) >> 8;
            (
                (l + (((r - l) * 315) >> 8)).clamp(0, 255),
                (l + (((g - l) * 315) >> 8) + 8).clamp(0, 255),
                (l + (((b - l) * 330) >> 8) + 18).clamp(0, 255),
            )
        }
        2 => {
            // Eccentric (Neon violet / cyber-magenta channel rotation)
            if is_peach {
                (r, g, b)
            } else {
                ((b * 235 / 255 + r / 4).min(255), (r * 135 / 255 + g / 3).min(255), (g * 225 / 255 + b / 3).min(255))
            }
        }
        3 => {
            // Coldblood (Glacial ice-cyan & frost navy)
            if is_peach {
                ((r * 220 / 255), (g * 235 / 255), (b + 28).min(255))
            } else {
                let lum = (r * 65 + g * 140 + b * 110) >> 8;
                ((lum * 95 / 255).clamp(12, 185), (lum * 225 / 255 + 22).min(255), (lum + 55).min(255))
            }
        }
        4 => {
            // Prismarine (Radiant emerald-teal & sea turquoise)
            if is_peach {
                (r, g, b)
            } else {
                let lum = (r * 90 + g * 120 + b * 115) >> 8;
                ((lum * 75 / 255).clamp(10, 140), (lum + 45).min(255), (lum * 215 / 255 + 28).min(255))
            }
        }
        5 => {
            // Vermillion (Blazing crimson-scarlet & molten amber)
            if is_peach {
                (r, g, b)
            } else {
                let lum = (r * 90 + g * 110 + b * 130) >> 8;
                ((lum + 72).min(255), (lum * 105 / 255).clamp(8, 170), (lum * 70 / 255).clamp(8, 125))
            }
        }
        6 => {
            // Menace (Shadow void-purple & blood-crimson highlights)
            if is_peach {
                ((r * 215 / 255), (g * 190 / 255), (b * 210 / 255))
            } else {
                let lum = (r * 95 + g * 85 + b * 105) >> 8;
                let is_red = r > g + 45 && r > b + 45;
                if is_red {
                    ((r + 25).min(255), (g * 70 / 255), (b * 90 / 255))
                } else {
                    ((lum * 145 / 255 + 14).min(210), (lum * 68 / 255).min(120), (lum * 195 / 255 + 24).min(235))
                }
            }
        }
        7 => {
            // Oldschool (Retro 90s CRT warm sepia-gold & indigo)
            let lum = (r * 85 + g * 140 + b * 35) >> 8;
            ((lum + 34).min(255), (lum + 14).min(245), (lum * 175 / 255).clamp(12, 210))
        }
        8 => {
            // Super Gold (Radiant Super Sonic metallic gold)
            if is_peach {
                (r, g, b)
            } else {
                let lum = (r * 85 + g * 120 + b * 125) >> 8;
                ((lum + 80).min(255), (lum + 56).min(248), (lum * 82 / 255).clamp(16, 155))
            }
        }
        _ => (r, g, b),
    };
    (nr as u32) | ((ng as u32) << 8) | ((nb as u32) << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: usize, h: usize, c: u32) -> Image {
        Image { w, h, px: vec![c; w * h] }
    }

    fn b(sw: i32, sh: i32, dx: f32, dy: f32, xs: f32, ys: f32) -> Blit {
        Blit { sx: 0, sy: 0, sw, sh, dx, dy, xs, ys, alpha: 255, tint: 0xFFFFFFFF }
    }

    #[test]
    fn blit_opaque_and_clip() {
        let mut f = Frame::new();
        let img = solid(4, 4, pack(255, 0, 0, 255));
        f.blit(&img, &b(4, 4, 2.0, 3.0, 1.0, 1.0));
        assert_eq!(f.px[3 * SCREEN_W + 2], pack(255, 0, 0, 255));
        assert_eq!(f.px[6 * SCREEN_W + 5], pack(255, 0, 0, 255));
        assert_eq!(f.px[7 * SCREEN_W + 5], 0xFF000000);
        // fully off-screen must not panic
        f.blit(&img, &b(4, 4, -100.0, -100.0, 1.0, 1.0));
        f.blit(&img, &b(4, 4, 10_000.0, 10_000.0, 1.0, 1.0));
        // partially clipped
        f.blit(&img, &b(4, 4, -2.0, -2.0, 1.0, 1.0));
        assert_eq!(f.px[0], pack(255, 0, 0, 255));
    }

    #[test]
    fn blit_mirror_swaps_columns() {
        let mut f = Frame::new();
        let mut img = solid(2, 1, 0);
        img.px[0] = pack(255, 0, 0, 255);
        img.px[1] = pack(0, 255, 0, 255);
        f.blit(&img, &b(2, 1, 0.0, 0.0, -1.0, 1.0));
        assert_eq!(f.px[0], pack(0, 255, 0, 255));
        assert_eq!(f.px[1], pack(255, 0, 0, 255));
    }

    #[test]
    fn blit_alpha_blend_and_transparent() {
        let mut f = Frame::new();
        f.clear(pack(0, 0, 0, 255));
        let img = solid(1, 1, pack(200, 200, 200, 128));
        f.blit(&img, &b(1, 1, 0.0, 0.0, 1.0, 1.0));
        let p = f.px[0] & 0xFF;
        assert!((95..=105).contains(&p), "blend {}", p);
        let clear = solid(1, 1, 0);
        f.blit(&clear, &b(1, 1, 1.0, 0.0, 1.0, 1.0));
        assert_eq!(f.px[1], 0xFF000000);
    }

    #[test]
    fn scale_doubles_size() {
        let mut f = Frame::new();
        let img = solid(2, 2, pack(1, 2, 3, 255));
        f.blit(&img, &b(2, 2, 0.0, 0.0, 2.0, 2.0));
        assert_eq!(f.px[3 * SCREEN_W + 3], pack(1, 2, 3, 255));
        assert_eq!(f.px[4 * SCREEN_W + 4], 0xFF000000);
    }

    #[test]
    fn inverse_and_png_roundtrip() {
        let mut f = Frame::new();
        f.clear(pack(10, 20, 30, 255));
        f.post_inverse();
        assert_eq!(f.px[0], pack(245, 235, 225, 255));
        let png = f.to_png();
        let img = Image::decode_png(&png).unwrap();
        assert_eq!((img.w, img.h), (SCREEN_W, SCREEN_H));
        assert_eq!(img.px[0], pack(245, 235, 225, 255));
    }
}
