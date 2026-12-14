//! Audio: pure-Rust Ogg/Opus decoding, a small software mixer and the game-side
//! sound manager. Device output lives in `audio_out.rs` (Android only).

use crate::assets::AssetIo;
use ogg::PacketReader;
use opus_decoder::OpusDecoder;
use serde::Deserialize;
use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

pub const RATE: u32 = 48_000;

pub struct OpusData {
    pub channels: usize,
    pub pre_skip: usize,
    pub packets: Vec<Vec<u8>>,
}

pub fn parse_ogg_opus(bytes: &[u8]) -> Result<OpusData, String> {
    let mut rd = PacketReader::new(Cursor::new(bytes));
    let head = rd.read_packet().map_err(|e| e.to_string())?.ok_or("empty ogg")?;
    if head.data.len() < 19 || &head.data[..8] != b"OpusHead" {
        return Err("not OpusHead".into());
    }
    let channels = head.data[9] as usize;
    let pre_skip = u16::from_le_bytes([head.data[10], head.data[11]]) as usize;
    let tags = rd.read_packet().map_err(|e| e.to_string())?.ok_or("no tags")?;
    if &tags.data[..8.min(tags.data.len())] != b"OpusTags" {
        return Err("not OpusTags".into());
    }
    let mut packets = Vec::new();
    while let Some(p) = rd.read_packet().map_err(|e| e.to_string())? {
        packets.push(p.data);
    }
    if channels == 0 || channels > 2 {
        return Err(format!("unsupported channel count {}", channels));
    }
    Ok(OpusData { channels, pre_skip, packets })
}

/// Incremental decoder producing interleaved stereo f32 frames.
pub struct OpusStream {
    data: Arc<OpusData>,
    dec: OpusDecoder,
    idx: usize,
    pcm: Vec<f32>,
    buf: Vec<f32>,
    pos: usize,
    skip: usize,
    pub looped: bool,
    pub finished: bool,
}

impl OpusStream {
    pub fn new(data: Arc<OpusData>, looped: bool) -> Result<OpusStream, String> {
        let dec = OpusDecoder::new(RATE, data.channels).map_err(|e| format!("{:?}", e))?;
        let skip = data.pre_skip;
        let ch = data.channels;
        Ok(OpusStream {
            data,
            dec,
            idx: 0,
            pcm: vec![0f32; 5760 * ch],
            buf: Vec::with_capacity(5760 * 2),
            pos: 0,
            skip,
            looped,
            finished: false,
        })
    }

    fn refill(&mut self) -> bool {
        loop {
            if self.idx >= self.data.packets.len() {
                if self.looped && !self.data.packets.is_empty() {
                    self.idx = 0;
                    self.dec.reset();
                    self.skip = self.data.pre_skip;
                } else {
                    self.finished = true;
                    return false;
                }
            }
            let ch = self.data.channels;
            let p = &self.data.packets[self.idx];
            self.idx += 1;
            let n = match self.dec.decode_float(p, &mut self.pcm, false) {
                Ok(n) => n,
                Err(_) => continue,
            };
            let mut start = 0;
            if self.skip > 0 {
                let s = self.skip.min(n);
                self.skip -= s;
                start = s;
            }
            if start >= n {
                continue;
            }
            self.buf.clear();
            self.pos = 0;
            for i in start..n {
                if ch == 1 {
                    self.buf.push(self.pcm[i]);
                    self.buf.push(self.pcm[i]);
                } else {
                    self.buf.push(self.pcm[i * 2]);
                    self.buf.push(self.pcm[i * 2 + 1]);
                }
            }
            return true;
        }
    }

    /// Add `vol`-scaled audio into `out` (interleaved stereo). Returns frames written.
    pub fn mix_into(&mut self, out: &mut [f32], vol: f32) -> usize {
        let mut written = 0;
        let frames = out.len() / 2;
        while written < frames {
            if self.pos >= self.buf.len() && !self.refill() {
                break;
            }
            let avail = (self.buf.len() - self.pos) / 2;
            let n = avail.min(frames - written);
            for i in 0..n {
                out[(written + i) * 2] += self.buf[self.pos + i * 2] * vol;
                out[(written + i) * 2 + 1] += self.buf[self.pos + i * 2 + 1] * vol;
            }
            self.pos += n * 2;
            written += n;
        }
        written
    }
}

/// Decode a whole (short) sound to stereo f32.
pub fn decode_all(data: &Arc<OpusData>) -> Result<Vec<f32>, String> {
    let mut s = OpusStream::new(data.clone(), false)?;
    let mut out = Vec::new();
    let mut tmp = vec![0f32; 2048 * 2];
    loop {
        tmp.iter_mut().for_each(|v| *v = 0.0);
        let n = s.mix_into(&mut tmp, 1.0);
        out.extend_from_slice(&tmp[..n * 2]);
        if n < 2048 {
            break;
        }
    }
    Ok(out)
}

// ----------------------------------------------------------------- mixer

pub enum Cmd {
    Sfx { data: Arc<Vec<f32>>, vol: f32 },
    SfxOpus { id: String, data: Arc<OpusData>, vol: f32 },
    Music { data: Arc<OpusData>, vol: f32, id: String },
    StopMusic,
    MusicVolume(f32),
    SfxVolume(f32),
    MasterVolume(f32),
}

struct SfxVoice {
    data: Arc<Vec<f32>>,
    pos: usize,
    vol: f32,
}

const XFADE_FRAMES: usize = 7200; // 150 ms at 48 kHz: silky-smooth zero-pop track switching

pub type CmdQueue = Arc<Mutex<VecDeque<Cmd>>>;

pub struct Mixer {
    queue: CmdQueue,
    sfx: Vec<SfxVoice>,
    decoded_sfx: HashMap<String, Arc<Vec<f32>>>,
    music: Option<(OpusStream, f32, String)>,
    prev_music: Option<(OpusStream, f32)>,
    xfade_rem: usize,
    fade_buf: Vec<f32>,
    music_scale: f32,
    sfx_scale: f32,
    master: f32,
}

impl Mixer {
    pub fn new(queue: CmdQueue) -> Mixer {
        Mixer {
            queue,
            sfx: Vec::new(),
            decoded_sfx: HashMap::new(),
            music: None,
            prev_music: None,
            xfade_rem: 0,
            fade_buf: Vec::new(),
            music_scale: 1.0,
            sfx_scale: 1.0,
            master: 1.0,
        }
    }

    pub fn music_id(&self) -> Option<&str> {
        self.music.as_ref().map(|m| m.2.as_str())
    }

    fn apply(&mut self) {
        let cmds: Vec<Cmd> = {
            let mut q = self.queue.lock().unwrap();
            q.drain(..).collect()
        };
        for c in cmds {
            match c {
                Cmd::Sfx { data, vol } => {
                    if self.sfx.len() < 48 {
                        self.sfx.push(SfxVoice { data, pos: 0, vol });
                    }
                }
                Cmd::SfxOpus { id, data, vol } => {
                    if self.sfx.len() < 48 {
                        let pcm = if let Some(d) = self.decoded_sfx.get(&id) {
                            d.clone()
                        } else if let Ok(v) = decode_all(&data) {
                            let a = Arc::new(v);
                            self.decoded_sfx.insert(id, a.clone());
                            a
                        } else {
                            continue;
                        };
                        self.sfx.push(SfxVoice { data: pcm, pos: 0, vol });
                    }
                }
                Cmd::Music { data, vol, id } => {
                    if self.music.as_ref().map(|m| m.2.as_str()) == Some(id.as_str()) {
                        continue;
                    }
                    if let Ok(s) = OpusStream::new(data, true) {
                        if let Some((old_s, old_v, _)) = self.music.take() {
                            self.prev_music = Some((old_s, old_v));
                            self.xfade_rem = XFADE_FRAMES;
                        } else {
                            self.prev_music = None;
                            self.xfade_rem = 0;
                        }
                        self.music = Some((s, vol, id));
                    }
                }
                Cmd::StopMusic => {
                    self.music = None;
                    self.prev_music = None;
                    self.xfade_rem = 0;
                }
                Cmd::MusicVolume(v) => self.music_scale = v,
                Cmd::SfxVolume(v) => self.sfx_scale = v.clamp(0.0, 1.5),
                Cmd::MasterVolume(v) => self.master = v,
            }
        }
    }

    /// Fill interleaved stereo 48 kHz.
    pub fn mix(&mut self, out: &mut [f32]) {
        self.apply();
        out.iter_mut().for_each(|v| *v = 0.0);
        let frames = out.len() / 2;
        if self.xfade_rem > 0 && self.prev_music.is_some() {
            if self.fade_buf.len() < out.len() {
                self.fade_buf.resize(out.len(), 0.0);
            }
            let fb = &mut self.fade_buf[..out.len()];
            fb.fill(0.0);
            if let Some((s, vol, _)) = self.music.as_mut() {
                s.mix_into(out, *vol * self.music_scale);
            }
            if let Some((ps, pvol)) = self.prev_music.as_mut() {
                ps.mix_into(fb, *pvol * self.music_scale);
            }
            for i in 0..frames {
                let t = if self.xfade_rem > 0 {
                    let frac = self.xfade_rem as f32 / XFADE_FRAMES as f32; // 1 -> 0
                    self.xfade_rem -= 1;
                    frac
                } else {
                    0.0
                };
                let g_new = 1.0 - t;
                let g_old = t;
                out[i * 2] = out[i * 2] * g_new + fb[i * 2] * g_old;
                out[i * 2 + 1] = out[i * 2 + 1] * g_new + fb[i * 2 + 1] * g_old;
            }
            if self.xfade_rem == 0 {
                self.prev_music = None;
            }
        } else if let Some((s, vol, _)) = self.music.as_mut() {
            s.mix_into(out, *vol * self.music_scale);
        }
        let sfx_s = self.sfx_scale;
        for v in self.sfx.iter_mut() {
            let remain = (v.data.len() - v.pos) / 2;
            let n = remain.min(frames);
            let gain = v.vol * sfx_s;
            for i in 0..n * 2 {
                out[i] += v.data[v.pos + i] * gain;
            }
            v.pos += n * 2;
        }
        self.sfx.retain(|v| v.pos < v.data.len());
        let m = self.master;
        for s in out.iter_mut() {
            *s = (*s * m).clamp(-1.0, 1.0);
        }
    }
}

/// Linear resampler from 48 kHz stereo to an arbitrary device rate / channel count.
pub struct DeviceAdapter {
    pub mixer: Mixer,
    ratio: f64, // source frames per device frame
    frac: f64,
    last: [f32; 2],
    next: [f32; 2],
    scratch: Vec<f32>,
    spos: usize,
    slen: usize,
}

impl DeviceAdapter {
    pub fn new(mixer: Mixer, device_rate: u32) -> DeviceAdapter {
        DeviceAdapter {
            mixer,
            ratio: RATE as f64 / device_rate as f64,
            frac: 0.0,
            last: [0.0; 2],
            next: [0.0; 2],
            scratch: vec![0.0; 1024 * 2],
            spos: 0,
            slen: 0,
        }
    }

    fn pull(&mut self) -> [f32; 2] {
        if self.spos >= self.slen {
            let n = self.scratch.len();
            let mut tmp = std::mem::take(&mut self.scratch);
            self.mixer.mix(&mut tmp[..n]);
            self.scratch = tmp;
            self.spos = 0;
            self.slen = n / 2;
        }
        let f = [self.scratch[self.spos * 2], self.scratch[self.spos * 2 + 1]];
        self.spos += 1;
        f
    }

    /// Write `frames` device frames of `channels` interleaved f32 samples.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        for frame in out.chunks_mut(channels) {
            while self.frac >= 1.0 {
                self.last = self.next;
                self.next = self.pull();
                self.frac -= 1.0;
            }
            let t = self.frac as f32;
            let l = self.last[0] + (self.next[0] - self.last[0]) * t;
            let r = self.last[1] + (self.next[1] - self.last[1]) * t;
            self.frac += self.ratio;
            match channels {
                1 => frame[0] = (l + r) * 0.5,
                _ => {
                    frame[0] = l;
                    frame[1] = r;
                    for s in frame.iter_mut().skip(2) {
                        *s = 0.0;
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------ game-side manager

#[derive(Deserialize, Clone)]
pub struct SoundDef {
    pub id: String,
    pub path: String,
    pub volume: f32,
    #[serde(default)]
    pub bank: String,
    #[serde(default)]
    pub stream: bool,
    #[serde(default)]
    pub duration: f32,
}

#[derive(Deserialize)]
struct SoundManifest {
    sounds: Vec<SoundDef>,
}

pub struct SoundBank {
    io: Rc<dyn AssetIo>,
    pub defs: HashMap<String, SoundDef>,
    sfx_pcm_cache: Arc<Mutex<HashMap<String, Arc<Vec<f32>>>>>,
    sfx_opus_cache: HashMap<String, Arc<OpusData>>,
    music_cache: HashMap<String, Arc<OpusData>>,
    decode_tx: std::sync::mpsc::Sender<(String, Arc<OpusData>, f32)>,
    pub queue: CmdQueue,
    pub current_music: Option<String>,
    pub enabled: bool,
}

impl SoundBank {
    pub fn load(io: Rc<dyn AssetIo>) -> Result<SoundBank, String> {
        let m: SoundManifest = serde_json::from_slice(&io.read("audio/audio_manifest.json")?).map_err(|e| e.to_string())?;
        let queue: CmdQueue = Arc::new(Mutex::new(VecDeque::new()));
        let sfx_pcm_cache: Arc<Mutex<HashMap<String, Arc<Vec<f32>>>>> = Arc::new(Mutex::new(HashMap::new()));
        let (decode_tx, decode_rx) = std::sync::mpsc::channel::<(String, Arc<OpusData>, f32)>();
        let q_bg = queue.clone();
        let cache_bg = sfx_pcm_cache.clone();
        // Dedicated background SFX decode thread so neither main thread nor real-time audio mixer ever stalls!
        let _ = std::thread::Builder::new()
            .name("sfx-decoder".into())
            .spawn(move || {
                while let Ok((id, op, vol)) = decode_rx.recv() {
                    let pcm_opt = {
                        let c = cache_bg.lock().unwrap();
                        c.get(&id).cloned()
                    };
                    let pcm = if let Some(p) = pcm_opt {
                        p
                    } else if let Ok(v) = decode_all(&op) {
                        let a = Arc::new(v);
                        cache_bg.lock().unwrap().insert(id, a.clone());
                        a
                    } else {
                        continue;
                    };
                    if vol > 0.0 {
                        q_bg.lock().unwrap().push_back(Cmd::Sfx { data: pcm, vol });
                    }
                }
            });
        Ok(SoundBank {
            io,
            defs: m.sounds.into_iter().map(|s| (s.id.clone(), s)).collect(),
            sfx_pcm_cache,
            sfx_opus_cache: HashMap::new(),
            music_cache: HashMap::new(),
            decode_tx,
            queue,
            current_music: None,
            enabled: true,
        })
    }

    pub fn load_opus(&self, id: &str) -> Result<Arc<OpusData>, String> {
        let d = self.defs.get(id).ok_or_else(|| format!("unknown sound {}", id))?;
        Ok(Arc::new(parse_ogg_opus(&self.io.read(&format!("audio/{}", d.path))?)?))
    }

    pub fn sfx(&mut self, id: &str) {
        if !self.enabled {
            return;
        }
        let vol = self.defs.get(id).map(|d| d.volume).unwrap_or(1.0);
        // Fast path: already decoded PCM plays immediately with zero decode overhead!
        if let Some(pcm) = self.sfx_pcm_cache.lock().unwrap().get(id).cloned() {
            self.queue.lock().unwrap().push_back(Cmd::Sfx { data: pcm, vol });
            return;
        }
        let op = if let Some(d) = self.sfx_opus_cache.get(id) {
            d.clone()
        } else {
            let Some(def) = self.defs.get(id) else { return };
            if def.stream {
                return;
            }
            let Ok(op) = self.load_opus(id) else { return };
            self.sfx_opus_cache.insert(id.to_string(), op.clone());
            op
        };
        // Off-thread decode: never stalls real-time OpenSL ES audio mixer!
        let _ = self.decode_tx.send((id.to_string(), op, vol));
    }

    pub fn precache_gameplay_sfx(&mut self) {
        // Pre-warm core combat/jump/ring/rewrite/remake SFX asynchronously on the background decoder thread!
        for id in [
            "snd_jump", "snd_ring", "snd_hit", "snd_hurt", "snd_dash",
            "snd_spring", "snd_spring_reverb", "snd_redring", "snd_achivement", "snd_cash",
            "snd_electroshock", "snd_watersplash", "snd_thunder",
            "snd_exe_stun2", "snd_spin", "snd_chaos_land", "snd_blackring_ball",
            "snd_rewrite_laugh", "snd_rewrite_attack", "snd_rewrite_transform", "snd_rewrite_scan",
        ] {
            if self.sfx_pcm_cache.lock().unwrap().contains_key(id) {
                continue;
            }
            if let Ok(op) = self.load_opus(id) {
                self.sfx_opus_cache.insert(id.to_string(), op.clone());
                let _ = self.decode_tx.send((id.to_string(), op, 0.0));
            }
        }
    }

    pub fn set_sfx_volume(&mut self, vol: f32) {
        self.queue.lock().unwrap().push_back(Cmd::SfxVolume(vol.clamp(0.0, 1.5)));
    }

    pub fn music(&mut self, id: &str) {
        if self.current_music.as_deref() == Some(id) {
            return;
        }
        self.current_music = Some(id.to_string());
        if !self.enabled {
            return;
        }
        let data = if let Some(d) = self.music_cache.get(id) {
            d.clone()
        } else {
            let Ok(d) = self.load_opus(id) else { return };
            // Keep up to 4 music tracks (menu + map + EXE chase + win) without ever evicting SFX!
            if self.music_cache.len() >= 4 {
                self.music_cache.clear();
            }
            self.music_cache.insert(id.to_string(), d.clone());
            d
        };
        let vol = self.defs.get(id).map(|d| d.volume.max(0.15) * 1.6).unwrap_or(0.5).min(1.0);
        self.queue.lock().unwrap().push_back(Cmd::Music { data, vol, id: id.to_string() });
    }

    pub fn stop_music(&mut self) {
        self.current_music = None;
        self.queue.lock().unwrap().push_back(Cmd::StopMusic);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::FsIo;
    use std::path::PathBuf;

    fn assets() -> Option<PathBuf> {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        p.join("audio/audio_manifest.json").exists().then_some(p)
    }

    #[test]
    fn every_sound_parses_and_decodes_first_packets() {
        let Some(root) = assets() else { return };
        let bank = SoundBank::load(Rc::new(FsIo(root))).unwrap();
        assert!(bank.defs.len() >= 140);
        let _ = &bank;
        let mut checked = 0;
        for (id, def) in &bank.defs {
            if def.bank == "unused" {
                continue; // shipped without files in the clean asset pack
            }
            checked += 1;
            let op = bank.load_opus(id).unwrap_or_else(|e| panic!("{}: {}", id, e));
            assert!(!op.packets.is_empty(), "{} has no packets", id);
            let mut s = OpusStream::new(op.clone(), false).unwrap();
            let mut buf = vec![0f32; 960 * 2];
            let n = s.mix_into(&mut buf, 1.0);
            assert!(n > 0, "{} decoded nothing", id);
            assert!(buf.iter().all(|v| v.is_finite()), "{} produced NaN", id);
            if !def.stream {
                let all = decode_all(&op).unwrap();
                let secs = all.len() as f32 / 2.0 / RATE as f32;
                if def.duration > 0.0 {
                    assert!((secs - def.duration).abs() < 0.25, "{}: decoded {}s vs manifest {}s", id, secs, def.duration);
                }
            }
        }
        assert!(checked >= 140, "only {} active sounds", checked);
    }

    #[test]
    fn music_loops_and_mixer_outputs_signal() {
        let Some(root) = assets() else { return };
        let mut bank = SoundBank::load(Rc::new(FsIo(root))).unwrap();
        bank.music("mus_hill");
        bank.sfx("snd_jump");
        let mut mixer = Mixer::new(bank.queue.clone());
        let mut out = vec![0f32; 4800 * 2];
        let mut energy = 0.0f32;
        for _ in 0..20 {
            mixer.mix(&mut out);
            energy += out.iter().map(|v| v * v).sum::<f32>();
        }
        assert!(energy > 0.01, "silent mix");
        assert_eq!(mixer.music_id(), Some("mus_hill"));
        assert!(out.iter().all(|v| (-1.0..=1.0).contains(v)));
    }

    #[test]
    fn opus_stream_loop_wraps() {
        let Some(root) = assets() else { return };
        let bank = SoundBank::load(Rc::new(FsIo(root))).unwrap();
        let op = bank.load_opus("snd_jump").unwrap();
        let mut s = OpusStream::new(op, true).unwrap();
        let mut buf = vec![0f32; 48000 * 2 * 3];
        let n = s.mix_into(&mut buf, 1.0);
        assert_eq!(n, 48000 * 3, "looping stream must fill the entire buffer");
    }

    #[test]
    fn resampler_matches_device_rate() {
        let q: CmdQueue = Arc::new(Mutex::new(VecDeque::new()));
        let mut a = DeviceAdapter::new(Mixer::new(q), 44100);
        let mut out = vec![1.0f32; 4410 * 2];
        a.render(&mut out, 2);
        assert!(out.iter().all(|v| v.abs() < 1e-6));
        let mut mono = vec![1.0f32; 100];
        a.render(&mut mono, 1);
        assert!(mono.iter().all(|v| v.abs() < 1e-6));
    }

    #[test]
    fn music_decodes_continuously_without_dropouts() {
        let Some(root) = assets() else { return };
        let bank = SoundBank::load(Rc::new(FsIo(root))).unwrap();
        for id in ["mus_menu", "mus_hill", "mus_lobby"] {
            let op = bank.load_opus(id).unwrap();
            let mut s = OpusStream::new(op, true).unwrap();
            let mut buf = vec![0f32; 960 * 2]; // 20 ms chunks
            let mut active_chunks = 0usize;
            for _ in 0..250 {
                // 5.0 seconds
                buf.fill(0.0);
                let n = s.mix_into(&mut buf, 1.0);
                assert_eq!(n, 960, "{} short read", id);
                assert!(buf.iter().all(|v| v.is_finite()), "{} NaN", id);
                let energy: f32 = buf.iter().map(|v| v * v).sum();
                if energy > 1e-4 {
                    active_chunks += 1;
                }
            }
            assert!(active_chunks > 200, "{} had too many silent chunks ({}/250)", id, active_chunks);
        }
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_ogg_opus(b"not an ogg").is_err());
    }
}
