use disaster_assets::packer::{decode_rgba, write_optimal_png};
use disaster_assets::yy::{parse_json, Json};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;

// ==================== OBJECTS SCHEMA ====================
#[derive(Serialize)]
struct ObjectsBundle {
    version: u32,
    tag_names: Vec<String>,
    objects: BTreeMap<String, ObjectDef>,
}

#[derive(Serialize)]
struct ObjectDef {
    id: u16,
    sprite: Option<String>,
    mask: Option<String>,
    parent: Option<String>,
    ancestors: Vec<String>,
    tag_bits: u32,
    visible: bool,
    solid: bool,
    persistent: bool,
    folder: String,
    events: Vec<String>,
}

// ==================== ROOMS SCHEMA ====================
#[derive(Serialize)]
struct RoomsIndex {
    version: u32,
    rooms: Vec<RoomSummary>,
}

#[derive(Serialize)]
struct RoomSummary {
    name: String,
    path: String,
    width: i32,
    height: i32,
    instances: usize,
    backgrounds: usize,
    assets: usize,
    tile_layers: usize,
    parallax: usize,
}

#[derive(Serialize)]
struct RoomData {
    name: String,
    width: i32,
    height: i32,
    persistent: bool,
    views: Vec<RoomView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    music: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    room_sounds: Vec<RoomSoundInit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    parallax: Vec<ParallaxEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tile_layers: Vec<TileLayerDef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    extra_spawns: Vec<ExtraSpawn>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    android_clear_fx: Vec<String>,
    #[serde(skip_serializing_if = "is_false")]
    reset_palette: bool,
    #[serde(skip_serializing_if = "is_false")]
    randomize_rng: bool,
    layers: Vec<RoomLayer>,
}

fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Serialize)]
struct RoomSoundInit {
    id: String,
    loop_audio: bool,
    initial_gain: f32,
}

#[derive(Serialize)]
struct ParallaxEntry {
    layer: String,
    px: f32,
    py: f32,
    y_offset: f32,
}

#[derive(Serialize)]
struct TileLayerDef {
    sprite: String,
    depth: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    layer_name: Option<String>,
    visible: bool,
    alpha: f32,
    y_offset: f32,
}

#[derive(Serialize)]
struct ExtraSpawn {
    object: String,
    x: f32,
    y: f32,
    depth: i32,
}

#[derive(Serialize)]
struct RoomView {
    index: u8,
    visible: bool,
    xview: i32,
    yview: i32,
    wview: i32,
    hview: i32,
    xport: i32,
    yport: i32,
    wport: i32,
    hport: i32,
}

#[derive(Serialize)]
#[serde(tag = "kind")]
enum RoomLayer {
    Background {
        name: String,
        depth: i32,
        visible: bool,
        sprite: Option<String>,
        x: f32,
        y: f32,
        hspeed: f32,
        vspeed: f32,
        htiled: bool,
        vtiled: bool,
        stretch: bool,
        colour: u32,
        fps: f32,
    },
    Asset {
        name: String,
        depth: i32,
        visible: bool,
        assets: Vec<RoomGraphic>,
    },
    Instance {
        name: String,
        depth: i32,
        visible: bool,
        instances: Vec<RoomInstance>,
    },
}

#[derive(Serialize)]
struct RoomGraphic {
    name: String,
    sprite: Option<String>,
    x: f32,
    y: f32,
    scale_x: f32,
    scale_y: f32,
    rotation: f32,
    colour: u32,
    frame_index: f32,
    anim_speed: f32,
}

#[derive(Serialize)]
struct RoomInstance {
    name: String,
    object: String,
    x: f32,
    y: f32,
    scale_x: f32,
    scale_y: f32,
    rotation: f32,
    colour: u32,
    image_index: f32,
    image_speed: f32,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    props: BTreeMap<String, PropVal>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    calls: Vec<String>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(untagged)]
enum PropVal {
    Bool(bool),
    Num(f64),
    Str(String),
}

// ==================== FONT SCHEMA ====================
#[derive(Serialize)]
struct FontData {
    name: String,
    font_name: String,
    size: i32,
    ascender: i32,
    ascender_offset: i32,
    texture: String,
    texture_width: u32,
    texture_height: u32,
    glyphs: BTreeMap<u32, GlyphDef>,
}

#[derive(Serialize)]
struct GlyphDef {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    shift: i32,
    offset: i32,
}

// ==================== WGSL SHADERS ====================
const SPRITE_WGSL: &str = r#"// Auto-generated from shd_blackwhite.fsh + shd_colour.fsh
// mode: 0 = Normal, 1 = BlackWhite (shd_blackwhite), 2 = PaletteSwap (shd_colour)

struct ViewUniform {
    proj: mat4x4<f32>,
};

struct EffectUniform {
    mode: u32,
    colour_count: u32,
    _pad0: u32,
    _pad1: u32,
    pattern: array<vec4<f32>, 64>,
    replacements: array<vec4<f32>, 64>,
};

@group(0) @binding(0) var<uniform> u_view: ViewUniform;
@group(1) @binding(0) var t_sprite: texture_2d<f32>;
@group(1) @binding(1) var s_sprite: sampler;
@group(2) @binding(0) var<uniform> u_fx: EffectUniform;

struct VsIn {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) colour: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip_pos = u_view.proj * vec4<f32>(in.pos, 0.0, 1.0);
    out.uv = in.uv;
    out.colour = in.colour;
    return out;
}

fn are_equal(a: vec4<f32>, b: vec4<f32>) -> bool {
    let d = abs(a - b);
    return d.r < 0.01 && d.g < 0.01 && d.b < 0.01 && d.a < 0.01;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var colour = textureSample(t_sprite, s_sprite, in.uv);

    if (u_fx.mode == 2u) {
        let count = min(u_fx.colour_count, 64u);
        for (var i: u32 = 0u; i < count; i = i + 1u) {
            if (are_equal(colour, u_fx.pattern[i])) {
                colour = u_fx.replacements[i];
                break;
            }
        }
    }

    var final_col = in.colour * colour;

    if (u_fx.mode == 1u) {
        let brightness = dot(vec3<f32>(0.2989, 0.5870, 0.1140), final_col.rgb);
        final_col = vec4<f32>(vec3<f32>(brightness), final_col.a);
    }

    return final_col;
}
"#;

const POST_INVERSE_WGSL: &str = r#"// Auto-generated from shd_inverse.fsh
// Applied during Draw_77 over the 480x270 application surface

struct InverseUniform {
    point: vec2<f32>,   // posX - camera.x, posY - camera.y (in 480x270 space)
    scale: vec2<f32>,   // output_width / 480.0, output_height / 270.0
    radius: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

@group(0) @binding(0) var t_screen: texture_2d<f32>;
@group(0) @binding(1) var s_screen: sampler;
@group(0) @binding(2) var<uniform> u_inv: InverseUniform;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 2.0),
        vec2<f32>(2.0, 0.0),
        vec2<f32>(0.0, 0.0),
    );
    var out: VsOut;
    out.clip_pos = vec4<f32>(positions[vid], 0.0, 1.0);
    out.uv = uvs[vid];
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let screen_size = vec2<f32>(480.0, 270.0) * u_inv.scale;
    let differ = in.clip_pos.xy - (u_inv.point * u_inv.scale);
    let len = length(differ);
    let radius = vec2<f32>(u_inv.radius * u_inv.scale.x, u_inv.radius * u_inv.scale.y);

    if (len < radius.x && len < radius.y) {
        let size = vec2<f32>(
            max(len - radius.x * 0.5, 0.0) / max(radius.x, 0.0001),
            max(len - radius.y * 0.5, 0.0) / max(radius.y, 0.0001),
        ) * 10.0 * u_inv.scale;

        let pos = vec2<f32>(cos(len * 0.2) * size.x, sin(len * 0.2) * size.y) / screen_size;
        let sample = textureSample(t_screen, s_screen, in.uv + pos);
        return vec4<f32>(1.0 - sample.rgb, sample.a);
    }

    return textureSample(t_screen, s_screen, in.uv);
}
"#;

// ==================== INSTANCE CREATION CODE PARSER ====================
fn unescape_gml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut in_str = false;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                i += 1;
                out.push(chars[i]);
            } else if c == '"' {
                in_str = false;
            }
            i += 1;
        } else if c == '"' {
            in_str = true;
            out.push(c);
            i += 1;
        } else if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

fn split_gml_statements(src: &str) -> Vec<String> {
    let clean = strip_comments(src);
    let mut stmts = Vec::new();
    let mut cur = String::new();
    let mut in_str = false;
    let chars: Vec<char> = clean.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            cur.push(c);
            if c == '\\' && i + 1 < chars.len() {
                i += 1;
                cur.push(chars[i]);
            } else if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_str = true;
            cur.push(c);
            i += 1;
            continue;
        }
        if c == ';' || c == '\n' || c == '\r' {
            let trimmed = cur.trim();
            if !trimmed.is_empty() {
                stmts.push(trimmed.to_string());
            }
            cur.clear();
            i += 1;
            continue;
        }
        cur.push(c);
        i += 1;
    }
    let trimmed = cur.trim();
    if !trimmed.is_empty() {
        stmts.push(trimmed.to_string());
    }
    stmts
}

fn parse_instance_creation_code(
    src: &str,
    props: &mut BTreeMap<String, PropVal>,
    calls: &mut Vec<String>,
    unknown: &mut Vec<String>,
) {
    for stmt in split_gml_statements(src) {
        if let Some((lhs, rhs)) = stmt.split_once('=') {
            let key = lhs.trim();
            let val = rhs.trim();
            if !key.is_empty()
                && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !val.starts_with('=')
            {
                let pv = if val == "true" {
                    PropVal::Bool(true)
                } else if val == "false" {
                    PropVal::Bool(false)
                } else if val.starts_with('"') && val.ends_with('"') && val.len() >= 2 {
                    PropVal::Str(unescape_gml_string(&val[1..val.len() - 1]))
                } else if let Ok(n) = val.parse::<f64>() {
                    PropVal::Num(n)
                } else {
                    PropVal::Str(val.to_string())
                };
                props.insert(key.to_string(), pv);
                continue;
            }
        }
        if stmt.contains('(') && stmt.ends_with(')') {
            calls.push(stmt);
        } else {
            unknown.push(stmt);
        }
    }
}

// ==================== ROOM CREATION CODE PARSER ====================
fn extract_between_delims(s: &str, start_idx: usize, open: char, close: char) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut i = start_idx;
    let mut body_start = None;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' {
                i += 2;
                continue;
            } else if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_str = true;
        } else if c == open {
            if depth == 0 {
                body_start = Some(i + 1);
            }
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                let bs = body_start?;
                return Some((s[bs..i].to_string(), i + 1));
            }
        }
        i += 1;
    }
    None
}

fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            cur.push(c);
            if c == '\\' && i + 1 < chars.len() {
                i += 1;
                cur.push(chars[i]);
            } else if c == '"' {
                in_str = false;
            }
        } else {
            match c {
                '"' => { in_str = true; cur.push(c); }
                '(' | '[' => { depth += 1; cur.push(c); }
                ')' | ']' => { depth -= 1; cur.push(c); }
                ',' if depth == 0 => {
                    let t = cur.trim();
                    if !t.is_empty() { out.push(t.to_string()); }
                    cur.clear();
                }
                _ => cur.push(c),
            }
        }
        i += 1;
    }
    let t = cur.trim();
    if !t.is_empty() { out.push(t.to_string()); }
    out
}

fn unquote(s: &str) -> String {
    s.trim().trim_matches('"').to_string()
}

struct RoomCodeParsed {
    music: Option<String>,
    room_sounds: Vec<RoomSoundInit>,
    parallax: Vec<ParallaxEntry>,
    tile_layers: Vec<TileLayerDef>,
    extra_spawns: Vec<ExtraSpawn>,
    android_clear_fx: Vec<String>,
    reset_palette: bool,
    randomize_rng: bool,
}

fn parse_room_creation_code(
    rname: &str,
    src: &str,
    layer_depths: &HashMap<String, i32>,
    unknown: &mut Vec<String>,
) -> RoomCodeParsed {
    let mut out = RoomCodeParsed {
        music: None,
        room_sounds: Vec::new(),
        parallax: Vec::new(),
        tile_layers: Vec::new(),
        extra_spawns: Vec::new(),
        android_clear_fx: Vec::new(),
        reset_palette: false,
        randomize_rng: false,
    };

    let mut clean = strip_comments(src);

    // 1. global.parallax = [ ... ];
    while let Some(pos) = clean.find("global.parallax") {
        if let Some(br_off) = clean[pos..].find('[') {
            if let Some((body, end_idx)) = extract_between_delims(&clean, pos + br_off, '[', ']') {
                let mut cur = 0;
                while let Some(sub_off) = body[cur..].find('[') {
                    if let Some((entry_str, sub_end)) = extract_between_delims(&body, cur + sub_off, '[', ']') {
                        let args = split_args(&entry_str);
                        if args.len() >= 3 {
                            let layer = if let Some(q1) = args[0].find('"') {
                                let rest = &args[0][q1 + 1..];
                                rest.split('"').next().unwrap_or("").to_string()
                            } else {
                                unquote(&args[0])
                            };
                            let px = args[1].parse::<f32>().unwrap_or(0.0);
                            let py = args[2].parse::<f32>().unwrap_or(0.0);
                            let y_offset = args.get(3).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                            out.parallax.push(ParallaxEntry { layer, px, py, y_offset });
                        } else {
                            unknown.push(format!("{}: parallax [{}]", rname, entry_str));
                        }
                        cur = sub_end;
                    } else {
                        break;
                    }
                }
                let mut cut_end = end_idx;
                while cut_end < clean.len() && matches!(clean.as_bytes()[cut_end], b';' | b' ' | b'\t') {
                    cut_end += 1;
                }
                clean.replace_range(pos..cut_end, "\n");
                continue;
            }
        }
        break;
    }

    // 2. if(os_type == os_android) { layer_clear_fx(...); }
    while let Some(pos) = clean.find("if(os_type == os_android)") {
        if let Some(br_off) = clean[pos..].find('{') {
            if let Some((body, end_idx)) = extract_between_delims(&clean, pos + br_off, '{', '}') {
                for stmt in split_gml_statements(&body) {
                    if let Some(inner) = stmt.strip_prefix("layer_clear_fx(").and_then(|s| s.strip_suffix(')')) {
                        out.android_clear_fx.push(unquote(inner));
                    } else {
                        unknown.push(format!("{}: android_if '{}'", rname, stmt));
                    }
                }
                clean.replace_range(pos..end_idx, "\n");
                continue;
            }
        }
        break;
    }

    // 3. with(obj_tile) { ... } -> kaydet, tile_layers olustuktan sonra uygula
    let mut tile_overrides: Vec<(bool, i32, Option<bool>, Option<f32>)> = Vec::new();
    while let Some(pos) = clean.find("with(obj_tile)") {
        if let Some(br_off) = clean[pos..].find('{') {
            if let Some((body, end_idx)) = extract_between_delims(&clean, pos + br_off, '{', '}') {
                let b = body.trim();
                let mut target_depth: Option<i32> = None;
                let mut vis_override: Option<bool> = None;
                let mut alpha_override: Option<f32> = None;

                if let Some(eq_p) = b.find("depth ==") {
                    let rest = b[eq_p + 8..].trim_start();
                    let num_s: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
                    target_depth = num_s.parse::<i32>().ok();
                } else if let Some(neq_p) = b.find("depth !=") {
                    let rest = b[neq_p + 8..].trim_start();
                    let num_s: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
                    target_depth = num_s.parse::<i32>().ok();
                }

                if b.contains("isVis = false") { vis_override = Some(false); }
                if b.contains("isVis = true") { vis_override = Some(true); }
                if let Some(ap) = b.find("image_alpha =") {
                    let rest = b[ap + 13..].trim_start();
                    let num_s: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
                    alpha_override = num_s.parse::<f32>().ok();
                }

                if let Some(d) = target_depth {
                    tile_overrides.push((true, d, vis_override, alpha_override));
                } else {
                    unknown.push(format!("{}: with(obj_tile) '{}'", rname, b));
                }

                clean.replace_range(pos..end_idx, "\n");
                continue;
            }
        }
        break;
    }

    // 4. Kalan tek satirlik komutlar
    for stmt in split_gml_statements(&clean) {
        if let Some(inner) = stmt.strip_prefix("scr_play_music(").and_then(|s| s.strip_suffix(')')) {
            out.music = Some(inner.trim().to_string());
        } else if let Some(inner) = stmt.strip_prefix("scr_level_split(").and_then(|s| s.strip_suffix(')')) {
            let args = split_args(inner);
            if args.len() >= 2 {
                let sprite = args[0].clone();
                let depth = args[1].parse::<i32>().unwrap_or(0);
                let visible = args.get(2).map(|v| v != "false").unwrap_or(true);
                let y_offset = args.get(3).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                out.tile_layers.push(TileLayerDef {
                    sprite,
                    depth,
                    layer_name: None,
                    visible,
                    alpha: 1.0,
                    y_offset,
                });
            } else {
                unknown.push(format!("{}: {}", rname, stmt));
            }
        } else if let Some(inner) = stmt.strip_prefix("scr_level_splitl(").and_then(|s| s.strip_suffix(')')) {
            let args = split_args(inner);
            if args.len() >= 2 {
                let sprite = args[0].clone();
                let lname = unquote(&args[1]);
                let depth = *layer_depths.get(&lname).unwrap_or(&0);
                let visible = args.get(2).map(|v| v != "false").unwrap_or(true);
                let y_offset = args.get(3).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                out.tile_layers.push(TileLayerDef {
                    sprite,
                    depth,
                    layer_name: Some(lname),
                    visible,
                    alpha: 1.0,
                    y_offset,
                });
            } else {
                unknown.push(format!("{}: {}", rname, stmt));
            }
        } else if let Some(inner) = stmt.strip_prefix("audio_play_sound(").and_then(|s| s.strip_suffix(')')) {
            let args = split_args(inner);
            if args.len() >= 3 {
                out.room_sounds.push(RoomSoundInit {
                    id: args[0].clone(),
                    loop_audio: args[2] == "true",
                    initial_gain: 1.0,
                });
            } else {
                unknown.push(format!("{}: {}", rname, stmt));
            }
        } else if let Some(inner) = stmt.strip_prefix("audio_sound_gain(").and_then(|s| s.strip_suffix(')')) {
            let args = split_args(inner);
            if args.len() >= 2 {
                let gain = args[1].parse::<f32>().unwrap_or(1.0);
                if let Some(s) = out.room_sounds.iter_mut().find(|x| x.id == args[0]) {
                    s.initial_gain = gain;
                }
            }
        } else if let Some(inner) = stmt.strip_prefix("instance_create_depth(").and_then(|s| s.strip_suffix(')')) {
            let args = split_args(inner);
            if args.len() >= 4 {
                out.extra_spawns.push(ExtraSpawn {
                    x: args[0].parse::<f32>().unwrap_or(0.0),
                    y: args[1].parse::<f32>().unwrap_or(0.0),
                    depth: args[2].parse::<i32>().unwrap_or(0),
                    object: args[3].clone(),
                });
            } else {
                unknown.push(format!("{}: {}", rname, stmt));
            }
        } else if stmt.starts_with("global.palleteFrom") || stmt.starts_with("global.palleteTo") {
            out.reset_palette = true;
        } else if stmt == "randomize()" {
            out.randomize_rng = true;
        } else {
            unknown.push(format!("{}: {}", rname, stmt));
        }
    }

    // 5. with(obj_tile) kurallarini uygula
    for (_, d, vis_o, alpha_o) in tile_overrides {
        for tl in &mut out.tile_layers {
            if tl.depth == d {
                if let Some(v) = vis_o { tl.visible = v; }
                if let Some(a) = alpha_o { tl.alpha = a; }
            }
        }
    }

    out
}

fn event_label(ev_type: i64, ev_num: i64) -> String {
    let prefix = match ev_type {
        0 => "Create",
        1 => "Destroy",
        2 => "Alarm",
        3 => "Step",
        4 => "Collision",
        5 => "Keyboard",
        6 => "Mouse",
        7 => "Other",
        8 => "Draw",
        9 => "KeyPress",
        10 => "KeyRelease",
        12 => "CleanUp",
        _ => "Event",
    };
    format!("{}_{}", prefix, ev_num)
}

fn clean_folder(path: &str, prefix: &str) -> String {
    if let Some(rest) = path.strip_prefix(prefix) {
        rest.strip_suffix(".yy").unwrap_or(rest).to_string()
    } else {
        "(kok)".to_string()
    }
}

fn collect_layers(
    layers: &[Json],
    room_dir: &Path,
    used_cc_files: &mut HashSet<String>,
    unknown_cc: &mut Vec<String>,
    layer_depths: &mut HashMap<String, i32>,
    out: &mut Vec<RoomLayer>,
) {
    for l in layers {
        let rtype = l.get("resourceType").and_then(|v| v.as_str()).unwrap_or("");
        let name = l.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let depth = l.get("depth").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let visible = l.get("visible").and_then(|v| v.as_bool()).unwrap_or(true);
        layer_depths.insert(name.clone(), depth);

        match rtype {
            "GMRBackgroundLayer" => {
                let sprite = l
                    .get("spriteId")
                    .and_then(|v| v.get("name"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                out.push(RoomLayer::Background {
                    name,
                    depth,
                    visible,
                    sprite,
                    x: l.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    y: l.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    hspeed: l.get("hspeed").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    vspeed: l.get("vspeed").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    htiled: l.get("htiled").and_then(|v| v.as_bool()).unwrap_or(false),
                    vtiled: l.get("vtiled").and_then(|v| v.as_bool()).unwrap_or(false),
                    stretch: l.get("stretch").and_then(|v| v.as_bool()).unwrap_or(false),
                    colour: l.get("colour").and_then(|v| v.as_u64()).unwrap_or(0xFFFF_FFFF) as u32,
                    fps: l.get("animationFPS").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                });
            }
            "GMRAssetLayer" => {
                let mut assets = Vec::new();
                if let Some(arr) = l.get("assets").and_then(|v| v.as_arr()) {
                    for a in arr {
                        assets.push(RoomGraphic {
                            name: a.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                            sprite: a
                                .get("spriteId")
                                .and_then(|v| v.get("name"))
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string()),
                            x: a.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                            y: a.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                            scale_x: a.get("scaleX").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32,
                            scale_y: a.get("scaleY").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32,
                            rotation: a.get("rotation").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                            colour: a.get("colour").and_then(|v| v.as_u64()).unwrap_or(0xFFFF_FFFF) as u32,
                            frame_index: a.get("frameIndex").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                            anim_speed: a.get("animationSpeed").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32,
                        });
                    }
                }
                out.push(RoomLayer::Asset { name, depth, visible, assets });
            }
            "GMRInstanceLayer" => {
                let mut instances = Vec::new();
                if let Some(arr) = l.get("instances").and_then(|v| v.as_arr()) {
                    for inst in arr {
                        let iname = inst.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let obj = inst
                            .get("objectId")
                            .and_then(|v| v.get("name"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();

                        let mut props = BTreeMap::new();
                        let mut calls = Vec::new();

                        let cc_name = format!("InstanceCreationCode_{}.gml", iname);
                        let cc_path = room_dir.join(&cc_name);
                        if cc_path.exists() {
                            if let Ok(code) = fs::read_to_string(&cc_path) {
                                parse_instance_creation_code(&code, &mut props, &mut calls, unknown_cc);
                                used_cc_files.insert(cc_path.to_string_lossy().to_string());
                            }
                        } else if let Some(ccf) = inst.get("creationCodeFile").and_then(|v| v.as_str()) {
                            if !ccf.is_empty() {
                                if let Some(fname) = Path::new(ccf).file_name() {
                                    let p = room_dir.join(fname);
                                    if p.exists() {
                                        if let Ok(code) = fs::read_to_string(&p) {
                                            parse_instance_creation_code(&code, &mut props, &mut calls, unknown_cc);
                                            used_cc_files.insert(p.to_string_lossy().to_string());
                                        }
                                    }
                                }
                            }
                        }

                        instances.push(RoomInstance {
                            name: iname,
                            object: obj,
                            x: inst.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                            y: inst.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                            scale_x: inst.get("scaleX").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32,
                            scale_y: inst.get("scaleY").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32,
                            rotation: inst.get("rotation").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                            colour: inst.get("colour").and_then(|v| v.as_u64()).unwrap_or(0xFFFF_FFFF) as u32,
                            image_index: inst.get("imageIndex").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                            image_speed: inst.get("imageSpeed").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32,
                            props,
                            calls,
                        });
                    }
                }
                out.push(RoomLayer::Instance { name, depth, visible, instances });
            }
            _ => {}
        }

        if let Some(sub) = l.get("layers").and_then(|v| v.as_arr()) {
            collect_layers(sub, room_dir, used_cc_files, unknown_cc, layer_depths, out);
        }
    }
}

fn main() {
    let proj = Path::new("/storage/emulated/0/Download/Disaster_Test/kaynak/disaster2d-oss-main");
    let spr_manifest_path = Path::new("/storage/emulated/0/Download/Disaster_Test/optimized_sprites/sprite_manifest.json");
    let out_root = Path::new("/storage/emulated/0/Download/Disaster_Test/optimized_world");
    let rooms_out = out_root.join("rooms");
    let fonts_out = out_root.join("fonts");
    let shaders_out = out_root.join("shaders");

    let _ = fs::remove_dir_all(out_root);
    fs::create_dir_all(&rooms_out).unwrap();
    fs::create_dir_all(&fonts_out).unwrap();
    fs::create_dir_all(&shaders_out).unwrap();

    let mut known_sprites: HashSet<String> = HashSet::new();
    if let Ok(stxt) = fs::read_to_string(spr_manifest_path) {
        if let Ok(sj) = parse_json(&stxt) {
            if let Some(m) = sj.get("sprites").and_then(|v| v.as_obj()) {
                for k in m.keys() {
                    known_sprites.insert(k.clone());
                }
            }
        }
    }

    // ==================== 1. 300 OBJE ====================
    let mut obj_dirs: Vec<_> = fs::read_dir(proj.join("objects"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .collect();
    obj_dirs.sort_by_key(|e| e.file_name());

    struct RawObj {
        name: String,
        sprite: Option<String>,
        mask: Option<String>,
        parent: Option<String>,
        visible: bool,
        solid: bool,
        persistent: bool,
        folder: String,
        events: Vec<String>,
    }

    let mut raw_objs: Vec<RawObj> = Vec::new();
    let mut parent_map: HashMap<String, Option<String>> = HashMap::new();
    let mut unique_parents: BTreeSet<String> = BTreeSet::new();

    for d in &obj_dirs {
        let name = d.file_name().to_string_lossy().to_string();
        let txt = fs::read_to_string(d.path().join(format!("{}.yy", name))).unwrap();
        let j = parse_json(&txt).expect("object .yy parse hatasi");

        let sprite = j.get("spriteId").and_then(|v| v.get("name")).and_then(|v| v.as_str()).map(|s| s.to_string());
        let mask = j.get("spriteMaskId").and_then(|v| v.get("name")).and_then(|v| v.as_str()).map(|s| s.to_string());
        let parent = j.get("parentObjectId").and_then(|v| v.get("name")).and_then(|v| v.as_str()).map(|s| s.to_string());
        let visible = j.get("visible").and_then(|v| v.as_bool()).unwrap_or(true);
        let solid = j.get("solid").and_then(|v| v.as_bool()).unwrap_or(false);
        let persistent = j.get("persistent").and_then(|v| v.as_bool()).unwrap_or(false);
        let folder = clean_folder(
            j.get("parent").and_then(|v| v.get("path")).and_then(|v| v.as_str()).unwrap_or(""),
            "folders/Objects/",
        );

        let mut events = Vec::new();
        if let Some(el) = j.get("eventList").and_then(|v| v.as_arr()) {
            for ev in el {
                let et = ev.get("eventType").and_then(|v| v.as_i64()).unwrap_or(-1);
                let en = ev.get("eventNum").and_then(|v| v.as_i64()).unwrap_or(0);
                events.push(event_label(et, en));
            }
        }
        events.sort();

        if let Some(ref p) = parent {
            unique_parents.insert(p.clone());
        }
        parent_map.insert(name.clone(), parent.clone());

        raw_objs.push(RawObj { name, sprite, mask, parent, visible, solid, persistent, folder, events });
    }

    let tag_names: Vec<String> = unique_parents.into_iter().collect();
    assert!(tag_names.len() <= 32, "32'den fazla parent tag var!");
    let tag_idx: HashMap<String, u32> = tag_names
        .iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), 1u32 << i))
        .collect();

    let mut objects_map: BTreeMap<String, ObjectDef> = BTreeMap::new();
    let mut missing_obj_sprites = 0usize;

    for (idx, ro) in raw_objs.into_iter().enumerate() {
        if let Some(ref s) = ro.sprite {
            if !known_sprites.is_empty() && !known_sprites.contains(s) {
                missing_obj_sprites += 1;
            }
        }
        let mut ancestors = Vec::new();
        let mut tag_bits: u32 = tag_idx.get(&ro.name).copied().unwrap_or(0);
        let mut cur = ro.parent.clone();
        let mut guard = 0;
        while let Some(p) = cur {
            guard += 1;
            assert!(guard < 32, "Parent dongusu: {}", ro.name);
            if let Some(&bit) = tag_idx.get(&p) {
                tag_bits |= bit;
            }
            ancestors.push(p.clone());
            cur = parent_map.get(&p).cloned().flatten();
        }

        objects_map.insert(
            ro.name,
            ObjectDef {
                id: idx as u16,
                sprite: ro.sprite,
                mask: ro.mask,
                parent: ro.parent,
                ancestors,
                tag_bits,
                visible: ro.visible,
                solid: ro.solid,
                persistent: ro.persistent,
                folder: ro.folder,
                events: ro.events,
            },
        );
    }

    let obj_bundle = ObjectsBundle { version: 1, tag_names: tag_names.clone(), objects: objects_map };
    fs::write(out_root.join("objects.json"), serde_json::to_string_pretty(&obj_bundle).unwrap()).unwrap();

    // ==================== 2. 30 HARITA + PARALLAX + TILE LAYERS ====================
    let mut room_dirs: Vec<_> = fs::read_dir(proj.join("rooms"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .collect();
    room_dirs.sort_by_key(|e| e.file_name());

    let mut all_disk_cc: HashSet<String> = HashSet::new();
    let mut used_cc_files: HashSet<String> = HashSet::new();
    let mut unknown_cc: Vec<String> = Vec::new();
    let mut room_summaries: Vec<RoomSummary> = Vec::new();
    let mut total_instances = 0usize;
    let mut total_bgs = 0usize;
    let mut total_assets = 0usize;
    let mut total_tiles = 0usize;
    let mut total_parallax = 0usize;
    let mut missing_refs = 0usize;
    let mut rooms_total_bytes = 0u64;

    for rd in &room_dirs {
        let rname = rd.file_name().to_string_lossy().to_string();
        for f in fs::read_dir(rd.path()).unwrap().flatten() {
            let p = f.path();
            if p.extension().and_then(|s| s.to_str()) == Some("gml") {
                all_disk_cc.insert(p.to_string_lossy().to_string());
            }
        }

        let txt = fs::read_to_string(rd.path().join(format!("{}.yy", rname))).unwrap();
        let j = parse_json(&txt).expect("room .yy parse hatasi");

        let rs = j.get("roomSettings");
        let width = rs.and_then(|r| r.get("Width")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let height = rs.and_then(|r| r.get("Height")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let persistent = rs.and_then(|r| r.get("persistent")).and_then(|v| v.as_bool()).unwrap_or(false);

        let mut views = Vec::new();
        if let Some(vs) = j.get("views").and_then(|v| v.as_arr()) {
            for (vi, v) in vs.iter().enumerate() {
                let vis = v.get("visible").and_then(|x| x.as_bool()).unwrap_or(false);
                if vis || vi == 0 {
                    views.push(RoomView {
                        index: vi as u8,
                        visible: vis,
                        xview: v.get("xview").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                        yview: v.get("yview").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                        wview: v.get("wview").and_then(|x| x.as_i64()).unwrap_or(480) as i32,
                        hview: v.get("hview").and_then(|x| x.as_i64()).unwrap_or(270) as i32,
                        xport: v.get("xport").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                        yport: v.get("yport").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                        wport: v.get("wport").and_then(|x| x.as_i64()).unwrap_or(480) as i32,
                        hport: v.get("hport").and_then(|x| x.as_i64()).unwrap_or(270) as i32,
                    });
                }
            }
        }

        let mut layers = Vec::new();
        let mut layer_depths: HashMap<String, i32> = HashMap::new();
        if let Some(larr) = j.get("layers").and_then(|v| v.as_arr()) {
            collect_layers(larr, &rd.path(), &mut used_cc_files, &mut unknown_cc, &mut layer_depths, &mut layers);
        }

        let rcc_path = rd.path().join("RoomCreationCode.gml");
        let parsed = if rcc_path.exists() {
            used_cc_files.insert(rcc_path.to_string_lossy().to_string());
            let code = fs::read_to_string(&rcc_path).unwrap_or_default();
            parse_room_creation_code(&rname, &code, &layer_depths, &mut unknown_cc)
        } else {
            RoomCodeParsed {
                music: None,
                room_sounds: Vec::new(),
                parallax: Vec::new(),
                tile_layers: Vec::new(),
                extra_spawns: Vec::new(),
                android_clear_fx: Vec::new(),
                reset_palette: false,
                randomize_rng: false,
            }
        };

        // Referans dogrulama
        for tl in &parsed.tile_layers {
            if !known_sprites.is_empty() && !known_sprites.contains(&tl.sprite) {
                eprintln!("  [UYARI] {} tile sprite eksik: {}", rname, tl.sprite);
                missing_refs += 1;
            }
        }
        for sp in &parsed.extra_spawns {
            if !obj_bundle.objects.contains_key(&sp.object) {
                eprintln!("  [UYARI] {} extra spawn obje eksik: {}", rname, sp.object);
                missing_refs += 1;
            }
        }
        for p in &parsed.parallax {
            if !layer_depths.contains_key(&p.layer) {
                eprintln!("  [UYARI] {} parallax katmani yok: {}", rname, p.layer);
                missing_refs += 1;
            }
        }

        layers.sort_by(|a, b| {
            let da = match a {
                RoomLayer::Background { depth, .. } | RoomLayer::Asset { depth, .. } | RoomLayer::Instance { depth, .. } => *depth,
            };
            let db = match b {
                RoomLayer::Background { depth, .. } | RoomLayer::Asset { depth, .. } | RoomLayer::Instance { depth, .. } => *depth,
            };
            db.cmp(&da)
        });

        let mut r_inst = 0usize;
        let mut r_bg = 0usize;
        let mut r_asset = 0usize;
        for layer in &layers {
            match layer {
                RoomLayer::Instance { instances, .. } => {
                    r_inst += instances.len();
                    for inst in instances {
                        if !obj_bundle.objects.contains_key(&inst.object) {
                            missing_refs += 1;
                        }
                    }
                }
                RoomLayer::Background { sprite, visible, .. } => {
                    r_bg += 1;
                    if let Some(s) = sprite {
                        if *visible && !known_sprites.is_empty() && !known_sprites.contains(s) {
                            missing_refs += 1;
                        }
                    }
                }
                RoomLayer::Asset { assets, visible, .. } => {
                    r_asset += assets.len();
                    if *visible {
                        for a in assets {
                            if let Some(ref s) = a.sprite {
                                if !known_sprites.is_empty() && !known_sprites.contains(s) {
                                    missing_refs += 1;
                                }
                            }
                        }
                    }
                }
            }
        }

        let r_tiles = parsed.tile_layers.len();
        let r_para = parsed.parallax.len();
        total_instances += r_inst;
        total_bgs += r_bg;
        total_assets += r_asset;
        total_tiles += r_tiles;
        total_parallax += r_para;

        let rdata = RoomData {
            name: rname.clone(),
            width,
            height,
            persistent,
            views,
            music: parsed.music,
            room_sounds: parsed.room_sounds,
            parallax: parsed.parallax,
            tile_layers: parsed.tile_layers,
            extra_spawns: parsed.extra_spawns,
            android_clear_fx: parsed.android_clear_fx,
            reset_palette: parsed.reset_palette,
            randomize_rng: parsed.randomize_rng,
            layers,
        };
        let rjson = serde_json::to_string(&rdata).unwrap();
        let rel_path = format!("rooms/{}.json", rname);
        fs::write(out_root.join(&rel_path), &rjson).unwrap();
        rooms_total_bytes += rjson.len() as u64;

        room_summaries.push(RoomSummary {
            name: rname,
            path: rel_path,
            width,
            height,
            instances: r_inst,
            backgrounds: r_bg,
            assets: r_asset,
            tile_layers: r_tiles,
            parallax: r_para,
        });
    }

    let rindex = RoomsIndex { version: 1, rooms: room_summaries };
    fs::write(out_root.join("rooms_index.json"), serde_json::to_string_pretty(&rindex).unwrap()).unwrap();

    let orphan_cc = all_disk_cc.difference(&used_cc_files).count();

    // ==================== 3. FONT (fnt_big) ====================
    let font_dir = proj.join("fonts/fnt_big");
    let fyy_txt = fs::read_to_string(font_dir.join("fnt_big.yy")).unwrap();
    let fj = parse_json(&fyy_txt).expect("font .yy parse hatasi");
    let (fw, fh, f_orig_rgba) = decode_rgba(&font_dir.join("fnt_big.png")).unwrap();
    let f_out_png = fonts_out.join("fnt_big.png");
    let (f_indexed, f_png_bytes) = write_optimal_png(&f_out_png, fw, fh, &f_orig_rgba).unwrap();
    let (fw2, fh2, f_check_rgba) = decode_rgba(&f_out_png).unwrap();
    assert_eq!((fw, fh), (fw2, fh2));
    assert!(f_orig_rgba.chunks_exact(4).zip(f_check_rgba.chunks_exact(4)).all(|(a, b)| {
        if a[3] == 0 { b[3] == 0 } else { a == b }
    }));

    let mut glyphs = BTreeMap::new();
    let mut glyph_oob = 0usize;
    if let Some(gmap) = fj.get("glyphs").and_then(|v| v.as_obj()) {
        for g in gmap.values() {
            let ch = g.get("character").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
            let x = g.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
            let y = g.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
            let w = g.get("w").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
            let h = g.get("h").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
            let shift = g.get("shift").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let offset = g.get("offset").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            if x + w > fw || y + h > fh { glyph_oob += 1; }
            glyphs.insert(ch, GlyphDef { x, y, w, h, shift, offset });
        }
    }

    let fdata = FontData {
        name: "fnt_big".into(),
        font_name: fj.get("fontName").and_then(|v| v.as_str()).unwrap_or("Andy").to_string(),
        size: fj.get("size").and_then(|v| v.as_i64()).unwrap_or(12) as i32,
        ascender: fj.get("ascender").and_then(|v| v.as_i64()).unwrap_or(11) as i32,
        ascender_offset: fj.get("ascenderOffset").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
        texture: "fonts/fnt_big.png".into(),
        texture_width: fw,
        texture_height: fh,
        glyphs,
    };
    fs::write(fonts_out.join("fnt_big.json"), serde_json::to_string_pretty(&fdata).unwrap()).unwrap();

    // ==================== 4. WGSL SHADERS ====================
    fs::write(shaders_out.join("sprite.wgsl"), SPRITE_WGSL).unwrap();
    fs::write(shaders_out.join("post_inverse.wgsl"), POST_INVERSE_WGSL).unwrap();

    // ==================== 5. OZET ====================
    println!("================ FAZ 1B v2: TAM DUNYA DERLEME OZETI ================");
    println!("Objeler                     : {} obje | {} parent bitflag | Eksik sprite: {}",
        obj_bundle.objects.len(), tag_names.len(), missing_obj_sprites);
    println!("Haritalar (Rooms)           : {} oda ({:.1} KB toplam moduler JSON)",
        rindex.rooms.len(), rooms_total_bytes as f64 / 1024.0);
    println!("  Instance / BG / Asset     : {} / {} / {}", total_instances, total_bgs, total_assets);
    println!("  TileLayers / Parallax     : {} / {}", total_tiles, total_parallax);
    println!("  Eksik referans (tumu)     : {}", missing_refs);
    println!("CreationCode (.gml)         : {} aktif eslesti | {} yetim atlandi | Bilinmeyen satir: {}",
        used_cc_files.len(), orphan_cc, unknown_cc.len());
    for u in unknown_cc.iter().take(15) {
        println!("  [PARSE?] {}", u);
    }
    println!("Font (fnt_big)              : {} glif (Sinir disi: {}) | {}x{} ({}, {:.1} KB, Piksel OK)",
        fdata.glyphs.len(), glyph_oob, fw, fh,
        if f_indexed { "Indexed" } else { "RGBA8" }, f_png_bytes as f64 / 1024.0);
    println!("WGSL Shaderlar              : sprite.wgsl, post_inverse.wgsl");
    println!("Cikti klasoru               : {}", out_root.display());
}
