use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct BitMask {
    pub width: u32,
    pub height: u32,
    pub frame_count: u32,
    words_per_frame: usize,
    words: Vec<u64>,
}

impl BitMask {
    pub fn load(path: &Path) -> Result<Self, String> {
        let data = fs::read(path).map_err(|e| format!("mask okuma {}: {}", path.display(), e))?;
        Self::from_bytes(&data, &path.display().to_string())
    }

    pub fn from_bytes(data: &[u8], name: &str) -> Result<Self, String> {
        if data.len() < 16 || &data[0..4] != b"DMSK" {
            return Err(format!("gecersiz DMSK: {}", name));
        }
        let width = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        let height = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
        let frame_count = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
        let pixels = (width as usize) * (height as usize);
        let words_per_frame = (pixels + 63) / 64;
        let expected_words = (frame_count as usize) * words_per_frame;
        if data.len() < 16 + expected_words * 8 {
            return Err(format!("eksik DMSK verisi: {}", name));
        }
        let mut words = Vec::with_capacity(expected_words);
        for chunk in data[16..16 + expected_words * 8].chunks_exact(8) {
            words.push(u64::from_le_bytes([
                chunk[0], chunk[1], chunk[2], chunk[3],
                chunk[4], chunk[5], chunk[6], chunk[7],
            ]));
        }
        Ok(Self { width, height, frame_count, words_per_frame, words })
    }

    #[inline]
    pub fn is_solid(&self, frame: u32, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return false;
        }
        let f = if self.frame_count == 0 { 0 } else { (frame % self.frame_count) as usize };
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        let word = self.words[f * self.words_per_frame + (idx >> 6)];
        ((word >> (idx & 63)) & 1) != 0
    }
}
