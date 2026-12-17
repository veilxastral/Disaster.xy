//! Country flag icon bank (`assets/ui/flags/{code}.png`) with lazy caching.

use crate::assets::AssetIo;
use crate::gfx::{Blit, Frame, Image};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub struct FlagBank {
    io: Rc<dyn AssetIo>,
    cache: RefCell<HashMap<String, Option<Image>>>,
}

impl FlagBank {
    pub fn new(io: Rc<dyn AssetIo>) -> Self {
        Self { io, cache: RefCell::new(HashMap::new()) }
    }

    pub fn draw(&self, out: &mut Frame, code: &str, x: i32, y: i32) {
        let us = out.ui_scale();
        let mut map = self.cache.borrow_mut();
        let entry = map.entry(code.to_string()).or_insert_with(|| {
            let path = format!("sprites/ui/flags/{}.png", code);
            self.io.read(&path).ok().and_then(|b| Image::decode_png(&b).ok())
        });
        if let Some(img) = entry {
            let xs = us as f32;
            out.blit_bilinear(
                img,
                &Blit {
                    sx: 0,
                    sy: 0,
                    sw: img.w as i32,
                    sh: img.h as i32,
                    dx: (x * us) as f32,
                    dy: (y * us) as f32,
                    xs,
                    ys: xs,
                    alpha: 255,
                    tint: 0xFFFFFFFF,
                },
            );
            out.ui_rect_outline(x, y, img.w as i32, img.h as i32, 0x80FFFFFF);
        }
    }

    pub fn draw_scaled(&self, out: &mut Frame, code: &str, x: i32, y: i32, w: i32, h: i32) {
        let us = out.ui_scale();
        let mut map = self.cache.borrow_mut();
        let entry = map.entry(code.to_string()).or_insert_with(|| {
            let path = format!("sprites/ui/flags/{}.png", code);
            self.io.read(&path).ok().and_then(|b| Image::decode_png(&b).ok())
        });
        if let Some(img) = entry {
            out.blit_bilinear(
                img,
                &Blit {
                    sx: 0,
                    sy: 0,
                    sw: img.w as i32,
                    sh: img.h as i32,
                    dx: (x * us) as f32,
                    dy: (y * us) as f32,
                    xs: (w * us) as f32 / img.w.max(1) as f32,
                    ys: (h * us) as f32 / img.h.max(1) as f32,
                    alpha: 255,
                    tint: 0xFFFFFFFF,
                },
            );
            out.ui_rect_outline(x, y, w, h, 0x88FFFFFF);
        }
    }
}
