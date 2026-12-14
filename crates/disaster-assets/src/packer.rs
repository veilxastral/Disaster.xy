use std::collections::HashMap;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

pub const MAX_PAGE: u32 = 2048;

pub struct Skyline {
    max_w: u32,
    max_h: u32,
    nodes: Vec<(u32, u32, u32)>,
    pub used_w: u32,
    pub used_h: u32,
}

impl Skyline {
    pub fn new(max_w: u32, max_h: u32) -> Self {
        Self {
            max_w,
            max_h,
            nodes: vec![(0, 0, max_w)],
            used_w: 0,
            used_h: 0,
        }
    }

    pub fn insert(&mut self, rw: u32, rh: u32) -> Option<(u32, u32)> {
        let mut best: Option<(u32, u32, u32, usize)> = None;
        for i in 0..self.nodes.len() {
            let x = self.nodes[i].0;
            if x + rw > self.max_w {
                break;
            }
            let mut y = self.nodes[i].1;
            let mut rem = rw;
            let mut j = i;
            let mut ok = true;
            while rem > 0 {
                if j >= self.nodes.len() {
                    ok = false;
                    break;
                }
                if self.nodes[j].1 > y {
                    y = self.nodes[j].1;
                }
                if y + rh > self.max_h {
                    ok = false;
                    break;
                }
                let take = rem.min(self.nodes[j].2);
                rem -= take;
                j += 1;
            }
            if ok {
                let cand = (y + rh, y, x, i);
                if best.map_or(true, |b| cand < b) {
                    best = Some(cand);
                }
            }
        }

        let (_, by, bx, idx) = best?;
        self.nodes.insert(idx, (bx, by + rh, rw));

        let k = idx + 1;
        while k < self.nodes.len() {
            let prev_end = self.nodes[k - 1].0 + self.nodes[k - 1].2;
            if self.nodes[k].0 < prev_end {
                let shrink = prev_end - self.nodes[k].0;
                if self.nodes[k].2 <= shrink {
                    self.nodes.remove(k);
                    continue;
                } else {
                    self.nodes[k].0 += shrink;
                    self.nodes[k].2 -= shrink;
                    break;
                }
            } else {
                break;
            }
        }

        let mut m = 0;
        while m + 1 < self.nodes.len() {
            if self.nodes[m].1 == self.nodes[m + 1].1 {
                self.nodes[m].2 += self.nodes[m + 1].2;
                self.nodes.remove(m + 1);
            } else {
                m += 1;
            }
        }

        self.used_w = self.used_w.max(bx + rw);
        self.used_h = self.used_h.max(by + rh);
        Some((bx, by))
    }
}

pub fn decode_rgba(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let f = File::open(path).map_err(|e| format!("acma hatasi {}: {}", path.display(), e))?;
    let mut decoder = png::Decoder::new(f);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("png info {}: {}", path.display(), e))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("png frame {}: {}", path.display(), e))?;
    let src = &buf[..info.buffer_size()];
    let w = info.width;
    let h = info.height;

    let rgba = match info.color_type {
        png::ColorType::Rgba => src.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for c in src.chunks_exact(3) {
                out.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for c in src.chunks_exact(2) {
                out.extend_from_slice(&[c[0], c[0], c[0], c[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for &g in src {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        other => return Err(format!("desteklenmeyen color_type {:?}", other)),
    };
    Ok((w, h, rgba))
}

pub fn write_optimal_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(bool, u64), String> {
    let mut color_map: HashMap<[u8; 4], u8> = HashMap::new();
    let mut palette_rgba: Vec<[u8; 4]> = Vec::new();
    let mut can_index = true;

    for px in rgba.chunks_exact(4) {
        let key = if px[3] == 0 { [0, 0, 0, 0] } else { [px[0], px[1], px[2], px[3]] };
        if !color_map.contains_key(&key) {
            if palette_rgba.len() >= 256 {
                can_index = false;
                break;
            }
            let idx = palette_rgba.len() as u8;
            color_map.insert(key, idx);
            palette_rgba.push(key);
        }
    }

    let file = File::create(path).map_err(|e| format!("yazma hatasi {}: {}", path.display(), e))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), w, h);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Best);

    if can_index && !palette_rgba.is_empty() {
        let mut pal_rgb = Vec::with_capacity(palette_rgba.len() * 3);
        let mut pal_a = Vec::with_capacity(palette_rgba.len());
        let mut any_trans = false;
        for c in &palette_rgba {
            pal_rgb.extend_from_slice(&[c[0], c[1], c[2]]);
            pal_a.push(c[3]);
            if c[3] < 255 { any_trans = true; }
        }
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_palette(pal_rgb);
        if any_trans {
            encoder.set_trns(pal_a);
        }
        encoder.set_filter(png::FilterType::NoFilter);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        let mut indices = Vec::with_capacity((w * h) as usize);
        for px in rgba.chunks_exact(4) {
            let key = if px[3] == 0 { [0, 0, 0, 0] } else { [px[0], px[1], px[2], px[3]] };
            indices.push(color_map[&key]);
        }
        writer.write_image_data(&indices).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        let sz = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
        Ok((true, sz))
    } else {
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_filter(png::FilterType::Paeth);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        let mut clean = Vec::with_capacity(rgba.len());
        for px in rgba.chunks_exact(4) {
            if px[3] == 0 {
                clean.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                clean.extend_from_slice(px);
            }
        }
        writer.write_image_data(&clean).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        let sz = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
        Ok((false, sz))
    }
}
