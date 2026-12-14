use crate::mask::BitMask;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

// ==================== JSON DESERIALIZATION ====================
#[derive(Deserialize)]
struct ObjectsBundle {
    tag_names: Vec<String>,
    objects: BTreeMap<String, ObjectDef>,
}

#[derive(Deserialize, Clone)]
pub struct ObjectDef {
    pub id: u16,
    pub sprite: Option<String>,
    pub mask: Option<String>,
    pub tag_bits: u32,
    pub visible: bool,
    pub solid: bool,
}

#[derive(Deserialize)]
struct SpriteManifestLite {
    sprites: BTreeMap<String, SpriteMeta>,
}

#[derive(Deserialize, Clone)]
pub struct SpriteMeta {
    pub width: u32,
    pub height: u32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub collision_kind: u8,
    pub bbox: [i32; 4], // [left, top, right, bottom]
    pub mask: Option<String>,
}

#[derive(Deserialize)]
struct RoomFile {
    pub name: String,
    pub width: i32,
    pub height: i32,
    #[serde(default)]
    pub layers: Vec<RoomLayer>,
}

#[derive(Deserialize)]
#[serde(tag = "kind")]
enum RoomLayer {
    Background {},
    Asset {},
    Instance {
        instances: Vec<RoomInstance>,
    },
}

#[derive(Deserialize)]
struct RoomInstance {
    name: String,
    object: String,
    x: f32,
    y: f32,
    scale_x: f32,
    scale_y: f32,
    #[serde(default)]
    rotation: f32,
    #[serde(default)]
    image_index: f32,
    #[serde(default)]
    props: BTreeMap<String, serde_json::Value>,
}

// ==================== COLLISION WORLD ====================
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColliderFlags(pub u32);

impl ColliderFlags {
    pub const FLOOR: u32 = 1 << 0;
    pub const JUMPTROUGH: u32 = 1 << 1;
    pub const SPRING: u32 = 1 << 2;
    pub const HD_SPRING: u32 = 1 << 3;
    pub const DAMAGE: u32 = 1 << 4;
    pub const SPIKE: u32 = 1 << 5;
    pub const ANGLE_ALLOWER: u32 = 1 << 6;
    pub const ANGLE_ANULLER: u32 = 1 << 7;
    pub const HIDING: u32 = 1 << 8;
    pub const INTERIOR_TRIGGER: u32 = 1 << 9;
    pub const ZIPLINE_START: u32 = 1 << 10;
    pub const ZIPLINE_END: u32 = 1 << 11;
    pub const ICE_BLOCK: u32 = 1 << 12;
    pub const BIG_RING: u32 = 1 << 13;
    pub const LADDER: u32 = 1 << 14;
    pub const VASE: u32 = 1 << 15;
    pub const ABYSS: u32 = 1 << 16;

    #[inline]
    pub fn has(self, bit: u32) -> bool {
        (self.0 & bit) != 0
    }
}

#[derive(Debug, Clone)]
pub struct Collider {
    pub name: String,
    pub object: String,
    pub x: f32,
    pub y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rotation: f32,
    pub cos_r: f32,
    pub sin_r: f32,
    pub rotated: bool,
    pub origin_x: f32,
    pub origin_y: f32,
    pub bbox_left: f32,
    pub bbox_top: f32,
    pub bbox_right: f32,
    pub bbox_bottom: f32,
    pub world_min_x: f32,
    pub world_min_y: f32,
    pub world_max_x: f32,
    pub world_max_y: f32,
    pub collision_kind: u8,
    pub mask_id: Option<usize>,
    pub frame: u32,
    pub flags: ColliderFlags,
    pub spring_xdir: f32,
    pub spring_ydir: f32,
    pub can_stuck: bool,
    pub cooldown: i32,
    pub anim_timer: i32,
}

pub struct CollisionWorld {
    pub room_name: String,
    pub room_width: f32,
    pub room_height: f32,
    pub colliders: Vec<Collider>,
    pub masks: Vec<BitMask>,
    pub spawns: Vec<(f32, f32, String)>,
}

impl CollisionWorld {
    /// Load from a directory on disk (`world/` + `sprites/` or the legacy `optimized_*` layout).
    pub fn load(assets_root: &Path, room_name: &str) -> Result<Self, String> {
        let legacy = !assets_root.join("world").exists();
        let root = assets_root.to_path_buf();
        Self::load_with(
            &move |rel: &str| {
                let rel = if legacy {
                    rel.replacen("world/", "optimized_world/", 1).replacen("sprites/", "optimized_sprites/", 1)
                } else {
                    rel.to_string()
                };
                fs::read(root.join(&rel)).map_err(|e| format!("{}: {}", rel, e))
            },
            room_name,
        )
    }

    /// Load through an arbitrary reader (used for APK assets). Paths are relative to the
    /// asset root, e.g. `world/objects.json`, `sprites/masks/spr_block.mask`.
    pub fn load_with(read: &dyn Fn(&str) -> Result<Vec<u8>, String>, room_name: &str) -> Result<Self, String> {
        let obj_bundle: ObjectsBundle =
            serde_json::from_slice(&read("world/objects.json")?).map_err(|e| format!("objects.json: {}", e))?;
        let spr_manifest: SpriteManifestLite =
            serde_json::from_slice(&read("sprites/sprite_manifest.json")?).map_err(|e| format!("sprite_manifest.json: {}", e))?;
        let room: RoomFile = serde_json::from_slice(&read(&format!("world/rooms/{}.json", room_name))?)
            .map_err(|e| format!("{}: {}", room_name, e))?;

        let tag_bit = |name: &str| -> u32 {
            obj_bundle
                .tag_names
                .iter()
                .position(|t| t == name)
                .map(|i| 1u32 << i)
                .unwrap_or(0)
        };
        let bit_floor = tag_bit("obj_floor_parent");
        let bit_jt = tag_bit("obj_platform_jumptrough");
        let bit_spring = tag_bit("obj_spring_parent");
        let bit_hiding = tag_bit("obj_hiding_parent");

        let mut masks: Vec<BitMask> = Vec::new();
        let mut mask_cache: HashMap<String, usize> = HashMap::new();
        let mut colliders: Vec<Collider> = Vec::new();
        let mut spawns: Vec<(f32, f32, String)> = Vec::new();

        for layer in room.layers {
            let RoomLayer::Instance { instances } = layer else { continue };
            for inst in instances {
                if inst.object.contains("spawn") || inst.object == "obj_abyss_target" || inst.object == "obj_deathtp_point" {
                    spawns.push((inst.x, inst.y, inst.object.clone()));
                }

                let Some(odef) = obj_bundle.objects.get(&inst.object) else { continue };

                let mut fbits = 0u32;
                if (odef.tag_bits & bit_floor) != 0 || inst.object == "obj_floor_parent" {
                    fbits |= ColliderFlags::FLOOR;
                }
                if (odef.tag_bits & bit_jt) != 0 || inst.object == "obj_platform_jumptrough" {
                    fbits |= ColliderFlags::JUMPTROUGH;
                }
                if (odef.tag_bits & bit_spring) != 0 || inst.object == "obj_spring_parent" {
                    fbits |= ColliderFlags::SPRING;
                }
                if inst.object == "obj_hd_spring" {
                    fbits |= ColliderFlags::HD_SPRING;
                }
                if matches!(inst.object.as_str(), "obj_damage" | "obj_act9_instakill") {
                    fbits |= ColliderFlags::DAMAGE;
                }
                if matches!(
                    inst.object.as_str(),
                    "obj_spike" | "obj_movingspike" | "obj_spile_r" | "obj_nap_icespike"
                ) {
                    fbits |= ColliderFlags::SPIKE;
                }
                if inst.object == "obj_angleallower" {
                    fbits |= ColliderFlags::ANGLE_ALLOWER;
                }
                if inst.object == "obj_angleanuller" || inst.object == "obj_angleanuller_eggsafe" {
                    fbits |= ColliderFlags::ANGLE_ANULLER;
                }
                if (odef.tag_bits & bit_hiding) != 0 || inst.object == "obj_hiding_parent" {
                    fbits |= ColliderFlags::HIDING;
                }
                if matches!(
                    inst.object.as_str(),
                    "obj_deserttown_trigger"
                        | "obj_nap_trigger"
                        | "obj_dotdotdot_trigger"
                        | "obj_dotdotdot_trigger2"
                        | "obj_dotdotdot_trigger3"
                        | "obj_majong_trigger"
                ) {
                    fbits |= ColliderFlags::INTERIOR_TRIGGER;
                }
                if inst.object == "obj_dotdotdot_shitladder" {
                    fbits |= ColliderFlags::LADDER;
                }
                if inst.object == "obj_vv_vase" {
                    fbits |= ColliderFlags::VASE;
                }
                if inst.object == "obj_aiz_zipline_start" {
                    fbits |= ColliderFlags::ZIPLINE_START;
                }
                if inst.object == "obj_aiz_zipline_end" {
                    fbits |= ColliderFlags::ZIPLINE_END;
                }
                if inst.object == "obj_nap_iceblock" {
                    fbits |= ColliderFlags::ICE_BLOCK | ColliderFlags::FLOOR;
                }
                if inst.object == "obj_bigring" || inst.object == "obj_bigring_teleport" {
                    fbits |= ColliderFlags::BIG_RING;
                }
                if inst.object == "obj_abyss" {
                    fbits |= ColliderFlags::ABYSS;
                }

                if fbits == 0 {
                    continue;
                }

                let spr_name = odef.mask.as_ref().or(odef.sprite.as_ref());
                let Some(sname) = spr_name else { continue };
                let Some(smeta) = spr_manifest.sprites.get(sname) else { continue };

                let mask_id = if let Some(ref mrel) = smeta.mask {
                    if let Some(&id) = mask_cache.get(mrel) {
                        Some(id)
                    } else {
                        let m = BitMask::from_bytes(&read(&format!("sprites/{}", mrel))?, mrel)?;
                        let id = masks.len();
                        masks.push(m);
                        mask_cache.insert(mrel.clone(), id);
                        Some(id)
                    }
                } else {
                    None
                };

                let sx = if inst.scale_x == 0.0 { 1.0 } else { inst.scale_x };
                let sy = if inst.scale_y == 0.0 { 1.0 } else { inst.scale_y };
                let ox = smeta.origin_x as f32;
                let oy = smeta.origin_y as f32;
                let rotated = inst.rotation.abs() > 0.01;
                let rad = inst.rotation.to_radians();
                let (cos_r, sin_r) = if rotated { (rad.cos(), rad.sin()) } else { (1.0, 0.0) };

                let lx1 = (smeta.bbox[0] as f32 - ox) * sx;
                let lx2 = (smeta.bbox[2] as f32 + 1.0 - ox) * sx;
                let ly1 = (smeta.bbox[1] as f32 - oy) * sy;
                let ly2 = (smeta.bbox[3] as f32 + 1.0 - oy) * sy;

                let (wmin_x, wmax_x, wmin_y, wmax_y) = if rotated {
                    // GMS2 image_angle rotates CCW in Y-down screen space:
                    // wx = x + lx*cos + ly*sin, wy = y - lx*sin + ly*cos
                    let corners = [
                        (inst.x + lx1 * cos_r + ly1 * sin_r, inst.y - lx1 * sin_r + ly1 * cos_r),
                        (inst.x + lx2 * cos_r + ly1 * sin_r, inst.y - lx2 * sin_r + ly1 * cos_r),
                        (inst.x + lx1 * cos_r + ly2 * sin_r, inst.y - lx1 * sin_r + ly2 * cos_r),
                        (inst.x + lx2 * cos_r + ly2 * sin_r, inst.y - lx2 * sin_r + ly2 * cos_r),
                    ];
                    let min_x = corners.iter().map(|c| c.0).fold(f32::INFINITY, f32::min);
                    let max_x = corners.iter().map(|c| c.0).fold(f32::NEG_INFINITY, f32::max);
                    let min_y = corners.iter().map(|c| c.1).fold(f32::INFINITY, f32::min);
                    let max_y = corners.iter().map(|c| c.1).fold(f32::NEG_INFINITY, f32::max);
                    (min_x, max_x, min_y, max_y)
                } else {
                    let x1 = inst.x + lx1;
                    let x2 = inst.x + lx2;
                    let y1 = inst.y + ly1;
                    let y2 = inst.y + ly2;
                    (x1.min(x2), x1.max(x2), y1.min(y2), y1.max(y2))
                };

                // Exact Create_0.gml spring vectors for each spring object
                let (def_sx, def_sy) = match inst.object.as_str() {
                    "obj_spring_up" => (0.0, -12.5),
                    "obj_bspring_up" => (0.0, -10.5),
                    "obj_yspring_up" => (0.0, -11.5),
                    "obj_bspring_left" => (-10.0, -10.5),
                    "obj_bspring_right" => (10.0, -10.5),
                    "obj_spring_left" => (-12.0, -12.5),
                    "obj_spring_right" => (12.0, -12.5),
                    "obj_hd_spring" => (0.0, -13.0),
                    "obj_pf_lift" => (0.0, -15.5),
                    _ => (0.0, -10.5),
                };
                let spring_xdir = inst.props.get("xdir").and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(def_sx);
                let spring_ydir = inst.props.get("ydir").and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(def_sy);
                let can_stuck = inst.props.get("canStuck").and_then(|v| v.as_bool()).unwrap_or(true);

                colliders.push(Collider {
                    name: inst.name,
                    object: inst.object,
                    x: inst.x,
                    y: inst.y,
                    scale_x: sx,
                    scale_y: sy,
                    rotation: inst.rotation,
                    cos_r,
                    sin_r,
                    rotated,
                    origin_x: ox,
                    origin_y: oy,
                    bbox_left: smeta.bbox[0] as f32,
                    bbox_top: smeta.bbox[1] as f32,
                    bbox_right: smeta.bbox[2] as f32,
                    bbox_bottom: smeta.bbox[3] as f32,
                    world_min_x: wmin_x,
                    world_max_x: wmax_x,
                    world_min_y: wmin_y,
                    world_max_y: wmax_y,
                    collision_kind: smeta.collision_kind,
                    mask_id,
                    frame: inst.image_index.max(0.0) as u32,
                    flags: ColliderFlags(fbits),
                    spring_xdir,
                    spring_ydir,
                    can_stuck,
                    cooldown: 0,
                    anim_timer: 0,
                });
            }
        }

        Ok(Self {
            room_name: room.name,
            room_width: room.width as f32,
            room_height: room.height as f32,
            colliders,
            masks,
            spawns,
        })
    }

    /// GameMaker collision_circle_list(cx, cy, radius, obj_floor_parent) equivalent
    pub fn query_floor_near(&self, cx: f32, cy: f32, radius: f32, out: &mut Vec<usize>) {
        out.clear();
        let r2 = radius * radius;
        for (i, c) in self.colliders.iter().enumerate() {
            if !c.flags.has(ColliderFlags::FLOOR) {
                continue;
            }
            let closest_x = cx.clamp(c.world_min_x, c.world_max_x);
            let closest_y = cy.clamp(c.world_min_y, c.world_max_y);
            let dx = cx - closest_x;
            let dy = cy - closest_y;
            if dx * dx + dy * dy <= r2 {
                out.push(i);
            }
        }
    }

    #[inline]
    pub fn point_hits_collider(&self, px: f32, py: f32, idx: usize) -> bool {
        let c = &self.colliders[idx];
        if px < c.world_min_x || px >= c.world_max_x || py < c.world_min_y || py >= c.world_max_y {
            return false;
        }
        if c.rotated {
            let dx = px - c.x;
            let dy = py - c.y;
            // Inverse of GMS2 CCW rotation in Y-down space
            let rlx = dx * c.cos_r - dy * c.sin_r;
            let rly = dx * c.sin_r + dy * c.cos_r;
            let lx = rlx / c.scale_x + c.origin_x;
            let ly = rly / c.scale_y + c.origin_y;
            if lx < c.bbox_left || lx > c.bbox_right + 1.0 || ly < c.bbox_top || ly > c.bbox_bottom + 1.0 {
                return false;
            }
            if let Some(mid) = c.mask_id {
                return self.masks[mid].is_solid(c.frame, lx.floor() as i32, ly.floor() as i32);
            }
            return true;
        }
        if let Some(mid) = c.mask_id {
            let lx = ((px - c.x) / c.scale_x + c.origin_x).floor() as i32;
            let ly = ((py - c.y) / c.scale_y + c.origin_y).floor() as i32;
            return self.masks[mid].is_solid(c.frame, lx, ly);
        }
        if c.collision_kind == 2 {
            let cx = (c.world_min_x + c.world_max_x) * 0.5;
            let cy = (c.world_min_y + c.world_max_y) * 0.5;
            let rx = ((c.world_max_x - c.world_min_x) * 0.5).max(0.5);
            let ry = ((c.world_max_y - c.world_min_y) * 0.5).max(0.5);
            let nx = (px - cx) / rx;
            let ny = (py - cy) / ry;
            return nx * nx + ny * ny <= 1.0;
        }
        true
    }

    pub fn position_meeting_list(&self, px: f32, py: f32, list: &[usize]) -> Option<usize> {
        for &idx in list {
            if self.point_hits_collider(px, py, idx) {
                return Some(idx);
            }
        }
        None
    }

    pub fn position_meeting_flag(&self, px: f32, py: f32, flag: u32) -> Option<usize> {
        for (i, c) in self.colliders.iter().enumerate() {
            if c.flags.has(flag) && self.point_hits_collider(px, py, i) {
                return Some(i);
            }
        }
        None
    }

    /// Find an active (off-cooldown) spring or HD spring at `(px, py)` (Item #8).
    pub fn position_meeting_active_spring(&self, px: f32, py: f32) -> Option<usize> {
        for (i, c) in self.colliders.iter().enumerate() {
            if (c.flags.has(ColliderFlags::SPRING) || c.flags.has(ColliderFlags::HD_SPRING))
                && c.cooldown <= 0
                && self.point_hits_collider(px, py, i)
            {
                return Some(i);
            }
        }
        None
    }

    /// Find any spring or HD spring at `(px, py)` regardless of global cooldown
    /// (used for per-actor spring cooldowns so one player bouncing doesn't lock out others).
    pub fn position_meeting_spring(&self, px: f32, py: f32) -> Option<usize> {
        for (i, c) in self.colliders.iter().enumerate() {
            if (c.flags.has(ColliderFlags::SPRING) || c.flags.has(ColliderFlags::HD_SPRING))
                && self.point_hits_collider(px, py, i)
            {
                return Some(i);
            }
        }
        None
    }

    /// Append a dynamic solid floor box collider (e.g. moving stone deck on Echidna Ruins lava jet).
    pub fn push_solid_box(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) -> usize {
        let idx = self.colliders.len();
        self.colliders.push(Collider {
            name: name.to_string(),
            object: name.to_string(),
            x,
            y,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation: 0.0,
            cos_r: 1.0,
            sin_r: 0.0,
            rotated: false,
            origin_x: 0.0,
            origin_y: 0.0,
            bbox_left: 0.0,
            bbox_top: 0.0,
            bbox_right: w - 1.0,
            bbox_bottom: h - 1.0,
            world_min_x: x,
            world_max_x: x + w,
            world_min_y: y,
            world_max_y: y + h,
            collision_kind: 1,
            mask_id: None,
            frame: 0,
            flags: ColliderFlags(ColliderFlags::FLOOR),
            spring_xdir: 0.0,
            spring_ydir: 0.0,
            can_stuck: true,
            cooldown: 0,
            anim_timer: 0,
        });
        idx
    }

    /// Translate a moving collider (e.g. Haunting Dream sliding doors / Echidna Ruins lava platform) by `(dx, dy)`.
    pub fn move_collider(&mut self, idx: usize, dx: f32, dy: f32) {
        if let Some(c) = self.colliders.get_mut(idx) {
            c.x += dx;
            c.y += dy;
            c.world_min_x += dx;
            c.world_max_x += dx;
            c.world_min_y += dy;
            c.world_max_y += dy;
        }
    }
}
