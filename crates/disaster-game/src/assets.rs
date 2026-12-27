//! Asset IO abstraction (filesystem on desktop, APK AssetManager on Android),
//! sprite bank and bitmap font.

use crate::gfx::{Blit, Frame, Image};
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::rc::Rc;

pub trait AssetIo {
    fn read(&self, path: &str) -> Result<Vec<u8>, String>;
}

pub struct FsIo(pub PathBuf);

impl AssetIo for FsIo {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let p = self.0.join(path);
        std::fs::read(&p).map_err(|e| format!("{}: {}", p.display(), e))
    }
}

// ---------------------------------------------------------------- sprites

#[derive(Deserialize, Clone, Debug)]
pub struct Piece {
    /// The sprite's atlas image.
    pub file: usize,
    /// Where this piece sits inside the atlas.
    #[serde(default)]
    pub sx: i32,
    #[serde(default)]
    pub sy: i32,
    pub w: i32,
    pub h: i32,
    pub dx: i32,
    pub dy: i32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct SpriteDef {
    pub module: String,
    pub width: i32,
    pub height: i32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub fps: f32,
    pub bbox: [i32; 4],
    pub frames: Vec<Vec<Piece>>,
    /// Map tile layers stored at a lower resolution are drawn this many times larger.
    #[serde(default = "unit_scale")]
    pub scale: f32,
    /// New high-resolution map art (from tools/maps/import_map_art.py).
    #[serde(default)]
    pub hires: bool,
}

fn unit_scale() -> f32 {
    1.0
}

#[derive(Deserialize)]
struct Manifest {
    files: Vec<String>,
    file_modules: Vec<String>,
    sprites: BTreeMap<String, SpriteDef>,
}

pub struct SpriteBank {
    io: Rc<dyn AssetIo>,
    files: Vec<String>,
    file_modules: Vec<String>,
    pub sprites: BTreeMap<String, SpriteDef>,
    cache: RefCell<HashMap<usize, Rc<Image>>>,
}

impl SpriteBank {
    pub fn load(io: Rc<dyn AssetIo>) -> Result<SpriteBank, String> {
        let bytes = io.read("sprites/sprite_manifest.json")?;
        let m: Manifest = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        Ok(SpriteBank {
            io,
            files: m.files,
            file_modules: m.file_modules,
            sprites: m.sprites,
            cache: RefCell::new(HashMap::new()),
        })
    }

    pub fn has(&self, name: &str) -> bool {
        self.sprites.contains_key(name)
    }

    pub fn get(&self, name: &str) -> Option<&SpriteDef> {
        self.sprites.get(name)
    }

    pub fn frame_count(&self, name: &str) -> usize {
        self.sprites.get(name).map(|s| s.frames.len()).unwrap_or(0)
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn texture(&self, file_idx: usize) -> Option<Rc<Image>> {
        if let Some(i) = self.cache.borrow().get(&file_idx) {
            return Some(i.clone());
        }
        let path = self.files.get(file_idx)?;
        let bytes = self.io.read(&format!("sprites/{}", path)).ok()?;
        let img = Rc::new(Image::decode_png(&bytes).ok()?);
        self.cache.borrow_mut().insert(file_idx, img.clone());
        Some(img)
    }

    /// Decode every texture `name` uses now, so the first time it is drawn
    /// in a match does not stall a frame.
    pub fn prewarm(&self, name: &str) {
        let Some(s) = self.sprites.get(name) else { return };
        let mut seen: Vec<usize> = Vec::new();
        for fr in &s.frames {
            for p in fr {
                if !seen.contains(&p.file) {
                    seen.push(p.file);
                    let _ = self.texture(p.file);
                }
            }
        }
    }

    /// Drop textures of non-core modules (called on room change / LowMemory to bound RAM).
    pub fn evict_except(&self, keep: &[&str]) {
        self.cache.borrow_mut().retain(|&idx, _| {
            let m = self.file_modules.get(idx).map(|s| s.as_str()).unwrap_or("");
            m == "core" || keep.contains(&m)
        });
    }

    /// Original sprite playback speed in FPS (from GameMaker `.yy`).
    pub fn sprite_fps(&self, name: &str) -> f32 {
        self.sprites.get(name).map(|s| s.fps).unwrap_or(10.0)
    }

    /// Animation frame for a given tick counter (GameMaker image_speed semantic at 60 Hz room speed).
    pub fn anim_frame(&self, name: &str, tick: f32, speed: f32) -> usize {
        let Some(s) = self.sprites.get(name) else { return 0 };
        let n = s.frames.len().max(1);
        let f = (tick * speed * s.fps / 60.0) as usize;
        f % n
    }

    /// Draw `frame` of sprite `name` with its origin at (x, y).
    pub fn draw(&self, out: &mut Frame, name: &str, frame: usize, x: f32, y: f32, xs: f32, ys: f32, alpha: u32, tint: u32) -> bool {
        let Some(s) = self.sprites.get(name) else { return false };
        if s.frames.is_empty() {
            return false;
        }
        let fr = &s.frames[frame % s.frames.len()];
        for p in fr {
            let Some(img) = self.texture(p.file) else { continue };
            // Piece offset inside the sprite, relative to origin, scaled.
            let ox = (p.dx - s.origin_x) as f32 * xs;
            let oy = (p.dy - s.origin_y) as f32 * ys;
            let pw = p.w as f32 * xs;
            let ph = p.h as f32 * ys;
            // For negative scale the piece's left edge is dx+pw (pw negative).
            let dx = if xs < 0.0 { x + ox + pw } else { x + ox };
            let dy = if ys < 0.0 { y + oy + ph } else { y + oy };
            // Quick reject.
            if dx > out.lw() as f32 || dy > out.lh() as f32 || dx + pw.abs() < 0.0 || dy + ph.abs() < 0.0 {
                continue;
            }
            out.blit(&img, &Blit { sx: p.sx, sy: p.sy, sw: p.w, sh: p.h, dx, dy, xs, ys, alpha, tint });
        }
        true
    }

    /// Draw `frame` of sprite `name` with optional character palette skin (`0 = default`, `1..=8 = skin`).
    pub fn draw_skinned(
        &self,
        out: &mut Frame,
        name: &str,
        frame: usize,
        x: f32,
        y: f32,
        xs: f32,
        ys: f32,
        alpha: u32,
        tint: u32,
        skin: u8,
    ) -> bool {
        if skin == 0 {
            return self.draw(out, name, frame, x, y, xs, ys, alpha, tint);
        }
        let Some(s) = self.sprites.get(name) else { return false };
        if s.frames.is_empty() {
            return false;
        }
        let fr = &s.frames[frame % s.frames.len()];
        for p in fr {
            let Some(img) = self.texture(p.file) else { continue };
            let pw = p.w as f32 * xs;
            let ph = p.h as f32 * ys;
            let dx = if xs >= 0.0 {
                x + (p.dx - s.origin_x) as f32 * xs
            } else {
                x + (p.dx - s.origin_x) as f32 * xs + pw
            };
            let dy = if ys >= 0.0 {
                y + (p.dy - s.origin_y) as f32 * ys
            } else {
                y + (p.dy - s.origin_y) as f32 * ys + ph
            };
            if dx > out.lw() as f32 || dy > out.lh() as f32 || dx + pw.abs() < 0.0 || dy + ph.abs() < 0.0 {
                continue;
            }
            out.blit_skinned(&img, &Blit { sx: p.sx, sy: p.sy, sw: p.w, sh: p.h, dx, dy, xs, ys, alpha, tint }, skin);
        }
        true
    }

    /// Draw `frame` of sprite `name` clipped strictly to screen rectangle `[cx0..cx1, cy0..cy1]`.
    pub fn draw_clipped(
        &self,
        out: &mut Frame,
        name: &str,
        frame: usize,
        x: f32,
        y: f32,
        xs: f32,
        ys: f32,
        alpha: u32,
        tint: u32,
        clip: (i32, i32, i32, i32),
    ) -> bool {
        let Some(s) = self.sprites.get(name) else { return false };
        if s.frames.is_empty() || xs <= 0.0 || ys <= 0.0 {
            return false;
        }
        let (cx0, cy0, cx1, cy1) = (clip.0 as f32, clip.1 as f32, clip.2 as f32, clip.3 as f32);
        let fr = &s.frames[frame % s.frames.len()];
        for p in fr {
            let Some(img) = self.texture(p.file) else { continue };
            let dx = x + (p.dx - s.origin_x) as f32 * xs;
            let dy = y + (p.dy - s.origin_y) as f32 * ys;
            let pw = p.w as f32 * xs;
            let ph = p.h as f32 * ys;
            let nx0 = dx.max(cx0);
            let ny0 = dy.max(cy0);
            let nx1 = (dx + pw).min(cx1);
            let ny1 = (dy + ph).min(cy1);
            if nx1 <= nx0 || ny1 <= ny0 {
                continue;
            }
            let src_x = ((nx0 - dx) / xs).floor() as i32;
            let src_y = ((ny0 - dy) / ys).floor() as i32;
            let src_w = (((nx1 - nx0) / xs).ceil() as i32).min(p.w - src_x).max(0);
            let src_h = (((ny1 - ny0) / ys).ceil() as i32).min(p.h - src_y).max(0);
            if src_w > 0 && src_h > 0 {
                out.blit(&img, &Blit { sx: p.sx + src_x, sy: p.sy + src_y, sw: src_w, sh: src_h, dx: nx0, dy: ny0, xs, ys, alpha, tint });
            }
        }
        true
    }

    /// Sprite world-space bounding box for an instance with origin at (x, y).
    pub fn bbox(&self, name: &str, x: f32, y: f32, xs: f32, ys: f32) -> Option<(f32, f32, f32, f32)> {
        let s = self.sprites.get(name)?;
        let x1 = x + (s.bbox[0] - s.origin_x) as f32 * xs;
        let x2 = x + (s.bbox[2] + 1 - s.origin_x) as f32 * xs;
        let y1 = y + (s.bbox[1] - s.origin_y) as f32 * ys;
        let y2 = y + (s.bbox[3] + 1 - s.origin_y) as f32 * ys;
        Some((x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2)))
    }

    /// Auto-scales and centers any sprite (accounting for its real origin & frame size)
    /// strictly inside `(bx, by, bw, bh)` with pixel-exact clipping — zero overflow guaranteed!
    pub fn draw_fit_box(
        &self,
        out: &mut Frame,
        name: &str,
        frame: usize,
        bx: i32,
        by: i32,
        bw: i32,
        bh: i32,
        max_scale: f32,
        tint: u32,
    ) -> bool {
        let Some(s) = self.sprites.get(name) else { return false };
        if s.frames.is_empty() || bw <= 0 || bh <= 0 {
            return false;
        }
        let us = out.ui_scale().max(1);
        let pbx = bx * us;
        let pby = by * us;
        let pbw = bw * us;
        let pbh = bh * us;
        let sw = s.width.max(1) as f32;
        let sh = s.height.max(1) as f32;
        let pad_w = (pbw - 4 * us).max(4) as f32;
        let pad_h = (pbh - 4 * us).max(4) as f32;
        let sc = (pad_w / sw).min(pad_h / sh).min(max_scale * us as f32).max(0.15);
        let draw_w = sw * sc;
        let draw_h = sh * sc;
        let left = pbx as f32 + (pbw as f32 - draw_w) * 0.5;
        let top = pby as f32 + (pbh as f32 - draw_h) * 0.5;
        let ox = left + s.origin_x as f32 * sc;
        let oy = top + s.origin_y as f32 * sc;
        self.draw_clipped(out, name, frame, ox, oy, sc, sc, 255, tint, (pbx, pby, pbx + pbw, pby + pbh))
    }
}

// ------------------------------------------------------------------- font

#[derive(Deserialize, Clone, Copy)]
struct Glyph {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    shift: i32,
    offset: i32,
    #[serde(skip)]
    min_y: i32,
    #[serde(skip)]
    max_y: i32,
}

#[derive(Deserialize)]
struct FontFile {
    texture: String,
    glyphs: BTreeMap<String, Glyph>,
}

pub struct Font {
    img: Image,
    glyphs: HashMap<u32, Glyph>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Accent {
    None,
    DotAbove,    // İ, ż
    DotlessI,    // ı (crop dot off i)
    Umlaut,      // ü, Ü, ö, Ö, ä, Ä, ë, ï, ÿ
    Cedilla,     // ç, Ç, ş, Ş, ș, ț
    Breve,       // ğ, Ğ, ă, Ă
    Acute,       // á, é, í, ó, ú, ý, ć, ń, ś, ź
    Grave,       // à, è, ì, ò, ù
    Circumflex,  // â, ê, î, ô, û
    Tilde,       // ñ, ã, õ
    Caron,       // č, š, ž, ř, ě, ď, ť, ň
    Ring,        // å, ů
    Stroke,      // ł, đ, ø
}

fn decompose_unicode(c: char) -> (char, Accent) {
    match c {
        'İ' => ('I', Accent::DotAbove),
        'ı' => ('i', Accent::DotlessI),
        'ğ' => ('g', Accent::Breve),
        'Ğ' => ('G', Accent::Breve),
        'ă' => ('a', Accent::Breve),
        'Ă' => ('A', Accent::Breve),
        'ş' | 'ș' => ('s', Accent::Cedilla),
        'Ş' | 'Ș' => ('S', Accent::Cedilla),
        'ç' => ('c', Accent::Cedilla),
        'Ç' => ('C', Accent::Cedilla),
        'ț' | 'ţ' => ('t', Accent::Cedilla),
        'Ț' | 'Ţ' => ('T', Accent::Cedilla),
        'ü' => ('u', Accent::Umlaut),
        'Ü' => ('U', Accent::Umlaut),
        'ö' | 'ő' => ('o', Accent::Umlaut),
        'Ö' | 'Ő' => ('O', Accent::Umlaut),
        'ä' => ('a', Accent::Umlaut),
        'Ä' => ('A', Accent::Umlaut),
        'ë' => ('e', Accent::Umlaut),
        'Ë' => ('E', Accent::Umlaut),
        'ï' => ('i', Accent::Umlaut),
        'Ï' => ('I', Accent::Umlaut),
        'ÿ' => ('y', Accent::Umlaut),
        'ű' => ('u', Accent::Umlaut),
        'Ű' => ('U', Accent::Umlaut),
        'á' => ('a', Accent::Acute),
        'Á' => ('A', Accent::Acute),
        'é' => ('e', Accent::Acute),
        'É' => ('E', Accent::Acute),
        'í' => ('i', Accent::Acute),
        'Í' => ('I', Accent::Acute),
        'ó' => ('o', Accent::Acute),
        'Ó' => ('O', Accent::Acute),
        'ú' => ('u', Accent::Acute),
        'Ú' => ('U', Accent::Acute),
        'ý' => ('y', Accent::Acute),
        'Ý' => ('Y', Accent::Acute),
        'ć' => ('c', Accent::Acute),
        'Ć' => ('C', Accent::Acute),
        'ń' => ('n', Accent::Acute),
        'Ń' => ('N', Accent::Acute),
        'ś' => ('s', Accent::Acute),
        'Ś' => ('S', Accent::Acute),
        'ź' => ('z', Accent::Acute),
        'Ź' => ('Z', Accent::Acute),
        'ż' => ('z', Accent::DotAbove),
        'Ż' => ('Z', Accent::DotAbove),
        'à' => ('a', Accent::Grave),
        'À' => ('A', Accent::Grave),
        'è' => ('e', Accent::Grave),
        'È' => ('E', Accent::Grave),
        'ì' => ('i', Accent::Grave),
        'Ì' => ('I', Accent::Grave),
        'ò' => ('o', Accent::Grave),
        'Ò' => ('O', Accent::Grave),
        'ù' => ('u', Accent::Grave),
        'Ù' => ('U', Accent::Grave),
        'â' => ('a', Accent::Circumflex),
        'Â' => ('A', Accent::Circumflex),
        'ê' => ('e', Accent::Circumflex),
        'Ê' => ('E', Accent::Circumflex),
        'î' => ('i', Accent::Circumflex),
        'Î' => ('I', Accent::Circumflex),
        'ô' => ('o', Accent::Circumflex),
        'Ô' => ('O', Accent::Circumflex),
        'û' => ('u', Accent::Circumflex),
        'Û' => ('U', Accent::Circumflex),
        'ñ' => ('n', Accent::Tilde),
        'Ñ' => ('N', Accent::Tilde),
        'ã' => ('a', Accent::Tilde),
        'Ã' => ('A', Accent::Tilde),
        'õ' => ('o', Accent::Tilde),
        'Õ' => ('O', Accent::Tilde),
        'č' => ('c', Accent::Caron),
        'Č' => ('C', Accent::Caron),
        'š' => ('s', Accent::Caron),
        'Š' => ('S', Accent::Caron),
        'ž' => ('z', Accent::Caron),
        'Ž' => ('Z', Accent::Caron),
        'ř' => ('r', Accent::Caron),
        'Ř' => ('R', Accent::Caron),
        'ě' => ('e', Accent::Caron),
        'Ě' => ('E', Accent::Caron),
        'å' => ('a', Accent::Ring),
        'Å' => ('A', Accent::Ring),
        'ů' => ('u', Accent::Ring),
        'Ů' => ('U', Accent::Ring),
        'ł' => ('l', Accent::Stroke),
        'Ł' => ('L', Accent::Stroke),
        'đ' => ('d', Accent::Stroke),
        'Đ' => ('D', Accent::Stroke),
        'ø' => ('o', Accent::Stroke),
        'Ø' => ('O', Accent::Stroke),
        'æ' => ('a', Accent::None),
        'Æ' => ('A', Accent::None),
        'ß' => ('B', Accent::None),
        'ə' => ('e', Accent::None),
        'Ə' => ('E', Accent::None),
        'ą' => ('a', Accent::Cedilla),
        'ę' => ('e', Accent::Cedilla),
        'į' => ('i', Accent::Cedilla),
        'ų' => ('u', Accent::Cedilla),
        'ā' => ('a', Accent::Tilde),
        'ē' => ('e', Accent::Tilde),
        'ī' => ('i', Accent::Tilde),
        'ū' => ('u', Accent::Tilde),
        'ķ' => ('k', Accent::Cedilla),
        'ļ' => ('l', Accent::Cedilla),
        'ņ' => ('n', Accent::Cedilla),
        'ģ' => ('g', Accent::Cedilla),
        'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => ('e', Accent::Circumflex),
        'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' => ('a', Accent::Circumflex),
        'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' => ('o', Accent::Circumflex),
        'ơ' | 'ớ' | 'ờ' | 'ở' | 'ỡ' | 'ợ' => ('o', Accent::Acute),
        'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => ('u', Accent::Acute),
        'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' => ('a', Accent::Breve),
        'ạ' | 'ả' => ('a', Accent::None),
        'ẹ' | 'ẻ' | 'ẽ' => ('e', Accent::None),
        'ị' | 'ỉ' | 'ĩ' => ('i', Accent::None),
        'ọ' | 'ỏ' => ('o', Accent::None),
        'ụ' | 'ủ' | 'ũ' => ('u', Accent::None),
        'ỳ' | 'ỷ' | 'ỹ' | 'ỵ' => ('y', Accent::None),
        other => (other, Accent::None),
    }
}

impl Font {
    pub fn load(io: &dyn AssetIo, json_path: &str) -> Result<Font, String> {
        let f: FontFile = serde_json::from_slice(&io.read(json_path)?).map_err(|e| e.to_string())?;
        let dir = json_path.rsplit_once('/').map(|x| x.0).unwrap_or("");
        let tex = f.texture.rsplit('/').next().unwrap_or(&f.texture);
        let img = Image::decode_png(&io.read(&format!("{}/{}", dir, tex)).or_else(|_| io.read(&f.texture))?)?;
        let mut glyphs = HashMap::new();
        for (k, mut g) in f.glyphs {
            if let Ok(code) = k.parse::<u32>() {
                let mut min_y = g.h;
                let mut max_y = 0;
                for ly in 0..g.h {
                    let sy = (g.y + ly) as usize;
                    if sy >= img.h { continue; }
                    for lx in 0..g.w {
                        let sx = (g.x + lx) as usize;
                        if sx >= img.w { continue; }
                        if (img.px[sy * img.w + sx] >> 24) > 32 {
                            if ly < min_y { min_y = ly; }
                            if ly > max_y { max_y = ly; }
                        }
                    }
                }
                if min_y > max_y {
                    min_y = 2;
                    max_y = (g.h - 2).max(4);
                }
                g.min_y = min_y;
                g.max_y = max_y;
                glyphs.insert(code, g);
            }
        }
        Ok(Font { img, glyphs })
    }

    pub fn measure(&self, s: &str) -> i32 {
        s.chars()
            .map(|c| {
                if let Some(g) = self.glyphs.get(&(c as u32)) {
                    g.shift
                } else {
                    let (base, _) = decompose_unicode(c);
                    self.glyphs.get(&(base as u32)).map(|g| g.shift).unwrap_or(0)
                }
            })
            .sum()
    }

    pub fn draw(&self, out: &mut Frame, s: &str, x: i32, y: i32, tint: u32) {
        let mut cx = x;
        let alpha = (tint >> 24) & 0xFF;
        let eff_a = if alpha == 0 { 255 } else { alpha };
        let mark_col = if alpha == 0 { tint | 0xFF000000 } else { tint };
        for c in s.chars() {
            // Direct smooth TTF glyph match (covers all Turkish & European letters natively!)
            if let Some(g) = self.glyphs.get(&(c as u32)) {
                let dx = cx + g.offset;
                out.blit(
                    &self.img,
                    &Blit {
                        sx: g.x, sy: g.y, sw: g.w, sh: g.h,
                        dx: dx as f32, dy: y as f32, xs: 1.0, ys: 1.0, alpha: eff_a, tint,
                    },
                );
                cx += g.shift;
                continue;
            }
            let (base, accent) = decompose_unicode(c);
            if let Some(g) = self.glyphs.get(&(base as u32)) {
                let dx = cx + g.offset;
                if accent == Accent::DotlessI && g.h > 6 {
                    let crop = (g.min_y + 3).min(g.max_y.saturating_sub(2));
                    out.blit(
                        &self.img,
                        &Blit {
                            sx: g.x, sy: g.y + crop, sw: g.w, sh: (g.h - crop).max(1),
                            dx: dx as f32, dy: (y + crop) as f32, xs: 1.0, ys: 1.0, alpha: eff_a, tint,
                        },
                    );
                } else {
                    out.blit(
                        &self.img,
                        &Blit {
                            sx: g.x, sy: g.y, sw: g.w, sh: g.h,
                            dx: dx as f32, dy: y as f32, xs: 1.0, ys: 1.0, alpha: eff_a, tint,
                        },
                    );
                }
                let mx = dx + g.w / 2;
                let top_y = y + g.min_y - 3;
                let bot_y = y + g.max_y + 1;
                match accent {
                    Accent::None | Accent::DotlessI => {}
                    Accent::DotAbove => {
                        out.fill_rect(mx - 1, top_y, 2, 2, mark_col);
                    }
                    Accent::Umlaut => {
                        out.fill_rect(mx - 3, top_y, 2, 2, mark_col);
                        out.fill_rect(mx + 1, top_y, 2, 2, mark_col);
                    }
                    Accent::Cedilla => {
                        // Tightly attached under C/c/S/s right below max_y
                        out.fill_rect(mx - 1, bot_y, 2, 2, mark_col);
                        out.fill_rect(mx - 2, bot_y + 1, 2, 1, mark_col);
                    }
                    Accent::Breve => {
                        out.fill_rect(mx - 3, top_y, 1, 2, mark_col);
                        out.fill_rect(mx - 2, top_y + 1, 4, 1, mark_col);
                        out.fill_rect(mx + 2, top_y, 1, 2, mark_col);
                    }
                    Accent::Acute => {
                        out.fill_rect(mx + 1, top_y, 2, 1, mark_col);
                        out.fill_rect(mx, top_y + 1, 2, 1, mark_col);
                    }
                    Accent::Grave => {
                        out.fill_rect(mx - 2, top_y, 2, 1, mark_col);
                        out.fill_rect(mx - 1, top_y + 1, 2, 1, mark_col);
                    }
                    Accent::Circumflex => {
                        out.fill_rect(mx - 1, top_y, 2, 1, mark_col);
                        out.fill_rect(mx - 2, top_y + 1, 1, 1, mark_col);
                        out.fill_rect(mx + 1, top_y + 1, 1, 1, mark_col);
                    }
                    Accent::Tilde => {
                        out.fill_rect(mx - 3, top_y, 2, 1, mark_col);
                        out.fill_rect(mx - 1, top_y + 1, 2, 1, mark_col);
                        out.fill_rect(mx + 1, top_y, 2, 1, mark_col);
                    }
                    Accent::Caron => {
                        out.fill_rect(mx - 2, top_y, 1, 1, mark_col);
                        out.fill_rect(mx + 1, top_y, 1, 1, mark_col);
                        out.fill_rect(mx - 1, top_y + 1, 2, 1, mark_col);
                    }
                    Accent::Ring => {
                        out.fill_rect(mx - 1, top_y, 2, 2, mark_col);
                    }
                    Accent::Stroke => {
                        out.fill_rect(mx - 3, y + (g.min_y + g.max_y) / 2, 6, 1, mark_col);
                    }
                }
                cx += g.shift;
            }
        }
    }

    pub fn draw_centered(&self, out: &mut Frame, s: &str, cx: i32, y: i32, tint: u32) {
        self.draw(out, s, cx - self.measure(s) / 2, y, tint);
    }

    pub fn draw_scaled(&self, out: &mut Frame, s: &str, x: i32, y: i32, scale: f32, tint: u32) {
        let sc = scale.clamp(0.4, 2.0);
        let mut cx = x as f32;
        let alpha = (tint >> 24) & 0xFF;
        let eff_a = if alpha == 0 { 255 } else { alpha };
        for c in s.chars() {
            let g = self.glyphs.get(&(c as u32)).or_else(|| {
                let (base, _) = decompose_unicode(c);
                self.glyphs.get(&(base as u32))
            });
            if let Some(g) = g {
                let dx = cx + g.offset as f32 * sc;
                out.blit(
                    &self.img,
                    &Blit {
                        sx: g.x,
                        sy: g.y,
                        sw: g.w,
                        sh: g.h,
                        dx,
                        dy: y as f32,
                        xs: sc,
                        ys: sc,
                        alpha: eff_a,
                        tint,
                    },
                );
                cx += g.shift as f32 * sc;
            }
        }
    }

    pub fn draw_centered_scaled(&self, out: &mut Frame, s: &str, cx: i32, y: i32, scale: f32, tint: u32) {
        let w = (self.measure(s) as f32 * scale.clamp(0.4, 2.0)).round() as i32;
        self.draw_scaled(out, s, cx - w / 2, y, scale, tint);
    }
}

// ---------------------------------------------------------------- hd ui font

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Deserialize, Clone, Copy)]
struct HdGlyph {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    advance: f32,
    xoff: f32,
    yoff: f32,
}

#[derive(Deserialize)]
struct HdFontFile {
    texture: String,
    cap_top: f32,
    cap_h: f32,
    line_h: f32,
    glyphs: BTreeMap<String, HdGlyph>,
}

/// High-resolution TrueType bitmap atlas font rendered with bilinear filtering for
/// 960x540 HD UI screens with automatic box fitting, word-wrap, and Turkish/Unicode coverage.
pub struct HdFont {
    img: Image,
    cap_top: f32,
    cap_h: f32,
    line_h: f32,
    glyphs: HashMap<u32, HdGlyph>,
}

impl HdFont {
    pub fn load(io: &dyn AssetIo) -> Result<HdFont, String> {
        let meta: HdFontFile = serde_json::from_slice(&io.read("sprites/ui/fnt_ui_hd.json")?).map_err(|e| e.to_string())?;
        let img = Image::decode_png(&io.read(&meta.texture)?)?;
        let mut glyphs = HashMap::with_capacity(meta.glyphs.len());
        for (k, g) in meta.glyphs {
            if let Ok(cp) = k.parse::<u32>() {
                glyphs.insert(cp, g);
            }
        }
        Ok(HdFont {
            img,
            cap_top: meta.cap_top,
            cap_h: meta.cap_h.max(1.0),
            line_h: meta.line_h.max(meta.cap_h),
            glyphs,
        })
    }

    /// True when `c` draws as itself (or its plain letter), not as '?'.
    pub fn can_render(&self, c: char) -> bool {
        c == ' ' || self.glyphs.contains_key(&(c as u32)) || {
            let (base, _) = decompose_unicode(c);
            self.glyphs.contains_key(&(base as u32))
        }
    }

    #[inline]
    fn glyph(&self, c: char) -> Option<&HdGlyph> {
        self.glyphs
            .get(&(c as u32))
            .or_else(|| {
                let (base, _) = decompose_unicode(c);
                self.glyphs.get(&(base as u32))
            })
            .or_else(|| self.glyphs.get(&(b'?' as u32)))
    }

    fn measure_raw(&self, s: &str) -> f32 {
        let mut w = 0.0f32;
        for c in s.chars() {
            if let Some(g) = self.glyph(c) {
                w += g.advance;
            }
        }
        w
    }

    /// Logical width in 480x270 space when drawn at logical cap height `cap_h_log`.
    pub fn measure_logical(&self, s: &str, cap_h_log: f32) -> f32 {
        self.measure_raw(s) * (cap_h_log.max(3.0) / self.cap_h)
    }

    fn draw_raw(&self, out: &mut Frame, s: &str, px_x: f32, px_y_origin: f32, sc: f32, tint: u32, clip: (i32, i32, i32, i32)) {
        let mut pen = px_x;
        let tint = if out.themed { crate::ui::theme::text(tint) } else { tint };
        let alpha = (tint >> 24) & 0xFF;
        let eff_a = if alpha == 0 { 255 } else { alpha };
        let rgb_tint = (tint & 0x00FFFFFF) | 0xFF000000;
        for c in s.chars() {
            let Some(g) = self.glyph(c) else { continue };
            if g.w > 0 && g.h > 0 {
                out.blit_bilinear_clipped(
                    &self.img,
                    &Blit {
                        sx: g.x,
                        sy: g.y,
                        sw: g.w,
                        sh: g.h,
                        dx: pen + g.xoff * sc,
                        dy: px_y_origin + g.yoff * sc,
                        xs: sc,
                        ys: sc,
                        alpha: eff_a,
                        tint: rgb_tint,
                    },
                    clip,
                );
            }
            pen += g.advance * sc;
        }
    }

    #[inline]
    fn snap(out: &Frame, h: f32) -> f32 {
        if out.themed {
            crate::ui::theme::snap_size(h)
        } else {
            h
        }
    }

    /// Draws text at logical `(x, y)` (top of cap box) scaled by `out.ui_scale()`.
    pub fn draw(&self, out: &mut Frame, s: &str, x: i32, y: i32, cap_h_log: f32, tint: u32) {
        let cap_h_log = Self::snap(out, cap_h_log);
        let us = out.ui_scale() as f32;
        let sc = (cap_h_log.max(3.5) * us) / self.cap_h;
        let px_x = x as f32 * us;
        let px_y_origin = y as f32 * us - self.cap_top * sc;
        self.draw_raw(out, s, px_x, px_y_origin, sc, tint, (0, 0, out.w as i32, out.h as i32));
    }

    /// Draws horizontally centered text at logical `(cx, y)` (top of cap box).
    pub fn draw_centered(&self, out: &mut Frame, s: &str, cx: i32, y: i32, cap_h_log: f32, tint: u32) {
        let cap_h_log = Self::snap(out, cap_h_log);
        let us = out.ui_scale() as f32;
        let sc = (cap_h_log.max(3.5) * us) / self.cap_h;
        let pw = self.measure_raw(s) * sc;
        let px_x = cx as f32 * us - pw * 0.5;
        let px_y_origin = y as f32 * us - self.cap_top * sc;
        self.draw_raw(out, s, px_x, px_y_origin, sc, tint, (0, 0, out.w as i32, out.h as i32));
    }

    /// Fits single-line text cleanly inside logical rectangle `r = (x, y, w, h)` with zero cutoff.
    pub fn draw_in_rect(
        &self,
        out: &mut Frame,
        s: &str,
        r: (i32, i32, i32, i32),
        max_cap_h_log: f32,
        align: TextAlign,
        tint: u32,
    ) {
        if s.is_empty() || r.2 <= 2 || r.3 <= 2 {
            return;
        }
        let us = out.ui_scale() as f32;
        let pad_x = 2.0f32;
        let avail_w = (r.2 as f32 - pad_x * 2.0).max(4.0);
        let max_cap_h_log = Self::snap(out, max_cap_h_log);
        let mut cap_log = max_cap_h_log.min((r.3 as f32 - 3.0).max(4.5));
        let floor = if out.themed { crate::ui::theme::T_MIN.min(cap_log) } else { 2.8 };
        let mut owned: Option<String> = None;
        let mut raw_w = self.measure_raw(s);
        if raw_w > 0.0 {
            let needed_log_w = raw_w * (cap_log / self.cap_h);
            if needed_log_w > avail_w {
                cap_log = (avail_w * self.cap_h / raw_w).max(floor);
                // Still too wide at the smallest readable size: shorten with "…".
                if raw_w * (cap_log / self.cap_h) > avail_w + 0.5 {
                    let mut chars: Vec<char> = s.chars().collect();
                    while chars.len() > 1 {
                        chars.pop();
                        while chars.last() == Some(&' ') {
                            chars.pop();
                        }
                        let cand: String = chars.iter().collect::<String>() + "…";
                        if self.measure_raw(&cand) * (cap_log / self.cap_h) <= avail_w {
                            owned = Some(cand);
                            break;
                        }
                    }
                }
            }
        }
        let s: &str = match &owned {
            Some(o) => {
                raw_w = self.measure_raw(o);
                o.as_str()
            }
            None => s,
        };
        let sc = (cap_log * us) / self.cap_h;
        let pw = raw_w * sc;
        let prx = r.0 as f32 * us;
        let pry = r.1 as f32 * us;
        let prw = r.2 as f32 * us;
        let prh = r.3 as f32 * us;
        let px_x = match align {
            TextAlign::Left => prx + pad_x * us,
            TextAlign::Center => prx + (prw - pw) * 0.5,
            TextAlign::Right => prx + prw - pad_x * us - pw,
        };
        let cap_px = self.cap_h * sc;
        let px_y_origin = pry + (prh - cap_px) * 0.5 - self.cap_top * sc;
        let usi = out.ui_scale();
        let clip = (
            r.0 * usi,
            (r.1 * usi - 2 * usi).max(0),
            (r.0 + r.2) * usi,
            ((r.1 + r.3) * usi + 2 * usi).min(out.h as i32),
        );
        self.draw_raw(out, s, px_x, px_y_origin, sc, tint, clip);
    }

    /// Word-wraps text cleanly inside logical rectangle `r = (x, y, w, h)`, scaling down
    /// slightly if needed so full Turkish/English descriptions never truncate mid-sentence.
    pub fn draw_wrapped(
        &self,
        out: &mut Frame,
        s: &str,
        r: (i32, i32, i32, i32),
        cap_h_log: f32,
        line_gap_log: f32,
        align: TextAlign,
        tint: u32,
    ) {
        if s.is_empty() || r.2 <= 6 || r.3 <= 6 {
            return;
        }
        let us = out.ui_scale() as f32;
        let mut cap = Self::snap(out, cap_h_log);
        let min_cap = if out.themed { crate::ui::theme::T_MIN.min(cap) } else { 4.4 };
        let mut lines: Vec<String> = Vec::new();
        for attempt in 0..4 {
            lines.clear();
            let avail_w = (r.2 as f32 - 4.0).max(12.0);
            for para in s.split('\n') {
                let mut cur = String::new();
                for word in para.split_whitespace() {
                    let cand = if cur.is_empty() {
                        word.to_string()
                    } else {
                        format!("{} {}", cur, word)
                    };
                    if self.measure_logical(&cand, cap) <= avail_w || cur.is_empty() {
                        cur = cand;
                    } else {
                        lines.push(cur);
                        cur = word.to_string();
                    }
                }
                lines.push(cur);
            }
            let step_log = (cap * (self.line_h / self.cap_h)).max(cap + line_gap_log);
            let total_h = lines.len().max(1) as f32 * step_log;
            if total_h <= r.3 as f32 + 2.0 || attempt == 3 {
                let sc = (cap * us) / self.cap_h;
                let step_px = step_log * us;
                let prx = r.0 as f32 * us;
                let prw = r.2 as f32 * us;
                let mut py = r.1 as f32 * us;
                let usi = out.ui_scale();
                let clip = (
                    r.0 * usi,
                    r.1 * usi,
                    (r.0 + r.2) * usi,
                    (r.1 + r.3) * usi,
                );
                for ln in &lines {
                    let pw = self.measure_raw(ln) * sc;
                    let px_x = match align {
                        TextAlign::Left => prx + 2.0 * us,
                        TextAlign::Center => prx + (prw - pw) * 0.5,
                        TextAlign::Right => prx + prw - 2.0 * us - pw,
                    };
                    let px_y_origin = py - self.cap_top * sc;
                    self.draw_raw(out, ln, px_x, px_y_origin, sc, tint, clip);
                    py += step_px;
                }
                return;
            }
            cap = (cap * 0.86).max(min_cap);
        }
    }
}
