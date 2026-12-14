use disaster_assets::packer::{decode_rgba, write_optimal_png, Skyline, MAX_PAGE};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use disaster_assets::yy::{parse_json, Json};

const CHUNK_SIZE: u32 = 256;
const LARGE_THRESHOLD: u32 = 512;

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn sanitize_mod(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect()
}

fn collect_ext(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_ext(&p, ext, out);
        } else if p.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case(ext)) == Some(true) {
            out.push(p);
        }
    }
}

fn tokenize_idents(text: &str, counts: &mut HashMap<String, usize>) {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_alphanumeric() || b[i] == b'_' {
            let s = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            if i - s >= 3 {
                *counts.entry(text[s..i].to_string()).or_insert(0) += 1;
            }
        } else {
            i += 1;
        }
    }
}

fn walk_bg_layers(layers: &[Json], out: &mut HashMap<String, (bool, bool)>) {
    for l in layers {
        if l.get("resourceType").and_then(|v| v.as_str()) == Some("GMRBackgroundLayer") {
            if let Some(name) = l.get("spriteId").and_then(|v| v.get("name")).and_then(|v| v.as_str()) {
                let ht = l.get("htiled").and_then(|v| v.as_bool()).unwrap_or(false);
                let vt = l.get("vtiled").and_then(|v| v.as_bool()).unwrap_or(false);
                let e = out.entry(name.to_string()).or_insert((false, false));
                e.0 |= ht;
                e.1 |= vt;
            }
        }
        if let Some(sub) = l.get("layers").and_then(|v| v.as_arr()) {
            walk_bg_layers(sub, out);
        }
    }
}

struct RawSprite {
    name: String,
    module: String,
    w: u32,
    h: u32,
    origin_x: i32,
    origin_y: i32,
    fps: f32,
    collision_kind: u8,
    bbox_mode: u8,
    bbox: [i32; 4], // [left, top, right, bottom]
    htiled: bool,
    vtiled: bool,
    frame_paths: Vec<PathBuf>,
}

#[derive(Serialize)]
struct Manifest {
    version: u32,
    max_texture_size: u32,
    modules: BTreeMap<String, ModuleInfo>,
    sprites: BTreeMap<String, SpriteEntry>,
    unused_sprites: Vec<String>,
}

#[derive(Serialize)]
struct ModuleInfo {
    kind: String,
    textures: Vec<TextureInfo>,
    vram_bytes: u64,
    disk_bytes: u64,
}

#[derive(Serialize)]
struct TextureInfo {
    path: String,
    width: u32,
    height: u32,
    tiled_x: bool,
    tiled_y: bool,
    indexed: bool,
    bytes: u64,
}

#[derive(Serialize)]
struct SpriteEntry {
    module: String,
    width: u32,
    height: u32,
    origin_x: i32,
    origin_y: i32,
    fps: f32,
    collision_kind: u8,
    bbox_mode: u8,
    bbox: [i32; 4],
    mask: Option<String>,
    frames: Vec<Vec<PieceRef>>,
}

#[derive(Serialize, Clone)]
struct PieceRef {
    tex: u32, // index into module.textures
    sx: u32,
    sy: u32,
    w: u32,
    h: u32,
    dx: u32,
    dy: u32,
}

struct UniquePiece {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

fn crop_rect(rgba: &[u8], img_w: u32, rx: u32, ry: u32, rw: u32, rh: u32) -> Vec<u8> {
    let mut out = vec![0u8; (rw * rh * 4) as usize];
    for y in 0..rh {
        let src_off = (((ry + y) * img_w + rx) * 4) as usize;
        let dst_off = ((y * rw) * 4) as usize;
        let row = &rgba[src_off..src_off + (rw * 4) as usize];
        for (i, px) in row.chunks_exact(4).enumerate() {
            if px[3] != 0 {
                let d = dst_off + i * 4;
                out[d..d + 4].copy_from_slice(px);
            }
        }
    }
    out
}

fn tight_bbox(rgba: &[u8], img_w: u32, rx: u32, ry: u32, rw: u32, rh: u32) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = rw;
    let mut min_y = rh;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut any = false;
    for y in 0..rh {
        let row_start = (((ry + y) * img_w + rx) * 4) as usize;
        for x in 0..rw {
            if rgba[row_start + (x * 4 + 3) as usize] > 0 {
                any = true;
                if x < min_x { min_x = x; }
                if x > max_x { max_x = x; }
                if y < min_y { min_y = y; }
                if y > max_y { max_y = y; }
            }
        }
    }
    if !any {
        None
    } else {
        Some((rx + min_x, ry + min_y, max_x - min_x + 1, max_y - min_y + 1))
    }
}

fn write_bitmask(path: &Path, w: u32, h: u32, frames_rgba: &[Vec<u8>]) -> Result<u64, String> {
    let pixels_per_frame = (w as usize) * (h as usize);
    let words_per_frame = (pixels_per_frame + 63) / 64;
    let mut out = Vec::with_capacity(16 + frames_rgba.len() * words_per_frame * 8);
    out.extend_from_slice(b"DMSK");
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&(frames_rgba.len() as u32).to_le_bytes());

    for rgba in frames_rgba {
        let mut words = vec![0u64; words_per_frame];
        for (idx, px) in rgba.chunks_exact(4).enumerate() {
            if px[3] > 0 {
                words[idx >> 6] |= 1u64 << (idx & 63);
            }
        }
        for word in words {
            out.extend_from_slice(&word.to_le_bytes());
        }
    }
    fs::write(path, &out).map_err(|e| e.to_string())?;
    Ok(out.len() as u64)
}

fn main() {
    let proj = Path::new("/storage/emulated/0/Download/Disaster_Test/kaynak/disaster2d-oss-main");
    let out_root = Path::new("/storage/emulated/0/Download/Disaster_Test/optimized_sprites");
    let mods_root = out_root.join("modules");
    let masks_root = out_root.join("masks");

    let _ = fs::remove_dir_all(out_root);
    fs::create_dir_all(&mods_root).unwrap();
    fs::create_dir_all(&masks_root).unwrap();

    // 1. dedup_map.tsv
    let mut dedup: HashMap<String, String> = HashMap::new();
    for line in fs::read_to_string(proj.join("dedup_map.tsv")).unwrap().lines() {
        if let Some((a, b)) = line.split_once('\t') {
            dedup.insert(a.to_string(), b.to_string());
        }
    }

    // 2. Referans ve BackgroundLayer taramasi
    let mut ref_counts: HashMap<String, usize> = HashMap::new();
    let mut bg_tiled: HashMap<String, (bool, bool)> = HashMap::new();

    for sub in ["scripts", "objects", "rooms"] {
        let mut files = Vec::new();
        collect_ext(&proj.join(sub), "gml", &mut files);
        for f in files {
            if let Ok(t) = fs::read_to_string(&f) { tokenize_idents(&t, &mut ref_counts); }
        }
    }
    let mut room_yys = Vec::new();
    collect_ext(&proj.join("rooms"), "yy", &mut room_yys);
    for f in room_yys {
        if let Ok(t) = fs::read_to_string(&f) {
            tokenize_idents(&t, &mut ref_counts);
            if let Ok(j) = parse_json(&t) {
                if let Some(layers) = j.get("layers").and_then(|v| v.as_arr()) {
                    walk_bg_layers(layers, &mut bg_tiled);
                }
            }
        }
    }
    let mut obj_yys = Vec::new();
    collect_ext(&proj.join("objects"), "yy", &mut obj_yys);
    for f in obj_yys {
        if let Ok(t) = fs::read_to_string(&f) { tokenize_idents(&t, &mut ref_counts); }
    }

    // 3. 895 Sprite .yy yukle ve modullere ayir
    let mut by_module: BTreeMap<String, Vec<RawSprite>> = BTreeMap::new();
    let mut unused_sprites: Vec<String> = Vec::new();

    let mut dirs: Vec<_> = fs::read_dir(proj.join("sprites"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .collect();
    dirs.sort_by_key(|e| e.file_name());

    let mut orig_raw_vram_active: u64 = 0;

    for d in dirs {
        let name = d.file_name().to_string_lossy().to_string();
        let yy_txt = fs::read_to_string(d.path().join(format!("{}.yy", name))).unwrap();
        let j = parse_json(&yy_txt).unwrap();

        let refs = *ref_counts.get(&name).unwrap_or(&0);
        if refs == 0 || name == "spr_weed_testiles" {
            unused_sprites.push(name);
            continue;
        }

        let w = j.get("width").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
        let h = j.get("height").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
        let tg = j.get("textureGroupId").and_then(|v| v.get("name")).and_then(|v| v.as_str()).unwrap_or("Default");
        let parent = j.get("parent").and_then(|v| v.get("path")).and_then(|v| v.as_str()).unwrap_or("");
        let seq = j.get("sequence");
        let origin_x = seq.and_then(|s| s.get("xorigin")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let origin_y = seq.and_then(|s| s.get("yorigin")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let fps = seq.and_then(|s| s.get("playbackSpeed")).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
        let collision_kind = j.get("collisionKind").and_then(|v| v.as_i64()).unwrap_or(1) as u8;
        let bbox_mode = j.get("bboxMode").and_then(|v| v.as_i64()).unwrap_or(0) as u8;
        let bbox = [
            j.get("bbox_left").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            j.get("bbox_top").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            j.get("bbox_right").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            j.get("bbox_bottom").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
        ];

        let (htiled, vtiled) = bg_tiled.get(&name).copied().unwrap_or((false, false));

        let module = if parent.contains("Main Menu/Gifs") {
            format!("menu_gif_{}", sanitize_mod(&name))
        } else if tg == "Game" || tg == "Default" {
            "core".to_string()
        } else if tg == "Menus" {
            "menus".to_string()
        } else {
            format!("zone_{}", sanitize_mod(tg))
        };

        let mut frame_paths = Vec::new();
        let mut uniq_files: HashSet<PathBuf> = HashSet::new();
        if let Some(arr) = j.get("frames").and_then(|v| v.as_arr()) {
            for f in arr {
                let fid = f.get("name").and_then(|v| v.as_str()).unwrap();
                let rel = format!("sprites/{}/{}.png", name, fid);
                let actual = if proj.join(&rel).exists() {
                    proj.join(&rel)
                } else {
                    proj.join(dedup.get(&rel).expect("eksik dedup"))
                };
                uniq_files.insert(actual.clone());
                frame_paths.push(actual);
            }
        }
        orig_raw_vram_active += (w as u64) * (h as u64) * (uniq_files.len() as u64) * 4;

        by_module.entry(module.clone()).or_default().push(RawSprite {
            name,
            module,
            w,
            h,
            origin_x,
            origin_y,
            fps,
            collision_kind,
            bbox_mode,
            bbox,
            htiled,
            vtiled,
            frame_paths,
        });
    }

    // 4. Modulleri tek tek paketle + piksel-piksel dogrula
    let mut manifest_modules: BTreeMap<String, ModuleInfo> = BTreeMap::new();
    let mut manifest_sprites: BTreeMap<String, SpriteEntry> = BTreeMap::new();

    let mut total_verified_frames = 0usize;
    let mut total_pixel_errors = 0usize;
    let mut total_masks = 0usize;
    let mut total_mask_bytes = 0u64;
    let mut max_tex_w = 0u32;
    let mut max_tex_h = 0u32;
    let mut indexed_pages = 0usize;
    let mut rgba_pages = 0usize;

    let mod_count = by_module.len();
    for (mod_idx, (mod_name, sprites)) in by_module.into_iter().enumerate() {
        let mod_dir = mods_root.join(&mod_name);
        fs::create_dir_all(&mod_dir).unwrap();

        let mut textures: Vec<TextureInfo> = Vec::new();
        let mut unique_pieces: Vec<UniquePiece> = Vec::new();
        let mut piece_dedup: HashMap<(u32, u32, u64), Vec<usize>> = HashMap::new();
        let mut bg_dedup: HashMap<(u32, u32, bool, bool, u64), Vec<(u32, Vec<u8>)>> = HashMap::new();

        enum Pending {
            Direct(PieceRef),
            Atlas { uid: usize, dx: u32, dy: u32, w: u32, h: u32 },
        }

        let mut pending_sprites: Vec<(RawSprite, Option<String>, Vec<Vec<Pending>>)> = Vec::new();

        for spr in sprites {
            let mut mask_rel: Option<String> = None;
            let mut mask_frames: Vec<Vec<u8>> = Vec::new();
            let need_mask = spr.collision_kind == 0 || spr.collision_kind == 4;

            let mut spr_frames_pending: Vec<Vec<Pending>> = Vec::with_capacity(spr.frame_paths.len());
            let mut frame_rgba_cache: HashMap<PathBuf, Vec<u8>> = HashMap::new();

            for fp in &spr.frame_paths {
                let rgba = if let Some(cached) = frame_rgba_cache.get(fp) {
                    cached.clone()
                } else {
                    let (dw, dh, data) = decode_rgba(fp).unwrap();
                    assert_eq!((dw, dh), (spr.w, spr.h));
                    frame_rgba_cache.insert(fp.clone(), data.clone());
                    data
                };

                if need_mask {
                    mask_frames.push(rgba.clone());
                }

                let mut f_pieces = Vec::new();

                if spr.htiled || spr.vtiled {
                    let (crop_x, crop_y, crop_w, crop_h) = if spr.htiled && !spr.vtiled {
                        if let Some((_, ty, _, th)) = tight_bbox(&rgba, spr.w, 0, 0, spr.w, spr.h) {
                            (0, ty, spr.w, th)
                        } else {
                            (0, 0, 0, 0)
                        }
                    } else if !spr.htiled && spr.vtiled {
                        if let Some((tx, _, tw, _)) = tight_bbox(&rgba, spr.w, 0, 0, spr.w, spr.h) {
                            (tx, 0, tw, spr.h)
                        } else {
                            (0, 0, 0, 0)
                        }
                    } else {
                        (0, 0, spr.w, spr.h)
                    };

                    if crop_w > 0 && crop_h > 0 {
                        let mut sy = 0u32;
                        while sy < crop_h {
                            let sh = (crop_h - sy).min(MAX_PAGE);
                            let mut sx = 0u32;
                            while sx < crop_w {
                                let sw = (crop_w - sx).min(MAX_PAGE);
                                let strip = crop_rect(&rgba, spr.w, crop_x + sx, crop_y + sy, sw, sh);
                                let hash = fnv1a(&strip);
                                let key = (sw, sh, spr.htiled, spr.vtiled, hash);

                                let existing = bg_dedup
                                    .get(&key)
                                    .and_then(|v| v.iter().find(|(_, b)| *b == strip).map(|(id, _)| *id));

                                let tex_id = if let Some(id) = existing {
                                    id
                                } else {
                                    let id = textures.len() as u32;
                                    let fname = format!("bg_{}.png", id);
                                    let fpath = mod_dir.join(&fname);
                                    let (is_idx, bytes) = write_optimal_png(&fpath, sw, sh, &strip).unwrap();
                                    if is_idx { indexed_pages += 1; } else { rgba_pages += 1; }
                                    max_tex_w = max_tex_w.max(sw);
                                    max_tex_h = max_tex_h.max(sh);
                                    textures.push(TextureInfo {
                                        path: format!("modules/{}/{}", mod_name, fname),
                                        width: sw,
                                        height: sh,
                                        tiled_x: spr.htiled,
                                        tiled_y: spr.vtiled,
                                        indexed: is_idx,
                                        bytes,
                                    });
                                    bg_dedup.entry(key).or_default().push((id, strip));
                                    id
                                };

                                f_pieces.push(Pending::Direct(PieceRef {
                                    tex: tex_id,
                                    sx: 0,
                                    sy: 0,
                                    w: sw,
                                    h: sh,
                                    dx: crop_x + sx,
                                    dy: crop_y + sy,
                                }));
                                sx += MAX_PAGE;
                            }
                            sy += MAX_PAGE;
                        }
                    }
                } else {
                    let mut regions: Vec<(u32, u32, u32, u32)> = Vec::new();
                    if spr.w > LARGE_THRESHOLD || spr.h > LARGE_THRESHOLD {
                        let mut cy = 0u32;
                        while cy < spr.h {
                            let ch = (spr.h - cy).min(CHUNK_SIZE);
                            let mut cx = 0u32;
                            while cx < spr.w {
                                let cw = (spr.w - cx).min(CHUNK_SIZE);
                                if let Some(tb) = tight_bbox(&rgba, spr.w, cx, cy, cw, ch) {
                                    regions.push(tb);
                                }
                                cx += CHUNK_SIZE;
                            }
                            cy += CHUNK_SIZE;
                        }
                    } else if let Some(tb) = tight_bbox(&rgba, spr.w, 0, 0, spr.w, spr.h) {
                        regions.push(tb);
                    }

                    for (rx, ry, rw, rh) in regions {
                        let crop = crop_rect(&rgba, spr.w, rx, ry, rw, rh);
                        let hash = fnv1a(&crop);
                        let key = (rw, rh, hash);
                        let found = piece_dedup.get(&key).and_then(|cands| {
                            cands.iter().copied().find(|&uid| unique_pieces[uid].rgba == crop)
                        });
                        let uid = if let Some(id) = found {
                            id
                        } else {
                            let id = unique_pieces.len();
                            unique_pieces.push(UniquePiece { w: rw, h: rh, rgba: crop });
                            piece_dedup.entry(key).or_default().push(id);
                            id
                        };
                        f_pieces.push(Pending::Atlas { uid, dx: rx, dy: ry, w: rw, h: rh });
                    }
                }

                spr_frames_pending.push(f_pieces);
            }

            if need_mask {
                let mname = format!("{}.mask", spr.name);
                let mbytes = write_bitmask(&masks_root.join(&mname), spr.w, spr.h, &mask_frames).unwrap();
                total_masks += 1;
                total_mask_bytes += mbytes;
                mask_rel = Some(format!("masks/{}", mname));
            }

            pending_sprites.push((spr, mask_rel, spr_frames_pending));
        }

        // Atlas parcalarini yukseklige gore azalan sirala ve <=2048x2048 sayfalara paketle
        let mut order: Vec<usize> = (0..unique_pieces.len()).collect();
        order.sort_by(|&a, &b| {
            unique_pieces[b]
                .h
                .cmp(&unique_pieces[a].h)
                .then_with(|| unique_pieces[b].w.cmp(&unique_pieces[a].w))
        });

        struct PageBuild {
            sky: Skyline,
            placements: Vec<(usize, u32, u32)>,
        }
        let mut pages: Vec<PageBuild> = Vec::new();
        let mut uid_loc: Vec<(u32, u32, u32)> = vec![(0, 0, 0); unique_pieces.len()];

        for uid in order {
            let pw = unique_pieces[uid].w + 2;
            let ph = unique_pieces[uid].h + 2;
            let mut placed = None;
            for (pi, page) in pages.iter_mut().enumerate() {
                if let Some((px, py)) = page.sky.insert(pw, ph) {
                    page.placements.push((uid, px + 1, py + 1));
                    placed = Some((pi, px + 1, py + 1));
                    break;
                }
            }
            if placed.is_none() {
                let mut page = PageBuild { sky: Skyline::new(MAX_PAGE, MAX_PAGE), placements: Vec::new() };
                let (px, py) = page.sky.insert(pw, ph).expect("2048 sinirina sigmadi");
                page.placements.push((uid, px + 1, py + 1));
                let pi = pages.len();
                pages.push(page);
                placed = Some((pi, px + 1, py + 1));
            }
            let (pi, sx, sy) = placed.unwrap();
            uid_loc[uid] = (pi as u32, sx, sy);
        }

        let base_tex_idx = textures.len() as u32;
        for (pi, page) in pages.iter().enumerate() {
            let pw = ((page.sky.used_w + 3) & !3).clamp(4, MAX_PAGE);
            let ph = ((page.sky.used_h + 3) & !3).clamp(4, MAX_PAGE);
            let mut canvas = vec![0u8; (pw * ph * 4) as usize];

            for &(uid, sx, sy) in &page.placements {
                let p = &unique_pieces[uid];
                for y in 0..p.h {
                    let src = (y * p.w * 4) as usize;
                    let dst = (((sy + y) * pw + sx) * 4) as usize;
                    canvas[dst..dst + (p.w * 4) as usize]
                        .copy_from_slice(&p.rgba[src..src + (p.w * 4) as usize]);
                }
            }

            let fname = format!("atlas_{}.png", pi);
            let fpath = mod_dir.join(&fname);
            let (is_idx, bytes) = write_optimal_png(&fpath, pw, ph, &canvas).unwrap();
            if is_idx { indexed_pages += 1; } else { rgba_pages += 1; }
            max_tex_w = max_tex_w.max(pw);
            max_tex_h = max_tex_h.max(ph);

            textures.push(TextureInfo {
                path: format!("modules/{}/{}", mod_name, fname),
                width: pw,
                height: ph,
                tiled_x: false,
                tiled_y: false,
                indexed: is_idx,
                bytes,
            });
        }

        drop(unique_pieces);
        drop(piece_dedup);
        drop(bg_dedup);

        let decoded_pages: Vec<(u32, u32, Vec<u8>)> = textures
            .iter()
            .map(|t| decode_rgba(&out_root.join(&t.path)).unwrap())
            .collect();

        let mut mod_err = 0usize;
        for (spr, mask_rel, frames_pend) in pending_sprites {
            let mut final_frames: Vec<Vec<PieceRef>> = Vec::with_capacity(frames_pend.len());
            for (fi, f_pend) in frames_pend.into_iter().enumerate() {
                let mut f_refs = Vec::with_capacity(f_pend.len());
                for item in f_pend {
                    match item {
                        Pending::Direct(pr) => f_refs.push(pr),
                        Pending::Atlas { uid, dx, dy, w, h } => {
                            let (pi, sx, sy) = uid_loc[uid];
                            f_refs.push(PieceRef { tex: base_tex_idx + pi, sx, sy, w, h, dx, dy });
                        }
                    }
                }

                let mut recon = vec![0u8; (spr.w * spr.h * 4) as usize];
                for pr in &f_refs {
                    let (tw, _, ref tdata) = decoded_pages[pr.tex as usize];
                    for y in 0..pr.h {
                        let s = (((pr.sy + y) * tw + pr.sx) * 4) as usize;
                        let d = (((pr.dy + y) * spr.w + pr.dx) * 4) as usize;
                        recon[d..d + (pr.w * 4) as usize]
                            .copy_from_slice(&tdata[s..s + (pr.w * 4) as usize]);
                    }
                }

                let (_, _, orig) = decode_rgba(&spr.frame_paths[fi]).unwrap();
                let mut mismatch = false;
                for (o, r) in orig.chunks_exact(4).zip(recon.chunks_exact(4)) {
                    if o[3] == 0 {
                        if r[3] != 0 { mismatch = true; break; }
                    } else if o != r {
                        mismatch = true;
                        break;
                    }
                }
                if mismatch {
                    eprintln!("  [PIKSEL HATASI] {} kare {}", spr.name, fi);
                    mod_err += 1;
                    total_pixel_errors += 1;
                }
                total_verified_frames += 1;
                final_frames.push(f_refs);
            }

            manifest_sprites.insert(
                spr.name,
                SpriteEntry {
                    module: spr.module,
                    width: spr.w,
                    height: spr.h,
                    origin_x: spr.origin_x,
                    origin_y: spr.origin_y,
                    fps: spr.fps,
                    collision_kind: spr.collision_kind,
                    bbox_mode: spr.bbox_mode,
                    bbox: spr.bbox,
                    mask: mask_rel,
                    frames: final_frames,
                },
            );
        }

        let vram_bytes: u64 = textures.iter().map(|t| (t.width as u64) * (t.height as u64) * 4).sum();
        let disk_bytes: u64 = textures.iter().map(|t| t.bytes).sum();
        let kind = if mod_name.starts_with("menu_gif_") {
            "lazy_gif"
        } else if mod_name == "core" {
            "core"
        } else if mod_name == "menus" {
            "menu"
        } else {
            "zone"
        };

        manifest_modules.insert(
            mod_name.clone(),
            ModuleInfo { kind: kind.to_string(), textures, vram_bytes, disk_bytes },
        );

        if (mod_idx + 1) % 8 == 0 || mod_idx + 1 == mod_count || mod_err > 0 {
            println!(
                "[{:2}/{}] {:<26} -> VRAM: {:5.1} MB | Disk: {:5.2} MB | Hata: {}",
                mod_idx + 1,
                mod_count,
                mod_name,
                vram_bytes as f64 / 1048576.0,
                disk_bytes as f64 / 1048576.0,
                mod_err
            );
        }
    }

    // 5. Manifest yaz + ozet tablo
    let total_vram: u64 = manifest_modules.values().map(|m| m.vram_bytes).sum();
    let total_disk: u64 = manifest_modules.values().map(|m| m.disk_bytes).sum();
    let core_vram = manifest_modules.get("core").map(|m| m.vram_bytes).unwrap_or(0);
    let max_zone = manifest_modules
        .iter()
        .filter(|(_, m)| m.kind == "zone")
        .max_by_key(|(_, m)| m.vram_bytes)
        .map(|(k, m)| (k.clone(), m.vram_bytes))
        .unwrap_or(("yok".into(), 0));
    let gif_vram: u64 = manifest_modules
        .iter()
        .filter(|(_, m)| m.kind == "lazy_gif")
        .map(|(_, m)| m.vram_bytes)
        .sum();
    let max_gif = manifest_modules
        .iter()
        .filter(|(_, m)| m.kind == "lazy_gif")
        .map(|(_, m)| m.vram_bytes)
        .max()
        .unwrap_or(0);

    let manifest = Manifest {
        version: 1,
        max_texture_size: MAX_PAGE,
        modules: manifest_modules,
        sprites: manifest_sprites,
        unused_sprites,
    };
    let mjson = serde_json::to_string_pretty(&manifest).unwrap();
    fs::write(out_root.join("sprite_manifest.json"), &mjson).unwrap();

    println!("\n================ MODULER GORSEL PAKETLEME OZETI ================");
    println!("Aktif Sprite / Unused         : {} / {}", manifest.sprites.len(), manifest.unused_sprites.len());
    println!("Piksel-Piksel Dogrulanan Kare : {} (Piksel Hatasi: {})", total_verified_frames, total_pixel_errors);
    println!("En Buyuk Doku Boyutu          : {}x{} (Limit: {}x{})", max_tex_w, max_tex_h, MAX_PAGE, MAX_PAGE);
    println!("PNG Sayfalari                 : {} Indexed (<=256 renk) + {} RGBA8", indexed_pages, rgba_pages);
    println!("1-bit Carpisma Maskeleri      : {} dosya ({:.2} MB RAM)", total_masks, total_mask_bytes as f64 / 1048576.0);
    println!("Ham Disk (58.79 MB) -> Yeni   : {:.2} MB (+ {:.2} MB manifest/mask)",
        total_disk as f64 / 1048576.0, (mjson.len() as u64 + total_mask_bytes) as f64 / 1048576.0);
    println!("Toplam VRAM ({:.1} MB) -> Yeni : {:.1} MB (Menu GIF haric: {:.1} MB)",
        orig_raw_vram_active as f64 / 1048576.0,
        total_vram as f64 / 1048576.0,
        (total_vram - gif_vram) as f64 / 1048576.0);
    println!("--- ANDROID 7-17 GERCEK CALISMA VRAM BUTCESI ---");
    println!("  Core (sabit)                : {:.1} MB", core_vram as f64 / 1048576.0);
    println!("  En Agir Harita ({:<16}): {:.1} MB", max_zone.0, max_zone.1 as f64 / 1048576.0);
    println!("  PIK MAC VRAM (Core + Zone)  : {:.1} MB", (core_vram + max_zone.1) as f64 / 1048576.0);
    println!("  Menu GIF Tekil Maksimum     : {:.1} MB (183 MB yerine lazy)", max_gif as f64 / 1048576.0);
    println!("Cikti klasoru                 : {}", out_root.display());
}
