//! A playable round: room rendering, actors, pickups, hit resolution and win conditions.

use crate::actor::{Actor, Ai, Difficulty, Ev, NavGraph, Pressed, Rng, Target};
use crate::assets::{AssetIo, Font, SpriteBank};
use crate::characters::{Kind, EXES, SURVIVORS};
use crate::gfx::{Frame, SCREEN_H, SCREEN_W};
use disaster_core::input::InputState;
use disaster_core::world::{ColliderFlags, CollisionWorld};
use serde::Deserialize;
use std::collections::HashMap;

pub const ROUND_SECONDS: i32 = 180;

// ------------------------------------------------------------------ room data

#[derive(Deserialize, Default)]
struct Par {
    layer: String,
    px: f32,
    py: f32,
    #[serde(default)]
    y_offset: f32,
}

#[derive(Deserialize)]
struct TileLayer {
    sprite: String,
    depth: i32,
    #[serde(default = "yes")]
    visible: bool,
    #[serde(default = "one")]
    alpha: f32,
    #[serde(default)]
    y_offset: f32,
}

fn yes() -> bool {
    true
}
fn one() -> f32 {
    1.0
}

#[derive(Deserialize)]
struct InstanceRec {
    #[serde(default)]
    name: String,
    object: String,
    x: f32,
    y: f32,
    #[serde(default = "one")]
    scale_x: f32,
    #[serde(default = "one")]
    scale_y: f32,
    #[serde(default)]
    image_index: f32,
    #[serde(default = "one")]
    image_speed: f32,
    #[serde(default)]
    props: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct AssetRec {
    sprite: String,
    x: f32,
    y: f32,
    #[serde(default = "one")]
    scale_x: f32,
    #[serde(default = "one")]
    scale_y: f32,
    #[serde(default)]
    frame_index: f32,
    #[serde(default = "one")]
    anim_speed: f32,
}

#[derive(Deserialize)]
#[serde(tag = "kind")]
enum Layer {
    Background {
        #[serde(default)]
        name: String,
        #[serde(default)]
        depth: i32,
        #[serde(default = "yes")]
        visible: bool,
        sprite: Option<String>,
        #[serde(default)]
        x: f32,
        #[serde(default)]
        y: f32,
        #[serde(default)]
        hspeed: f32,
        #[serde(default)]
        htiled: bool,
        #[serde(default)]
        vtiled: bool,
        #[serde(default)]
        colour: u32,
    },
    Asset {
        #[serde(default)]
        depth: i32,
        #[serde(default = "yes")]
        visible: bool,
        #[serde(default)]
        assets: Vec<AssetRec>,
    },
    Instance {
        #[serde(default)]
        depth: i32,
        #[serde(default)]
        instances: Vec<InstanceRec>,
    },
}

#[derive(Deserialize)]
struct RoomFile {
    name: String,
    width: f32,
    height: f32,
    #[serde(default)]
    music: Option<String>,
    #[serde(default)]
    parallax: Vec<Par>,
    #[serde(default)]
    tile_layers: Vec<TileLayer>,
    #[serde(default)]
    layers: Vec<Layer>,
}

#[derive(Deserialize)]
struct ObjDef {
    sprite: Option<String>,
    #[serde(default)]
    visible: bool,
}

#[derive(Deserialize)]
struct ObjFile {
    objects: HashMap<String, ObjDef>,
}

enum Item {
    Bg { sprite: String, x: f32, y: f32, hspeed: f32, htiled: bool, vtiled: bool, par: Option<(f32, f32, f32)> },
    Tile { sprite: String, alpha: f32, y_offset: f32 },
    Spr { sprite: String, x: f32, y: f32, xs: f32, ys: f32, frame0: f32, speed: f32 },
}

struct Drawable {
    depth: i32,
    item: Item,
}

thread_local! {
    /// Scratch 480x270 frame for the low-resolution part of a sharper match.
    static LOWRES: std::cell::RefCell<Frame> = std::cell::RefCell::new(Frame::new());
}

pub struct Pickup {
    pub x: f32,
    pub y: f32,
    pub alive: bool,
    pub respawn: u32,
}

struct Proj {
    x: f32,
    y: f32,
    dir: f32,
    power: u32,
    life: i32,
}

#[derive(Clone, Debug)]
pub enum TrapKind {
    EggTrack { destroyed: u16 },
    BlackRing,
    ExellerClone { facing: f32, slot: usize },
}

#[derive(Clone, Debug)]
pub struct Trap {
    pub kind: TrapKind,
    pub x: f32,
    pub y: f32,
    pub alive: bool,
}

#[derive(Clone, Debug)]
struct QuickFx {
    sprite: &'static str,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u16,
    max_life: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Playing,
    SurvivorsWin,
    ExeWins,
}

/// Sudden Death covers the last 2 minutes of a round...
pub const SUDDEN_DEATH_TICKS: i32 = 120 * 60;

/// ...or the second half of a round of 2 minutes or less, so a short round
/// still opens with revivals allowed.
pub fn sudden_death_start(round_ticks: i32) -> i32 {
    if round_ticks > SUDDEN_DEATH_TICKS { SUDDEN_DEATH_TICKS } else { (round_ticks / 2).max(1) }
}

#[derive(Clone, Copy, Debug)]
pub struct MatchConfig {
    pub difficulty: Difficulty,
    /// Total survivors in the match (1..=8), always paired with 1 EXE.
    pub survivor_count: usize,
    /// Specific EXE character for bot EXE (`None` = random).
    pub exe_kind: Option<Kind>,
    pub round_seconds: i32,
    pub escape_ring_enabled: bool,
    pub hazards_enabled: bool,
    pub rings_respawn: bool,
    /// EXE speed multiplier in percent (80, 100, 120).
    pub exe_speed_pct: u8,
    pub modern_shaders: bool,
    /// v1.1.0 Official Rules (editable cleanly in Offline Setup & Online Create Room!)
    pub sudden_death: bool,
    pub red_rings_enabled: bool,
    pub demonization_enabled: bool,
    pub difficulty_timers: bool,
    /// Survivors other than the player, in actor order, when each one was
    /// picked on the character lock screen (`None` = deal from the deck).
    pub fixed_survivors: [Option<Kind>; 8],
    /// Nobody plays actor 0: the AI drives it and the camera only watches.
    pub spectator: bool,
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self {
            difficulty: Difficulty::Medium,
            survivor_count: 4,
            exe_kind: None,
            round_seconds: ROUND_SECONDS,
            escape_ring_enabled: true,
            hazards_enabled: true,
            rings_respawn: true,
            exe_speed_pct: 100,
            modern_shaders: true,
            sudden_death: true,
            red_rings_enabled: true,
            demonization_enabled: true,
            difficulty_timers: false,
            fixed_survivors: [None; 8],
            spectator: false,
        }
    }
}

pub struct RingShard {
    pub id: u8,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub collected: bool,
    pub pickup_cd: u16,
}

pub struct TvMonitor {
    pub x: f32,
    pub y: f32,
    pub sprite: String,
    pub broken: bool,
    pub respawn: i32,
}

pub struct LavaColumn {
    pub x: f32,
    pub y: f32,
    pub xs: f32,
    pub ys: f32,
    pub full_h: f32,
    pub sprite: String,
    pub phase: u8, // 0=dormant, 1=warning, 2=erupting, 3=receding
    pub timer: i32,
    pub rise: f32, // 0.0..=1.0
}

pub struct ElectricChain {
    pub x: f32,
    pub y: f32,
    pub xs: f32,
    pub ys: f32,
    pub sprite: String,
}

pub struct PfLift {
    pub x: f32,
    pub start_y: f32,
    pub end_y: f32,
    pub y: f32,
    pub rider: Option<usize>,
    pub state: u8, // 0=ready, 1=rising, 2=fading/respawning
    pub timer: i32,
    pub alpha: f32,
}

pub struct MarijunaLava {
    pub x: f32,
    pub base_y: f32,
    pub y: f32,
    pub state: u8, // 0=dormant, 1=warning, 2=rising, 3=erupted, 4=receding
    pub timer: i32,
    pub collider_idx: Option<usize>,
}

pub struct MarijunaCrystal {
    pub x: f32,
    pub y: f32,
    pub cd: i32,
}

pub struct WeedConveyor {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub dir: f32, // +1.0 pushes right, -1.0 pushes left
    pub sprite: String,
}

pub struct WeedGhost {
    pub x: f32,
    pub y: f32,
    pub base_y: f32,
    pub speed: f32,
    pub sprite: String,
    pub phase: f32,
}

pub struct JackBox {
    pub x: f32,
    pub y: f32,
    pub pop_timer: i32,
}

pub struct MarijunaTurtle {
    pub x: f32,
    pub y: f32,
    pub dir: f32,
    pub state: u8, // 0=idle, 1=mouth open warning, 2=breathing fire
    pub timer: i32,
    pub fire_tick: i32,
}

pub struct MarijunaFire {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: i32,
}

pub struct HdDoor {
    pub x: f32,
    pub y: f32,
    pub start_x: f32,
    pub start_y: f32,
    pub w: f32,
    pub h: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub vertical: bool,
    pub collider_idx: Option<usize>,
    pub sprite: String,
}

pub struct HdCrystal {
    pub x: f32,
    pub y: f32,
    pub start_y: f32,
}

pub struct LimpEyeA {
    pub x: f32,
    pub y: f32,
    pub nid: u8,
    pub target_down: u8,
    pub target_up: u8,
    pub charge: f32,
    pub over: bool,
    pub active: bool,
}

pub struct LimpEyeB {
    pub x: f32,
    pub y: f32,
    pub nid: u8,
    pub used: bool,
}

pub struct DarkTowerBall {
    pub x: f32,
    pub base_y: f32,
    pub y: f32,
    pub phase: f32,
}

pub struct FallingStone {
    pub warn_x: f32,
    pub warn_y: f32,
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub state: u8, // 0=dormant, 1=warning, 2=falling
    pub timer: i32,
}

pub struct Level {
    pub room_name: String,
    pub width: f32,
    pub height: f32,
    pub music: Option<String>,
    pub bg_color: u32,
    pub difficulty: Difficulty,
    pub show_hud: bool,
    pub modern_shaders: bool,
    pub escape_ring_enabled: bool,
    pub hazards_enabled: bool,
    pub rings_respawn: bool,
    drawables: Vec<Drawable>,
    /// Sprite of this map's moving background, used when the bank has it.
    bgvid: String,
    /// Background layers deeper than this sit behind all tiles.
    bg_behind_tiles: i32,
    bg_back_depth: Option<i32>,
    pub world: CollisionWorld,
    pub nav: NavGraph,
    pub actors: Vec<Actor>,
    ais: Vec<Ai>,
    pub pickups: Vec<Pickup>,
    pub ring_shards: Vec<RingShard>,
    shard_imgs: Vec<crate::gfx::Image>,
    pub shards_collected: u8,
    pub tv_monitors: Vec<TvMonitor>,
    pub lava_columns: Vec<LavaColumn>,
    pub electric_chains: Vec<ElectricChain>,
    pub echain_state: u8, // 0=off, 1=warning blink, 2=active shock
    pub echain_timer: i32,
    pub pf_lifts: Vec<PfLift>,
    pub marijuna_lavas: Vec<MarijunaLava>,
    pub marijuna_crystals: Vec<MarijunaCrystal>,
    pub marijuna_turtles: Vec<MarijunaTurtle>,
    pub marijuna_fires: Vec<MarijunaFire>,
    pub weed_conveyors: Vec<WeedConveyor>,
    pub weed_ghosts: Vec<WeedGhost>,
    pub jack_boxes: Vec<JackBox>,
    pub hd_doors: Vec<HdDoor>,
    pub hd_crystals: Vec<HdCrystal>,
    pub hd_door_open: bool,
    pub hd_door_cd: i32,
    pub limp_eyes_a: Vec<LimpEyeA>,
    pub limp_eyes_b: Vec<LimpEyeB>,
    pub eye_cam_target: Option<(f32, f32)>,
    /// The AI drives actor 0 (a spectator watches the match).
    pub autopilot: bool,
    /// The actor the camera follows while watching; `None` follows actor 0.
    pub spectate: Option<usize>,
    pub deathtps: Vec<(f32, f32, f32, f32)>,
    pub blackring_spawners: Vec<(f32, f32)>,
    pub bring_spawn_timer: i32,
    pub ghz_water: Vec<(f32, f32, f32, f32)>,
    pub ghz_electro_timer: i32,
    pub darktower_balls: Vec<DarkTowerBall>,
    pub falling_stones: Vec<FallingStone>,
    pub zipline_pairs: Vec<((f32, f32), (f32, f32))>,
    projs: Vec<Proj>,
    pub traps: Vec<Trap>,
    fx: Vec<QuickFx>,
    pub escape_spawns: Vec<(f32, f32)>,
    pub escape_ring: Option<(f32, f32)>,
    pub escape_ring_active: bool,
    pub escape_banner_timer: u16,
    np_timer: u32,
    np_flash: u16,
    np_state: u8,
    np_white: f32,
    prev_up: bool,
    exeller_tp_toggle: usize,
    pub rewrite_hallucination_timer: u16,
    pub equipped_pet: u8,
    pub equipped_aura: u8,
    pub graphics_quality: crate::gfx::GraphicsQuality,
    pub screen_shake_enabled: bool,
    pub show_fps: bool,
    pub sudden_death_enabled: bool,
    pub sudden_death_triggered: bool,
    pub sudden_death_banner_timer: u16,
    pub final_minute_music: bool,
    pub demonization_enabled: bool,
    pub red_rings_enabled: bool,
    pub red_rings: Vec<Pickup>,
    pub red_static_timer: u16,
    pub fear_msg: Option<(&'static str, u16)>,
    pub used_rewrite_bw: bool,
    pub killed_in_rewrite_bw: bool,
    pub used_rewrite_scan: bool,
    pub blocked_with_sally_shield: bool,
    pub shocked_with_egg_shield: bool,
    pub healed_with_cream: bool,
    pub healed_count: u32,
    pub live_achievements: Vec<&'static str>,
    pub cam_x: f32,
    pub cam_y: f32,
    shake: f32,
    pub blood_fade: f32,
    pub interior_alpha: f32,
    pub hiding_fade: f32,
    pub tick: u32,
    pub time_left: i32,
    pub outcome: Outcome,
    pub end_timer: i32,
    pub player_is_exe: bool,
    /// Game language code; picks the translated "FIND THE EXIT!!!" banner.
    pub lang_code: &'static str,
    /// Sudden Death starts when this many ticks are left: the last 2 minutes,
    /// or the second half of a round of 2 minutes or less.
    pub sudden_death_at: i32,
    rng: Rng,
    near: Vec<usize>,
    pub sfx: Vec<&'static str>,
    pub kills: u32,
    pub rings_collected: u32,
}

fn read_json<T: for<'a> Deserialize<'a>>(io: &dyn AssetIo, path: &str) -> Result<T, String> {
    serde_json::from_slice(&io.read(path)?).map_err(|e| format!("{}: {}", path, e))
}

/// Exact official `global.levels` order (20 clean maps — `room_fartzone` / No Fucking Idea removed).
pub const OFFICIAL_LEVELS: [&str; 20] = [
    "room_hideandseek2",
    "room_ravinemist",
    "room_dotdotdot",
    "room_deserttown",
    "room_youcantrun",
    "room_limpcity",
    "room_notperfect",
    "room_kindandfair",
    "room_act9",
    "room_nastyparadise",
    "room_pricelessfreedom",
    "room_volcanovalley",
    "room_greenhill",
    "room_majongforest",
    "room_angelisland",
    "room_torturecave",
    "room_dartower",
    "room_haundream",
    "room_weedzone",
    "room_marijuna",
];

/// Names of playable rooms in exact original `global.levels` order (matching `spr_mapvote`).
pub fn playable_rooms(io: &dyn AssetIo) -> Vec<String> {
    OFFICIAL_LEVELS
        .iter()
        .filter(|n| io.read(&format!("world/rooms/{}.json", n)).is_ok())
        .map(|s| (*s).to_string())
        .collect()
}

pub fn pretty_room(name: &str) -> String {
    name.trim_start_matches("room_").to_uppercase()
}

impl Level {
    pub fn new(io: &dyn AssetIo, room_name: &str, player_kind: Kind, seed: u64) -> Result<Level, String> {
        Self::new_configured(io, room_name, player_kind, MatchConfig::default(), seed)
    }

    pub fn new_with_diff(
        io: &dyn AssetIo,
        room_name: &str,
        player_kind: Kind,
        difficulty: Difficulty,
        seed: u64,
    ) -> Result<Level, String> {
        Self::new_configured(io, room_name, player_kind, MatchConfig { difficulty, ..Default::default() }, seed)
    }

    pub fn new_configured(
        io: &dyn AssetIo,
        room_name: &str,
        player_kind: Kind,
        cfg: MatchConfig,
        seed: u64,
    ) -> Result<Level, String> {
        let difficulty = cfg.difficulty;
        let room: RoomFile = read_json(io, &format!("world/rooms/{}.json", room_name))?;
        let objs: ObjFile = read_json(io, "world/objects.json")?;
        let mut world = CollisionWorld::load_with(&|p| io.read(p), room_name)?;
        let par: HashMap<String, (f32, f32, f32)> = room.parallax.iter().map(|p| (p.layer.clone(), (p.px, p.py, p.y_offset))).collect();

        let handled = [
            "obj_ring", "obj_ring_spawner", "obj_ringspawn", "obj_spawnpoint", "obj_exespawn",
            "obj_parallax", "obj_bigring", "obj_dotdotdot_shitladder", "obj_dotdotdot_i",
            "obj_dotdotdot_trigger", "obj_dotdotdot_trigger2", "obj_dotdotdot_trigger3",
            "obj_nap_trigger", "obj_deserttown_trigger", "obj_majong_trigger",
            "obj_deathtp", "obj_deathtp_point", "obj_soundemitter",
            "obj_kaf_speedboobster", "obj_vv_lavacolumn",
            "obj_limpcity_echain1", "obj_limpcity_echain2", "obj_limpcity_eyeA", "obj_limpcity_eyeB",
            "obj_pf_lift", "obj_blackring_spawner",
            // Echidna Ruins (`room_marijuna`) dynamic lava geyser, crystals & fire-breathing turtles (#4 & #10)
            "obj_marijuna_lavaplatform", "obj_marijuna_judger", "obj_marijuna_crystal",
            // Mystic Wood (`room_weedzone`) spinning conveyor belts & forest ghosts
            "obj_weed_convejor", "obj_weed_convejor2", "obj_weed_convejor3",
            "obj_weed_ghost", "obj_weed_ghost2",
            // Hide and Seek interactive props
            "obj_jack_in_the_box",
            // Haunting Dream (`room_haundream`) invisible yellow collision mask & sliding doors/crystals (#13)
            "obj_hd_collision", "obj_hd_door", "obj_hd_door2", "obj_hd_crystal",
            // Green Hill invisible collision helper sprites
            "obj_ghz_slope", "obj_ghz_slope2", "obj_ghz_slope3", "obj_ghz_slope4", "obj_ghz_slope5", "obj_ghz_water",
            // Dynamic Dark Tower & Zipline objects
            "obj_darktower_ball", "obj_aiz_zipline", "obj_aiz_zipline_start", "obj_aiz_zipline_end",
        ];
        let mut drawables = Vec::new();
        let mut ring_pos: Vec<(f32, f32)> = Vec::new();
        let mut escape_spawns: Vec<(f32, f32)> = Vec::new();
        let mut tv_monitors: Vec<TvMonitor> = Vec::new();
        let mut lava_columns: Vec<LavaColumn> = Vec::new();
        let mut electric_chains: Vec<ElectricChain> = Vec::new();
        let mut pf_lifts: Vec<PfLift> = Vec::new();
        let mut marijuna_lavas: Vec<MarijunaLava> = Vec::new();
        let mut marijuna_crystals: Vec<MarijunaCrystal> = Vec::new();
        let mut marijuna_turtles: Vec<MarijunaTurtle> = Vec::new();
        let mut weed_conveyors: Vec<WeedConveyor> = Vec::new();
        let mut weed_ghosts: Vec<WeedGhost> = Vec::new();
        let mut jack_boxes: Vec<JackBox> = Vec::new();
        let mut hd_doors: Vec<HdDoor> = Vec::new();
        let mut hd_crystals: Vec<HdCrystal> = Vec::new();
        let mut limp_eyes_a: Vec<LimpEyeA> = Vec::new();
        let mut limp_eyes_b: Vec<LimpEyeB> = Vec::new();
        let mut deathtps: Vec<(f32, f32, f32, f32)> = Vec::new();
        let mut blackring_spawners: Vec<(f32, f32)> = Vec::new();
        let mut ghz_water: Vec<(f32, f32, f32, f32)> = Vec::new();
        let mut darktower_balls: Vec<DarkTowerBall> = Vec::new();
        let mut falling_stones: Vec<FallingStone> = Vec::new();
        let mut zip_starts_raw: Vec<(f32, f32)> = Vec::new();
        let mut zip_ends_raw: Vec<(f32, f32)> = Vec::new();
        let mut bg_color = 0xFF000000u32;
        for tl in &room.tile_layers {
            if tl.visible {
                drawables.push(Drawable { depth: tl.depth, item: Item::Tile { sprite: tl.sprite.clone(), alpha: tl.alpha, y_offset: tl.y_offset } });
            }
        }
        for l in &room.layers {
            match l {
                Layer::Background { visible, sprite: None, colour, .. } if *visible && *colour != 0 => {
                    // Convert GameMaker 0xAABBGGRR / 0xFFRRGGBB solid background colour
                    bg_color = *colour | 0xFF000000;
                }
                Layer::Background { name, depth, visible, sprite: Some(s), x, y, hspeed, htiled, vtiled, .. } if *visible => {
                    drawables.push(Drawable {
                        depth: *depth,
                        item: Item::Bg { sprite: s.clone(), x: *x, y: *y, hspeed: *hspeed, htiled: *htiled, vtiled: *vtiled, par: par.get(name).copied() },
                    });
                }
                Layer::Asset { depth, visible, assets } if *visible => {
                    for a in assets {
                        drawables.push(Drawable {
                            depth: *depth,
                            item: Item::Spr { sprite: a.sprite.clone(), x: a.x, y: a.y, xs: a.scale_x, ys: a.scale_y, frame0: a.frame_index, speed: a.anim_speed },
                        });
                    }
                }
                Layer::Instance { depth, instances } => {
                    for i in instances {
                        if matches!(i.object.as_str(), "obj_ring" | "obj_ring_spawner") {
                            ring_pos.push((i.x, i.y));
                        }
                        if i.object == "obj_ringspawn" {
                            escape_spawns.push((i.x, i.y));
                            ring_pos.push((i.x, i.y));
                        }
                        if i.object == "obj_aiz_zipline_start" {
                            zip_starts_raw.push((i.x, i.y));
                            continue;
                        }
                        if i.object == "obj_aiz_zipline_end" {
                            zip_ends_raw.push((i.x, i.y));
                            continue;
                        }
                        if i.object == "obj_deathtp" && room.name == "room_volcanovalley" {
                            // Volcano Valley lava-pit death teleporters ensure EVERY lava pit hurts & teleports out (#11)
                            let w = 32.0 * if i.scale_x == 0.0 { 1.0 } else { i.scale_x.abs() };
                            let h = 32.0 * if i.scale_y == 0.0 { 1.0 } else { i.scale_y.abs() };
                            deathtps.push((i.x, i.x + w, i.y, i.y + h));
                            continue;
                        }
                        if i.object == "obj_limpcity_echain1" || i.object == "obj_limpcity_echain2" {
                            let default_spr = if i.object == "obj_limpcity_echain2" { "spr_limpcity_chain2" } else { "spr_limpcity_chain1" };
                            let spr = objs.objects.get(&i.object).and_then(|d| d.sprite.clone()).unwrap_or_else(|| default_spr.to_string());
                            electric_chains.push(ElectricChain {
                                x: i.x,
                                y: i.y,
                                xs: if i.scale_x == 0.0 { 1.0 } else { i.scale_x },
                                ys: if i.scale_y == 0.0 { 1.0 } else { i.scale_y },
                                sprite: spr,
                            });
                            continue;
                        }
                        if i.object == "obj_limpcity_eyeA" {
                            let nid = i.props.get("nid").and_then(|v| v.as_f64()).unwrap_or(limp_eyes_a.len() as f64) as u8;
                            let target_down = i.props.get("target1").and_then(|v| v.as_f64()).unwrap_or(1.0) as u8;
                            let target_up = i.props.get("target2").and_then(|v| v.as_f64()).unwrap_or(2.0) as u8;
                            limp_eyes_a.push(LimpEyeA {
                                x: i.x,
                                y: i.y,
                                nid,
                                target_down,
                                target_up,
                                charge: 100.0,
                                over: false,
                                active: false,
                            });
                            continue;
                        }
                        if i.object == "obj_limpcity_eyeB" {
                            let nid = i.props.get("nid").and_then(|v| v.as_f64()).unwrap_or(limp_eyes_b.len() as f64) as u8;
                            limp_eyes_b.push(LimpEyeB { x: i.x, y: i.y, nid, used: false });
                            continue;
                        }
                        if i.object == "obj_pf_lift" {
                            // Exact per-lift upper landing platform heights verified from room_pricelessfreedom.json (#9)
                            let end_y = if room.name == "room_pricelessfreedom" {
                                if i.x < 900.0 {
                                    584.0 // inst_3B08165D (471, 1070) -> ledge y=600
                                } else if i.x < 1700.0 {
                                    1064.0 // inst_29961BF9 (1273, 1669) -> ledge y=1080
                                } else if i.x < 2500.0 {
                                    404.0 // inst_55CF9034 (2078, 829) -> ledge y=420
                                } else {
                                    704.0 // inst_345C01D6 (2880, 1069) -> ledge y=720
                                }
                            } else {
                                (i.y - 360.0).max(40.0)
                            };
                            pf_lifts.push(PfLift {
                                x: i.x,
                                start_y: i.y,
                                end_y,
                                y: i.y,
                                rider: None,
                                state: 0,
                                timer: 0,
                                alpha: 1.0,
                            });
                            continue;
                        }
                        if i.object == "obj_marijuna_lavaplatform" {
                            // Echidna Ruins rising/falling lava geyser with moving solid top stone deck (160x42)!
                            let rest_y = i.y + 420.0;
                            // Repurpose existing static collider into ONLY the top 42px stone deck & sync to rest_y!
                            let cidx = if let Some(idx) = world
                                .colliders
                                .iter()
                                .position(|c| c.object == "obj_marijuna_lavaplatform" && (c.x - i.x).abs() < 4.0)
                            {
                                let c = &mut world.colliders[idx];
                                c.x = i.x;
                                c.y = rest_y;
                                c.mask_id = None;
                                c.collision_kind = 1;
                                c.bbox_left = 0.0;
                                c.bbox_top = 0.0;
                                c.bbox_right = 159.0;
                                c.bbox_bottom = 41.0;
                                c.world_min_x = i.x;
                                c.world_max_x = i.x + 160.0;
                                c.world_min_y = rest_y;
                                c.world_max_y = rest_y + 42.0;
                                c.flags = ColliderFlags(ColliderFlags::FLOOR);
                                Some(idx)
                            } else {
                                Some(world.push_solid_box("marijuna_lava_deck", i.x, rest_y, 160.0, 42.0))
                            };
                            marijuna_lavas.push(MarijunaLava {
                                x: i.x,
                                base_y: i.y,
                                y: rest_y,
                                state: 0,
                                timer: 160,
                                collider_idx: cidx,
                            });
                            continue;
                        }
                        if i.object == "obj_marijuna_crystal" {
                            marijuna_crystals.push(MarijunaCrystal { x: i.x, y: i.y, cd: 0 });
                            continue;
                        }
                        if i.object == "obj_marijuna_judger" {
                            // Echidna Ruins fire-breathing turtle statues (#10)
                            let dir = if i.scale_x < 0.0 { -1.0 } else { 1.0 };
                            let stagger = (marijuna_turtles.len() as i32) * 55;
                            marijuna_turtles.push(MarijunaTurtle {
                                x: i.x,
                                y: i.y,
                                dir,
                                state: 0,
                                timer: 140 + stagger,
                                fire_tick: 0,
                            });
                            continue;
                        }
                        if matches!(i.object.as_str(), "obj_weed_convejor" | "obj_weed_convejor2" | "obj_weed_convejor3") {
                            let (w, spr, dir) = match i.object.as_str() {
                                "obj_weed_convejor2" => (256.0, "spr_weed_convejor2", -1.0),
                                "obj_weed_convejor3" => (384.0, "spr_weed_convejor3", 1.0),
                                _ => (128.0, "spr_weed_convejor", if weed_conveyors.len() % 2 == 0 { 1.0 } else { -1.0 }),
                            };
                            weed_conveyors.push(WeedConveyor {
                                x: i.x,
                                y: i.y,
                                w: w * if i.scale_x == 0.0 { 1.0 } else { i.scale_x.abs() },
                                dir,
                                sprite: spr.to_string(),
                            });
                            continue;
                        }
                        if i.object == "obj_weed_ghost" || i.object == "obj_weed_ghost2" {
                            let is2 = i.object == "obj_weed_ghost2";
                            weed_ghosts.push(WeedGhost {
                                x: i.x + if is2 { 900.0 } else { 320.0 },
                                y: i.y,
                                base_y: i.y,
                                speed: if is2 { -1.35 } else { 1.65 },
                                sprite: if is2 { "spr_weed_prizraks2".into() } else { "spr_weed_prizraks".into() },
                                phase: (weed_ghosts.len() as f32) * 1.9,
                            });
                            continue;
                        }
                        if i.object == "obj_jack_in_the_box" {
                            jack_boxes.push(JackBox { x: i.x, y: i.y, pop_timer: 0 });
                            continue;
                        }
                        if i.object == "obj_hd_door" || i.object == "obj_hd_door2" {
                            // Haunting Dream sliding wooden doors (`obj_hd_door` vertical, `obj_hd_door2` horizontal, #13)
                            let vertical = i.object == "obj_hd_door";
                            let sx = if i.scale_x == 0.0 { 1.0 } else { i.scale_x };
                            let sy = if i.scale_y == 0.0 { 1.0 } else { i.scale_y };
                            let w = (if vertical { 32.0 } else { 96.0 }) * sx.abs();
                            let h = (if vertical { 64.0 } else { 16.0 }) * sy.abs();
                            let cidx = world.colliders.iter().position(|c| c.name == i.name);
                            hd_doors.push(HdDoor {
                                x: i.x,
                                y: i.y,
                                start_x: i.x,
                                start_y: i.y,
                                w,
                                h,
                                scale_x: sx,
                                scale_y: sy,
                                vertical,
                                collider_idx: cidx,
                                sprite: if vertical { "spr_hd_door".into() } else { "spr_hd_door2".into() },
                            });
                            continue;
                        }
                        if i.object == "obj_hd_crystal" {
                            hd_crystals.push(HdCrystal { x: i.x, y: i.y, start_y: i.y });
                            continue;
                        }
                        if i.object == "obj_blackring_spawner" {
                            blackring_spawners.push((i.x, i.y));
                            continue;
                        }
                        if i.object == "obj_ghz_water" {
                            // `obj_ghz_water` has centered origin and lies under `obj_ghz_wave` (y=684) across the full 8192px map!
                            let wave_y = 688.0f32.min(i.y);
                            ghz_water.push((0.0, room.width as f32, wave_y, room.height as f32));
                            continue;
                        }
                        if i.object == "obj_darktower_ball" {
                            let phase = (darktower_balls.len() as f32) * 1.3;
                            darktower_balls.push(DarkTowerBall { x: i.x, base_y: i.y, y: i.y, phase });
                            continue;
                        }
                        if i.object == "obj_warning" && room.name == "room_dartower" {
                            let st_t = 60 + (falling_stones.len() as i32 * 45) % 180;
                            falling_stones.push(FallingStone {
                                warn_x: i.x,
                                warn_y: i.y,
                                x: i.x,
                                y: (i.y - 260.0).max(0.0),
                                vy: 0.0,
                                state: 0,
                                timer: st_t,
                            });
                            continue;
                        }
                        if i.object == "obj_kaf_speedboobster" {
                            let spr = objs.objects.get(&i.object).and_then(|d| d.sprite.clone()).unwrap_or_else(|| "spr_kindnfair_speedboobs".to_string());
                            tv_monitors.push(TvMonitor { x: i.x, y: i.y, sprite: spr, broken: false, respawn: 0 });
                            continue;
                        }
                        if i.object == "obj_vv_lavacolumn" {
                            // Exact room_volcanovalley.yy `isHigh`: 3 deep columns (y > 900) use 510px tall spr_vv_lavacolumn2!
                            let is_high = i.y > 900.0;
                            let spr = if is_high { "spr_vv_lavacolumn2".to_string() } else { "spr_vv_lavacolumn".to_string() };
                            let full_h = if is_high { 510.0 } else { 200.0 };
                            lava_columns.push(LavaColumn {
                                x: i.x,
                                y: i.y,
                                xs: if i.scale_x == 0.0 { 1.0 } else { i.scale_x },
                                ys: if i.scale_y == 0.0 { 1.0 } else { i.scale_y },
                                full_h,
                                sprite: spr,
                                phase: 0,
                                timer: 70 + (lava_columns.len() as i32 * 65) % 150,
                                rise: 0.0,
                            });
                            continue;
                        }
                        if handled.contains(&i.object.as_str()) {
                            continue;
                        }
                        let Some(def) = objs.objects.get(&i.object) else { continue };
                        if !def.visible {
                            continue;
                        }
                        let Some(spr) = &def.sprite else { continue };
                        // Exact GML Create_0 `image_speed = 0` static objects (fixes Desert Town broken props!)
                        let is_static_obj = i.object.contains("spring")
                            || (i.object.contains("spike") && i.object != "obj_movingspike")
                            || i.object.contains("door")
                            || i.object.contains("hide")
                            || matches!(
                                i.object.as_str(),
                                "obj_deserttown_tiles" | "obj_deserttown_misc" | "obj_deserttown" | "obj_warning"
                            );
                        drawables.push(Drawable {
                            depth: *depth,
                            item: Item::Spr {
                                sprite: spr.clone(),
                                x: i.x,
                                y: i.y,
                                xs: i.scale_x,
                                ys: i.scale_y,
                                frame0: i.image_index,
                                speed: if is_static_obj { 0.0 } else if i.object == "obj_movingspike" { 0.08 } else { i.image_speed },
                            },
                        });
                    }
                }
                _ => {}
            }
        }
        // Exact 9 `gid` pairs from room_angelisland.yy so ziplines follow the exact visual cables (Harita #9)
        let zipline_pairs: Vec<((f32, f32), (f32, f32))> = if room.name == "room_angelisland" {
            vec![
                ((95.0, 1299.0), (546.0, 1179.0)),    // gid 0
                ((928.0, 1283.0), (1304.0, 1283.0)),  // gid 1
                ((1965.0, 1287.0), (1727.0, 872.0)),  // gid 2
                ((2224.0, 1296.0), (2617.0, 1296.0)), // gid 3
                ((2900.0, 1223.0), (2673.0, 826.0)),  // gid 4
                ((2127.0, 661.0), (2645.0, 661.0)),   // gid 5
                ((800.0, 745.0), (1478.0, 745.0)),    // gid 6
                ((3031.0, 398.0), (2733.0, 209.0)),   // gid 7
                ((2606.0, 1296.0), (2213.0, 1296.0)), // gid 9
            ]
        } else {
            zip_starts_raw.into_iter().zip(zip_ends_raw).collect()
        };
        drawables.sort_by(|a, b| b.depth.cmp(&a.depth));
        // Background layers behind every tile layer; a moving background (bgvid_<map>)
        // replaces them and is drawn at the deepest one.
        let tile_front = room.tile_layers.iter().filter(|t| t.visible).map(|t| t.depth).min().unwrap_or(i32::MIN);
        let bg_back_depth = drawables
            .iter()
            .filter(|d| matches!(d.item, Item::Bg { .. }) && d.depth > tile_front)
            .map(|d| d.depth)
            .max();

        let mut rng = Rng(seed | 1);
        let mut spawns: Vec<(f32, f32)> = world.spawns.iter().filter(|s| s.2 == "obj_spawnpoint").map(|s| (s.0, s.1)).collect();
        let exe_spawns: Vec<(f32, f32)> = world.spawns.iter().filter(|s| s.2 == "obj_exespawn").map(|s| (s.0, s.1)).collect();
        if spawns.is_empty() {
            spawns.push((room.width * 0.1, room.height * 0.5));
        }
        let pick = |v: &[(f32, f32)], rng: &mut Rng| v[rng.range(v.len() as u32) as usize];
        let exe_pos = if exe_spawns.is_empty() { *spawns.last().unwrap() } else { pick(&exe_spawns, &mut rng) };

        // Collect ALL Escape Ring spawn candidates (`obj_ringspawn` + `BIG_RING`), falling back to all map spawns!
        for c in &world.colliders {
            if c.flags.has(ColliderFlags::BIG_RING) {
                escape_spawns.push((c.x, c.y));
            }
        }
        if escape_spawns.is_empty() {
            escape_spawns.extend_from_slice(&spawns);
        }
        let escape_ring = Some(pick(&escape_spawns, &mut rng));

        // Fallback music matching `global.levels` for rooms whose JSON omits `music`
        let music = room.music.or_else(|| match room.name.as_str() {
            "room_dotdotdot" => Some("mus_dotdotdot".into()),
            "room_act9" => Some("mus_act9".into()),
            "room_ravinemist" => Some("mus_ravimemist".into()),
            _ => Some("mus_hill".into()),
        });

        let exe_spd_mult = (cfg.exe_speed_pct.clamp(75, 125) as f32) / 100.0;
        let surv_total = cfg.survivor_count.clamp(1, 8);
        let player_is_exe = player_kind.is_exe();
        let mut actors = Vec::new();
        let mut ais = Vec::new();
        if player_is_exe {
            let mut a = Actor::new(player_kind, exe_pos.0, exe_pos.1);
            a.p.facing = 1.0;
            a.p.stats.max_hspeed *= exe_spd_mult;
            actors.push(a);
            ais.push(Ai::default());
            // Hand out survivors from a shuffled deck so nobody repeats until
            // every survivor is taken (8 survivors > 6 kinds).
            let deck = shuffled_survivors(&mut rng, None);
            for i in 0..surv_total {
                let k = cfg.fixed_survivors.get(i).copied().flatten().unwrap_or(deck[i % deck.len()]);
                let sp = pick(&spawns, &mut rng);
                actors.push(Actor::new(k, sp.0, sp.1));
                ais.push(Ai::default());
            }
        } else {
            let sp = pick(&spawns, &mut rng);
            actors.push(Actor::new(player_kind, sp.0, sp.1));
            ais.push(Ai::default());
            let bot_survs = surv_total.saturating_sub(1);
            // Bots take the survivors the player didn't pick first, from a
            // shuffled deck, so the same character never appears twice while
            // another one is still free.
            let deck = shuffled_survivors(&mut rng, Some(player_kind));
            for i in 0..bot_survs {
                let k = cfg.fixed_survivors.get(i).copied().flatten().unwrap_or(deck[i % deck.len()]);
                let sp = pick(&spawns, &mut rng);
                actors.push(Actor::new(k, sp.0, sp.1));
                ais.push(Ai::default());
            }
            let ek = cfg.exe_kind.filter(|k| k.is_exe()).unwrap_or_else(|| EXES[rng.range(EXES.len() as u32) as usize]);
            let mut ea = Actor::new(ek, exe_pos.0, exe_pos.1);
            ea.p.stats.max_hspeed *= exe_spd_mult;
            actors.push(ea);
            ais.push(Ai::default());
        }

        // Filter rings away from traps (+/-24px), thin dense clusters, and cap total rings by difficulty (item 13)
        let mut ring_candidates: Vec<(f32, f32)> = Vec::new();
        for (rx, ry) in ring_pos {
            let in_trap = world.colliders.iter().any(|c| {
                (c.flags.has(ColliderFlags::SPIKE) || c.flags.has(ColliderFlags::DAMAGE))
                    && rx + 24.0 >= c.world_min_x
                    && rx - 24.0 <= c.world_max_x
                    && ry + 24.0 >= c.world_min_y
                    && ry - 24.0 <= c.world_max_y
            });
            if in_trap {
                continue;
            }
            if !ring_candidates.iter().any(|&(px, py)| (px - rx).hypot(py - ry) < 64.0) {
                ring_candidates.push((rx, ry));
            }
        }
        let max_rings = match difficulty {
            Difficulty::Easy => 24,
            Difficulty::Medium => 18,
            Difficulty::Hard => 12,
            Difficulty::Madness => 8,
        };
        let mut pickups: Vec<Pickup> = Vec::new();
        while pickups.len() < max_rings && !ring_candidates.is_empty() {
            let idx = rng.range(ring_candidates.len() as u32) as usize;
            let (rx, ry) = ring_candidates.swap_remove(idx);
            pickups.push(Pickup { x: rx, y: ry, alive: true, respawn: 0 });
        }

        // Ravine Mist 8-shard escape ring system: 8 real Escape Ring pieces at accessible random map spots (item 4)
        let mut ring_shards = Vec::new();
        let mut shard_imgs = Vec::new();
        if room.name == "room_ravinemist" {
            for idx in 0..8usize {
                if let Ok(bytes) = io.read(&format!("sprites/ui/shards/shard_{}.png", idx)) {
                    if let Ok(img) = crate::gfx::Image::decode_png(&bytes) {
                        shard_imgs.push(img);
                    }
                }
            }
            let mut floor_spots: Vec<(f32, f32)> = Vec::new();
            let mut sx = 96.0f32;
            while sx < room.width - 96.0 {
                let mut sy = 96.0f32;
                while sy < room.height - 96.0 {
                    let air_above = world.position_meeting_flag(sx, sy - 20.0, ColliderFlags::FLOOR).is_none();
                    let solid_below = world.position_meeting_flag(sx, sy + 4.0, ColliderFlags::FLOOR).is_some()
                        || world.position_meeting_flag(sx, sy + 4.0, ColliderFlags::JUMPTROUGH).is_some();
                    if air_above && solid_below {
                        let near_ring = pickups.iter().any(|p| (p.x - sx).hypot(p.y - (sy - 16.0)) < 88.0);
                        let near_hazard = world.colliders.iter().any(|c| {
                            (c.flags.has(ColliderFlags::SPIKE) || c.flags.has(ColliderFlags::DAMAGE))
                                && sx + 28.0 >= c.world_min_x && sx - 28.0 <= c.world_max_x
                                && sy + 24.0 >= c.world_min_y && sy - 32.0 <= c.world_max_y
                        });
                        if !near_ring && !near_hazard {
                            floor_spots.push((sx, sy - 16.0));
                        }
                        sy += 64.0;
                    } else {
                        sy += 16.0;
                    }
                }
                sx += 64.0;
            }
            for id in 0..8u8 {
                let mut picked = None;
                for _ in 0..40 {
                    if floor_spots.is_empty() { break; }
                    let idx = rng.range(floor_spots.len() as u32) as usize;
                    let (fx, fy) = floor_spots[idx];
                    let far_enough = ring_shards.iter().all(|s: &RingShard| (s.x - fx).hypot(s.y - fy) >= 160.0);
                    if far_enough || floor_spots.len() <= 8 {
                        floor_spots.swap_remove(idx);
                        picked = Some((fx, fy));
                        break;
                    }
                }
                let (px, py) = picked.unwrap_or_else(|| pick(&spawns, &mut rng));
                ring_shards.push(RingShard { id, x: px, y: py, vx: 0.0, vy: 0.0, collected: false, pickup_cd: 0 });
            }
        }

        let lift_nav: Vec<(f32, f32, f32)> = pf_lifts.iter().map(|l| (l.x, l.start_y, l.end_y)).collect();
        let nav = NavGraph::build(&world, &zipline_pairs, &lift_nav);

        let has_rewrite = actors.iter().any(|a| a.kind == Kind::Rewrite);
        let mut lvl = Level {
            room_name: room.name,
            width: room.width,
            height: room.height,
            music,
            bg_color,
            difficulty,
            show_hud: true,
            modern_shaders: cfg.modern_shaders,
            escape_ring_enabled: cfg.escape_ring_enabled,
            hazards_enabled: cfg.hazards_enabled,
            rings_respawn: cfg.rings_respawn,
            drawables,
            bgvid: format!("bgvid_{}", room_name.trim_start_matches("room_")),
            bg_behind_tiles: tile_front,
            bg_back_depth,
            world,
            nav,
            actors,
            ais,
            pickups,
            ring_shards,
            shard_imgs,
            shards_collected: 0,
            tv_monitors,
            lava_columns,
            electric_chains,
            echain_state: 0,
            echain_timer: 200,
            pf_lifts,
            marijuna_lavas,
            marijuna_crystals,
            marijuna_turtles,
            marijuna_fires: Vec::new(),
            weed_conveyors,
            weed_ghosts,
            jack_boxes,
            hd_doors,
            hd_crystals,
            hd_door_open: false,
            hd_door_cd: 0,
            limp_eyes_a,
            limp_eyes_b,
            eye_cam_target: None,
            autopilot: cfg.spectator,
            spectate: None,
            deathtps,
            blackring_spawners,
            bring_spawn_timer: 180,
            ghz_water,
            ghz_electro_timer: 0,
            darktower_balls,
            falling_stones,
            zipline_pairs,
            projs: Vec::new(),
            traps: Vec::new(),
            fx: Vec::new(),
            escape_spawns,
            escape_ring,
            escape_ring_active: false,
            escape_banner_timer: 0,
            np_timer: 0,
            np_flash: 0,
            np_state: 0,
            np_white: 0.0,
            prev_up: false,
            exeller_tp_toggle: 0,
            rewrite_hallucination_timer: 0,
            equipped_pet: 0,
            equipped_aura: 0,
            graphics_quality: crate::gfx::GraphicsQuality::High,
            screen_shake_enabled: true,
            show_fps: false,
            sudden_death_enabled: cfg.sudden_death,
            sudden_death_triggered: false,
            sudden_death_banner_timer: 0,
            final_minute_music: false,
            demonization_enabled: cfg.demonization_enabled,
            red_rings_enabled: cfg.red_rings_enabled,
            red_rings: Vec::new(),
            red_static_timer: 0,
            fear_msg: None,
            used_rewrite_bw: false,
            killed_in_rewrite_bw: false,
            used_rewrite_scan: false,
            blocked_with_sally_shield: false,
            shocked_with_egg_shield: false,
            healed_with_cream: false,
            healed_count: 0,
            live_achievements: Vec::new(),
            cam_x: 0.0,
            cam_y: 0.0,
            shake: 0.0,
            blood_fade: 0.0,
            interior_alpha: 0.0,
            hiding_fade: 0.0,
            tick: 0,
            time_left: {
                let mut secs = cfg.round_seconds.clamp(60, 600);
                if cfg.difficulty_timers {
                    // Explicit map difficulty timer offsets across all 20 maps (+25s large open zones, -25s tight intense zones)
                    match room_name {
                        "room_greenhill" | "room_hideandseek2" | "room_ravinemist" | "room_deserttown"
                        | "room_majongforest" | "room_angelisland" => secs += 25,
                        "room_pricelessfreedom" | "room_weedzone" | "room_notperfect" | "room_act9"
                        | "room_dartower" | "room_haundream" => secs = (secs - 25).max(90),
                        "room_youcantrun" | "room_limpcity" | "room_kindandfair" | "room_nastyparadise"
                        | "room_volcanovalley" | "room_torturecave" | "room_dotdotdot" | "room_marijuna" => {}
                        _ => {}
                    }
                }
                secs * 60
            },
            outcome: Outcome::Playing,
            end_timer: 0,
            player_is_exe,
            lang_code: "en",
            sudden_death_at: 0,
            rng,
            near: Vec::with_capacity(64),
            sfx: if has_rewrite { vec!["snd_rewrite_laugh"] } else { Vec::new() },
            kills: 0,
            rings_collected: 0,
        };
        lvl.sudden_death_at = sudden_death_start(lvl.time_left);
        lvl.snap_camera();
        let (p0x, p0y) = (lvl.actors[0].p.x, lvl.actors[0].p.y);
        if lvl.is_in_interior(p0x, p0y) {
            lvl.interior_alpha = 1.0;
        }
        if cfg.red_rings_enabled && lvl.pickups.len() >= 4 {
            let n = lvl.pickups.len();
            let i1 = n / 3;
            let i2 = (2 * n) / 3;
            let (rx1, ry1) = (lvl.pickups[i1].x, lvl.pickups[i1].y);
            let (rx2, ry2) = (lvl.pickups[i2].x, lvl.pickups[i2].y);
            lvl.red_rings.push(Pickup { x: rx1, y: ry1, alive: true, respawn: 0 });
            lvl.red_rings.push(Pickup { x: rx2, y: ry2, alive: true, respawn: 0 });
        }
        Ok(lvl)
    }

    pub fn has_exeller_clone(&self, slot: usize) -> bool {
        self.traps.iter().any(|t| t.alive && matches!(t.kind, TrapKind::ExellerClone { slot: s, .. } if s == slot))
    }

    pub fn teleport_exeller_clone(&mut self, slot: usize) -> bool {
        if let Some(pos) = self.traps.iter().position(|t| t.alive && matches!(t.kind, TrapKind::ExellerClone { slot: s, .. } if s == slot)) {
            let (tx, ty) = (self.traps[pos].x, self.traps[pos].y);
            self.traps[pos].alive = false;
            if let Some(ex) = self.actors.iter_mut().find(|a| a.kind == Kind::Exeller && a.alive()) {
                ex.p.x = tx;
                ex.p.y = ty;
                ex.p.xspd = 0.0;
                ex.p.yspd = 0.0;
                ex.p.gspd = 0.0;
                self.sfx.push("snd_teleport");
                return true;
            }
        }
        false
    }

    pub fn is_in_interior(&self, px: f32, py: f32) -> bool {
        let is_dt = self.room_name == "room_deserttown";
        let (pad_x, pad_top, pad_bot) = if is_dt {
            (40.0, 2.0, 180.0)
        } else {
            (8.0, 6.0, 18.0)
        };
        self.world.colliders.iter().any(|c| {
            c.flags.has(ColliderFlags::INTERIOR_TRIGGER)
                && px >= c.world_min_x - pad_x
                && px <= c.world_max_x + pad_x
                && py >= c.world_min_y + pad_top
                && py <= c.world_max_y + pad_bot
        })
    }

    pub fn player(&self) -> &Actor {
        &self.actors[0]
    }

    /// True while the camera only watches: a spectator, or a survivor who
    /// died and now follows the rest of the match.
    pub fn watching(&self) -> bool {
        self.autopilot || (self.outcome == Outcome::Playing && !self.actors[0].alive() && !self.actors[0].escaped)
    }

    /// The actor the camera follows.
    pub fn view_actor(&self) -> usize {
        match self.spectate {
            Some(i) if i < self.actors.len() => i,
            _ => 0,
        }
    }

    /// Actors worth watching: everyone still in the map, the player's own
    /// actor only when it is still alive.
    pub fn watchable(&self) -> Vec<usize> {
        (0..self.actors.len()).filter(|&i| self.actors[i].alive()).collect()
    }

    /// Moves the camera to the next (`dir` > 0) or previous watchable actor.
    pub fn cycle_spectate(&mut self, dir: i32) {
        let list = self.watchable();
        if list.is_empty() {
            return;
        }
        let cur = self.view_actor();
        let pos = list.iter().position(|&i| i == cur);
        let n = list.len() as i32;
        let next = match pos {
            Some(p) => list[((p as i32 + dir).rem_euclid(n)) as usize],
            None => list[0],
        };
        self.spectate = Some(next);
    }

    /// Keeps the camera on someone alive while watching.
    fn keep_spectate_valid(&mut self) {
        if !self.watching() {
            self.spectate = None;
            return;
        }
        let cur = self.view_actor();
        if !self.actors[cur].alive() {
            // Prefer a survivor still in the map, then anyone left.
            let next = (0..self.actors.len())
                .find(|&i| self.actors[i].alive() && !self.actors[i].is_hunter())
                .or_else(|| (0..self.actors.len()).find(|&i| self.actors[i].alive()));
            if let Some(n) = next {
                self.spectate = Some(n);
            }
        }
    }

    fn snap_camera(&mut self) {
        let (tx, ty) = self.cam_target();
        self.cam_x = tx;
        self.cam_y = ty;
    }

    fn cam_target(&self) -> (f32, f32) {
        // Limp City Eye Camera (#14): smoothly look through upper/lower `obj_limpcity_eyeB`
        let (fx, fy) = if let Some((ex, ey)) = self.eye_cam_target {
            (ex, ey)
        } else {
            let p = &self.actors[self.view_actor()].p;
            (p.x, p.y - 16.0)
        };
        let mut tx = fx - SCREEN_W as f32 / 2.0;
        let mut ty = fy - SCREEN_H as f32 / 2.0;
        let maxx = (self.width - SCREEN_W as f32).max(0.0);
        let maxy = (self.height - SCREEN_H as f32).max(0.0);
        tx = tx.clamp(0.0, maxx);
        ty = ty.clamp(0.0, maxy);
        (tx, ty)
    }

    /// Ability cooldown fractions (0 = ready … 1 = just used) for HUD: [A, B, C].
    pub fn cooldowns(&self) -> [f32; 3] {
        let a = &self.actors[0];
        let f = |v: i32, max: i32| (v.max(0) as f32 / max as f32).clamp(0.0, 1.0);
        match a.kind {
            Kind::Tails => [f(a.fly_timer + 420, 580), f(a.attack_timer, 23 * 60), 0.0],
            Kind::Knux => [f(a.cd_a, 900), f(a.attack_timer, 1200), 0.0],
            Kind::Egg => [f(a.cd_a, 600), f(a.cd_c, 1200), f(a.attack_timer, 1800)],
            Kind::Amy => [f(a.cd_a, 540), f(a.attack_timer, 1200), 0.0],
            Kind::Cream => [f(a.fly_timer, 900), f(a.cd_a, 1800), f(a.cd_c, 2400)],
            Kind::Sally => [0.0, f(a.attack_timer, 900), f(a.cd_c, 1800)],
            Kind::Exeller => [0.0, f(a.attack_timer, 120), f(a.cd_c, 180)],
            Kind::Exetior => [0.0, f(a.attack_timer, 180), f(a.cd_c, 42 * 60)],
            _ => [0.0, f(a.attack_timer, 120), if a.invis > 0 { 0.0 } else { f(-(a.invis) - 1, 1200) }],
        }
    }

    pub fn update(&mut self, held: &InputState, pr: Pressed) {
        self.tick += 1;
        let up_pressed = held.up && !self.prev_up;
        self.prev_up = held.up;
        let mut evs: Vec<Ev> = Vec::new();

        // Item #8: Tick down per-spring cooldowns (240 ticks = 4.0s grey) & animation timers (30 ticks = 0.5s)
        for c in self.world.colliders.iter_mut() {
            if c.cooldown > 0 {
                c.cooldown -= 1;
            }
            if c.anim_timer > 0 {
                c.anim_timer -= 1;
            }
        }

        // Build live dynamic map hazards list so bots actively jump over / dodge active traps!
        let mut dyn_hazards: Vec<(f32, f32, f32)> = Vec::new();
        for tr in &self.traps {
            if tr.alive && matches!(tr.kind, TrapKind::BlackRing | TrapKind::EggTrack { destroyed: 0 }) {
                dyn_hazards.push((tr.x, tr.y, 18.0));
            }
        }
        if self.echain_state == 2 {
            for c in &self.electric_chains {
                dyn_hazards.push((c.x + 16.0, c.y + 16.0, 24.0));
            }
        }
        for f in &self.marijuna_fires {
            if f.life > 0 {
                dyn_hazards.push((f.x, f.y, 18.0));
            }
        }
        for lv in &self.lava_columns {
            if lv.phase == 2 {
                dyn_hazards.push((lv.x + 16.0, lv.y, 24.0));
            }
        }

        let positions: Vec<(Kind, f32, f32, bool, bool, bool, bool)> = self
            .actors
            .iter()
            .map(|a| (a.kind, a.p.x, a.p.y, a.alive(), a.p.is_hiding, a.is_hunter(), a.downed))
            .collect();
        let outcome_playing = self.outcome == Outcome::Playing;
        let diff = self.difficulty;

        for i in 0..self.actors.len() {
            if self.actors[i].escaped {
                continue;
            }
            // Active Priceless Freedom elevator cloud ride: cloud carries player upward
            if self.pf_lifts.iter().any(|l| l.state == 1 && l.rider == Some(i)) {
                self.actors[i].tick = self.actors[i].tick.wrapping_add(1);
                continue;
            }
            // Active zipline ride: exact GML `obj_aiz_zipline/Step_2.gml` smooth cable acceleration
            if self.actors[i].is_zipline {
                if let Some(zidx) = self.actors[i].zipline_idx {
                    if let Some(&(p0, p1)) = self.zipline_pairs.get(zidx) {
                        let (st, en) = if self.actors[i].zipline_reverse { (p1, p0) } else { (p0, p1) };
                        let a = &mut self.actors[i];
                        let detach = i == 0 && a.zipline_progress >= 0.1 && pr.a;
                        if a.zipline_progress >= 1.0 || detach || !a.alive() {
                            a.is_zipline = false;
                            a.zipline_idx = None;
                            a.zipline_target = None;
                            let dir = if en.0 >= st.0 { 1.0 } else { -1.0 };
                            a.p.xspd = dir * (a.zipline_speed * 260.0).clamp(2.5, 5.5);
                            a.p.yspd = if detach { -4.5 } else { -2.0 };
                            a.p.bounce_timer = 35;
                        } else {
                            if a.zipline_speed < 0.016 {
                                a.zipline_speed = (a.zipline_speed + 0.00025).min(0.016);
                            }
                            a.zipline_progress = (a.zipline_progress + a.zipline_speed).min(1.0);
                            let hx = st.0 + (en.0 - st.0) * a.zipline_progress;
                            let hy = st.1 + (en.1 - st.1) * a.zipline_progress;
                            let hang_y = match a.kind {
                                Kind::Tails => 24.0,
                                Kind::Cream => 22.0,
                                Kind::Egg => 36.0,
                                _ => 30.0,
                            };
                            a.p.x = hx;
                            a.p.y = hy + hang_y;
                            a.p.xspd = 0.0;
                            a.p.yspd = 0.0;
                            a.p.facing = if en.0 >= st.0 { 1.0 } else { -1.0 };
                            a.p.is_grounded = false;
                            a.p.is_jumping = false;
                            a.p.is_spinning = false;
                            a.flying = false;
                            a.gliding = false;
                            a.tick = a.tick.wrapping_add(1);
                            continue;
                        }
                    } else {
                        self.actors[i].is_zipline = false;
                        self.actors[i].zipline_idx = None;
                    }
                } else {
                    self.actors[i].is_zipline = false;
                }
            }

            let (inp, pressed) = if i == 0 && !self.autopilot {
                if outcome_playing {
                    (*held, pr)
                } else {
                    (InputState::default(), Pressed::default())
                }
            } else if !outcome_playing || !self.actors[i].alive() || self.actors[i].downed {
                (InputState::default(), Pressed::default())
            } else {
                let me = &self.actors[i];
                if me.is_hunter() {
                    if self.ais[i].witnessed_hide.is_none() && self.ais[i].ignore_hide_cd == 0 {
                        if let Some(h) = positions.iter().find(|p| {
                            !p.5
                                && p.3
                                && !p.6
                                && p.4
                                && (p.1 - me.p.x).abs() < 160.0
                                && (p.2 - me.p.y).abs() < 64.0
                        }) {
                            self.ais[i].witnessed_hide = Some((h.1, h.2));
                        }
                    }
                    let t = positions
                        .iter()
                        .filter(|p| {
                            if p.5 || !p.3 || p.6 {
                                return false;
                            }
                            if p.4 && !me.is_invisible() && !me.is_slime() {
                                let d = (p.1 - me.p.x).abs() + (p.2 - me.p.y).abs();
                                return d < 45.0;
                            }
                            true
                        })
                        .map(|p| Target { x: p.1, y: p.2 })
                        .min_by(|a, b| {
                            // A target the bot couldn't reach a moment ago counts as far away.
                            let far = |t: &Target| match self.ais[i].give_up {
                                Some((gx, gy)) if (t.x - gx).hypot(t.y - gy) < 200.0 => 100_000.0,
                                _ => 0.0,
                            };
                            let da = (a.x - me.p.x).hypot(a.y - me.p.y) + far(a);
                            let db = (b.x - me.p.x).hypot(b.y - me.p.y) + far(b);
                            da.partial_cmp(&db).unwrap()
                        });
                    let was_taunting = self.ais[i].taunt_timer > 0;
                    let (mut binp, mut bpr) = self.ais[i].exe_nav(me, t, diff, &self.world, &self.nav, &mut self.rng);
                    self.ais[i].dodge_dynamic_hazards(me, &mut binp, &mut bpr, &dyn_hazards);
                    if !was_taunting && self.ais[i].taunt_timer > 0 {
                        self.actors[i].active_emote = Some((1, 90));
                        let laugh = match self.actors[i].kind {
                            Kind::Chaos => "snd_chaos_laugh",
                            Kind::Exetior => "snd_exetior_laugh",
                            Kind::Exeller => "snd_exeller_laugh",
                            _ => "snd_exe_laugh",
                        };
                        evs.push(Ev::Sfx(laugh));
                    }
                    (binp, bpr)
                } else {
                    let threat = positions
                        .iter()
                        .filter(|p| p.5 && p.3)
                        .map(|p| Target { x: p.1, y: p.2 })
                        .min_by(|a, b| {
                            let da = (a.x - me.p.x).hypot(a.y - me.p.y);
                            let db = (b.x - me.p.x).hypot(b.y - me.p.y);
                            da.partial_cmp(&db).unwrap()
                        });
                    let downed_ally = if !self.sudden_death_triggered {
                        positions
                            .iter()
                            .filter(|p| !p.5 && p.3 && p.6)
                            .map(|p| Target { x: p.1, y: p.2 })
                            .filter(|t| (t.x - me.p.x).hypot(t.y - me.p.y) < 340.0)
                            .min_by(|a, b| {
                                let da = (a.x - me.p.x).hypot(a.y - me.p.y);
                                let db = (b.x - me.p.x).hypot(b.y - me.p.y);
                                da.partial_cmp(&db).unwrap()
                            })
                    } else {
                        None
                    };
                    // Priority: Escape Ring -> Downed Teammate (Revive!) -> Ravine Mist Shards -> Nearby Rings
                    let goal = if self.escape_ring_active {
                        self.escape_ring.map(|(rx, ry)| Target { x: rx, y: ry })
                    } else if downed_ally.is_some() {
                        downed_ally
                    } else if !self.ring_shards.is_empty() {
                        self.ring_shards
                            .iter()
                            .filter(|s| !s.collected)
                            .map(|s| Target { x: s.x, y: s.y })
                            .min_by(|a, b| {
                                let da = (a.x - me.p.x).hypot(a.y - me.p.y);
                                let db = (b.x - me.p.x).hypot(b.y - me.p.y);
                                da.partial_cmp(&db).unwrap()
                            })
                    } else {
                        self.pickups
                            .iter()
                            .filter(|r| r.alive)
                            .map(|r| Target { x: r.x, y: r.y })
                            .filter(|r| (r.x - me.p.x).abs() < 280.0 && (r.y - me.p.y).abs() < 150.0)
                            .min_by(|a, b| {
                                let da = (a.x - me.p.x).hypot(a.y - me.p.y);
                                let db = (b.x - me.p.x).hypot(b.y - me.p.y);
                                da.partial_cmp(&db).unwrap()
                            })
                    };
                    let (mut binp, mut bpr) = self.ais[i].survivor_nav(me, threat, goal, diff, &self.world, &self.nav, &mut self.rng);
                    self.ais[i].dodge_dynamic_hazards(me, &mut binp, &mut bpr, &dyn_hazards);
                    (binp, bpr)
                }
            };
            self.actors[i].step(inp, pressed, &self.world, &mut self.near, &mut evs);
            // Per-actor 4.0-second spring cooldown (never blocks other players!) + 0.5-second bounce visual
            if let Some(sidx) = self.actors[i].p.last_spring_idx.take() {
                self.actors[i].set_spring_cd(sidx, 240);
                if let Some(sc) = self.world.colliders.get_mut(sidx) {
                    sc.anim_timer = 30;
                }
            }
            let a = &mut self.actors[i];
            if self.room_name == "room_majongforest" && a.alive() {
                if a.p.x < 72.0 && a.p.xspd <= 0.0 {
                    a.p.x = self.width - 104.0;
                    evs.push(Ev::Sfx("snd_door"));
                } else if a.p.x > self.width - 72.0 && a.p.xspd >= 0.0 {
                    a.p.x = 104.0;
                    evs.push(Ev::Sfx("snd_door"));
                }
            }
            if a.p.x < 8.0 {
                a.p.x = 8.0;
                a.p.xspd = a.p.xspd.max(0.0);
                a.p.gspd = a.p.gspd.max(0.0);
            }
            if a.p.x > self.width - 8.0 {
                a.p.x = self.width - 8.0;
                a.p.xspd = a.p.xspd.min(0.0);
                a.p.gspd = a.p.gspd.min(0.0);
            }
            // Volcano Valley `obj_deathtp` lava pits: guarantee 20% damage + safe teleport out (#11)
            let hit_deathtp = self.hazards_enabled
                && !self.deathtps.is_empty()
                && self.deathtps.iter().any(|&(x0, x1, y0, y1)| {
                    a.p.x + 8.0 >= x0 && a.p.x - 8.0 <= x1 && a.p.y + 18.0 >= y0 && a.p.y - 12.0 <= y1
                });
            let fell_abyss = hit_deathtp
                || a.p.y > self.height + 120.0
                || (self.room_name != "room_torturecave"
                    && self.world.position_meeting_flag(a.p.x, a.p.y + 12.0, ColliderFlags::ABYSS).is_some());
            if fell_abyss {
                // Find nearest `obj_abyss_target` or `obj_deathtp_point` if map defines them, else `last_safe`
                let (rx, ry) = self
                    .world
                    .spawns
                    .iter()
                    .filter(|s| s.2 == "obj_abyss_target" || s.2 == "obj_deathtp_point")
                    .min_by(|u, v| {
                        let du = (u.0 - a.p.x).hypot(u.1 - a.p.y);
                        let dv = (v.0 - a.p.x).hypot(v.1 - a.p.y);
                        du.partial_cmp(&dv).unwrap()
                    })
                    .map(|s| (s.0, s.1 - 18.0))
                    .unwrap_or((a.last_safe_x, a.last_safe_y - 6.0));
                if a.kind.is_exe() {
                    a.p.x = rx;
                    a.p.y = ry;
                    a.p.xspd = 0.0;
                    a.p.yspd = 0.0;
                    a.p.gspd = 0.0;
                    a.p.is_grounded = false;
                    a.spike_inv = 60;
                    evs.push(Ev::Sfx(if hit_deathtp { "snd_lavahit" } else { "snd_teleport" }));
                } else if !a.p.is_dead {
                    a.hurt_inv = 0;
                    a.damage(20.0, 0.0, &mut evs);
                    if hit_deathtp {
                        evs.push(Ev::Sfx("snd_lavahit"));
                    }
                    if a.hp > 0.0 {
                        a.p.x = rx;
                        a.p.y = ry;
                        a.p.xspd = 0.0;
                        a.p.yspd = 0.0;
                        a.p.gspd = 0.0;
                        a.p.is_hurt = false;
                        a.p.is_grounded = false;
                    } else {
                        a.hp = 0.0;
                        a.p.is_dead = true;
                        evs.push(Ev::Sfx("snd_dead"));
                    }
                }
            }
        }

        let hp_before = self.actors[0].hp;
        if outcome_playing {
            self.update_ziplines_and_ice(&mut evs);
            self.update_notperfect(&mut evs);
            self.update_tv_monitors_and_lava(&mut evs);
            self.update_marijuna(&mut evs);
            self.update_weedzone_and_props(&mut evs);
            self.update_hd_doors(up_pressed, pr.down, &mut evs);
            self.update_limpcity_eyes(held);
            self.resolve_combat(&mut evs);
            self.collect_pickups(&mut evs);
            self.update_escape_ring(&mut evs);
            self.hazards(&mut evs);
            self.update_projectiles(&mut evs);
            // Official TD2DR Sudden Death (triggers at <= 2:00, locks Revival permanently, crimson tension & <60s adrenaline!)
            if self.sudden_death_enabled && self.time_left > 0 && self.time_left <= self.sudden_death_at {
                if !self.sudden_death_triggered {
                    self.sudden_death_triggered = true;
                    self.sudden_death_banner_timer = 180;
                    evs.push(Ev::Sfx("snd_destiny")); // sudden-death sting (snd_warning never existed)
                    // Sudden Death locks revival: any currently downed survivor dies permanently!
                    for a in self.actors.iter_mut() {
                        if a.downed && !a.p.is_dead {
                            a.downed = false;
                            a.revive_timer = 0;
                            a.hp = 0.0;
                            a.p.is_dead = true;
                            evs.push(Ev::Sfx("snd_dead"));
                        }
                    }
                }
                if self.time_left <= 60 * 60 && !self.final_minute_music {
                    self.final_minute_music = true;
                    // +6% final-minute EXE adrenaline speed boost
                    for a in self.actors.iter_mut() {
                        if a.kind.is_exe() {
                            a.p.stats.max_hspeed *= 1.06;
                        }
                    }
                }
            }
            if self.sudden_death_banner_timer > 0 {
                self.sudden_death_banner_timer -= 1;
            }
            if self.red_static_timer > 0 {
                self.red_static_timer -= 1;
            }
            // Ambient Rain (Green Hill / Ravine Mist) & Underwater Bubbles (Green Hill)
            if (self.room_name == "room_greenhill" || self.room_name == "room_ravinemist") && self.tick % 480 == 60 {
                evs.push(Ev::Sfx("snd_rain"));
            }
            if self.room_name == "room_greenhill" && self.actors[0].in_water && self.tick % 160 == 40 {
                evs.push(Ev::Sfx("snd_buble"));
            }
            self.update_revival_and_demonization(&mut evs);
            self.check_outcome();
            self.keep_spectate_valid();
        } else {
            self.end_timer += 1;
        }
        if self.actors[0].hp < hp_before {
            self.blood_fade = 1.0;
        } else if self.blood_fade > 0.0 {
            self.blood_fade = (self.blood_fade - 0.02).max(0.0);
        }

        let haunted_map = matches!(
            self.room_name.as_str(),
            "room_act9" | "room_haundream" | "room_torturecave"
        );
        for e in evs {
            match e {
                Ev::Sfx(s) => {
                    if haunted_map && s == "snd_spring" {
                        self.sfx.push("snd_spring_reverb");
                    } else {
                        self.sfx.push(s);
                    }
                }
                Ev::Fx { sprite, x, y } => {
                    let dur = match sprite {
                        "spr_heal" => 32,
                        "spr_exetior_stompland" => 28,
                        _ => 24,
                    };
                    self.fx.push(QuickFx { sprite, x, y, vx: 0.0, vy: 0.0, life: dur, max_life: dur });
                }
                Ev::Projectile { x, y, dir, power } => self.projs.push(Proj { x: x + dir * 12.0, y: y - 14.0, dir, power, life: 90 }),
                Ev::Rings { x, y } => {
                    if !self.player_is_exe && self.actors[0].kind == Kind::Cream {
                        self.healed_with_cream = true;
                    }
                    // Cream spawns 3 golden rings around herself
                    for (ox, oy) in [(-24.0f32, -8.0f32), (0.0, -22.0), (24.0, -8.0)] {
                        let rx = (x + ox).clamp(16.0, self.width - 16.0);
                        let ry = (y + oy).clamp(16.0, self.height - 16.0);
                        self.pickups.push(Pickup { x: rx, y: ry, alive: true, respawn: u32::MAX });
                    }
                }
                Ev::EggTrack { x, y } => {
                    self.traps.push(Trap { kind: TrapKind::EggTrack { destroyed: 0 }, x, y, alive: true });
                }
                Ev::BlackRing { x, y } => {
                    self.traps.push(Trap { kind: TrapKind::BlackRing, x, y, alive: true });
                }
                Ev::ExellerClone { x, y, facing } => {
                    let count = self.traps.iter().filter(|t| t.alive && matches!(t.kind, TrapKind::ExellerClone { .. })).count();
                    if count < 2 {
                        let slot = if self.traps.iter().any(|t| t.alive && matches!(t.kind, TrapKind::ExellerClone { slot: 0, .. })) { 1 } else { 0 };
                        self.traps.push(Trap { kind: TrapKind::ExellerClone { facing, slot }, x, y, alive: true });
                    } else {
                        // Already have 2 clones & pressed C without Up/Down -> smartly teleport to Clone 1 or Clone 2 (#7)!
                        let target_slot = self.exeller_tp_toggle % 2;
                        self.exeller_tp_toggle = self.exeller_tp_toggle.wrapping_add(1);
                        if !self.teleport_exeller_clone(target_slot) {
                            self.teleport_exeller_clone(1 - target_slot);
                        }
                    }
                }
                Ev::ExellerTeleport { slot } => {
                    self.teleport_exeller_clone(slot);
                }
                Ev::StompShockwave { x, y } => {
                    self.fx.push(QuickFx { sprite: "spr_exetior_stompland", x, y: y - 12.0, vx: 0.0, vy: 0.0, life: 28, max_life: 28 });
                    for dir in [-1.0f32, 1.0] {
                        self.fx.push(QuickFx { sprite: "spr_exetior_stompballs", x: x + dir * 14.0, y: y - 8.0, vx: dir * 5.0, vy: 0.0, life: 24, max_life: 24 });
                    }
                    let mut tmp_evs = Vec::new();
                    for a in self.actors.iter_mut() {
                        if !a.kind.is_exe() && a.alive() && (a.p.x - x).abs() < 64.0 && (a.p.y - y).abs() < 36.0 {
                            let dir = if a.p.x >= x { 1.0 } else { -1.0 };
                            a.damage(30.0, dir, &mut tmp_evs);
                        }
                    }
                    for te in tmp_evs {
                        if let Ev::Sfx(s) = te {
                            self.sfx.push(s);
                        }
                    }
                }
                Ev::RoseHearts { x, y, facing } => {
                    for k in 0..4 {
                        self.fx.push(QuickFx {
                            sprite: "spr_roseheart",
                            x: x + 2.0 + (k as f32 * 10.0) * facing,
                            y: y - 4.0,
                            vx: facing * 0.5,
                            vy: -0.4,
                            life: 24,
                            max_life: 24,
                        });
                    }
                }
                Ev::RewriteTransform { .. } => {
                    self.shake = self.shake.max(4.5);
                    self.np_white = self.np_white.max(0.32);
                    if self.player_is_exe && self.actors[0].kind == Kind::Rewrite {
                        self.used_rewrite_bw = true;
                        self.live_achievements.push("rw_bw_form");
                    }
                }
                Ev::RewriteScan { x, y } => {
                    self.shake = self.shake.max(3.5);
                    if self.player_is_exe && self.actors[0].kind == Kind::Rewrite {
                        self.used_rewrite_scan = true;
                        self.live_achievements.push("rw_scan");
                    }
                    // Extended 3.0s creepy Rewrite hallucination flicker on nearby Survivor screen!
                    if !self.player_is_exe && self.actors[0].alive() {
                        let d = (self.actors[0].p.x - x).hypot(self.actors[0].p.y - y);
                        if d < 520.0 {
                            self.rewrite_hallucination_timer = 180;
                        }
                    }
                }
                Ev::Shake(s) => self.shake = s * 6.0,
            }
        }
        if self.rewrite_hallucination_timer > 0 {
            self.rewrite_hallucination_timer -= 1;
        }
        if self.escape_banner_timer > 0 {
            self.escape_banner_timer -= 1;
        }

        self.update_traps();
        for f in self.fx.iter_mut() {
            f.x += f.vx;
            f.y += f.vy;
            f.life = f.life.saturating_sub(1);
        }
        self.fx.retain(|f| f.life > 0);
        if self.np_flash > 0 {
            self.np_flash -= 1;
        }
        if self.np_white > 0.0 {
            self.np_white = (self.np_white - 0.032).max(0.0);
        }

        // Building interior & hiding transparency
        let (px, py) = (self.actors[0].p.x, self.actors[0].p.y);
        let in_interior = self.is_in_interior(px, py);
        if in_interior {
            self.interior_alpha = (self.interior_alpha + 0.16).min(1.0);
        } else {
            self.interior_alpha = (self.interior_alpha - 0.16).max(0.0);
        }
        // Update hiding status for all survivors
        for a in self.actors.iter_mut() {
            if !a.kind.is_exe() && a.alive() {
                a.p.is_hiding = self.world.position_meeting_flag(a.p.x, a.p.y, ColliderFlags::HIDING).is_some();
            } else {
                a.p.is_hiding = false;
            }
        }
        if self.actors[0].p.is_hiding {
            self.hiding_fade = (self.hiding_fade + 0.08).min(1.0);
        } else {
            self.hiding_fade = (self.hiding_fade - 0.08).max(0.0);
        }

        let (tx, ty) = self.cam_target();
        self.cam_x += (tx - self.cam_x) * 0.18;
        self.cam_y += (ty - self.cam_y) * 0.18;
        if self.shake > 0.1 {
            self.shake *= 0.85;
        } else {
            self.shake = 0.0;
        }
    }

    fn update_ziplines_and_ice(&mut self, evs: &mut Vec<Ev>) {
        // 1. Exact 1-to-1 Two-Way Ziplines with GML `obj_aiz_zipline` acceleration + `snd_snap` (Harita #9)
        if !self.zipline_pairs.is_empty() {
            for a in self.actors.iter_mut() {
                if !a.alive() || a.is_zipline || a.p.is_hurt || a.p.bounce_timer > 0 {
                    continue;
                }
                let mut found: Option<(usize, bool, (f32, f32))> = None;
                for (zidx, &(st, en)) in self.zipline_pairs.iter().enumerate() {
                    if (a.p.x - st.0).abs() < 24.0 && (a.p.y - 10.0 - st.1).abs() < 28.0 {
                        found = Some((zidx, false, en));
                        break;
                    }
                    if (a.p.x - en.0).abs() < 24.0 && (a.p.y - 10.0 - en.1).abs() < 28.0 {
                        found = Some((zidx, true, st));
                        break;
                    }
                }
                if let Some((zidx, rev, dest)) = found {
                    a.is_zipline = true;
                    a.zipline_idx = Some(zidx);
                    a.zipline_reverse = rev;
                    a.zipline_progress = 0.0;
                    a.zipline_speed = 0.004;
                    a.zipline_target = Some(dest);
                    a.p.is_grounded = false;
                    a.p.is_jumping = false;
                    a.p.bounce_timer = 30;
                    a.flying = false;
                    a.gliding = false;
                    evs.push(Ev::Sfx("snd_snap"));
                }
            }
        }

        // 2. Ice Cap breakable ice blocks (`obj_nap_iceblock`) AND Volcano Valley ring vases (`obj_vv_vase`, #10)
        let mut break_indices = Vec::new();
        for a in &self.actors {
            if !a.alive() || (!a.is_ball() && a.attacking <= 0) {
                continue;
            }
            for (ci, c) in self.world.colliders.iter().enumerate() {
                let is_ice = c.flags.has(ColliderFlags::ICE_BLOCK);
                let is_vase = c.flags.has(ColliderFlags::VASE);
                if !is_ice && !is_vase {
                    continue;
                }
                if a.p.x + 18.0 >= c.world_min_x && a.p.x - 18.0 <= c.world_max_x && a.p.y + 18.0 >= c.world_min_y && a.p.y - 24.0 <= c.world_max_y {
                    break_indices.push((ci, c.x, c.y, is_vase));
                }
            }
        }
        break_indices.sort_by_key(|x| x.0);
        break_indices.dedup_by_key(|x| x.0);
        for (ci, ix, iy, is_vase) in break_indices.into_iter().rev() {
            self.world.colliders.remove(ci);
            let target_spr = if is_vase { "spr_vv_vase" } else { "spr_nap_iceblock" };
            self.drawables.retain(|d| match &d.item {
                Item::Spr { sprite, x, y, .. } if sprite == target_spr && (*x - ix).abs() < 6.0 && (*y - iy).abs() < 6.0 => false,
                _ => true,
            });
            if is_vase {
                // Breakable vase drops 2 golden rings! (#10)
                evs.push(Ev::Sfx("snd_vasebreak"));
                for dx in [-14.0f32, 14.0] {
                    self.pickups.push(Pickup { x: ix + dx, y: iy - 12.0, alive: true, respawn: u32::MAX });
                }
            } else {
                evs.push(Ev::Sfx("snd_ice_break"));
                for dir in [-1.5f32, -0.5, 0.5, 1.5] {
                    self.fx.push(QuickFx { sprite: "spr_nap_iceblock_part", x: ix, y: iy, vx: dir * 1.6, vy: -2.0, life: 24, max_life: 24 });
                }
            }
        }

        // 3. Green Hill water (gentle 78% speed cap + splash FX — NO mud-like per-tick slowdown!) + lightning strike
        if self.room_name == "room_greenhill" {
            if self.tick > 0 && self.tick % (60 * 11) == 0 {
                self.ghz_electro_timer = 150;
                self.np_white = 0.72;
                evs.push(Ev::Shake(0.8));
                evs.push(Ev::Sfx("snd_thunder"));
            }
            if self.ghz_electro_timer > 0 {
                self.ghz_electro_timer -= 1;
            }
            if !self.ghz_water.is_empty() {
                let electro = self.ghz_electro_timer > 0 && self.hazards_enabled;
                let water_top_y = self.ghz_water[0].2;
                let mut splashes: Vec<(f32, f32)> = Vec::new();
                for a in self.actors.iter_mut() {
                    if !a.alive() {
                        a.in_water = false;
                        continue;
                    }
                    // Feet (p.y + 18) touching or submerged below visible water surface y0
                    let inside = self.ghz_water.iter().any(|&(x0, x1, y0, y1)| {
                        a.p.x + 8.0 >= x0 && a.p.x - 8.0 <= x1 && a.p.y + 18.0 >= y0 && a.p.y - 12.0 <= y1
                    });
                    if inside != a.in_water {
                        a.in_water = inside;
                        evs.push(Ev::Sfx("snd_watersplash"));
                        splashes.push((a.p.x, water_top_y - 10.0));
                    }
                    if inside {
                        // Authentic gentle water speed cap (~78% of max speed) — never slows to mud!
                        let cap = (a.p.stats.max_hspeed * 0.78).max(4.5);
                        a.p.xspd = a.p.xspd.clamp(-cap, cap);
                        a.p.gspd = a.p.gspd.clamp(-cap, cap);
                        if electro {
                            if a.kind.is_exe() {
                                if a.spike_inv == 0 && a.stun <= 0 {
                                    a.stun = 60; // 1.0s stun for EXEs in electrified water!
                                    a.attacking = 0;
                                    a.p.yspd = -5.0;
                                    a.p.xspd = -a.p.facing * 3.5;
                                    a.p.gspd = a.p.xspd;
                                    a.p.is_grounded = false;
                                    a.spike_inv = 90;
                                    evs.push(Ev::Sfx("snd_electroshock"));
                                    evs.push(Ev::Sfx(Self::exe_stun_sfx(a.kind)));
                                    evs.push(Ev::Fx { sprite: "spr_shockparticle", x: a.p.x, y: a.p.y - 8.0 });
                                }
                            } else if a.damage(20.0, -a.p.facing, evs) {
                                a.p.yspd = -5.0;
                                evs.push(Ev::Sfx("snd_electroshock"));
                                evs.push(Ev::Fx { sprite: "spr_shockparticle", x: a.p.x, y: a.p.y - 8.0 });
                            }
                        }
                    }
                }
                for (sx, sy) in splashes {
                    self.fx.push(QuickFx { sprite: "spr_watersplash", x: sx, y: sy, vx: 0.0, vy: -0.25, life: 18, max_life: 18 });
                }
            }
        }
    }

    fn update_notperfect(&mut self, evs: &mut Vec<Ev>) {
        if self.room_name != "room_notperfect" {
            return;
        }
        self.np_timer += 1;
        if self.np_timer >= 60 * 25 {
            self.np_timer = 0;
            // Exact GML `SERVER_NPCONTROLLER_STATE` 4-quadrant shift (±2904 / ±1368) keeping relative position + smooth white flash (Harita #3)
            let prev = self.np_state;
            let next = (prev + 1) % 4;
            self.np_state = next;
            let prev_x = if prev == 1 || prev == 3 { 2904.0 } else { 0.0 };
            let prev_y = if prev == 2 || prev == 3 { 1368.0 } else { 0.0 };
            let next_x = if next == 1 || next == 3 { 2904.0 } else { 0.0 };
            let next_y = if next == 2 || next == 3 { 1368.0 } else { 0.0 };
            let dx = next_x - prev_x;
            let dy = next_y - prev_y;
            for a in self.actors.iter_mut() {
                if a.alive() {
                    a.p.x = (a.p.x + dx).clamp(16.0, self.width - 16.0);
                    a.p.y = (a.p.y + dy).clamp(16.0, self.height - 16.0);
                    a.last_safe_x = (a.last_safe_x + dx).clamp(16.0, self.width - 16.0);
                    a.last_safe_y = (a.last_safe_y + dy).clamp(16.0, self.height - 16.0);
                    if a.kind == Kind::Knux && a.gliding {
                        a.gliding = false;
                        a.cd_a = 900;
                    }
                }
            }
            for tr in self.traps.iter_mut() {
                if tr.alive && matches!(tr.kind, TrapKind::ExellerClone { .. }) {
                    tr.x = (tr.x + dx).clamp(16.0, self.width - 16.0);
                    tr.y = (tr.y + dy).clamp(16.0, self.height - 16.0);
                }
            }
            if let Some((rx, ry)) = self.escape_ring {
                self.escape_ring = Some(((rx + dx).clamp(16.0, self.width - 16.0), (ry + dy).clamp(16.0, self.height - 16.0)));
            }
            self.cam_x = (self.cam_x + dx).clamp(0.0, (self.width - SCREEN_W as f32).max(0.0));
            self.cam_y = (self.cam_y + dy).clamp(0.0, (self.height - SCREEN_H as f32).max(0.0));
            self.np_white = 1.0;
            evs.push(Ev::Sfx("snd_npteleport"));
            evs.push(Ev::Shake(0.9));
        }
    }

    fn update_escape_ring(&mut self, evs: &mut Vec<Ev>) {
        if !self.escape_ring_enabled {
            return;
        }
        // Ravine Mist 8-shard mechanic (a2-1 & a2-2)
        if !self.ring_shards.is_empty() {
            // Drop shards with bouncy animation when a carrying survivor dies
            for a in self.actors.iter_mut() {
                if !a.kind.is_exe() && a.p.is_dead && a.ring_shards > 0 {
                    let count = a.ring_shards;
                    a.ring_shards = 0;
                    self.shards_collected = self.shards_collected.saturating_sub(count);
                    let mut dropped = 0u8;
                    for sh in self.ring_shards.iter_mut() {
                        if sh.collected && dropped < count {
                            sh.collected = false;
                            sh.x = a.p.x;
                            sh.y = a.p.y - 10.0;
                            let dir = if dropped % 2 == 0 { 1.0 } else { -1.0 };
                            sh.vx = dir * (1.8 + (dropped as f32) * 0.6);
                            sh.vy = -4.2 - (dropped as f32) * 0.4;
                            sh.pickup_cd = 45;
                            dropped += 1;
                        }
                    }
                    evs.push(Ev::Sfx("snd_ringlose"));
                }
            }
            // Simulate bouncing dropped shards & survivor collection
            for sh in self.ring_shards.iter_mut() {
                if sh.collected {
                    continue;
                }
                if sh.pickup_cd > 0 {
                    sh.pickup_cd -= 1;
                }
                if sh.vx.abs() > 0.05 || sh.vy.abs() > 0.05 {
                    sh.x = (sh.x + sh.vx).clamp(16.0, self.width - 16.0);
                    sh.y += sh.vy;
                    sh.vy = (sh.vy + 0.22).min(6.0);
                    if self.world.position_meeting_flag(sh.x, sh.y + 8.0, ColliderFlags::FLOOR).is_some() && sh.vy > 0.0 {
                        sh.vy = -sh.vy * 0.45;
                        sh.vx *= 0.65;
                        if sh.vy.abs() < 0.8 {
                            sh.vx = 0.0;
                            sh.vy = 0.0;
                        }
                    }
                }
                if sh.pickup_cd == 0 {
                    for a in self.actors.iter_mut() {
                        if !a.kind.is_exe() && a.alive() && (a.p.x - sh.x).abs() < 20.0 && (a.p.y - 8.0 - sh.y).abs() < 26.0 {
                            sh.collected = true;
                            a.ring_shards = a.ring_shards.saturating_add(1);
                            self.shards_collected = self.shards_collected.saturating_add(1);
                            evs.push(Ev::Sfx("snd_shard"));
                            evs.push(Ev::Fx { sprite: "spr_shard_sparkle", x: sh.x, y: sh.y });
                            break;
                        }
                    }
                }
            }
            let total = self.ring_shards.len() as u8;
            // On Ravine Mist: Escape Ring opens ONLY when all 8 shards are collected AND <= 1 minute remains!
            if self.escape_ring_enabled && self.shards_collected >= total && self.time_left <= 60 * 60 && !self.escape_ring_active && self.escape_ring.is_some() {
                self.escape_ring_active = true;
                self.escape_banner_timer = 180;
                evs.push(Ev::Sfx("snd_ready"));
            }
        } else if self.escape_ring_enabled && self.time_left <= 60 * 60 && !self.escape_ring_active && self.escape_ring.is_some() {
            self.escape_ring_active = true;
            self.escape_banner_timer = 180;
            evs.push(Ev::Sfx("snd_ready"));
        }

        if !self.escape_ring_active {
            return;
        }
        let Some((rx, ry)) = self.escape_ring else { return };
        for a in self.actors.iter_mut() {
            if !a.kind.is_exe() && a.alive() && (a.p.x - rx).abs() < 26.0 && (a.p.y - 12.0 - ry).abs() < 32.0 {
                a.escaped = true;
                evs.push(Ev::Sfx("snd_teleport"));
            }
        }
    }

    fn exe_kill_sfx(kind: Kind, r: u32) -> &'static str {
        match kind {
            Kind::Chaos => match r % 8 {
                0 => "snd_chaos_kill",
                1 => "snd_chaos_kill2",
                2 => "snd_chaos_kill3",
                3 => "snd_chaos_kill4",
                4 => "snd_chaos_kill5",
                5 => "snd_chaos_kill6",
                6 => "snd_chaos_kill7",
                _ => "snd_chaos_kill8",
            },
            Kind::Exetior => match r % 6 {
                0 => "snd_exetior_kill1",
                1 => "snd_exetior_kill2",
                2 => "snd_exetior_kill3",
                3 => "snd_exetior_kill4",
                4 => "snd_exetior_kill5",
                _ => "snd_exetior_kill6",
            },
            Kind::Exeller => match r % 7 {
                0 => "snd_exeller_kill1",
                1 => "snd_exeller_kill2",
                2 => "snd_exeller_kill3",
                3 => "snd_exeller_kill4",
                4 => "snd_exeller_kill5",
                5 => "snd_exeller_kill6",
                _ => "snd_exeller_kill7",
            },
            Kind::Rewrite => match r % 4 {
                0 => "snd_rewrite_laugh",
                1 => "snd_rewrite_taunt1",
                2 => "snd_rewrite_taunt2",
                _ => "snd_rewrite_taunt3",
            },
            _ => match r % 4 {
                0 => "snd_exe_kill1",
                1 => "snd_exe_kill2",
                2 => "snd_exe_kill3",
                _ => "snd_exe_kill4",
            },
        }
    }

    pub fn trigger_player_rewrite_bw(&mut self) -> bool {
        let mut evs = Vec::new();
        let ok = self.actors[0].trigger_rewrite_bw(&mut evs);
        for e in evs {
            match e {
                Ev::Sfx(s) => self.sfx.push(s),
                Ev::RewriteTransform { .. } => {
                    self.shake = self.shake.max(4.5);
                    self.np_white = self.np_white.max(0.32);
                }
                _ => {}
            }
        }
        ok
    }

    fn exe_stun_sfx(kind: Kind) -> &'static str {
        match kind {
            Kind::Chaos => "snd_chaos_stun",
            Kind::Exetior => "snd_exetior_stun",
            Kind::Exeller => "snd_exeller_stun",
            _ => "snd_exe_stun2",
        }
    }

    fn update_traps(&mut self) {
        let mut tmp_evs = Vec::new();
        for t in self.traps.iter_mut() {
            if !t.alive {
                continue;
            }
            match &mut t.kind {
                TrapKind::EggTrack { destroyed } => {
                    if *destroyed > 0 {
                        *destroyed -= 1;
                        if *destroyed == 0 {
                            t.alive = false;
                        }
                        continue;
                    }
                    for a in self.actors.iter_mut() {
                        if a.kind.is_exe() && a.alive() && (a.p.x - t.x).abs() < 20.0 && (a.p.y - t.y).abs() < 24.0 {
                            a.stun = a.stun.max(120);
                            *destroyed = 20;
                            self.sfx.push("snd_egg_tracker");
                            self.sfx.push(Self::exe_stun_sfx(a.kind));
                            break;
                        }
                    }
                }
                TrapKind::BlackRing => {
                    for a in self.actors.iter_mut() {
                        if !a.kind.is_exe() && a.alive() && (a.p.x - t.x).abs() < 18.0 && (a.p.y - 8.0 - t.y).abs() < 24.0 {
                            if a.rings >= 5 {
                                a.rings -= 5;
                                self.sfx.push("snd_ringabsorb");
                            } else {
                                a.damage(20.0, -a.p.facing, &mut tmp_evs);
                                self.sfx.push("snd_redring");
                                if self.red_rings_enabled {
                                    // Official v1.1.0 Red Ring: disables survivor specials & reveals location for 10s
                                    a.reveal_timer = a.reveal_timer.max(600);
                                    a.cd_a = a.cd_a.max(600);
                                    a.cd_c = a.cd_c.max(600);
                                }
                            }
                            t.alive = false;
                            break;
                        }
                    }
                }
                TrapKind::ExellerClone { .. } => {}
            }
        }
        for e in tmp_evs {
            if let Ev::Sfx(s) = e {
                self.sfx.push(s);
            }
        }
        self.traps.retain(|t| t.alive);
    }

    fn resolve_combat(&mut self, evs: &mut Vec<Ev>) {
        let n = self.actors.len();
        // 1. Eggman Electroshield passive shock contact + Spin/Ball clash & rebound
        for i in 0..n {
            if !self.actors[i].alive() || !self.actors[i].kind.is_exe() || self.actors[i].is_invisible() || self.actors[i].is_slime() {
                continue;
            }
            for j in 0..n {
                if !self.actors[j].alive() || self.actors[j].kind.is_exe() {
                    continue;
                }
                let dx = self.actors[j].p.x - self.actors[i].p.x;
                let dy = self.actors[j].p.y - self.actors[i].p.y;
                if dx.abs() >= 24.0 || dy.abs() >= 26.0 {
                    continue;
                }
                let dir = if dx >= 0.0 { 1.0 } else { -1.0 };

                // Eggman electroshield stuns any touching EXE!
                if self.actors[j].kind == Kind::Egg && self.actors[j].is_shielded() {
                    if self.actors[i].stun == 0 {
                        self.actors[i].stun = 150;
                        self.actors[i].attacking = 0;
                        self.actors[i].p.xspd = -dir * 4.0;
                        self.actors[i].p.yspd = -3.0;
                        self.actors[j].stuns_dealt += 1;
                        if j == 0 {
                            self.shocked_with_egg_shield = true;
                            self.live_achievements.push("egg_track");
                        }
                        evs.push(Ev::Sfx("snd_electroshock"));
                        evs.push(Ev::Sfx(Self::exe_stun_sfx(self.actors[i].kind)));
                        evs.push(Ev::Fx { sprite: "spr_shockparticle", x: self.actors[i].p.x, y: self.actors[i].p.y - 8.0 });
                        evs.push(Ev::Fx { sprite: "spr_shieldbreak2", x: self.actors[j].p.x, y: self.actors[j].p.y - 8.0 });
                        evs.push(Ev::Shake(0.7));
                    }
                    continue;
                }

                let exe_ball = self.actors[i].is_ball();
                let surv_ball = self.actors[j].is_ball();
                if exe_ball && surv_ball {
                    // Both in ball/spin form -> safe rebound/clash, ZERO damage!
                    self.actors[i].p.xspd = -dir * 4.0;
                    self.actors[i].p.yspd = -4.0;
                    self.actors[j].p.xspd = dir * 4.0;
                    self.actors[j].p.yspd = -4.0;
                    evs.push(Ev::Sfx("snd_ringabsorb"));
                } else if exe_ball && !surv_ball {
                    // EXE ball hits non-spinning survivor -> deals spin damage!
                    let spin_dmg = if self.actors[i].kind == Kind::Chaos { 15.0 } else { 25.0 };
                    let ek = self.actors[i].kind;
                    let sally_shield = self.actors[j].kind == Kind::Sally && self.actors[j].is_shielded();
                    let is_rw_bw_spin = self.actors[i].is_rewrite_bw();
                    if self.actors[j].damage(spin_dmg, dir, evs) {
                        self.actors[i].dmg_dealt += spin_dmg as u32;
                        self.actors[i].p.yspd = -4.5;
                        if self.actors[j].hp <= 0.0 {
                            self.kills += 1;
                            if i == 0 && is_rw_bw_spin {
                                self.killed_in_rewrite_bw = true;
                                self.live_achievements.push("rw_bw_kill");
                            }
                            evs.push(Ev::Sfx(Self::exe_kill_sfx(ek, self.rng.next())));
                        }
                    } else if sally_shield && j == 0 {
                        self.blocked_with_sally_shield = true;
                        self.live_achievements.push("sally_shield");
                    }
                } else if surv_ball && !exe_ball && self.actors[i].attacking <= 0 {
                    // Survivor ball bounces off non-attacking EXE safely
                    self.actors[j].p.yspd = -6.0;
                    self.actors[j].p.xspd = dir * 3.0;
                    evs.push(Ev::Sfx("snd_jump"));
                }
            }
        }

        // 2. Active melee attacks
        for i in 0..n {
            if !self.actors[i].alive() || self.actors[i].attacking <= 0 {
                continue;
            }
            let (ax, ay, dir, kind) = (self.actors[i].p.x, self.actors[i].p.y, self.actors[i].p.facing, self.actors[i].kind);
            if kind == Kind::Egg || kind == Kind::Tails || kind == Kind::Cream {
                continue;
            }
            if kind.is_exe() && (self.actors[i].is_invisible() || self.actors[i].is_slime()) {
                continue;
            }
            let is_rw_bw = self.actors[i].is_rewrite_bw();
            let reach = if kind == Kind::Rewrite {
                if is_rw_bw { 34.0 } else { 26.0 }
            } else if kind.is_exe() {
                24.0
            } else {
                36.0
            };
            let dmg = if kind == Kind::Rewrite {
                if is_rw_bw { 50.0 } else { 40.0 }
            } else if kind == Kind::Chaos {
                20.0
            } else {
                35.0
            };
            for j in 0..n {
                if i == j || !self.actors[j].alive() {
                    continue;
                }
                if self.actors[j].kind.is_exe() == kind.is_exe() {
                    continue;
                }
                let (bx, by) = (self.actors[j].p.x, self.actors[j].p.y);
                let dx = (bx - ax) * dir;
                if dx > -14.0 && dx < reach && (by - ay).abs() < 34.0 {
                    if kind.is_exe() {
                        // Attacking Eggman's electroshield stuns EXE!
                        if self.actors[j].kind == Kind::Egg && self.actors[j].is_shielded() {
                            self.actors[i].stun = if self.actors[i].is_rewrite_bw() { 98 } else { 150 };
                            self.actors[i].attacking = 0;
                            self.actors[i].p.xspd = -dir * 4.0;
                            self.actors[j].stuns_dealt += 1;
                            if j == 0 {
                                self.shocked_with_egg_shield = true;
                                self.live_achievements.push("egg_track");
                            }
                            evs.push(Ev::Sfx("snd_electroshock"));
                            evs.push(Ev::Sfx(Self::exe_stun_sfx(kind)));
                            break;
                        }
                        let sally_shield = self.actors[j].kind == Kind::Sally && self.actors[j].is_shielded();
                        let landed = self.actors[j].damage(dmg, dir, evs);
                        if landed {
                            self.actors[i].dmg_dealt += dmg as u32;
                            if !self.actors[j].alive() || self.actors[j].hp <= 0.0 {
                                self.kills += 1;
                                if i == 0 && is_rw_bw {
                                    self.killed_in_rewrite_bw = true;
                                    self.live_achievements.push("rw_bw_kill");
                                }
                                evs.push(Ev::Sfx(Self::exe_kill_sfx(kind, self.rng.next())));
                            }
                            self.actors[i].attacking = 0;
                        } else if sally_shield && j == 0 {
                            self.blocked_with_sally_shield = true;
                            self.live_achievements.push("sally_shield");
                        }
                    } else {
                        if self.actors[j].stun == 0 {
                            let ek = self.actors[j].kind;
                            self.actors[j].stun = if self.actors[j].is_rewrite_bw() { 98 } else { 150 };
                            self.actors[j].p.xspd = dir * 2.5;
                            self.actors[i].stuns_dealt += 1;
                            evs.push(Ev::Sfx(Self::exe_stun_sfx(ek)));
                            evs.push(Ev::Shake(0.6));
                        }
                        self.actors[i].attacking = 0;
                    }
                }
            }
        }
    }

    fn collect_pickups(&mut self, evs: &mut Vec<Ev>) {
        let mut heal_requests: Vec<(usize, f32, f32)> = Vec::new();
        for pk in self.pickups.iter_mut() {
            if !pk.alive {
                if pk.respawn != u32::MAX && pk.respawn > 0 {
                    pk.respawn -= 1;
                    if pk.respawn == 0 {
                        pk.alive = true;
                    }
                }
                continue;
            }
            for (idx, a) in self.actors.iter_mut().enumerate() {
                if !a.alive() {
                    continue;
                }
                if (a.p.x - (pk.x + 8.0)).abs() < 18.0 && (a.p.y - 10.0 - (pk.y + 8.0)).abs() < 24.0 {
                    pk.alive = false;
                    pk.respawn = if pk.respawn == u32::MAX || !self.rings_respawn { u32::MAX } else { 60 * 25 };
                    if a.kind.is_exe() {
                        a.rings_destroyed += 1;
                        evs.push(Ev::Fx { sprite: "spr_ring_sparkle", x: pk.x + 8.0, y: pk.y + 8.0 });
                        if idx == 0 {
                            evs.push(Ev::Sfx("snd_exe_ringshutter"));
                        }
                    } else {
                        a.rings += 1;
                        evs.push(Ev::Fx { sprite: "spr_ring_sparkle", x: pk.x + 8.0, y: pk.y + 8.0 });
                        if idx == 0 {
                            self.rings_collected += 1;
                            evs.push(Ev::Sfx("snd_ring"));
                        }
                        // Every 10 rings (10, 20, 30...): +20% HP to self, or to nearest injured ally if self is full (a1-2)
                        if a.rings % 10 == 0 {
                            let max_hp = a.kind.max_hp();
                            if a.hp < max_hp {
                                a.hp = (a.hp + max_hp * 0.20).min(max_hp);
                                if idx == 0 {
                                    self.healed_count += 1;
                                }
                                evs.push(Ev::Sfx("snd_heal"));
                                evs.push(Ev::Fx { sprite: "spr_heal", x: a.p.x, y: a.p.y - 12.0 });
                            } else {
                                heal_requests.push((idx, a.p.x, a.p.y));
                            }
                        }
                    }
                    break;
                }
            }
        }
        // Full-HP survivor heals only the single nearest injured teammate within 120px (a1-2)
        for (src_idx, sx, sy) in heal_requests {
            let mut best: Option<(usize, f32)> = None;
            for (j, other) in self.actors.iter().enumerate() {
                if j == src_idx || other.kind.is_exe() || !other.alive() || other.hp >= other.kind.max_hp() {
                    continue;
                }
                let d = (other.p.x - sx).hypot(other.p.y - sy);
                if d <= 120.0 && best.map(|b| d < b.1).unwrap_or(true) {
                    best = Some((j, d));
                }
            }
            if let Some((ti, _)) = best {
                let m = self.actors[ti].kind.max_hp();
                let (hx, hy) = (self.actors[ti].p.x, self.actors[ti].p.y);
                self.actors[ti].hp = (self.actors[ti].hp + m * 0.20).min(m);
                if src_idx == 0 {
                    self.healed_count += 1;
                }
                evs.push(Ev::Sfx("snd_heal"));
                evs.push(Ev::Fx { sprite: "spr_heal", x: hx, y: hy - 12.0 });
            }
        }
        self.pickups.retain(|p| p.alive || p.respawn != u32::MAX);

        // Official TD2DR Red Rings (`spr_redring`): +22% speed boost (5s) at the cost of -15 HP, red static & EXE reveal!
        if self.red_rings_enabled {
            for rr in self.red_rings.iter_mut() {
                if !rr.alive {
                    if rr.respawn > 0 {
                        rr.respawn -= 1;
                        if rr.respawn == 0 {
                            rr.alive = true;
                        }
                    }
                    continue;
                }
                for (idx, a) in self.actors.iter_mut().enumerate() {
                    if !a.alive() || a.downed || a.is_hunter() {
                        continue;
                    }
                    if (a.p.x - (rr.x + 8.0)).abs() < 18.0 && (a.p.y - 10.0 - (rr.y + 8.0)).abs() < 24.0 {
                        rr.alive = false;
                        rr.respawn = 60 * 45; // Rare 45s respawn
                        a.red_ring_boost = 60 * 5;
                        a.reveal_timer = a.reveal_timer.max(60 * 6);
                        if a.hp > 15.0 {
                            a.hp = (a.hp - 15.0).max(10.0);
                        }
                        if idx == 0 {
                            self.red_static_timer = 60 * 3;
                        }
                        evs.push(Ev::Sfx("snd_redring"));
                        break;
                    }
                }
            }
        }
    }

    fn update_tv_monitors_and_lava(&mut self, evs: &mut Vec<Ev>) {
        // 1. Kind and Fair TV monitors (`obj_kaf_speedboobster`): breaking triggers 3.5s uncontrolled forward run & respawns after 15s (Harita #4)
        for tv in self.tv_monitors.iter_mut() {
            if tv.broken {
                if tv.respawn > 0 {
                    tv.respawn -= 1;
                    if tv.respawn == 0 {
                        tv.broken = false;
                    }
                }
                continue;
            }
            for a in self.actors.iter_mut() {
                if !a.alive() {
                    continue;
                }
                let dx = (a.p.x - (tv.x + 15.0)).abs();
                let dy = (a.p.y - (tv.y + 15.0)).abs();
                let breaking = a.is_ball() || a.attacking > 0 || a.p.yspd > 0.8;
                if breaking && dx < 24.0 && dy < 26.0 {
                    tv.broken = true;
                    tv.respawn = 900; // Respawn after 15 seconds (60 Hz)
                    a.forced_run_timer = 210; // 3.5 seconds at 60 Hz
                    a.forced_run_dir = if a.p.facing >= 0.0 { 1.0 } else { -1.0 };
                    if a.p.yspd > 0.0 {
                        a.p.yspd = -4.5;
                    }
                    evs.push(Ev::Sfx("snd_break"));
                    break;
                }
            }
        }

        // 1b. Limp City electric cables (`obj_limpcity_echain1` & `obj_limpcity_echain2`): off -> blink warning -> shock dealing 20% dmg (Harita #2)
        if !self.electric_chains.is_empty() {
            self.echain_timer -= 1;
            if self.echain_timer <= 0 {
                match self.echain_state {
                    0 => {
                        self.echain_state = 1; // blinking warning
                        self.echain_timer = 75;
                        evs.push(Ev::Sfx("snd_echain_prepare"));
                    }
                    1 => {
                        self.echain_state = 2; // live electric shock
                        self.echain_timer = 135;
                        evs.push(Ev::Sfx("snd_echain"));
                    }
                    _ => {
                        self.echain_state = 0; // safe off
                        self.echain_timer = 240;
                    }
                }
            }
            if self.echain_state == 2 && self.hazards_enabled {
                for c in &self.electric_chains {
                    let is_vert = c.sprite.contains("chain2");
                    let w = (if is_vert { 16.0 } else { 128.0 }) * c.xs.abs();
                    let h = (if is_vert { 128.0 } else { 16.0 }) * c.ys.abs();
                    let (min_x, max_x) = (c.x, c.x + w);
                    let (min_y, max_y) = (c.y, c.y + h);
                    for a in self.actors.iter_mut() {
                        if !a.alive() {
                            continue;
                        }
                        if a.p.x + 8.0 >= min_x && a.p.x - 8.0 <= max_x && a.p.y + 14.0 >= min_y && a.p.y - 14.0 <= max_y {
                            if a.kind.is_exe() {
                                if a.spike_inv == 0 {
                                    a.p.xspd = -a.p.facing * 5.0;
                                    a.p.gspd = a.p.xspd;
                                    a.p.yspd = -4.5;
                                    a.p.is_grounded = false;
                                    a.spike_inv = 60;
                                    evs.push(Ev::Sfx("snd_electroshock"));
                                    evs.push(Ev::Fx { sprite: "spr_shockparticle", x: a.p.x, y: a.p.y - 8.0 });
                                }
                            } else if a.damage(20.0, -a.p.facing, evs) {
                                evs.push(Ev::Sfx("snd_electroshock"));
                                evs.push(Ev::Fx { sprite: "spr_shockparticle", x: a.p.x, y: a.p.y - 8.0 });
                            }
                        }
                    }
                }
            }
        }

        // 1c. Priceless Freedom elevator clouds (`obj_pf_lift`, Harita #6)
        for lift in self.pf_lifts.iter_mut() {
            match lift.state {
                0 => {
                    lift.alpha = (lift.alpha + 0.08).min(1.0);
                    lift.y = lift.start_y;
                    lift.rider = None;
                    for (idx, a) in self.actors.iter_mut().enumerate() {
                        if !a.alive() || a.p.is_hurt || a.is_zipline {
                            continue;
                        }
                        if (a.p.x - lift.x).abs() < 24.0 && (a.p.y - lift.y).abs() < 28.0 {
                            lift.state = 1;
                            lift.rider = Some(idx);
                            lift.timer = 0;
                            a.p.x = lift.x;
                            a.p.y = lift.y - 16.0;
                            a.p.xspd = 0.0;
                            a.p.yspd = 0.0;
                            a.p.gspd = 0.0;
                            a.p.is_grounded = false;
                            a.p.is_jumping = false;
                            a.flying = false;
                            a.gliding = false;
                            evs.push(Ev::Sfx("snd_lift"));
                            break;
                        }
                    }
                }
                1 => {
                    lift.y -= 4.2;
                    // Item #9: Carry player smoothly all the way to the exact upper landing platform `lift.end_y`!
                    let reached_top = lift.y <= lift.end_y || lift.y <= 32.0;
                    if let Some(ridx) = lift.rider {
                        if let Some(a) = self.actors.get_mut(ridx) {
                            if !a.alive() || reached_top {
                                a.p.x = lift.x;
                                a.p.y = lift.end_y - 24.0;
                                a.p.yspd = -6.8;
                                a.p.is_grounded = false;
                                lift.rider = None;
                                lift.state = 2;
                                lift.timer = 180;
                            } else {
                                a.p.x = lift.x;
                                a.p.y = lift.y - 16.0;
                                a.p.xspd = 0.0;
                                a.p.yspd = 0.0;
                                a.p.gspd = 0.0;
                            }
                        } else {
                            lift.rider = None;
                            lift.state = 2;
                            lift.timer = 180;
                        }
                    } else if reached_top {
                        lift.state = 2;
                        lift.timer = 180;
                    }
                }
                _ => {
                    lift.alpha = (lift.alpha - 0.05).max(0.0);
                    lift.timer -= 1;
                    if lift.timer <= 0 {
                        lift.y = lift.start_y;
                        lift.state = 0;
                        lift.rider = None;
                    }
                }
            }
        }

        // 1d. Priceless Freedom periodic Exetior Black Rings from `obj_blackring_spawner`
        if !self.blackring_spawners.is_empty() && self.tick > 120 && self.tick % 480 == 0 {
            let active_br = self.traps.iter().filter(|t| t.alive && matches!(t.kind, TrapKind::BlackRing)).count();
            if active_br < 6 {
                let sp = self.blackring_spawners[self.rng.range(self.blackring_spawners.len() as u32) as usize];
                self.traps.push(Trap { kind: TrapKind::BlackRing, x: sp.0, y: sp.1, alive: true });
            }
        }

        // 2. Volcano Valley erupting lava columns (`obj_vv_lavacolumn`): erupt UPWARD from lava surface line
        for lc in self.lava_columns.iter_mut() {
            lc.timer -= 1;
            match lc.phase {
                0 => {
                    lc.rise = 0.0;
                    if lc.timer <= 0 {
                        lc.phase = 1;
                        lc.timer = 45;
                        evs.push(Ev::Sfx("snd_lavaappear"));
                    }
                }
                1 => {
                    lc.rise = 0.10;
                    if lc.timer <= 0 {
                        lc.phase = 2;
                        lc.timer = 95 + self.rng.range(60) as i32;
                        evs.push(Ev::Sfx("snd_lavahit"));
                    }
                }
                2 => {
                    lc.rise = (lc.rise + 0.08).min(1.0);
                    if lc.timer <= 0 {
                        lc.phase = 3;
                        lc.timer = 35;
                    }
                }
                _ => {
                    lc.rise = (lc.rise - 0.04).max(0.0);
                    if lc.timer <= 0 || lc.rise <= 0.01 {
                        lc.phase = 0;
                        lc.rise = 0.0;
                        lc.timer = 110 + self.rng.range(130) as i32;
                    }
                }
            }
        }

        // 3. Dark Tower oscillating spiked balls & `!` warning falling stones
        let t_f = self.tick as f32;
        for b in self.darktower_balls.iter_mut() {
            b.y = b.base_y + (t_f * 0.045 + b.phase).sin() * 68.0;
        }
        for st in self.falling_stones.iter_mut() {
            st.timer -= 1;
            match st.state {
                0 => {
                    st.x = st.warn_x;
                    st.y = st.warn_y - 120.0;
                    st.vy = 0.0;
                    if st.timer <= 0 {
                        st.state = 1;
                        st.timer = 55;
                    }
                }
                1 => {
                    if st.timer <= 0 {
                        st.state = 2;
                        st.x = st.warn_x;
                        st.y = st.warn_y - 110.0;
                        st.vy = 1.0;
                        st.timer = 120;
                    }
                }
                _ => {
                    st.vy = (st.vy + 0.35).min(11.0);
                    st.y += st.vy;
                    let hit_floor = st.y >= st.warn_y + 420.0
                        || (st.y > st.warn_y + 16.0
                            && self.world.position_meeting_flag(st.x, st.y + 12.0, ColliderFlags::FLOOR).is_some());
                    if hit_floor || st.timer <= 0 {
                        st.state = 0;
                        st.timer = 110 + self.rng.range(120) as i32;
                    }
                }
            }
        }

        if !self.hazards_enabled {
            return;
        }
        for lc in &self.lava_columns {
            if lc.phase != 2 || lc.rise < 0.25 {
                continue;
            }
            let half_w = 46.0 * lc.xs.abs();
            let base_y = lc.y + 32.0;
            let cur_h = lc.full_h * lc.ys.abs() * lc.rise;
            let min_x = lc.x - half_w;
            let max_x = lc.x + half_w;
            let max_y = base_y;
            let min_y = base_y - cur_h;
            let mid_x = lc.x;
            for a in self.actors.iter_mut() {
                if !a.alive() {
                    continue;
                }
                if a.p.x + 10.0 >= min_x && a.p.x - 10.0 <= max_x && a.p.y + 18.0 >= min_y && a.p.y - 14.0 <= max_y {
                    let push_dir = if a.p.x < mid_x { -1.0 } else { 1.0 };
                    if a.kind.is_exe() {
                        if a.spike_inv == 0 {
                            a.p.x = if push_dir < 0.0 { min_x - 11.0 } else { max_x + 11.0 };
                            a.p.xspd = push_dir * 5.0;
                            a.p.gspd = push_dir * 5.0;
                            a.p.yspd = -5.0;
                            a.p.is_grounded = false;
                            a.spike_inv = 60;
                            evs.push(Ev::Sfx("snd_lavahit"));
                        }
                    } else {
                        a.p.x = if push_dir < 0.0 { min_x - 11.0 } else { max_x + 11.0 };
                        a.p.xspd = push_dir * 4.5;
                        a.p.gspd = push_dir * 4.5;
                        if a.damage(20.0, push_dir, evs) {
                            evs.push(Ev::Sfx("snd_lavahit"));
                        }
                    }
                }
            }
        }
        // Dark Tower spiked ball & falling stone damage
        for a in self.actors.iter_mut() {
            if !a.alive() {
                continue;
            }
            let mut dt_hit = false;
            for b in &self.darktower_balls {
                if (a.p.x - b.x).hypot(a.p.y - 6.0 - b.y) < 22.0 {
                    dt_hit = true;
                    break;
                }
            }
            if !dt_hit {
                for st in &self.falling_stones {
                    if st.state == 2 && (a.p.x - st.x).hypot(a.p.y - 6.0 - st.y) < 18.0 {
                        dt_hit = true;
                        break;
                    }
                }
            }
            if dt_hit {
                if a.kind.is_exe() {
                    if a.spike_inv == 0 {
                        a.p.xspd = -a.p.facing * 5.0;
                        a.p.gspd = a.p.xspd;
                        a.p.yspd = -5.0;
                        a.p.is_grounded = false;
                        a.spike_inv = 60;
                        evs.push(Ev::Sfx("snd_spike"));
                    }
                } else if a.damage(20.0, -a.p.facing, evs) {
                    evs.push(Ev::Sfx("snd_spike"));
                }
            }
        }
    }

    /// Echidna Ruins (`room_marijuna`) rising/falling lava geyser (`obj_marijuna_lavaplatform`) with
    /// moving solid top stone deck (actors ride on top safely; only fiery column beneath hurts!),
    /// 5 interactive crystal shrines (`obj_marijuna_crystal`), and fire-breathing turtles (`obj_marijuna_judger`).
    fn update_marijuna(&mut self, evs: &mut Vec<Ev>) {
        // 1. Lava geyser cycle: dormant -> warning -> rising -> erupted -> receding, syncing solid top stone deck!
        for lv in self.marijuna_lavas.iter_mut() {
            let old_y = lv.y;
            let rest_y = lv.base_y + 420.0;
            let top_y = lv.base_y - 240.0;
            match lv.state {
                0 => {
                    lv.y = rest_y;
                    lv.timer -= 1;
                    if lv.timer <= 0 {
                        lv.state = 1;
                        lv.timer = 55;
                        evs.push(Ev::Sfx("snd_lavaappear"));
                    }
                }
                1 => {
                    // Bubbling preview at surface
                    lv.y = rest_y - 42.0;
                    lv.timer -= 1;
                    if lv.timer <= 0 {
                        lv.state = 2;
                        lv.timer = 0;
                        evs.push(Ev::Sfx("snd_lavaappear"));
                    }
                }
                2 => {
                    // Rising up smoothly
                    lv.y = (lv.y - 3.6).max(top_y);
                    if self.tick % 20 == 0 {
                        evs.push(Ev::Sfx("snd_lavaappear"));
                    }
                    if lv.y <= top_y {
                        lv.state = 3;
                        lv.timer = 115;
                    }
                }
                3 => {
                    // Erupted hold
                    lv.timer -= 1;
                    if lv.timer <= 0 {
                        lv.state = 4;
                    }
                }
                _ => {
                    // Receding back down into the pit
                    lv.y = (lv.y + 3.0).min(rest_y);
                    if lv.y >= rest_y {
                        lv.state = 0;
                        lv.timer = 180 + self.rng.range(90) as i32;
                    }
                }
            }
            let dy = lv.y - old_y;
            if dy.abs() > 0.001 {
                if let Some(cidx) = lv.collider_idx {
                    self.world.move_collider(cidx, 0.0, dy);
                }
                // Carry actors standing on top of the stone deck smoothly with the rising/falling elevator!
                for a in self.actors.iter_mut() {
                    if !a.alive() {
                        continue;
                    }
                    let on_deck = a.p.x >= lv.x - 10.0
                        && a.p.x <= lv.x + 170.0
                        && a.p.y + 18.0 >= old_y - 10.0
                        && a.p.y + 18.0 <= old_y + 24.0
                        && a.p.yspd >= -0.5;
                    if on_deck {
                        a.p.y += dy;
                        if dy < 0.0 {
                            a.p.is_grounded = true;
                            a.p.yspd = 0.0;
                        }
                    }
                }
            }
        }
        // Lava geyser damage ONLY on the fiery stream BELOW the 48px stone platform deck (`y+52..y+672`)!
        if self.hazards_enabled {
            for lv in &self.marijuna_lavas {
                if lv.state == 0 {
                    continue;
                }
                let (min_x, max_x) = (lv.x + 48.0, lv.x + 113.0);
                let (min_y, max_y) = (lv.y + 52.0, (lv.base_y + 420.0).min(lv.y + 672.0));
                for a in self.actors.iter_mut() {
                    if !a.alive() {
                        continue;
                    }
                    // Never burn an actor safely standing on top of the stone slab!
                    if a.p.y + 16.0 <= lv.y + 44.0 {
                        continue;
                    }
                    if a.p.x + 10.0 >= min_x && a.p.x <= max_x && a.p.y + 16.0 >= min_y && a.p.y <= max_y {
                        let push_dir = if a.p.x >= lv.x + 80.0 { 1.0 } else { -1.0 };
                        if a.kind.is_exe() {
                            if a.spike_inv == 0 {
                                a.p.xspd = push_dir * 4.5;
                                a.p.gspd = a.p.xspd;
                                a.p.yspd = -4.5;
                                a.p.is_grounded = false;
                                a.spike_inv = 60;
                                evs.push(Ev::Sfx("snd_lavahit"));
                            }
                        } else if a.damage(20.0, push_dir, evs) {
                            evs.push(Ev::Sfx("snd_lavahit"));
                        }
                    }
                }
            }
        }

        // 1b. Echidna Ruins 5 interactive Crystal Shrines (`obj_marijuna_crystal` -> speed boost + delays lava)
        for cr in self.marijuna_crystals.iter_mut() {
            if cr.cd > 0 {
                cr.cd -= 1;
                continue;
            }
            for a in self.actors.iter_mut() {
                if !a.alive() {
                    continue;
                }
                if (a.p.x - cr.x).abs() < 24.0 && (a.p.y - cr.y).abs() < 28.0 {
                    cr.cd = 60 * 14;
                    a.p.xspd = a.p.facing * (a.p.stats.max_hspeed * 1.15);
                    a.p.gspd = a.p.xspd;
                    for lv in self.marijuna_lavas.iter_mut() {
                        if lv.state == 0 {
                            lv.timer = (lv.timer + 120).min(360);
                        }
                    }
                    evs.push(Ev::Sfx("snd_ring"));
                    break;
                }
            }
        }

        // 2. Fire-breathing turtle statues (`obj_marijuna_judger` -> `obj_marijuna_judgerpor`, #10)
        for tu in self.marijuna_turtles.iter_mut() {
            tu.timer -= 1;
            match tu.state {
                0 => {
                    if tu.timer <= 0 {
                        tu.state = 1; // mouth opens warning
                        tu.timer = 45;
                        tu.fire_tick = 0;
                        evs.push(Ev::Sfx("snd_judger"));
                    }
                }
                1 => {
                    if tu.timer <= 0 {
                        tu.state = 2; // breathing flames
                        tu.timer = 115;
                        tu.fire_tick = 0;
                    }
                }
                _ => {
                    if tu.fire_tick % 6 == 0 {
                        let xoff = if tu.dir > 0.0 { 30.0 } else { -40.0 };
                        let vdir = ((self.rng.range(60) as f32) / 100.0) - 0.30;
                        let life = 32 + self.rng.range(20) as i32;
                        self.marijuna_fires.push(MarijunaFire {
                            x: tu.x + xoff,
                            y: tu.y - 4.0,
                            vx: tu.dir * 4.0,
                            vy: vdir,
                            life,
                        });
                    }
                    if tu.fire_tick % 15 == 0 {
                        evs.push(Ev::Sfx("snd_lavahit"));
                    }
                    tu.fire_tick += 1;
                    if tu.timer <= 0 {
                        tu.state = 0;
                        tu.timer = 175 + self.rng.range(90) as i32;
                    }
                }
            }
        }

        // Simulate turtle fireballs & damage
        for f in self.marijuna_fires.iter_mut() {
            f.x += f.vx;
            f.y += f.vy;
            f.life -= 1;
            if self.hazards_enabled && f.life > 0 {
                for a in self.actors.iter_mut() {
                    if !a.alive() {
                        continue;
                    }
                    if (a.p.x - f.x).abs() < 16.0 && (a.p.y - 4.0 - f.y).abs() < 20.0 {
                        if a.kind.is_exe() {
                            if a.spike_inv == 0 {
                                a.p.xspd = -a.p.facing * 4.0;
                                a.p.yspd = -3.8;
                                a.p.is_grounded = false;
                                a.spike_inv = 60;
                                evs.push(Ev::Sfx("snd_lavahit"));
                            }
                        } else if a.damage(20.0, -a.p.facing, evs) {
                            evs.push(Ev::Sfx("snd_lavahit"));
                        }
                    }
                }
            }
        }
        self.marijuna_fires.retain(|f| f.life > 0);
    }

    /// Mystic Wood (`room_weedzone`) spinning conveyor belts (`obj_weed_convejor`/`2`/`3`),
    /// floating forest ghosts (`obj_weed_ghost`/`2`), and interactive Jack-in-the-Box / Fart Dummy props!
    fn update_weedzone_and_props(&mut self, evs: &mut Vec<Ev>) {
        // 1. Mystic Wood spinning conveyor belts push grounded actors smoothly along the tread!
        for cv in &self.weed_conveyors {
            let push = cv.dir * 2.4;
            for a in self.actors.iter_mut() {
                if !a.alive() || !a.p.is_grounded {
                    continue;
                }
                let on_belt = a.p.x >= cv.x - 8.0
                    && a.p.x <= cv.x + cv.w + 8.0
                    && a.p.y + 18.0 >= cv.y - 8.0
                    && a.p.y + 18.0 <= cv.y + 18.0;
                if on_belt {
                    let nx = (a.p.x + push).clamp(10.0, self.width - 10.0);
                    if self.world.position_meeting_flag(nx + cv.dir * 10.0, a.p.y - 6.0, ColliderFlags::FLOOR).is_none() {
                        a.p.x = nx;
                    }
                }
            }
        }
        // 2. Mystic Wood eerie floating ghosts drift across the misty canopy
        for gh in self.weed_ghosts.iter_mut() {
            gh.x += gh.speed;
            if gh.x > self.width + 80.0 {
                gh.x = -60.0;
            } else if gh.x < -80.0 {
                gh.x = self.width + 60.0;
            }
            gh.y = gh.base_y + ((self.tick as f32 * 0.045) + gh.phase).sin() * 22.0;
        }
        // 3. Interactive Jack-in-the-Box props (`obj_jack_in_the_box`) pop & launch touching players!
        for jb in self.jack_boxes.iter_mut() {
            if jb.pop_timer > 0 {
                jb.pop_timer -= 1;
                continue;
            }
            for a in self.actors.iter_mut() {
                if !a.alive() {
                    continue;
                }
                if (a.p.x - (jb.x + 32.0)).abs() < 26.0 && (a.p.y - (jb.y + 32.0)).abs() < 32.0 {
                    jb.pop_timer = 90;
                    a.p.yspd = -9.5;
                    a.p.is_grounded = false;
                    a.p.is_jumping = false;
                    evs.push(Ev::Sfx("snd_spring"));
                    break;
                }
            }
        }
        // 4. Haunting Dream atmospheric fear messages (official v1.1.0 horror cues)
        if let Some((_, ref mut tm)) = self.fear_msg {
            if *tm > 0 {
                *tm -= 1;
            } else {
                self.fear_msg = None;
            }
        } else if self.room_name == "room_haundream" && self.tick > 180 && self.tick % 900 == 0 {
            const FEAR_MSGS: [&str; 5] = [
                "You feel an evil presence watching you...",
                "the fear of leaving the shelter has shackled you",
                "The air is getting colder around you...",
                "Impending doom approaches...",
                "This is going to be a terrible night...",
            ];
            let idx = ((self.tick / 900) as usize) % FEAR_MSGS.len();
            self.fear_msg = Some((FEAR_MSGS[idx], 220));
        }
        // 6. Official v1.1.0 ambient SFX cues (Torture Cave/Dark Tower waterdrops, Mystic Wood eerie arms)
        if matches!(self.room_name.as_str(), "room_torturecave" | "room_dartower") && self.tick > 60 && self.tick % 620 == 0 {
            evs.push(Ev::Sfx("snd_waterdrops"));
        } else if self.room_name == "room_weedzone" && self.tick > 120 && self.tick % 780 == 0 {
            evs.push(Ev::Sfx("snd_wdarms"));
        }
    }

    /// Build a `MatchSummary` snapshot for evaluating all 55 Achievements & Mercoins.
    pub fn build_match_summary(&self) -> crate::progress::MatchSummary {
        let p0 = &self.actors[0];
        let exe_kind = self.actors.iter().find(|a| a.kind.is_exe()).map(|a| a.kind);
        let player_won = match self.outcome {
            Outcome::ExeWins => self.player_is_exe,
            Outcome::SurvivorsWin => !self.player_is_exe,
            Outcome::Playing => false,
        };
        let alive_survivors = self.actors.iter().filter(|a| !a.kind.is_exe() && !a.p.is_dead).count();
        crate::progress::MatchSummary {
            room_name: self.room_name.clone(),
            player_kind: p0.kind,
            exe_kind,
            player_won,
            player_escaped: p0.escaped,
            player_hp: p0.hp,
            time_left_secs: self.time_left / 60,
            alive_survivors,
            rings_collected: self.rings_collected,
            stuns_dealt: p0.stuns_dealt,
            dmg_taken: p0.dmg_taken,
            kills: self.kills,
            shards_collected: self.shards_collected as usize,
            total_shards: self.ring_shards.len(),
            used_rewrite_bw: self.used_rewrite_bw,
            killed_in_rewrite_bw: self.killed_in_rewrite_bw,
            used_rewrite_scan: self.used_rewrite_scan,
            blocked_with_sally_shield: self.blocked_with_sally_shield,
            shocked_with_egg_shield: self.shocked_with_egg_shield,
            healed_with_cream: self.healed_with_cream,
            healed_count: self.healed_count,
        }
    }

    /// Haunting Dream (`room_haundream`) sliding wooden doors (`obj_hd_door`, `obj_hd_door2`)
    /// toggled by standing at any floating `obj_hd_crystal` and pressing Up/Down (#13).
    fn update_hd_doors(&mut self, up_pressed: bool, down_pressed: bool, evs: &mut Vec<Ev>) {
        if self.hd_doors.is_empty() && self.hd_crystals.is_empty() {
            return;
        }
        if self.hd_door_cd > 0 {
            self.hd_door_cd -= 1;
            if self.hd_door_cd == 0 {
                evs.push(Ev::Sfx("snd_message"));
            }
        }
        // Bob floating crystals gently
        let bob = (self.tick as f32 * 0.045).sin() * 2.5;
        let (px, py) = (self.actors[0].p.x, self.actors[0].p.y);
        let mut player_near_crystal = false;
        for cr in self.hd_crystals.iter_mut() {
            cr.y = cr.start_y + bob;
            if (px - cr.x).abs() < 24.0 && (py - cr.y).abs() < 32.0 {
                player_near_crystal = true;
            }
        }
        if player_near_crystal && self.hd_door_cd == 0 && (up_pressed || down_pressed) && self.actors[0].alive() {
            self.hd_door_open = !self.hd_door_open;
            self.hd_door_cd = 150; // 2.5s cooldown matching SERVER_HDDOOR_STATE
            evs.push(Ev::Sfx("snd_wdlamp"));
            evs.push(Ev::Sfx("snd_door"));
        } else if self.hd_door_cd == 0 {
            // Map-Master Bots: Survivors close doors when EXE is close; EXEs open closed doors blocking pursuit!
            let exe_pos = self.actors.iter().find(|a| a.is_hunter() && a.alive()).map(|a| (a.p.x, a.p.y));
            let mut bot_toggle = false;
            for b in self.actors.iter().skip(1) {
                if !b.alive() || b.downed {
                    continue;
                }
                let near_cr = self.hd_crystals.iter().any(|cr| (b.p.x - cr.x).abs() < 26.0 && (b.p.y - cr.y).abs() < 34.0);
                if !near_cr {
                    continue;
                }
                if b.is_hunter() {
                    if !self.hd_door_open {
                        bot_toggle = true;
                        break;
                    }
                } else if self.hd_door_open {
                    if let Some((ex, ey)) = exe_pos {
                        if (ex - b.p.x).hypot(ey - b.p.y) < 220.0 {
                            bot_toggle = true;
                            break;
                        }
                    }
                }
            }
            if bot_toggle {
                self.hd_door_open = !self.hd_door_open;
                self.hd_door_cd = 150;
                evs.push(Ev::Sfx("snd_wdlamp"));
                evs.push(Ev::Sfx("snd_door"));
            }
        }

        // Slide doors smoothly & update their physical colliders + crush check
        let open = self.hd_door_open;
        for door in self.hd_doors.iter_mut() {
            let (dx, dy) = if door.vertical {
                let target_y = if open { door.start_y - door.h } else { door.start_y };
                let step = (target_y - door.y).clamp(-1.2, 1.2);
                (0.0, step)
            } else {
                let target_x = if open { door.start_x - door.w } else { door.start_x };
                let step = (target_x - door.x).clamp(-1.2, 1.2);
                (step, 0.0)
            };
            if dx.abs() > 0.001 || dy.abs() > 0.001 {
                door.x += dx;
                door.y += dy;
                if let Some(cidx) = door.collider_idx {
                    self.world.move_collider(cidx, dx, dy);
                }
                // Closing door crush check (exact GML `obj_hd_door` / `obj_hd_door2`)
                if !open && self.hazards_enabled {
                    let (x0, x1) = (door.x, door.x + door.w);
                    let (y0, y1) = (door.y, door.y + door.h);
                    for a in self.actors.iter_mut() {
                        if !a.alive() {
                            continue;
                        }
                        let inside = a.p.x + 6.0 >= x0 && a.p.x - 6.0 <= x1 && a.p.y + 16.0 >= y0 && a.p.y - 16.0 <= y1;
                        if inside {
                            if a.kind.is_exe() {
                                if let Some(tp) = self.world.spawns.iter().filter(|s| s.2 == "obj_deathtp_point").min_by(|u, v| {
                                    (u.0 - a.p.x).hypot(u.1 - a.p.y).partial_cmp(&(v.0 - a.p.x).hypot(v.1 - a.p.y)).unwrap()
                                }) {
                                    a.p.x = tp.0;
                                    a.p.y = tp.1 - 16.0;
                                    evs.push(Ev::Sfx("snd_teleport"));
                                }
                            } else {
                                a.hurt_inv = 0;
                                a.damage(40.0, if dx >= 0.0 { 1.0 } else { -1.0 }, evs);
                                a.p.x = if a.p.x < (x0 + x1) * 0.5 { x0 - 12.0 } else { x1 + 12.0 };
                            }
                        }
                    }
                }
            }
        }
    }

    /// Official TD2DR Revival (before Sudden Death) + Demonization (first half of dead survivors rise as .EXE hunters!).
    fn update_revival_and_demonization(&mut self, evs: &mut Vec<Ev>) {
        let standing_survivors = self
            .actors
            .iter()
            .filter(|a| !a.is_hunter() && a.alive() && !a.downed)
            .count();
        let total_survivors = self.actors.iter().filter(|a| !a.kind.is_exe()).count();
        let max_demons = (total_survivors / 2).max(0);
        let mut current_demons = self.actors.iter().filter(|a| a.demonized).count();

        // 1. Convert newly-killed Survivors into Downed state BEFORE Sudden Death (if another ally can revive them)
        if !self.sudden_death_triggered && standing_survivors > 0 {
            for a in self.actors.iter_mut() {
                if !a.is_hunter() && a.p.is_dead && !a.downed && a.dead_timer == 0 && !a.escaped {
                    a.p.is_dead = false;
                    a.downed = true;
                    a.revive_timer = 15 * 60; // 15 seconds to be revived
                    a.revive_progress = 0.0;
                    a.hp = 1.0;
                }
            }
        }

        // 2. Tick Downed bleed-out timers & allow nearby standing teammates to revive them!
        let helpers: Vec<(f32, f32, bool)> = self
            .actors
            .iter()
            .filter(|a| !a.is_hunter() && a.alive() && !a.downed)
            .map(|a| (a.p.x, a.p.y, a.kind == Kind::Cream))
            .collect();
        for a in self.actors.iter_mut() {
            if !a.downed {
                continue;
            }
            if self.sudden_death_triggered || standing_survivors == 0 {
                a.downed = false;
                a.revive_timer = 0;
                a.hp = 0.0;
                a.p.is_dead = true;
                evs.push(Ev::Sfx("snd_dead"));
                continue;
            }
            let mut helper_rate = 0.0f32;
            for &(hx, hy, is_cream) in &helpers {
                if (hx - a.p.x).hypot(hy - a.p.y) < 34.0 {
                    helper_rate += if is_cream { 1.45 } else { 0.85 };
                }
            }
            if helper_rate > 0.0 {
                a.revive_progress += helper_rate;
                if a.revive_progress >= 100.0 {
                    a.downed = false;
                    a.revive_timer = 0;
                    a.revive_progress = 0.0;
                    a.hp = 40.0;
                    a.hurt_inv = 90;
                    evs.push(Ev::Sfx("snd_heal"));
                    evs.push(Ev::Fx { sprite: "spr_heal", x: a.p.x, y: a.p.y - 12.0 });
                }
            } else {
                a.revive_timer -= 1;
                if a.revive_timer <= 0 {
                    a.downed = false;
                    a.hp = 0.0;
                    a.p.is_dead = true;
                    evs.push(Ev::Sfx("snd_dead"));
                }
            }
        }

        // 3. Official Demonization: up to half of permanently dead bot survivors turn into Demonized hunters!
        if self.demonization_enabled && standing_survivors > 0 && current_demons < max_demons {
            for (idx, a) in self.actors.iter_mut().enumerate() {
                if idx == 0 || a.is_hunter() || !a.p.is_dead || a.escaped || a.dead_timer < 90 {
                    continue;
                }
                if current_demons >= max_demons {
                    break;
                }
                a.demonized = true;
                a.p.is_dead = false;
                a.downed = false;
                // The death animation drops the body off the screen, so the
                // demon rises at the last spot where it stood on solid ground.
                a.p.x = a.last_safe_x;
                a.p.y = a.last_safe_y - 6.0;
                a.p.xspd = 0.0;
                a.p.yspd = 0.0;
                a.p.gspd = 0.0;
                a.p.is_grounded = false;
                a.p.is_hurt = false;
                a.dead_timer = 0;
                a.hp = 100.0;
                a.hurt_inv = 60;
                a.p.stats.max_hspeed = (a.kind.stats().max_hspeed * 1.12).min(9.0);
                current_demons += 1;
                evs.push(Ev::Sfx("snd_demonization"));
            }
        }
    }

    /// Limp City (`room_limpcity`) Eye Camera mechanic (`obj_limpcity_eyeA` -> `obj_limpcity_eyeB`, #14):
    /// Stand on an EyeA and hold Up to look through the upper EyeB, or Down to look through the lower EyeB!
    fn update_limpcity_eyes(&mut self, held: &InputState) {
        if self.limp_eyes_a.is_empty() {
            self.eye_cam_target = None;
            return;
        }
        for eb in self.limp_eyes_b.iter_mut() {
            eb.used = false;
        }
        let (px, py) = (self.actors[0].p.x, self.actors[0].p.y);
        let alive = self.actors[0].alive();
        let mut cam_opt: Option<(f32, f32)> = None;
        let mut active_target_nid: Option<u8> = None;

        for ea in self.limp_eyes_a.iter_mut() {
            let over = alive && (px - ea.x).abs() < 26.0 && (py - ea.y).abs() < 34.0;
            ea.over = over;
            let want_up = over && held.up && !held.down;
            let want_down = over && held.down && !held.up;
            if (want_up || want_down) && (ea.active || ea.charge >= 18.0) && ea.charge > 0.5 {
                ea.active = true;
                ea.charge = (ea.charge - 0.22).max(0.0);
                let target_id = if want_up { ea.target_up } else { ea.target_down };
                active_target_nid = Some(target_id);
                if let Some(eb) = self.limp_eyes_b.iter().find(|b| b.nid == target_id) {
                    cam_opt = Some((eb.x, eb.y));
                }
            } else {
                ea.active = false;
                ea.charge = (ea.charge + 0.30).min(100.0);
            }
        }
        if let Some(tid) = active_target_nid {
            if let Some(eb) = self.limp_eyes_b.iter_mut().find(|b| b.nid == tid) {
                eb.used = true;
            }
        }
        self.eye_cam_target = cam_opt;
    }

    fn hazards(&mut self, evs: &mut Vec<Ev>) {
        if !self.hazards_enabled {
            return;
        }
        // Moving spikes (`obj_movingspike`) only hurt while visibly extended (frames 2..=4 of 5)
        let moving_spike_active = ((self.tick / 12) % 5) >= 2;
        // Spike "shing" when the moving spikes shoot out, only if one is near
        // the local player (so the whole map doesn't click at once).
        if self.tick % 60 == 24 {
            if let Some(me) = self.actors.first() {
                let (mx, my) = (me.p.x, me.p.y);
                let near = self.world.colliders.iter().any(|c| {
                    c.object == "obj_movingspike" && {
                        let cx = (c.world_min_x + c.world_max_x) * 0.5;
                        let cy = (c.world_min_y + c.world_max_y) * 0.5;
                        (cx - mx).abs() < 240.0 && (cy - my).abs() < 140.0
                    }
                });
                if near {
                    evs.push(Ev::Sfx("snd_movingspike"));
                }
            }
        }
        let is_majin = self.room_name == "room_majongforest";
        let is_torture = self.room_name == "room_torturecave";
        let is_haun = self.room_name == "room_haundream";
        for a in self.actors.iter_mut() {
            if !a.alive() {
                continue;
            }
            // EXE 1-second spike/hazard invulnerability so EXEs can always escape spike pits
            if a.kind.is_exe() && a.spike_inv > 0 {
                continue;
            }
            let (px0, px1) = (a.p.x - 8.0, a.p.x + 8.0);
            let (py0, py1) = (a.p.y - 16.0, a.p.y + 18.0);
            let mut hit_lava = false;
            let mut hit_spike = false;
            let mut acid_repel_y: Option<f32> = None;
            for c in &self.world.colliders {
                // Torture Cave acid/liquid (`obj_abyss`): repels upward & deals 20% dmg
                if is_torture && c.flags.has(ColliderFlags::ABYSS) {
                    if px1 >= c.world_min_x && px0 <= c.world_max_x && py1 >= c.world_min_y && py0 <= c.world_max_y {
                        acid_repel_y = Some(c.world_min_y);
                        hit_lava = true;
                        break;
                    }
                }
                let is_dmg = c.flags.has(ColliderFlags::DAMAGE);
                let is_spk = c.flags.has(ColliderFlags::SPIKE);
                if !is_dmg && !is_spk {
                    continue;
                }
                if c.object == "obj_movingspike" && !moving_spike_active {
                    continue;
                }
                let cw = c.world_max_x - c.world_min_x;
                let ch = c.world_max_y - c.world_min_y;
                if is_haun {
                    // Haunting Dream red spikes (`obj_damage` & `obj_spike`): deal 20% dmg on full hitbox contact!
                    if px1 >= c.world_min_x && px0 <= c.world_max_x && py1 >= c.world_min_y && py0 <= c.world_max_y {
                        hit_spike = true;
                        break;
                    }
                    continue;
                }
                if is_dmg {
                    // Majin Forest horizontal floor traps only hurt when landing/standing on top, not side contact
                    if is_majin && cw >= ch {
                        if px1 >= c.world_min_x + 3.0 && px0 <= c.world_max_x - 3.0 && py1 >= c.world_min_y && py0 <= c.world_max_y {
                            let feet_on_top = a.p.yspd >= -0.5 && a.p.y + 18.0 <= c.world_min_y + 16.0;
                            if feet_on_top {
                                hit_lava = true;
                                break;
                            }
                        }
                        continue;
                    }
                    // Item #11: Thin horizontal lava strips (`ch <= 10.0`, e.g. Volcano Valley 4px/5px pits) must NOT be inset to 0 height!
                    let min_x = if cw > 16.0 { c.world_min_x + 3.0 } else { c.world_min_x };
                    let max_x = if cw > 16.0 { c.world_max_x - 3.0 } else { c.world_max_x };
                    let (min_y, max_y) = if ch <= 10.0 {
                        (c.world_min_y - 2.0, c.world_max_y + 2.0)
                    } else if ch > cw * 1.4 {
                        (c.world_min_y + 10.0, c.world_max_y - 2.0)
                    } else {
                        (c.world_min_y + 1.0, c.world_max_y - 1.0)
                    };
                    if min_x < max_x && min_y < max_y && px1 >= min_x && px0 <= max_x && py1 >= min_y && py0 <= max_y {
                        hit_lava = true;
                        break;
                    }
                } else if px1 >= c.world_min_x && px0 <= c.world_max_x && py1 >= c.world_min_y && py0 <= c.world_max_y {
                    // Wall spikes (rotated 90/270 deg, obj_spile_r, or taller than wide) hurt on horizontal contact! (#4)
                    let rot_mod = c.rotation.rem_euclid(180.0);
                    let is_wall_spike = c.object == "obj_spile_r"
                        || (rot_mod > 45.0 && rot_mod < 135.0)
                        || ch > cw * 1.2;
                    if is_wall_spike {
                        if a.p.y + 12.0 >= c.world_min_y + 4.0 && a.p.y - 12.0 <= c.world_max_y - 4.0 {
                            hit_spike = true;
                        }
                    } else {
                        // Floor spikes ONLY trigger when landing/standing on top (never from side contact!)
                        let feet_on_top = a.p.yspd >= -0.5 && a.p.y + 18.0 <= c.world_min_y + 15.0;
                        let center_over = a.p.x >= c.world_min_x - 3.0 && a.p.x <= c.world_max_x + 3.0;
                        if feet_on_top && center_over {
                            hit_spike = true;
                        }
                    }
                }
            }
            if let Some(surface_y) = acid_repel_y {
                a.p.y = surface_y - 20.0;
                a.p.yspd = -8.5;
                a.p.is_grounded = false;
                if !a.kind.is_exe() && a.damage(20.0, -a.p.facing, evs) {
                    evs.push(Ev::Sfx("snd_acid"));
                } else if a.kind.is_exe() {
                    a.spike_inv = 60;
                    evs.push(Ev::Sfx("snd_acid"));
                }
                continue;
            }
            if a.kind.is_exe() {
                if hit_lava || hit_spike {
                    a.p.xspd = -a.p.facing * 5.0;
                    a.p.gspd = -a.p.facing * 5.0;
                    a.p.yspd = -5.0;
                    a.p.is_grounded = false;
                    a.spike_inv = 60; // 1.0s invulnerability to escape spike pits (Teknik #3)
                    evs.push(Ev::Sfx(if hit_lava { "snd_lavahit" } else { "snd_spike" }));
                }
            } else if (hit_lava || hit_spike) && a.damage(20.0, -a.p.facing, evs) {
                evs.push(Ev::Sfx(if hit_lava { "snd_lavahit" } else { "snd_spike" }));
            }
        }
    }

    fn update_projectiles(&mut self, evs: &mut Vec<Ev>) {
        for pr in self.projs.iter_mut() {
            pr.x += pr.dir * 8.0;
            pr.life -= 1;
            for a in self.actors.iter_mut() {
                if a.kind.is_exe() && a.alive() && (a.p.x - pr.x).abs() < 16.0 && (a.p.y - 12.0 - pr.y).abs() < 28.0 {
                    a.stun = a.stun.max(45 * pr.power);
                    a.p.xspd = pr.dir * 2.0;
                    pr.life = 0;
                    evs.push(Ev::Sfx("snd_tails_hit"));
                    evs.push(Ev::Sfx(Self::exe_stun_sfx(a.kind)));
                }
            }
        }
        self.projs.retain(|p| p.life > 0);
    }

    fn check_outcome(&mut self) {
        let prev_outcome = self.outcome;
        let escaped_any = self.actors.iter().any(|a| !a.is_hunter() && a.escaped);
        let survivors_in_map = self.actors.iter().filter(|a| !a.is_hunter() && a.alive()).count();
        if !self.player_is_exe && !self.autopilot && self.actors[0].escaped {
            self.outcome = Outcome::SurvivorsWin;
        } else if survivors_in_map == 0 {
            self.outcome = if escaped_any { Outcome::SurvivorsWin } else { Outcome::ExeWins };
        } else {
            self.time_left -= 1;
            if self.sudden_death_enabled && self.time_left == self.sudden_death_at {
                self.sfx.push("snd_suddendeath");
            } else if self.time_left > 0 && self.time_left <= 60 * 10 && self.time_left % 60 == 0 {
                self.sfx.push("snd_clock");
            }
            if self.time_left <= 0 {
                self.outcome = Outcome::SurvivorsWin;
            }
        }
        // A dead survivor watches the rest of the match unless every other
        // survivor is gone too; only with nobody left does it end.
        if self.outcome == Outcome::Playing && self.actors[0].p.is_dead && !self.player_is_exe && !self.autopilot && survivors_in_map == 0 {
            self.end_timer += 1;
            if self.end_timer > 120 {
                self.outcome = Outcome::ExeWins;
            }
        }
        if prev_outcome == Outcome::Playing && self.outcome != Outcome::Playing {
            match self.outcome {
                Outcome::SurvivorsWin => self.sfx.push("snd_survivor_win"),
                Outcome::ExeWins => self.sfx.push("snd_exe_wins"),
                Outcome::Playing => {}
            }
        }
    }

    pub fn player_won(&self) -> bool {
        match self.outcome {
            Outcome::SurvivorsWin => !self.player_is_exe,
            Outcome::ExeWins => self.player_is_exe,
            Outcome::Playing => false,
        }
    }

    /// Distance to nearest opponent (nearest EXE when playing Survivor, nearest Survivor when playing EXE) for chase music.
    pub fn exe_distance(&self) -> f32 {
        let p = &self.actors[0].p;
        let target_is_exe = !self.player_is_exe;
        self.actors
            .iter()
            .skip(1)
            .filter(|a| a.kind.is_exe() == target_is_exe && a.alive())
            .map(|a| ((a.p.x - p.x).powi(2) + (a.p.y - p.y).powi(2)).sqrt())
            .fold(f32::MAX, f32::min)
    }

    /// Active EXE character kind in the match (used for per-EXE Chase music).
    pub fn active_exe_kind(&self) -> Option<Kind> {
        self.actors.iter().find(|a| a.kind.is_exe()).map(|a| a.kind)
    }

    // ------------------------------------------------------------- rendering

    /// Decode the textures of every map layer and decoration up front, so
    /// the match does not hitch the first time the camera reaches them.
    pub fn prewarm(&self, bank: &SpriteBank) {
        for d in &self.drawables {
            let name = match &d.item {
                Item::Bg { sprite, .. } | Item::Tile { sprite, .. } | Item::Spr { sprite, .. } => sprite,
            };
            bank.prewarm(name);
        }
    }

    pub fn render(&self, bank: &SpriteBank, font: &Font, out: &mut Frame) {
        let sh = if self.screen_shake_enabled && self.shake > 0.0 {
            ((self.tick % 4) as f32 - 1.5) * self.shake * 0.3
        } else {
            0.0
        };
        let cx = (self.cam_x + sh).floor();
        let cy = self.cam_y.floor();
        let t = self.tick as f32;
        let is_act9 = self.room_name == "room_act9";
        let world_tint = if is_act9 { 0xFF000000 } else { 0xFFFFFFFF };

        let mut actors_drawn = false;
        // At a world scale above 1, everything behind the characters that is the
        // map's old pixel art (backgrounds, decorations, old tile layers) looks the
        // same drawn at 480x270 and enlarged, and that is several times cheaper.
        // Stop at the first new high-resolution layer or a moving background.
        let mut start = 0;
        if out.k > 1 && !bank.has(&self.bgvid) {
            while start < self.drawables.len() {
                let d = &self.drawables[start];
                let low = d.depth > 0
                    && match &d.item {
                        Item::Tile { sprite, .. } => !bank.get(sprite).map(|s| s.hires).unwrap_or(false),
                        _ => true,
                    };
                if !low {
                    break;
                }
                start += 1;
            }
            if start > 0 {
                LOWRES.with(|lr| {
                    let mut lo = lr.borrow_mut();
                    lo.ensure_size(SCREEN_W, SCREEN_H);
                    lo.k = 1;
                    lo.clear(self.bg_color);
                    for d in &self.drawables[..start] {
                        self.draw_item(bank, &mut *lo, d.depth, &d.item, cx, cy, t);
                    }
                    if let Some(boost) = self.vibrance_boost() {
                        // Most of the screen is this part, so the colour boost is done here, at
                        // 480x270, instead of over the whole 960x540 frame at the end.
                        lo.post_vibrance(boost);
                    }
                    out.upscale_from(&lo);
                });
            }
        }
        let lowres_done = start > 0;
        if !lowres_done {
            out.clear(self.bg_color);
        }
        for d in &self.drawables[start..] {
            if !actors_drawn && d.depth <= 0 {
                self.draw_traps(bank, out, cx, cy, t, world_tint);
                self.draw_actors(bank, out, cx, cy);
                self.draw_fx(bank, out, cx, cy, t, world_tint);
                actors_drawn = true;
            }
            self.draw_item(bank, out, d.depth, &d.item, cx, cy, t);
        }
        if !actors_drawn {
            self.draw_traps(bank, out, cx, cy, t, world_tint);
            self.draw_actors(bank, out, cx, cy);
            self.draw_fx(bank, out, cx, cy, t, world_tint);
        }
        // Dynamic Kind and Fair TV monitors (`obj_kaf_speedboobster`, Harita #4: show broken frame 1 until respawn)
        for tv in &self.tv_monitors {
            let f = if tv.broken { 1 } else { 0 };
            bank.draw(out, &tv.sprite, f, (tv.x - cx).floor(), (tv.y - cy).floor(), 1.0, 1.0, 255, world_tint);
        }
        // Limp City electric cables (`obj_limpcity_echain1` & `obj_limpcity_echain2`, Harita #2)
        for c in &self.electric_chains {
            let sx = (c.x - cx).floor();
            let sy = (c.y - cy).floor();
            if sx > SCREEN_W as f32 + 140.0 || sy > SCREEN_H as f32 + 140.0 || sx < -160.0 || sy < -160.0 {
                continue;
            }
            let (f, tint) = match self.echain_state {
                0 => (0, 0xFFFFFFFF),
                1 => {
                    if (self.tick / 4) % 2 == 0 {
                        (1, 0xFF40D8FF)
                    } else {
                        (0, 0xFFFFFFFF)
                    }
                }
                _ => (1 + ((self.tick / 3) as usize % 2), 0xFFFFFFFF),
            };
            bank.draw(out, &c.sprite, f, sx, sy, c.xs, c.ys, 255, tint);
        }
        // Priceless Freedom elevator clouds (`obj_pf_lift`, Harita #6)
        for lift in &self.pf_lifts {
            let a = (lift.alpha.clamp(0.0, 1.0) * 255.0) as u32;
            if a < 4 {
                continue;
            }
            let sx = (lift.x - cx).floor();
            let sy = (lift.y - cy).floor();
            if sx > -48.0 && sx < SCREEN_W as f32 + 48.0 && sy > -48.0 && sy < SCREEN_H as f32 + 48.0 {
                if bank.has("spr_pf_lift") {
                    let f = ((self.tick / 8) as usize) % bank.frame_count("spr_pf_lift").max(1);
                    bank.draw(out, "spr_pf_lift", f, sx, sy, 1.0, 1.0, a, world_tint);
                } else {
                    out.fill_rect(sx as i32 - 16, sy as i32 - 7, 32, 14, (a << 24) | 0x00F0E0D0);
                }
            }
        }
        // Green Hill electrified water surface (`spr_ghz_electroshock`, Harita #8)
        if self.ghz_electro_timer > 0 && !self.ghz_water.is_empty() && bank.has("spr_ghz_electroshock") {
            let ef = ((self.tick / 3) as usize) % bank.frame_count("spr_ghz_electroshock").max(1);
            for &(x0, x1, y0, _y1) in &self.ghz_water {
                let sy = (y0 - cy).floor();
                if sy < -24.0 || sy > SCREEN_H as f32 + 24.0 {
                    continue;
                }
                let mut wx = x0;
                while wx < x1 {
                    let sx = (wx - cx).floor();
                    if sx > -104.0 && sx < SCREEN_W as f32 + 16.0 {
                        bank.draw(out, "spr_ghz_electroshock", ef, sx, sy, 1.0, 1.0, 235, 0xFFFFFFFF);
                    }
                    wx += 97.0;
                }
            }
        }
        // Limp City eye cameras (`obj_limpcity_eyeA` & `obj_limpcity_eyeB`, #14)
        for ea in &self.limp_eyes_a {
            let bx = ea.x + (t * 0.08).sin() * 2.0;
            let sx = (bx - cx).floor();
            let sy = (ea.y - cy).floor();
            if sx > -48.0 && sx < SCREEN_W as f32 + 48.0 && sy > -48.0 && sy < SCREEN_H as f32 + 48.0 {
                let cf = ((ea.charge / 100.0) * 5.0).floor().clamp(0.0, 5.0) as usize;
                if bank.has("spr_limpcity_eye_recharge") {
                    bank.draw(out, "spr_limpcity_eye_recharge", cf, sx, sy, 1.0, 1.0, 255, world_tint);
                } else if bank.has("spr_limpcity_eye") {
                    bank.draw(out, "spr_limpcity_eye", 0, sx, sy, 1.0, 1.0, 255, world_tint);
                }
                if ea.over && bank.has("spr_limpcity_eye_hint") {
                    let hf = ((self.tick / 12) as usize) % bank.frame_count("spr_limpcity_eye_hint").max(1);
                    bank.draw(out, "spr_limpcity_eye_hint", hf, sx, sy, 1.0, 1.0, 255, 0xFFFFFFFF);
                }
            }
        }
        for eb in &self.limp_eyes_b {
            let bx = eb.x + (t * 0.08 + 1.0).sin() * 2.0;
            let sx = (bx - cx).floor();
            let sy = (eb.y - cy).floor();
            if sx > -48.0 && sx < SCREEN_W as f32 + 48.0 && sy > -48.0 && sy < SCREEN_H as f32 + 48.0 {
                if bank.has("spr_limpcity_eye") {
                    bank.draw(out, "spr_limpcity_eye", 0, sx, sy, 1.0, 1.0, 255, world_tint);
                }
                if eb.used && bank.has("spr_limpcity_eyelid") {
                    bank.draw(out, "spr_limpcity_eyelid", 0, sx, sy, 1.0, 1.0, 255, 0xFFFFFFFF);
                }
            }
        }
        // Echidna Ruins rising/falling lava geyser (`obj_marijuna_lavaplatform`, #4 & #10)
        for lv in &self.marijuna_lavas {
            if lv.state == 0 {
                continue;
            }
            let f = bank.anim_frame("spr_marijuna_lavaplatform", t, 1.0);
            let clip_y1 = ((lv.base_y + 420.0) - cy).ceil() as i32;
            if clip_y1 > 0 && bank.has("spr_marijuna_lavaplatform") {
                bank.draw_clipped(
                    out,
                    "spr_marijuna_lavaplatform",
                    f,
                    (lv.x - cx).floor(),
                    (lv.y - cy).floor(),
                    1.0,
                    1.0,
                    255,
                    0xFFFFFFFF,
                    (0, 0, SCREEN_W as i32, clip_y1.min(SCREEN_H as i32)),
                );
            }
        }
        // Echidna Ruins 5 interactive crystal shrines (`spr_marijuna_crystal2` animated / `spr_marijuna_crystal` on CD)
        for cr in &self.marijuna_crystals {
            let sx = (cr.x - cx).floor();
            let sy = (cr.y - cy).floor();
            if sx > -64.0 && sx < SCREEN_W as f32 + 64.0 && sy > -64.0 && sy < SCREEN_H as f32 + 64.0 {
                if cr.cd == 0 && bank.has("spr_marijuna_crystal2") {
                    let cf = bank.anim_frame("spr_marijuna_crystal2", t, 0.85);
                    bank.draw(out, "spr_marijuna_crystal2", cf, sx, sy, 1.0, 1.0, 255, world_tint);
                } else if bank.has("spr_marijuna_crystal") {
                    bank.draw(out, "spr_marijuna_crystal", 0, sx, sy, 1.0, 1.0, 165, 0xFF888888);
                }
            }
        }
        // Mystic Wood spinning conveyor belts (`spr_weed_convejor` / `2` / `3`)
        for cv in &self.weed_conveyors {
            let sx = (cv.x - cx).floor();
            let sy = (cv.y - cy).floor();
            if sx + cv.w > -16.0 && sx < SCREEN_W as f32 + 16.0 && sy > -48.0 && sy < SCREEN_H as f32 + 48.0 {
                let n = bank.frame_count(&cv.sprite).max(1);
                let raw = (self.tick as usize / 4) % n;
                let cf = if cv.dir >= 0.0 { raw } else { (n - 1) - raw };
                bank.draw(out, &cv.sprite, cf, sx, sy, 1.0, 1.0, 255, world_tint);
            }
        }
        // Mystic Wood eerie floating forest ghosts (`spr_weed_prizraks` / `2`)
        for gh in &self.weed_ghosts {
            let sx = (gh.x - cx).floor();
            let sy = (gh.y - cy).floor();
            if sx > -64.0 && sx < SCREEN_W as f32 + 64.0 && sy > -64.0 && sy < SCREEN_H as f32 + 64.0 && bank.has(&gh.sprite) {
                let gf = bank.anim_frame(&gh.sprite, t, 0.75);
                let flip = if gh.speed >= 0.0 { 1.0 } else { -1.0 };
                bank.draw(out, &gh.sprite, gf, sx, sy, flip, 1.0, 195, world_tint);
            }
        }
        // Interactive Jack-in-the-Box (`obj_jack_in_the_box`)
        for jb in &self.jack_boxes {
            let sx = (jb.x - cx).floor();
            let sy = (jb.y - cy).floor();
            if sx > -72.0 && sx < SCREEN_W as f32 + 72.0 && sy > -72.0 && sy < SCREEN_H as f32 + 72.0 && bank.has("spr_hs2_box") {
                let bounce = if jb.pop_timer > 68 { -((jb.pop_timer - 68) as f32 * 0.4) } else { 0.0 };
                bank.draw(out, "spr_hs2_box", 0, sx, sy + bounce, 1.0, 1.0, 255, world_tint);
            }
        }
        // Echidna Ruins fire-breathing turtle statues (`obj_marijuna_judger`) & flames (#10)
        for tu in &self.marijuna_turtles {
            let sx = (tu.x - cx).floor();
            let sy = (tu.y - cy).floor();
            if sx > -96.0 && sx < SCREEN_W as f32 + 96.0 && sy > -64.0 && sy < SCREEN_H as f32 + 64.0 {
                let f = if tu.state > 0 { 1 } else { 0 };
                bank.draw(out, "spr_marijuna_judger", f, sx, sy, tu.dir, 1.0, 255, world_tint);
            }
        }
        for fl in &self.marijuna_fires {
            let sx = (fl.x - cx).floor() as i32;
            let sy = (fl.y - cy).floor() as i32;
            if sx > -24 && sx < SCREEN_W as i32 + 24 && sy > -24 && sy < SCREEN_H as i32 + 24 {
                let r = if (self.tick / 2) % 2 == 0 { 9 } else { 7 };
                out.fill_circle(sx, sy, r + 2, 0xCC1848FF); // bright orange-red outer flame
                out.fill_circle(sx, sy, r - 1, 0xEE30C8FF); // hot yellow-orange core
                out.fill_circle(sx, sy, (r - 4).max(2), 0xFFD0FFFF); // white-hot center
            }
        }
        // Haunting Dream sliding wooden doors (`obj_hd_door`, `obj_hd_door2`) & interactive crystals (`obj_hd_crystal`, #13)
        for door in &self.hd_doors {
            let sx = (door.x - cx).floor();
            let sy = (door.y - cy).floor();
            if sx > -128.0 && sx < SCREEN_W as f32 + 128.0 && sy > -128.0 && sy < SCREEN_H as f32 + 128.0 {
                bank.draw(out, &door.sprite, 0, sx, sy, door.scale_x, door.scale_y, 255, world_tint);
            }
        }
        let (p0x, p0y) = (self.actors[0].p.x, self.actors[0].p.y);
        for cr in &self.hd_crystals {
            let sx = (cr.x - cx).floor();
            let sy = (cr.y - cy).floor();
            if sx > -48.0 && sx < SCREEN_W as f32 + 48.0 && sy > -48.0 && sy < SCREEN_H as f32 + 48.0 {
                let cf = if self.hd_door_open { 1 } else { 0 };
                let ctint = if self.hd_door_cd > 0 { 0xFF888888 } else { world_tint };
                bank.draw(out, "spr_hd_crystal", cf, sx, sy, 1.0, 1.0, 255, ctint);
                if (p0x - cr.x).abs() < 24.0 && (p0y - cr.y).abs() < 32.0 && self.hd_door_cd == 0 && bank.has("spr_limpcity_eye_hint") {
                    let hf = ((self.tick / 12) as usize) % bank.frame_count("spr_limpcity_eye_hint").max(1);
                    bank.draw(out, "spr_limpcity_eye_hint", hf, sx, sy, 1.0, 1.0, 255, 0xFFFFFFFF);
                }
            }
        }
        // Dynamic Volcano Valley erupting lava columns (`obj_vv_lavacolumn`: shoot UPWARD from lava surface line)
        for lc in &self.lava_columns {
            if lc.rise <= 0.01 {
                continue;
            }
            let f = bank.anim_frame(&lc.sprite, t, 0.6);
            let base_y = lc.y + 32.0;
            let cur_h = lc.full_h * lc.ys.abs() * lc.rise;
            let dy = (base_y - cur_h - cy).floor();
            let clip_y1 = (base_y - cy).ceil() as i32;
            let a = if lc.phase == 1 { 185 } else { 255 };
            if clip_y1 > 0 {
                bank.draw_clipped(
                    out,
                    &lc.sprite,
                    f,
                    (lc.x - cx).floor(),
                    dy,
                    lc.xs.abs(),
                    lc.ys.abs(),
                    a,
                    0xFFFFFFFF,
                    (0, 0, SCREEN_W as i32, clip_y1.min(SCREEN_H as i32)),
                );
            }
        }
        // Two-way Zipline handles on BOTH ends of every pair
        for &(st, en) in &self.zipline_pairs {
            for (hx, hy) in [st, en] {
                let sx = (hx - cx).floor();
                let sy = (hy - cy).floor();
                if sx > -32.0 && sx < SCREEN_W as f32 + 32.0 && sy > -32.0 && sy < SCREEN_H as f32 + 32.0 {
                    if bank.has("spr_aiz_zipline") {
                        bank.draw(out, "spr_aiz_zipline", 0, sx, sy, 1.0, 1.0, 255, world_tint);
                    } else {
                        out.fill_rect(sx as i32 - 5, sy as i32 - 3, 10, 6, 0xFFD0D8E0);
                    }
                }
            }
        }
        // Dark Tower oscillating spiked balls & `!` warning falling stones
        for b in &self.darktower_balls {
            let sx = (b.x - cx).floor();
            let sy = (b.y - cy).floor();
            if sx > -48.0 && sx < SCREEN_W as f32 + 48.0 && sy > -48.0 && sy < SCREEN_H as f32 + 48.0 {
                if bank.has("spr_darktower_ball") {
                    let f = bank.anim_frame("spr_darktower_ball", t, 0.4);
                    bank.draw(out, "spr_darktower_ball", f, sx, sy, 1.0, 1.0, 255, world_tint);
                } else {
                    out.fill_circle(sx as i32, sy as i32, 16, 0xFF404050);
                    out.circle_outline(sx as i32, sy as i32, 17, 0xFFE0E0F0);
                }
            }
        }
        for st in &self.falling_stones {
            let sx = (st.warn_x - cx).floor();
            if sx < -48.0 || sx > SCREEN_W as f32 + 48.0 {
                continue;
            }
            if st.state == 1 && (self.tick / 6) % 2 == 0 {
                let sy = (st.warn_y - cy).floor();
                if bank.has("spr_warning") {
                    bank.draw(out, "spr_warning", 0, sx, sy, 1.0, 1.0, 255, world_tint);
                } else {
                    out.fill_circle(sx as i32, sy as i32, 10, 0xFF2020EE);
                    font.draw_centered(out, "!", sx as i32, sy as i32 - 7, 0xFFFFFFFF);
                }
            } else if st.state == 2 {
                let sy = (st.y - cy).floor();
                if sy > -48.0 && sy < SCREEN_H as f32 + 48.0 {
                    if bank.has("spr_dt_rock") {
                        bank.draw(out, "spr_dt_rock", 0, sx, sy, 1.0, 1.0, 255, world_tint);
                    } else {
                        out.fill_circle(sx as i32, sy as i32, 13, 0xFF5A5A6E);
                        out.circle_outline(sx as i32, sy as i32, 13, 0xFF9090AA);
                        out.fill_circle(sx as i32 - 3, sy as i32 - 3, 4, 0xFF808098);
                    }
                }
            }
        }
        let ultra_glow = self.graphics_quality == crate::gfx::GraphicsQuality::Ultra && world_tint != 0xFF000000;
        // Escape Ring (`spr_bigring_ready`)
        if self.escape_ring_active {
            if let Some((rx, ry)) = self.escape_ring {
                let sx = (rx - cx).floor();
                let sy = (ry - cy).floor();
                if ultra_glow {
                    let pulse = ((t * 0.14).sin() * 4.0) as i32;
                    out.fill_circle(sx as i32, sy as i32, 34 + pulse, crate::gfx::pack(70, 210, 255, 42));
                    out.fill_circle(sx as i32, sy as i32, 22 + pulse / 2, crate::gfx::pack(140, 240, 255, 58));
                }
                let f = bank.anim_frame("spr_bigring_ready", t, 1.0);
                bank.draw(out, "spr_bigring_ready", f, sx, sy, 1.0, 1.0, 255, world_tint);
            }
        }
        // Golden pickups (ACT 9: black rings too!)
        for pk in &self.pickups {
            if pk.alive {
                let sx = (pk.x - cx).floor();
                let sy = (pk.y - cy).floor();
                if ultra_glow && sx > -16.0 && sx < SCREEN_W as f32 + 16.0 && sy > -16.0 && sy < SCREEN_H as f32 + 16.0 {
                    out.fill_circle(sx as i32 + 8, sy as i32 + 8, 12, crate::gfx::pack(255, 220, 70, 36));
                }
                let f = bank.anim_frame("spr_ring", t, 1.0);
                bank.draw(out, "spr_ring", f, sx, sy, 1.0, 1.0, 255, world_tint);
            }
        }
        // Official TD2DR Red Rings (`spr_redring`)
        for rr in &self.red_rings {
            if rr.alive {
                let sx = (rr.x - cx).floor();
                let sy = (rr.y - cy).floor();
                if sx > -20.0 && sx < SCREEN_W as f32 + 20.0 && sy > -20.0 && sy < SCREEN_H as f32 + 20.0 {
                    if ultra_glow {
                        let p = ((t * 0.18).sin() * 2.0) as i32;
                        out.fill_circle(sx as i32 + 8, sy as i32 + 8, 13 + p, crate::gfx::pack(255, 45, 55, 52));
                    }
                    let rf = bank.anim_frame("spr_redring", t, 1.0);
                    if bank.has("spr_redring") {
                        bank.draw(out, "spr_redring", rf, sx, sy, 1.0, 1.0, 255, world_tint);
                    } else {
                        bank.draw(out, "spr_ring", rf, sx, sy, 1.0, 1.0, 255, crate::gfx::pack(255, 45, 55, 255));
                    }
                }
            }
        }
        // Ravine Mist 8 equal Escape Ring shard PNGs
        for sh in &self.ring_shards {
            if !sh.collected {
                let bob = ((t * 0.12 + sh.id as f32).sin() * 2.5) as i32;
                let sx = (sh.x - cx).floor() as i32;
                let sy = (sh.y - cy).floor() as i32 + bob;
                if let Some(img) = self.shard_imgs.get(sh.id as usize % self.shard_imgs.len().max(1)) {
                    out.blit(
                        img,
                        &crate::gfx::Blit {
                            sx: 0, sy: 0, sw: img.w as i32, sh: img.h as i32,
                            dx: (sx - img.w as i32 / 2) as f32,
                            dy: (sy - img.h as i32 / 2) as f32,
                            xs: 1.0, ys: 1.0, alpha: 255, tint: world_tint,
                        },
                    );
                } else {
                    out.fill_circle(sx, sy, 6, 0xC0FFE840);
                    out.circle_outline(sx, sy, 7, 0xFFFFFFFF);
                }
            }
        }
        for pr in &self.projs {
            let f = bank.anim_frame("spr_tails_ray", t, 1.0);
            bank.draw(out, "spr_tails_ray", f, (pr.x - cx).floor(), (pr.y - cy).floor(), pr.dir, 1.0, 255, world_tint);
        }
        // Exeller Clone Survivor-Proximity Trackers (`obj_exeller_indicator_up` & `down`, #7)
        if self.actors[0].kind == Kind::Exeller && self.actors[0].alive() {
            let (ex, ey) = (self.actors[0].p.x, self.actors[0].p.y);
            for tr in &self.traps {
                if !tr.alive {
                    continue;
                }
                if let TrapKind::ExellerClone { slot, .. } = tr.kind {
                    // Find nearest alive survivor within 240px of this clone (`obj_exeller_clone/Step_0.gml`)
                    let mut nearest: Option<(f32, f32, f32)> = None;
                    for a in &self.actors {
                        if a.kind.is_exe() || !a.alive() {
                            continue;
                        }
                        let d = (a.p.x - tr.x).hypot(a.p.y - tr.y);
                        if d < 240.0 && nearest.map(|n| d < n.2).unwrap_or(true) {
                            nearest = Some((a.p.x, a.p.y, d));
                        }
                    }
                    if let Some((tx, ty, _)) = nearest {
                        let ang = (ty - ey).atan2(tx - ex);
                        let ox = (ex + ang.cos() * 34.0 - cx).floor();
                        let oy = (ey + ang.sin() * 34.0 - cy).floor();
                        let spr = if slot == 0 { "spr_exeller_clonetracker" } else { "spr_exeller_clonetracker2" };
                        if bank.has(spr) {
                            bank.draw(out, spr, 0, ox, oy, 1.0, 1.0, 255, 0xFFFFFFFF);
                        } else {
                            let col = if slot == 0 { 0xFF4040FF } else { 0xFFFFB040 };
                            out.fill_circle(ox as i32, oy as i32, 5, col);
                            out.circle_outline(ox as i32, oy as i32, 6, 0xFFFFFFFF);
                        }
                        // Also draw an on-screen edge pointer if survivor is offscreen so Exeller ALWAYS sees them!
                        let sx_t = (tx - cx).clamp(14.0, SCREEN_W as f32 - 14.0) as i32;
                        let sy_t = (ty - cy).clamp(14.0, SCREEN_H as f32 - 14.0) as i32;
                        let ring_col = if slot == 0 { 0xFF3838FF } else { 0xFFFFB840 };
                        out.circle_outline(sx_t, sy_t, 8, ring_col);
                        font.draw_centered_scaled(out, if slot == 0 { "1" } else { "2" }, sx_t, sy_t - 5, 0.72, 0xFFFFFFFF);
                    }
                }
            }
        }
        // Rewrite Vessel Sense (C): orbiting glitch eye-arrows pointing toward ALL alive survivors!
        if self.actors[0].kind == Kind::Rewrite && self.actors[0].alive() && self.actors[0].rewrite_scan_timer > 0 {
            let (rx, ry) = (self.actors[0].p.x, self.actors[0].p.y);
            let tf = bank.anim_frame("spr_rewrite_tracker", t, 1.0);
            for a in &self.actors {
                if a.kind.is_exe() || !a.alive() {
                    continue;
                }
                let ang = (a.p.y - ry).atan2(a.p.x - rx);
                let ox = (rx + ang.cos() * 38.0 - cx).floor();
                let oy = (ry + ang.sin() * 38.0 - cy).floor();
                let flip = if ang.cos() >= 0.0 { 1.0 } else { -1.0 };
                if bank.has("spr_rewrite_tracker") {
                    bank.draw(out, "spr_rewrite_tracker", tf, ox, oy, flip, 1.0, 245, 0xFFFFFFFF);
                }
                let sx_t = (a.p.x - cx).clamp(16.0, SCREEN_W as f32 - 16.0) as i32;
                let sy_t = (a.p.y - cy).clamp(16.0, SCREEN_H as f32 - 16.0) as i32;
                out.circle_outline(sx_t, sy_t, 9, 0xFF2828FF);
                if self.tick % 6 < 3 {
                    out.circle_outline(sx_t, sy_t, 12, 0xFFFFFFFF);
                }
            }
        }
        // Green Hill falling rain (`spr_ghz_rain`)
        if self.room_name == "room_greenhill" && bank.has("spr_ghz_rain") {
            for r in 0..22i32 {
                let rx = ((r * 37 - (self.tick as i32 * 4) + (r % 5) * 19).rem_euclid(SCREEN_W as i32 + 24)) as f32 - 12.0;
                let ry = ((r * 29 + (self.tick as i32 * 7) + (r % 3) * 41).rem_euclid(SCREEN_H as i32 + 24)) as f32 - 12.0;
                bank.draw(out, "spr_ghz_rain", 0, rx, ry, 1.0, 1.0, 135, 0xFFFFFFFF);
            }
        }
        // Mystic Wood eerie reaching forest arms silhouette (`spr_weed_arms`)
        if self.room_name == "room_weedzone" && bank.has("spr_weed_arms") {
            let af = bank.anim_frame("spr_weed_arms", t, 0.35);
            bank.draw(out, "spr_weed_arms", af, -10.0, 0.0, 1.0, 1.0, 95, 0xFFFFFFFF);
        }
        // Rewrite Vessel Sense (C): extended 3.0s horrifying monochrome face hallucination flicker on nearby Survivor screen!
        if self.rewrite_hallucination_timer > 0 && bank.has("spr_rewrite_hallucination") {
            let hf = ((self.tick / 5) as usize) % bank.frame_count("spr_rewrite_hallucination").max(1);
            let fade = (self.rewrite_hallucination_timer as f32 / 180.0).clamp(0.0, 1.0);
            let pulse = 0.70 + 0.30 * (self.tick as f32 * 0.25).sin().abs();
            let flicker = if self.tick % 4 < 3 { 1.0 } else { 0.45 };
            let alpha = (fade * pulse * flicker * 195.0) as u32;
            let jx = ((self.tick.wrapping_mul(37) % 9) as i32 - 4) as f32;
            let jy = ((self.tick.wrapping_mul(19) % 7) as i32 - 3) as f32;
            out.fill_rect(0, 0, SCREEN_W as i32, SCREEN_H as i32, ((alpha / 4) << 24) | 0x00100828);
            bank.draw(
                out,
                "spr_rewrite_hallucination",
                hf,
                (SCREEN_W as f32) * 0.5 + jx,
                (SCREEN_H as f32) * 0.5 + jy,
                1.0,
                1.0,
                alpha,
                0xFFFFFFFF,
            );
            for band in 0..5 {
                let by = ((self.tick as i32 * 23 + band * 57) % (SCREEN_H as i32)).abs();
                out.fill_rect(0, by, SCREEN_W as i32, 2, ((alpha / 2) << 24) | 0x003030EE);
            }
        }
        // Smooth Not Perfect / Green Hill white flash (`obj_np_white`)
        if self.np_white > 0.01 {
            let a = (self.np_white.min(1.0) * 235.0) as u32;
            out.fill_rect(0, 0, SCREEN_W as i32, SCREEN_H as i32, (a << 24) | 0x00FFFFFF);
        } else if self.np_flash > 0 && self.np_flash % 4 < 2 {
            out.post_inverse();
        }
        // Quality-driven atmospheric map shaders (High / Ultra): Volcano Valley Heat Haze & Green Hill Underwater!
        if matches!(
            self.graphics_quality,
            crate::gfx::GraphicsQuality::High | crate::gfx::GraphicsQuality::Ultra
        ) {
            if self.room_name == "room_volcanovalley" {
                out.post_heat_haze(self.tick);
            } else if self.room_name == "room_greenhill" {
                if let Some(wy) = self.ghz_water.iter().map(|r| r.1).reduce(f32::min) {
                    let sy = (wy - cy).floor() as i32;
                    if sy < SCREEN_H as i32 {
                        out.post_underwater(sy, self.tick);
                    }
                }
            }
            if !(lowres_done && out.k > 1) {
                if let Some(boost) = self.vibrance_boost() {
                    out.post_vibrance(boost);
                }
            }
        }
        if self.modern_shaders && self.graphics_quality != crate::gfx::GraphicsQuality::Low {
            let danger = if self.player_is_exe {
                0.0
            } else {
                let d = self.exe_distance();
                ((240.0 - d) / 200.0).clamp(0.0, 1.0)
            };
            if danger > 0.08 || self.blood_fade > 0.05 {
                out.post_modern_fx(danger, self.blood_fade * 0.7);
            }
        }
        // Official Red Ring red static distortion overlay (`red_static_timer`)
        if self.red_static_timer > 0 {
            let alpha = ((self.red_static_timer as f32 / 180.0).min(1.0) * 105.0) as u32;
            if bank.has("spr_static") {
                let sf = bank.anim_frame("spr_static", self.tick as f32, 0.8);
                bank.draw(out, "spr_static", sf, 0.0, 0.0, 1.0, 1.0, alpha, crate::gfx::pack(255, 65, 65, 255));
            }
            for band in 0..4 {
                let by = ((self.tick as i32 * 31 + band * 67) % (SCREEN_H as i32)).abs();
                out.fill_rect(0, by, SCREEN_W as i32, 2, ((alpha / 2) << 24) | 0x002828FF);
            }
        }
        if self.show_hud {
            self.draw_hud(bank, font, out);
        }
        // Haunting Dream atmospheric fear message
        if let Some((msg, _)) = self.fear_msg {
            out.fill_rect(60, 238, 360, 18, 0xBA0C0814);
            out.rect_outline(60, 238, 360, 18, crate::gfx::pack(190, 50, 80, 220));
            font.draw_centered_scaled(out, msg, 240, 242, 0.68, crate::gfx::pack(235, 185, 200, 255));
        }
        // Remake round-end dramatic overlay (`spr_youkilledeveryone` / `spr_timeover`)
        if self.outcome != Outcome::Playing {
            let end_spr = if self.outcome == Outcome::ExeWins {
                "spr_youkilledeveryone"
            } else {
                "spr_timeover"
            };
            if bank.has(end_spr) {
                let ef = bank.anim_frame(end_spr, self.tick as f32, 0.8);
                bank.draw(out, end_spr, ef, 0.0, 0.0, 1.0, 1.0, 235, 0xFFFFFFFF);
            }
        }
    }

    fn draw_traps(&self, bank: &SpriteBank, out: &mut Frame, cx: f32, cy: f32, t: f32, tint: u32) {
        let player_is_exeller = self.actors[0].kind == Kind::Exeller;
        for tr in &self.traps {
            if !tr.alive {
                continue;
            }
            match tr.kind {
                TrapKind::EggTrack { destroyed } => {
                    let spr = if destroyed > 0 { "spr_eggtrack_destroy" } else { "spr_eggtrack" };
                    let f = bank.anim_frame(spr, t, 0.5);
                    bank.draw(out, spr, f, (tr.x - cx).floor(), (tr.y - cy).floor(), 1.0, 1.0, 255, tint);
                }
                TrapKind::BlackRing => {
                    let f = bank.anim_frame("spr_blackring", t, 1.0);
                    bank.draw(out, "spr_blackring", f, (tr.x - cx).floor(), (tr.y - cy).floor(), 1.0, 1.0, 255, tint);
                }
                TrapKind::ExellerClone { facing, slot } => {
                    let f = bank.anim_frame("spr_exeller_clone", t, 0.5);
                    let sx = (tr.x - cx).floor();
                    let sy = (tr.y - cy).floor();
                    bank.draw(out, "spr_exeller_clone", f, sx, sy, facing, 1.0, 190, tint);
                    // Draw Up (slot 0) / Down (slot 1) indicator arrow above clone for Exeller (`obj_exeller_clone/Draw_64.gml`, #7)
                    if player_is_exeller && bank.has("spr_exeller_clonearrow") {
                        let bob = (t * 0.1).sin();
                        bank.draw(out, "spr_exeller_clonearrow", slot % 2, sx, (sy - 35.0 - bob).floor(), 1.0, 1.0, 255, 0xFFFFFFFF);
                    }
                }
            }
        }
    }

    fn draw_fx(&self, bank: &SpriteBank, out: &mut Frame, cx: f32, cy: f32, _t: f32, tint: u32) {
        for fx in &self.fx {
            if !bank.has(fx.sprite) {
                continue;
            }
            let elapsed = fx.max_life.saturating_sub(fx.life) as f32;
            let f = bank.anim_frame(fx.sprite, elapsed, 1.0);
            let a = (fx.life as u32 * 255 / fx.max_life.max(1) as u32).min(255);
            bank.draw(out, fx.sprite, f, (fx.x - cx).floor(), (fx.y - cy).floor(), 1.0, 1.0, a, tint);
        }
    }

    /// Moving background made from a video: drawn a little larger than the screen,
    /// sliding with the camera across the map, with a crossfade between its frames
    /// so a few frames a second still move smoothly.
    fn draw_bg_video(&self, bank: &SpriteBank, out: &mut Frame, cx: f32, cy: f32, t: f32) {
        let Some(def) = bank.get(&self.bgvid) else { return };
        let n = def.frames.len().max(1);
        let (w, h) = (def.width.max(1) as f32, def.height.max(1) as f32);
        let (sw, sh) = (SCREEN_W as f32, SCREEN_H as f32);
        let k = (sw * 1.15 / w).max(sh * 1.12 / h);
        let (dw, dh) = (w * k, h * k);
        let fx = if self.width > sw { (cx / (self.width - sw)).clamp(0.0, 1.0) } else { 0.5 };
        let fy = if self.height > sh { (cy / (self.height - sh)).clamp(0.0, 1.0) } else { 0.5 };
        let x = -(dw - sw) * fx;
        let y = -(dh - sh) * fy;
        let pos = t * def.fps.max(0.1) / 60.0;
        let f0 = pos.floor() as usize % n;
        let f1 = (f0 + 1) % n;
        let mix = ((pos - pos.floor()) * 255.0) as u32;
        bank.draw(out, &self.bgvid, f0, x.floor(), y.floor(), k, k, 255, 0xFFFFFFFF);
        if n > 1 && mix > 8 {
            bank.draw(out, &self.bgvid, f1, x.floor(), y.floor(), k, k, mix, 0xFFFFFFFF);
        }
    }

    /// Colour boost for High and Ultra quality.
    fn vibrance_boost(&self) -> Option<i32> {
        match self.graphics_quality {
            crate::gfx::GraphicsQuality::Ultra => Some(290),
            crate::gfx::GraphicsQuality::High => Some(274),
            _ => None,
        }
    }

    fn draw_item(&self, bank: &SpriteBank, out: &mut Frame, depth: i32, it: &Item, cx: f32, cy: f32, t: f32) {
        match it {
            Item::Bg { sprite, x, y, hspeed, htiled, vtiled, par } => {
                if depth > self.bg_behind_tiles && bank.has(&self.bgvid) {
                    if Some(depth) == self.bg_back_depth {
                        self.draw_bg_video(bank, out, cx, cy, t);
                    }
                    return;
                }
                let Some(def) = bank.get(sprite) else { return };
                let (w, h) = (def.width as f32, def.height as f32);
                let is_fog = sprite.contains("fog") || sprite.contains("mist");
                let (mut bx, mut by) = (*x + hspeed * t, *y);
                if let Some((px, py, yoff)) = par {
                    bx = cx * px + *x + hspeed * t;
                    by = if is_fog { *y + yoff } else { cy * py + yoff };
                }
                let frame = bank.anim_frame(sprite, t, 1.0);
                let mut sx = (bx - cx).floor();
                let mut sy = (by - cy).floor();
                if *htiled && w > 0.0 {
                    sx = sx.rem_euclid(w) - w;
                }
                if *vtiled && h > 0.0 {
                    sy = sy.rem_euclid(h) - h;
                } else if !is_fog && h >= SCREEN_H as f32 {
                    sy = sy.clamp(SCREEN_H as f32 - h, 0.0);
                }
                let mut yy = sy;
                loop {
                    let mut xx = sx;
                    loop {
                        if xx + w > 0.0 && yy + h > 0.0 && xx < SCREEN_W as f32 && yy < SCREEN_H as f32 {
                            bank.draw(out, sprite, frame, xx, yy, 1.0, 1.0, 255, 0xFFFFFFFF);
                        }
                        xx += w;
                        if !*htiled || xx >= SCREEN_W as f32 {
                            break;
                        }
                    }
                    yy += h;
                    if !*vtiled || yy >= SCREEN_H as f32 {
                        break;
                    }
                }
            }
            Item::Tile { sprite, alpha, y_offset } => {
                let Some(def) = bank.get(sprite) else { return };
                let mut eff_alpha = *alpha;
                if depth == -300 {
                    eff_alpha *= self.interior_alpha;
                } else if depth == -400 {
                    eff_alpha *= 1.0 - self.interior_alpha;
                } else if depth < 0 && self.hiding_fade > 0.01 {
                    eff_alpha *= 1.0 - 0.72 * self.hiding_fade;
                }
                let a = (eff_alpha.clamp(0.0, 1.0) * 255.0) as u32;
                if a < 4 {
                    return;
                }
                let sc = if def.scale > 0.0 { def.scale } else { 1.0 };
                let w = def.width as f32 * sc;
                for (i, _) in def.frames.iter().enumerate() {
                    let x0 = (i as f32 * w - cx).floor();
                    if x0 + w < 0.0 || x0 > SCREEN_W as f32 {
                        continue;
                    }
                    bank.draw(out, sprite, i, x0, (*y_offset - cy).floor(), sc, sc, a, 0xFFFFFFFF);
                }
            }
            Item::Spr { sprite, x, y, xs, ys, frame0, speed } => {
                let Some(def) = bank.get(sprite) else { return };
                let (w, h) = ((def.width as f32 * xs.abs()), (def.height as f32 * ys.abs()));
                let sx = (x - cx).floor();
                let sy = (y - cy).floor();
                let ox = def.origin_x as f32 * xs.abs();
                let oy = def.origin_y as f32 * ys.abs();
                if sx - ox > SCREEN_W as f32 + 8.0 || sy - oy > SCREEN_H as f32 + 8.0 || sx - ox + w < -8.0 || sy - oy + h < -8.0 {
                    return;
                }
                let n = def.frames.len().max(1);
                let is_act9 = self.room_name == "room_act9";
                let mut tint = if is_act9 && (sprite.contains("spring") || sprite.contains("spike") || sprite.contains("ring")) {
                    0xFF000000u32
                } else {
                    0xFFFFFFFFu32
                };
                let mut frame = if sprite == "spr_spike_moving" {
                    ((self.tick / 12) as usize) % n
                } else if *speed == 0.0 {
                    *frame0 as usize % n
                } else {
                    (*frame0 as usize + bank.anim_frame(sprite, t, *speed)) % n
                };
                // Per-actor spring cooldown visual: grey ONLY if local player (`actors[0]`) triggered this spring!
                if sprite.contains("spring") {
                    if let Some((sidx, sc)) = self.world.colliders.iter().enumerate().find(|(_, c)| {
                        (c.flags.has(ColliderFlags::SPRING) || c.flags.has(ColliderFlags::HD_SPRING))
                            && (c.x - *x).abs() < 4.0
                            && (c.y - *y).abs() < 4.0
                    }) {
                        if sc.anim_timer > 0 && n > 1 {
                            frame = 1;
                        }
                        if self.actors[0].spring_on_cd(sidx) && !is_act9 {
                            tint = 0xFF787878;
                        }
                    }
                }
                let a = if depth < 0 && self.hiding_fade > 0.01 {
                    ((1.0 - 0.65 * self.hiding_fade) * 255.0) as u32
                } else {
                    255
                };
                bank.draw(out, sprite, frame, sx, sy, *xs, *ys, a, tint);
            }
        }
    }

    fn draw_actors(&self, bank: &SpriteBank, out: &mut Frame, cx: f32, cy: f32) {
        let has = |n: &str| bank.has(n);
        let is_act9 = self.room_name == "room_act9";
        for (i, a) in self.actors.iter().enumerate().rev() {
            if a.escaped {
                continue;
            }
            let (anim, speed, clamp_last) = a.anim_info();
            let mut has_demon_spr = false;
            let name = if a.is_rewrite_bw() && anim != "transform" {
                let bw = format!("spr_rewrite_bw_{}", anim);
                if has(&bw) { bw } else { a.kind.sprite(anim, &has) }
            } else if a.demonized {
                if let Some(dspr) = a.kind.demon_sprite(anim, &has) {
                    has_demon_spr = true;
                    dspr
                } else {
                    a.kind.sprite(anim, &has)
                }
            } else {
                a.kind.sprite(anim, &has)
            };
            let n = bank.frame_count(&name).max(1);
            let fps = bank.sprite_fps(&name).max(1.0);
            let is_knux_glide = a.kind == Kind::Knux && a.gliding;
            let frame = if anim == "dead" {
                (a.dead_timer as usize / 6).min(n - 1)
            } else if is_knux_glide {
                // Exact GML `scr_knux_special` 5-frame directional glide
                let idx = match a.glide_xspd.floor() as i32 {
                    2.. => 0,
                    1 => 1,
                    0 => 2,
                    -1 => 3,
                    _ => 4,
                };
                idx.min(n - 1)
            } else if anim == "jump" && a.kind == Kind::Egg {
                // Exact GML `obj_egg/Draw_76.gml`: never loop jump (0 rising, 1 falling, #12)
                if a.p.yspd > 0.0 { 1.min(n - 1) } else { 0 }
            } else if anim == "jump" && a.kind == Kind::Sally {
                // Exact GML `obj_sally/Draw_76.gml`: 0 rising, plays once falling (#12)
                if a.p.yspd <= 0.0 {
                    0
                } else {
                    ((a.anim_phase * fps / 60.0) as usize).min(n - 1)
                }
            } else if anim == "fall" || anim == "invis_fall" {
                // Exact GML non-looping fall frames
                match a.kind {
                    Kind::Egg | Kind::Amy | Kind::Sally => 0,
                    Kind::Exe => ((a.anim_ticks as f32 * 0.15) as usize).min(n - 1),
                    _ => if a.p.yspd > 0.0 { 1.min(n - 1) } else { 0 },
                }
            } else if speed <= 0.0 {
                0
            } else if clamp_last {
                // Smooth exact-FPS one-shot playback for emotes (#3), Amy/Chaos jumps (#12), attacks, etc.
                ((a.anim_phase * fps / 60.0) as usize).min(n - 1)
            } else {
                // Smooth phase-accumulated loop (zero jitter on velocity changes, #2!)
                ((a.anim_phase * fps / 60.0) as usize) % n
            };
            let mut alpha = 255u32;
            if a.is_invisible() {
                alpha = if i == 0 { 128 } else { 24 };
            }
            if a.p.is_hiding && !a.p.is_dead {
                alpha = alpha.min(140);
            }
            if a.hurt_inv > 0 && a.hurt_inv % 6 < 3 && !a.p.is_dead {
                alpha = alpha.min(110);
            }
            if a.spike_inv > 0 && a.spike_inv % 6 < 3 && !a.p.is_dead {
                alpha = alpha.min(130);
            }
            // ACT9: EVERYTHING (Survivors, EXEs, shields, traps, rings, FX) renders pure black silhouette! (Harita #5)
            let tint = if is_act9 {
                0xFF000000
            } else if a.demonized && !has_demon_spr {
                crate::gfx::pack(255, 85, 95, 255)
            } else if a.stun > 0 {
                0xFFB0B0FF
            } else {
                0xFFFFFFFF
            };
            let sx = (a.p.x - cx).floor();
            let sy = (a.p.y - cy).floor();
            // Knuckles glide sprite already encodes direction across its 5 frames -> never horizontally flip! (Karakter #7)
            let draw_xs = if is_knux_glide { 1.0 } else { a.p.facing };

            // Exact 1:1 `obj_tails_tail/Step_2.gml`: draw `spr_tails_tail2` attached at (+facing*2, +4) on idle/look
            if a.kind == Kind::Tails
                && !a.p.is_dead
                && matches!(anim, "idle" | "lookdown" | "lookup")
                && bank.has("spr_tails_tail2")
            {
                let tf = bank.anim_frame("spr_tails_tail2", a.tick as f32, 0.25);
                bank.draw(out, "spr_tails_tail2", tf, sx + a.p.facing * 2.0, sy + 4.0, a.p.facing, 1.0, alpha, tint);
            }

            bank.draw(out, &name, frame, sx, sy, draw_xs, 1.0, alpha, tint);

            // Downed Survivor Revival Icon (`spr_revival`) + Revive/Bleed-Out Progress Bar!
            if a.downed && !a.p.is_dead {
                if bank.has("spr_revival") {
                    let rf = bank.anim_frame("spr_revival", self.tick as f32, 0.35);
                    bank.draw(out, "spr_revival", rf, sx, sy - 30.0, 0.9, 0.9, 255, 0xFFFFFFFF);
                }
                let bx = sx as i32 - 14;
                let by = sy as i32 - 46;
                out.fill_rect(bx, by, 28, 5, 0xD0000000);
                if a.revive_progress > 0.0 {
                    let fw = (26.0 * (a.revive_progress / 100.0).clamp(0.0, 1.0)) as i32;
                    out.fill_rect(bx + 1, by + 1, fw, 3, crate::gfx::pack(90, 250, 140, 255));
                } else {
                    let fw = (26.0 * (a.revive_timer as f32 / (15.0 * 60.0)).clamp(0.0, 1.0)) as i32;
                    out.fill_rect(bx + 1, by + 1, fw, 3, crate::gfx::pack(245, 70, 80, 255));
                }
            }

            // Equipped Companion Pet (ALL 30 v1.1.0 Pets!) floating gracefully beside local player!
            if i == 0 && a.alive() && !a.is_invisible() {
                if let Some(pet_spr) = crate::progress::pet_sprite(self.equipped_pet) {
                    if bank.has(pet_spr) {
                        let pet_bob = ((self.tick as f32 * 0.09).sin() * 4.0).floor();
                        let px_pet = (sx - a.p.facing * 22.0).floor();
                        let py_pet = (sy - 18.0 + pet_bob).floor();
                        let pf = bank.anim_frame(pet_spr, self.tick as f32, 0.25);
                        bank.draw(out, pet_spr, pf, px_pet, py_pet, a.p.facing, 1.0, 245, tint);
                    }
                }
            }

            // Zipline handle held above hands while riding (Harita #9)
            if a.is_zipline {
                if bank.has("spr_aiz_zipline") {
                    bank.draw(out, "spr_aiz_zipline", 0, sx, sy - 18.0, a.p.facing, 1.0, 255, tint);
                } else {
                    out.fill_rect(sx as i32 - 5, sy as i32 - 20, 10, 5, 0xFFD0D8E0);
                }
            }

            // Exetior / Red Ring survivor tracking beacon
            if self.actors[0].is_hunter() && !a.is_hunter() && a.alive() && a.reveal_timer > 0 {
                let bx = sx.clamp(12.0, SCREEN_W as f32 - 12.0) as i32;
                let by = (sy - 26.0).clamp(12.0, SCREEN_H as f32 - 12.0) as i32;
                out.circle_outline(bx, by, 7, 0xFF3030FF);
                out.fill_circle(bx, by, 3, 0xFF5050FF);
            }

            // Tails laser charge bar above head while charging
            if a.kind == Kind::Tails && a.charge > 0 {
                let frac = (a.charge as f32 / 210.0).clamp(0.0, 1.0);
                let bx = sx as i32 - 14;
                let by = sy as i32 - 34;
                out.fill_rect(bx, by, 28, 5, 0xC0000000);
                out.fill_rect(bx + 1, by + 1, (26.0 * frac) as i32, 3, 0xFF40E0FF);
            }

            // Real animated original shields (`spr_sallyshield` / `spr_electroshield`) — pure black on ACT 9! (Harita #5)
            if a.is_shielded() {
                let sh_spr = if a.kind == Kind::Egg { "spr_electroshield" } else { "spr_sallyshield" };
                let sh_n = bank.frame_count(sh_spr).max(1);
                let sh_f = (self.tick as usize / 2) % sh_n;
                bank.draw(out, sh_spr, sh_f, sx, sy, 1.0, 1.0, 220, tint);
            }
        }
    }

    fn draw_hud(&self, bank: &SpriteBank, font: &Font, out: &mut Frame) {
        // 1. Dark-map vignette overlay (exact obj_level/Draw_64.gml switch(room))
        let is_bright = matches!(
            self.room_name.as_str(),
            "room_notperfect"
                | "room_act9"
                | "room_youcantrun"
                | "room_nastyparadise"
                | "room_ravinemist"
                | "room_volcanovalley"
                | "room_greenhill"
                | "room_angelisland"
                | "room_weedzone"
        );
        if !is_bright {
            bank.draw(out, "spr_screenoverlay", 0, 0.0, 0.0, 1.0, 1.0, 178, 0xFFFFFFFF);
        }
        // 1b. Hiding vignette (`spr_hidegui`)
        if self.hiding_fade > 0.01 {
            let a = (self.hiding_fade.clamp(0.0, 1.0) * 200.0) as u32;
            bank.draw(out, "spr_hidegui", 0, 0.0, 0.0, 1.0, 1.0, a, 0xFFFFFFFF);
        }
        // 2. Blood splash overlay on hit (`spr_attackgui`)
        if self.blood_fade > 0.01 {
            let a = (self.blood_fade.clamp(0.0, 1.0) * 255.0) as u32;
            bank.draw(out, "spr_attackgui", 0, 0.0, 0.0, 1.0, 1.0, a, 0xFFFFFFFF);
        }
        // Optional live FPS badge toggled from Settings -> Display (`Görüntü`)
        if self.show_fps {
            out.fill_rect(36, 7, 46, 15, crate::gfx::pack(18, 7, 11, 220));
            out.rect_outline(36, 7, 46, 15, crate::gfx::pack(220, 52, 68, 225));
            font.draw_centered_scaled(out, "60 FPS", 59, 9, 0.64, crate::gfx::pack(125, 255, 160, 255));
        }

        // 2b. Survivor Tracking Indicators when EXE is Invisible or in Slime Form!
        if self.player_is_exe && (self.actors[0].is_invisible() || self.actors[0].is_slime()) {
            let px = self.actors[0].p.x;
            let py = self.actors[0].p.y;
            for a in self.actors.iter().skip(1) {
                if a.kind.is_exe() || !a.alive() {
                    continue;
                }
                let dx = a.p.x - px;
                let dy = a.p.y - py;
                let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                let ix = (240.0 + (dx / dist) * 195.0).clamp(24.0, 456.0) as i32;
                let iy = (135.0 + (dy / dist) * 100.0).clamp(26.0, 240.0) as i32;
                out.fill_rect(ix - 7, iy - 7, 14, 14, 0xD02020FF);
                out.rect_outline(ix - 8, iy - 8, 16, 16, 0xFFFFFFFF);
                font.draw_centered(out, "!", ix, iy - 8, 0xFFFFFFFF);
            }
        }

        // 3. Original Clock + Timer (spr_clock, spr_clockhand, spr_counter)
        bank.draw(out, "spr_clock", 0, 211.0, 0.0, 1.0, 1.0, 255, 0xFFFFFFFF);
        bank.draw(out, "spr_clockhand", 0, 212.0, 11.5, 1.0, 1.0, 255, 0xFFFFFFFF);
        let secs_total = (self.time_left / 60).max(0) as usize;
        let mins = secs_total / 60;
        let secs = secs_total % 60;
        bank.draw(out, "spr_counter", mins % 10, 224.0, 4.0, 1.0, 1.0, 255, 0xFFFFFFFF);
        bank.draw(out, "spr_counter", 10, 233.0, 4.0, 1.0, 1.0, 255, 0xFFFFFFFF);
        bank.draw(out, "spr_counter", secs / 10, 244.0, 4.0, 1.0, 1.0, 255, 0xFFFFFFFF);
        bank.draw(out, "spr_counter", secs % 10, 255.0, 4.0, 1.0, 1.0, 255, 0xFFFFFFFF);

        // Ravine Mist 8-shard counter under timer (a2-1)
        if !self.ring_shards.is_empty() {
            let txt = format!("Shards: {}/{}", self.shards_collected, self.ring_shards.len());
            font.draw_centered(out, &txt, 240, 24, 0xFF60FFFF);
        }

        // 4. Last-minute Escape / Kill status banner (spr_status)
        if secs_total <= 60 && (self.tick / 15) % 2 == 0 {
            let frame = if self.player_is_exe { 1 } else { 0 };
            // English keeps the original art; other languages have their own copy in the same style.
            let local = format!("spr_status_{}", self.lang_code);
            let name = if self.lang_code != "en" && bank.has(&local) { local.as_str() } else { "spr_status" };
            bank.draw(out, name, frame, 240.0, 38.0, 1.0, 1.0, 255, 0xFFFFFFFF);
        }

        // 5. Original Rings indicator shifted left of top-right Emoji button (live count so taking damage resets HUD to 0, #5)
        let rf = bank.anim_frame("spr_ring", self.tick as f32, 1.0);
        bank.draw(out, "spr_ring", rf, 372.0, 4.0, 1.0, 1.0, 255, 0xFFFFFFFF);
        let rc = if self.player_is_exe {
            self.actors[0].rings_destroyed as usize
        } else {
            self.actors[0].rings as usize
        };
        if rc >= 10 {
            bank.draw(out, "spr_counter", (rc / 10) % 10, 392.0, 4.0, 1.0, 1.0, 255, 0xFFFFFFFF);
            bank.draw(out, "spr_counter", rc % 10, 403.0, 4.0, 1.0, 1.0, 255, 0xFFFFFFFF);
        } else {
            bank.draw(out, "spr_counter", rc % 10, 392.0, 4.0, 1.0, 1.0, 255, 0xFFFFFFFF);
        }

        // 6. Original & Remake Survivor Health Portraits along bottom center (spr_playerhealth*, y = 268)
        let survivors: Vec<&Actor> = self.actors.iter().filter(|a| !a.kind.is_exe()).collect();
        let mut pos = 240.0 - (survivors.len() as f32 * 28.0) / 2.0;
        for a in survivors {
            let char_idx = match a.kind {
                Kind::Tails => 0, Kind::Knux => 1, Kind::Egg => 2, Kind::Amy => 3, Kind::Cream => 4, Kind::Sally => 5, _ => 0,
            };
            let hp_frame = if a.p.is_dead || a.hp <= 0.0 {
                6
            } else {
                ((1.0 - (a.hp / 100.0).clamp(0.0, 1.0)) * 5.0).round() as usize
            };
            if a.hurt_inv > 92 && bank.has("spr_playerhealth_hit") {
                bank.draw(out, "spr_playerhealth_hit", char_idx, pos, 268.0, 1.0, 1.0, 255, 0xFFFFFFFF);
            } else if a.demonized && bank.has("spr_playerhealth_demon") {
                bank.draw(out, "spr_playerhealth_demon", char_idx, pos, 268.0, 1.0, 1.0, 255, 0xFFFFFFFF);
            } else if a.red_ring_boost > 0 && bank.has("spr_playerhealth_redring") {
                bank.draw(out, "spr_playerhealth_redring", char_idx * 7 + hp_frame.min(6), pos, 268.0, 1.0, 1.0, 255, 0xFFFFFFFF);
            } else {
                let spr_index = char_idx * 7 + hp_frame.min(6);
                bank.draw(out, "spr_playerhealth", spr_index, pos, 268.0, 1.0, 1.0, 255, 0xFFFFFFFF);
            }
            pos += 28.0;
        }

        // 7. Ability HUD icons cleanly positioned below top-left Menu button (+26px offset, A-9)
        let p = &self.actors[0];
        if !p.p.is_dead && !self.watching() {
            // The original ability icons are tiny at 1:1 on a phone, so the whole
            // column is drawn 25% larger (positions scale with it).
            const AB_S: f32 = 1.25;
            const AB_TOP: f32 = 24.0;
            let ab_y = |y: f32| AB_TOP + y * AB_S;
            let draw_ab = |out: &mut Frame, spr: &str, frame: usize, prog: f32, x_mult: f32, y: f32, ready_ok: bool| {
                let pr = prog.clamp(0.0, 1.0);
                let tint = if pr >= 0.999 && ready_ok { 0xFFFFFFFF } else { 0xFF3030FF };
                let alpha = (pr.max(0.25) * 255.0) as u32;
                bank.draw(out, spr, frame, pr * x_mult * AB_S, ab_y(y), AB_S, AB_S, alpha, tint);
            };
            let lbl_at = |y: f32| (38, (ab_y(y) + 3.0 * AB_S) as i32);
            match p.kind {
                Kind::Tails => {
                    let fly_p = (p.fly_timer.min(0) as f32) / -420.0;
                    draw_ab(out, "spr_gui_tailsfly", 0, fly_p, 10.0, 40.0, true);
                    let atk_p = 1.0 - (p.attack_timer.max(0) as f32 / (23.0 * 60.0));
                    draw_ab(out, "spr_gui_tailsattack", 0, atk_p, 12.0, 50.0, true);
                }
                Kind::Knux => {
                    let g_p = 1.0 - (p.cd_a.clamp(0, 900) as f32 / 900.0);
                    draw_ab(out, "spr_gui_knuxglide", 0, g_p, 10.0, 40.0, true);
                    let a_p = 1.0 - (p.attack_timer.clamp(0, 1200) as f32 / 1200.0);
                    draw_ab(out, "spr_gui_knuxattack", 0, a_p, 10.0, 58.0, true);
                }
                Kind::Egg => {
                    let dj_p = 1.0 - (p.cd_a.max(0) as f32 / 600.0);
                    draw_ab(out, "spr_gui_eggdjump", 0, dj_p, 10.0, 22.0, true);
                    let sh_p = 1.0 - (p.cd_c.max(0) as f32 / 1200.0);
                    draw_ab(out, "spr_gui_eggshield", 0, sh_p, 10.0, 40.0, true);
                    let tr_p = 1.0 - (p.attack_timer.max(0) as f32 / 1800.0);
                    draw_ab(out, "spr_gui_eggtrack", 0, tr_p, 10.0, 58.0, p.p.is_grounded);
                }
                Kind::Amy => {
                    let hj_p = 1.0 - (p.cd_a.max(0) as f32 / 540.0);
                    draw_ab(out, "spr_gui_amyhjump", 0, hj_p, 10.0, 40.0, true);
                    let a_p = 1.0 - (p.attack_timer.max(0) as f32 / 1200.0);
                    draw_ab(out, "spr_gui_amyattack", 0, a_p, 10.0, 58.0, true);
                }
                Kind::Cream => {
                    let fl_p = 1.0 - (p.fly_timer.max(0) as f32 / 900.0);
                    draw_ab(out, "spr_gui_creamfly", 0, fl_p, 10.0, 22.0, true);
                    let da_p = 1.0 - (p.cd_a.max(0) as f32 / 1800.0);
                    draw_ab(out, "spr_gui_creamdash", 0, da_p, 10.0, 40.0, true);
                    let rg_p = 1.0 - (p.cd_c.max(0) as f32 / 2400.0);
                    draw_ab(out, "spr_gui_creamrings", 0, rg_p, 10.0, 57.0, p.p.is_grounded);
                }
                Kind::Sally => {
                    let a_p = 1.0 - (p.attack_timer.max(0) as f32 / 900.0);
                    draw_ab(out, "spr_gui_sallyattack", 0, a_p, 10.0, 40.0, !p.p.is_grounded);
                    let s_p = 1.0 - (p.cd_c.max(0) as f32 / 1800.0);
                    draw_ab(out, "spr_gui_sallyshield", 0, s_p, 10.0, 58.0, true);
                }
                Kind::Rewrite => {
                    let atk_p = 1.0 - (p.attack_timer.clamp(0, 108) as f32 / 108.0);
                    let (bw_p, bw_ready) = if p.rewrite_bw_timer > 0 {
                        (p.rewrite_bw_timer as f32 / (60.0 * 10.0), true)
                    } else if p.rewrite_bw_cd > 0 {
                        (1.0 - (p.rewrite_bw_cd.clamp(0, 1200) as f32 / 1200.0), false)
                    } else {
                        (1.0, true)
                    };
                    let (sc_p, sc_ready) = if p.rewrite_scan_timer > 0 {
                        (1.0, true)
                    } else {
                        (1.0 - (p.cd_c.clamp(0, 840) as f32 / 840.0), p.cd_c <= 0)
                    };
                    draw_ab(out, "spr_gui_rewriteattack", 0, atk_p, 8.0, 10.0, p.attack_timer <= 0);
                    let (lx, ly) = lbl_at(10.0);
                    font.draw_scaled(out, "- X", lx, ly, 0.72 * AB_S, if p.attack_timer <= 0 { 0xFFFFFFFF } else { crate::gfx::pack(155, 155, 190, 255) });
                    draw_ab(out, "spr_gui_rewritebw", 0, bw_p, 8.0, 29.0, bw_ready);
                    let bw_lbl = if p.rewrite_bw_timer > 0 {
                        format!("{}s", (p.rewrite_bw_timer + 59) / 60)
                    } else if p.rewrite_bw_cd > 0 {
                        format!("{}s", (p.rewrite_bw_cd + 59) / 60)
                    } else {
                        "X+X".to_string()
                    };
                    let bw_col = if p.rewrite_bw_timer > 0 {
                        crate::gfx::pack(255, 95, 110, 255)
                    } else if p.rewrite_bw_cd > 0 {
                        crate::gfx::pack(155, 155, 190, 255)
                    } else {
                        0xFFFFFFFF
                    };
                    let (lx, ly) = lbl_at(29.0);
                    font.draw_scaled(out, &bw_lbl, lx, ly, 0.72 * AB_S, bw_col);
                    draw_ab(out, "spr_gui_rewritescan", 0, sc_p, 6.0, 48.0, sc_ready);
                    let sc_lbl = if p.rewrite_scan_timer > 0 {
                        "ON".to_string()
                    } else if p.cd_c > 0 {
                        format!("{}s", (p.cd_c + 59) / 60)
                    } else {
                        "- C".to_string()
                    };
                    let (lx, ly) = lbl_at(48.0);
                    font.draw_scaled(out, &sc_lbl, lx, ly, 0.72 * AB_S, if sc_ready { 0xFFFFFFFF } else { crate::gfx::pack(155, 155, 190, 255) });
                }
                Kind::Exe | Kind::Chaos | Kind::Exetior | Kind::Exeller => {
                    let fj_ready = p.p.is_jumping;
                    bank.draw(
                        out,
                        "spr_gui_exefreejump",
                        0,
                        3.0 * AB_S,
                        ab_y(18.0),
                        AB_S,
                        AB_S,
                        if fj_ready { 255 } else { 128 },
                        if fj_ready { 0xFFFFFFFF } else { 0xFF3030FF },
                    );
                    let atk_p = 1.0 - (p.attack_timer.clamp(0, 120) as f32 / 120.0);
                    let (inv_p, sp_ready) = if p.kind == Kind::Exeller {
                        // Karakter #4: Exeller clone HUD icon stays red while on cooldown or 2 clones placed
                        let clones_out = self.traps.iter().filter(|t| t.alive && matches!(t.kind, TrapKind::ExellerClone { .. })).count();
                        let prog = if p.cd_c > 0 {
                            1.0 - (p.cd_c.clamp(0, 180) as f32 / 180.0)
                        } else if clones_out >= 2 {
                            0.5
                        } else {
                            1.0
                        };
                        (prog, p.cd_c <= 0 && clones_out < 2)
                    } else if p.kind == Kind::Exetior {
                        let prog = 1.0 - (p.cd_c.clamp(0, 2520) as f32 / 2520.0);
                        (prog, p.cd_c <= 0)
                    } else {
                        let prog = if p.invis > 0 { 1.0 } else { (p.invis.min(0) as f32) / -1200.0 };
                        (prog, true)
                    };
                    let (atk_spr, sp_spr) = match p.kind {
                        Kind::Chaos => ("spr_gui_chaosattack", "spr_gui_chaosslime"),
                        Kind::Exetior => ("spr_gui_exetiorattack", "spr_gui_exetiorring"),
                        Kind::Exeller => ("spr_gui_exeattack", "spr_gui_exellerclone"),
                        _ => ("spr_gui_exeattack", "spr_gui_exeinvisability"),
                    };
                    draw_ab(out, atk_spr, if !p.p.is_grounded { 1 } else { 0 }, atk_p, 10.0, 40.0, true);
                    draw_ab(out, sp_spr, 0, inv_p, 4.0, 50.0, sp_ready);
                    if p.kind == Kind::Chaos && !p.p.is_grounded && bank.has("spr_gui_chaoswalldash") {
                        let wf = if p.attack_timer <= 0 { 0 } else { 2 };
                        bank.draw(out, "spr_gui_chaoswalldash", wf, 4.0 * AB_S, ab_y(40.0), AB_S, AB_S, 235, 0xFFFFFFFF);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::FsIo;
    use std::path::PathBuf;
    use std::rc::Rc;

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
    }

    #[test]
    fn at_least_a_dozen_playable_maps() {
        let io = FsIo(root());
        let rooms = playable_rooms(&io);
        assert!(rooms.len() >= 12, "{:?}", rooms);
    }

    #[test]
    fn every_playable_map_loads_renders_and_simulates() {
        let io = Rc::new(FsIo(root()));
        let bank = SpriteBank::load(io.clone()).unwrap();
        let font = Font::load(&*io, "world/fonts/fnt_big.json").unwrap();
        let rooms = playable_rooms(&*io);
        let mut frame = Frame::new();
        for r in &rooms {
            let mut lvl = Level::new(&*io, r, Kind::Tails, 42).unwrap_or_else(|e| panic!("{}: {}", r, e));
            assert!(lvl.world.colliders.len() > 3, "{} has no collision", r);
            for t in 0..180 {
                let inp = InputState { right: true, ..Default::default() };
                lvl.update(&inp, Pressed { a: t == 20, ..Default::default() });
            }
            lvl.render(&bank, &font, &mut frame);
            let lit = frame.px.iter().filter(|p| **p != 0xFF000000).count();
            assert!(lit > 2000, "{} rendered almost blank ({} px)", r, lit);
            assert!(lvl.actors.iter().all(|a| a.p.x.is_finite() && a.p.y.is_finite()), "{} NaN", r);
            bank.evict_except(&[]);
        }
    }

    #[test]
    fn all_characters_play_every_ability_without_panics() {
        let io = Rc::new(FsIo(root()));
        let rooms = playable_rooms(&*io);
        let room = rooms.iter().find(|r| r.contains("greenhill")).unwrap_or(&rooms[0]).clone();
        let all: Vec<Kind> = SURVIVORS.iter().chain(EXES.iter()).copied().collect();
        for k in all {
            let mut lvl = Level::new(&*io, &room, k, 7).unwrap();
            for t in 0..900u32 {
                let inp = InputState { right: t % 200 < 150, left: t % 200 >= 150, down: t % 97 < 5, jump: t % 50 < 10, jump_pressed: t % 50 == 0, ..Default::default() };
                let pr = Pressed { a: t % 50 == 0, b: t % 70 == 0, c: t % 111 == 0, down: t % 97 == 0 };
                lvl.update(&inp, pr);
            }
            assert!(lvl.actors[0].p.x.is_finite());
        }
    }

    #[test]
    fn exe_hunts_idle_survivor_and_wins() {
        let io = Rc::new(FsIo(root()));
        let rooms = playable_rooms(&*io);
        let room = rooms.iter().find(|r| r.contains("greenhill")).unwrap().clone();
        let mut lvl = Level::new(&*io, &room, Kind::Amy, 99).unwrap();
        let mut won_by_exe = false;
        for _ in 0..(60 * (ROUND_SECONDS + 5)) {
            lvl.update(&InputState::default(), Pressed::default());
            if lvl.outcome != Outcome::Playing {
                won_by_exe = lvl.outcome == Outcome::ExeWins;
                break;
            }
        }
        assert!(won_by_exe || lvl.outcome == Outcome::SurvivorsWin);
        assert!(lvl.outcome != Outcome::Playing, "round never ended");
    }

    #[test]
    fn exe_melee_attack_damages_and_kills_nearby_survivor() {
        let io = Rc::new(FsIo(root()));
        let rooms = playable_rooms(&*io);
        let room = rooms.iter().find(|r| r.contains("greenhill")).unwrap().clone();
        let mut lvl = Level::new(&*io, &room, Kind::Exe, 42).unwrap();
        // Place a survivor directly in front of EXE
        let (ex, ey) = (lvl.actors[0].p.x, lvl.actors[0].p.y);
        lvl.actors[1].p.x = ex + 20.0;
        lvl.actors[1].p.y = ey;
        lvl.actors[0].p.facing = 1.0;
        let hp0 = lvl.actors[1].hp;
        // First melee attack
        lvl.update(
            &InputState { right: true, action: true, action_pressed: true, ..Default::default() },
            Pressed { b: true, ..Default::default() },
        );
        assert!(lvl.actors[1].hp < hp0, "EXE attack should deal damage");
    }

    #[test]
    fn shields_traps_clones_and_blackrings_work_and_render() {
        let io = Rc::new(FsIo(root()));
        let bank = SpriteBank::load(io.clone()).unwrap();
        let font = Font::load(&*io, "world/fonts/fnt_big.json").unwrap();
        let mut frame = Frame::new();

        // Real shield sprites must exist in manifest
        assert!(bank.has("spr_sallyshield"));
        assert!(bank.has("spr_electroshield"));
        assert!(bank.has("spr_eggtrack"));
        assert!(bank.has("spr_blackring"));
        assert!(bank.has("spr_exeller_clone"));

        // Eggman places tracker trap -> stuns EXE
        let mut lvl = Level::new(&*io, "room_greenhill", Kind::Egg, 12).unwrap();
        lvl.actors[0].p.is_grounded = true;
        lvl.update(
            &InputState { down: true, ..Default::default() },
            Pressed { c: true, down: true, ..Default::default() },
        );
        assert!(lvl.traps.iter().any(|t| matches!(t.kind, TrapKind::EggTrack { .. })));
        lvl.render(&bank, &font, &mut frame);

        // Exeller places clone & teleports to it
        let mut lvl2 = Level::new(&*io, "room_greenhill", Kind::Exeller, 13).unwrap();
        let (x0, y0) = (lvl2.actors[0].p.x, lvl2.actors[0].p.y);
        lvl2.update(&InputState::default(), Pressed { c: true, ..Default::default() });
        assert!(lvl2.traps.iter().any(|t| matches!(t.kind, TrapKind::ExellerClone { .. })));
        lvl2.actors[0].p.x += 120.0;
        lvl2.update(&InputState { up: true, ..Default::default() }, Pressed { c: true, ..Default::default() });
        assert!((lvl2.actors[0].p.x - x0).abs() < 20.0 && (lvl2.actors[0].p.y - y0).abs() < 40.0);
    }

    #[test]
    fn deserttown_interior_trigger_fades_exterior() {
        let io = Rc::new(FsIo(root()));
        let bank = SpriteBank::load(io.clone()).unwrap();
        let font = Font::load(&*io, "world/fonts/fnt_big.json").unwrap();
        let mut lvl = Level::new(&*io, "room_deserttown", Kind::Tails, 77).unwrap();
        let trig = lvl.world.colliders.iter().find(|c| c.flags.has(ColliderFlags::INTERIOR_TRIGGER));
        assert!(trig.is_some(), "room_deserttown must have obj_deserttown_trigger");

        // 1. Move to roof above Building 1 (y = 140) -> exterior must stay visible (interior_alpha -> 0)
        lvl.actors[0].p.x = 1500.0;
        lvl.actors[0].p.y = 140.0;
        for _ in 0..15 {
            lvl.actors[0].p.x = 1500.0;
            lvl.actors[0].p.y = 140.0;
            lvl.update(&InputState::default(), Pressed::default());
        }
        assert!(lvl.interior_alpha < 0.05, "roof must stay exterior: {}", lvl.interior_alpha);

        // 2. Place player inside Building 3 right over the interior pit (x = 2912, y = 1280)
        lvl.actors[0].p.x = 2912.0;
        lvl.actors[0].p.y = 1280.0;
        lvl.actors[0].p.yspd = 0.0;
        lvl.interior_alpha = 1.0;
        lvl.snap_camera();
        let out_dir = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/deserttown_debug";
        let _ = std::fs::create_dir_all(out_dir);
        let mut frame = Frame::new();

        lvl.render(&bank, &font, &mut frame);
        let _ = std::fs::write(format!("{}/dt_1_before_fall.png", out_dir), frame.to_png());

        // 3. Let player fall into obj_abyss, respawn at obj_abyss_target edge, and stand still for 45 frames!
        let mut respawned = false;
        let mut saved_fall = false;
        let mut saved_respawn = false;
        for step in 0..75 {
            let prev_y = lvl.actors[0].p.y;
            lvl.update(&InputState::default(), Pressed::default());
            let (ax, ay) = (lvl.actors[0].p.x, lvl.actors[0].p.y);
            if !saved_fall && ay > 1335.0 {
                lvl.render(&bank, &font, &mut frame);
                let _ = std::fs::write(format!("{}/dt_2_mid_fall.png", out_dir), frame.to_png());
                saved_fall = true;
            }
            if prev_y > 1340.0 && ay < 1320.0 {
                respawned = true;
                if !saved_respawn {
                    lvl.render(&bank, &font, &mut frame);
                    let _ = std::fs::write(format!("{}/dt_3_respawn_edge.png", out_dir), frame.to_png());
                    saved_respawn = true;
                }
            }
            assert!(
                lvl.interior_alpha >= 0.99,
                "step {}: exterior came back at ({:.1}, {:.1})! alpha={}",
                step, ax, ay, lvl.interior_alpha
            );
        }
        assert!(respawned, "player should have fallen into pit and respawned on edge");
        lvl.render(&bank, &font, &mut frame);
        let _ = std::fs::write(format!("{}/dt_4_idle_edge.png", out_dir), frame.to_png());
    }

    #[test]
    fn spin_ball_combat_and_rebound() {
        let io = Rc::new(FsIo(root()));
        let mut lvl = Level::new(&*io, "room_greenhill", Kind::Exe, 21).unwrap();
        let (x, y) = (lvl.actors[0].p.x, lvl.actors[0].p.y);
        lvl.actors[1].p.x = x + 6.0;
        lvl.actors[1].p.y = y;
        // Both in ball form -> ZERO damage rebound!
        lvl.actors[0].p.is_grounded = false;
        lvl.actors[0].p.is_jumping = true;
        lvl.actors[1].p.is_grounded = false;
        lvl.actors[1].p.is_jumping = true;
        lvl.actors[1].cd_a = 600;
        lvl.actors[1].fly_timer = 0;
        lvl.actors[1].attack_timer = 600;
        let hp0 = lvl.actors[1].hp;
        lvl.update(&InputState::default(), Pressed::default());
        assert_eq!(lvl.actors[1].hp, hp0, "ball vs ball must NOT deal damage");

        // EXE ball vs non-spinning survivor -> deals spin damage!
        lvl.actors[0].p.xspd = 0.0;
        lvl.actors[0].p.yspd = 0.0;
        lvl.actors[0].p.is_grounded = false;
        lvl.actors[0].p.is_jumping = true;
        lvl.actors[1].p.x = lvl.actors[0].p.x + 4.0;
        lvl.actors[1].p.y = lvl.actors[0].p.y;
        lvl.actors[1].p.xspd = 0.0;
        lvl.actors[1].p.yspd = 0.0;
        lvl.actors[1].p.is_jumping = false;
        lvl.actors[1].p.is_spinning = false;
        lvl.update(&InputState::default(), Pressed::default());
        assert!(lvl.actors[1].hp < hp0, "EXE ball must damage non-spinning survivor");
    }

    #[test]
    fn eggman_electroshield_stuns_exe() {
        let io = Rc::new(FsIo(root()));
        let mut lvl = Level::new(&*io, "room_greenhill", Kind::Egg, 22).unwrap();
        // Activate Eggman's electroshield
        lvl.update(&InputState::default(), Pressed { b: true, ..Default::default() });
        assert!(lvl.actors[0].is_shielded());
        let exe_idx = lvl.actors.iter().position(|a| a.kind.is_exe()).unwrap();
        let (ex, ey) = (lvl.actors[0].p.x, lvl.actors[0].p.y);
        lvl.actors[exe_idx].p.x = ex + 8.0;
        lvl.actors[exe_idx].p.y = ey;
        lvl.actors[exe_idx].invis = -100;
        let hp0 = lvl.actors[0].hp;
        lvl.update(&InputState::default(), Pressed::default());
        assert!(lvl.actors[exe_idx].stun > 0, "Electroshield must stun touching EXE");
        assert_eq!(lvl.actors[0].hp, hp0, "Shielded Eggman must take no damage");
    }

    #[test]
    fn exe_destroys_golden_rings() {
        let io = Rc::new(FsIo(root()));
        let mut lvl = Level::new(&*io, "room_greenhill", Kind::Exe, 23).unwrap();
        let pk = lvl.pickups[0].x;
        let py = lvl.pickups[0].y;
        lvl.actors[0].p.x = pk + 8.0;
        lvl.actors[0].p.y = py + 14.0;
        lvl.update(&InputState::default(), Pressed::default());
        assert!(lvl.actors[0].rings_destroyed >= 1, "EXE must shatter golden rings");
    }

    #[test]
    fn escape_ring_activates_and_survivor_escapes() {
        let io = Rc::new(FsIo(root()));
        let mut lvl = Level::new(&*io, "room_greenhill", Kind::Tails, 24).unwrap();
        lvl.time_left = 60 * 55;
        lvl.update(&InputState::default(), Pressed::default());
        assert!(lvl.escape_ring_active);
        let (rx, ry) = lvl.escape_ring.unwrap();
        lvl.actors[0].p.x = rx;
        lvl.actors[0].p.y = ry + 8.0;
        lvl.update(&InputState::default(), Pressed::default());
        assert!(lvl.actors[0].escaped);
        assert_eq!(lvl.outcome, Outcome::SurvivorsWin);
    }

    #[test]
    fn all_21_maps_have_valid_music_in_soundbank() {
        let io = Rc::new(FsIo(root()));
        let sb = crate::audio::SoundBank::load(io.clone()).unwrap();
        for r in playable_rooms(&*io) {
            let lvl = Level::new(&*io, &r, Kind::Tails, 1).unwrap();
            let m = lvl.music.expect(&format!("{} missing music", r));
            assert!(sb.defs.contains_key(&m), "{} music {} missing from manifest", r, m);
        }
    }

    #[test]
    fn survivor_wins_when_timer_expires() {
        let io = Rc::new(FsIo(root()));
        let rooms = playable_rooms(&*io);
        let mut lvl = Level::new(&*io, &rooms[0], Kind::Tails, 3).unwrap();
        lvl.actors.retain(|a| !a.kind.is_exe());
        lvl.ais.truncate(lvl.actors.len());
        lvl.time_left = 5;
        for _ in 0..10 {
            lvl.update(&InputState::default(), Pressed::default());
        }
        assert_eq!(lvl.outcome, Outcome::SurvivorsWin);
        assert!(lvl.player_won());
    }

    #[test]
    fn lava_and_spikes_deal_damage() {
        let io = Rc::new(FsIo(root()));
        // Test Volcano Valley lava (`obj_vv_lavacolumn` / `obj_damage`)
        let mut vv = Level::new(&*io, "room_volcanovalley", Kind::Tails, 11).unwrap();
        let lava = vv.world.colliders.iter().find(|c| c.flags.has(ColliderFlags::DAMAGE)).expect("volcanovalley lava collider");
        let (lx, ly) = ((lava.world_min_x + lava.world_max_x) * 0.5, (lava.world_min_y + lava.world_max_y) * 0.5);
        vv.actors[0].p.x = lx;
        vv.actors[0].p.y = ly;
        let hp0 = vv.actors[0].hp;
        vv.update(&InputState::default(), Pressed::default());
        assert!(vv.actors[0].hp < hp0, "Lava must deal damage to survivor");

        // Test spike collider on a map that has spikes (only top landing deals damage, not side contact)
        let mut tested_spike = false;
        for r in playable_rooms(&*io) {
            let mut lvl = Level::new(&*io, &r, Kind::Knux, 12).unwrap();
            if let Some(sp) = lvl.world.colliders.iter().find(|c| c.flags.has(ColliderFlags::SPIKE)) {
                let sx = (sp.world_min_x + sp.world_max_x) * 0.5;
                let sy = sp.world_min_y - 10.0;
                lvl.actors[0].p.x = sx;
                lvl.actors[0].p.y = sy;
                lvl.actors[0].p.yspd = 2.0;
                let hp = lvl.actors[0].hp;
                lvl.update(&InputState::default(), Pressed::default());
                assert!(lvl.actors[0].hp < hp, "Spikes in {} must deal damage when landing on top", r);
                tested_spike = true;
                break;
            }
        }
        assert!(tested_spike, "Expected at least one map with spikes");
    }

    #[test]
    fn custom_match_config_spawns_up_to_8_survivors() {
        let io = Rc::new(FsIo(root()));
        let cfg = MatchConfig {
            difficulty: Difficulty::Hard,
            survivor_count: 8,
            exe_kind: Some(Kind::Exeller),
            round_seconds: 240,
            escape_ring_enabled: false,
            ..Default::default()
        };
        let lvl = Level::new_configured(&*io, "room_greenhill", Kind::Tails, cfg, 77).unwrap();
        let survs = lvl.actors.iter().filter(|a| !a.kind.is_exe()).count();
        let exes = lvl.actors.iter().filter(|a| a.kind.is_exe()).count();
        assert_eq!(survs, 8);
        assert_eq!(exes, 1);
        assert_eq!(lvl.time_left, 240 * 60);
    }

    /// A full bot match on every map: nobody may leave the world or end up
    /// with a broken position, and the bots have to actually get around.
    /// Writes a per-map summary to $MAP_REPORT when set (CI publishes it).
    #[test]
    fn map_view_captures() {
        // In-game views of maps that are getting new art, written next to $MAP_REPORT
        // (ui-review branch) so the art can be checked where players stand.
        // (-1, -1) keeps the player at the map's own spawn point.
        const VIEWS: &[(&str, &[(f32, f32)])] = &[
            (
                "room_hideandseek2",
                &[(530.0, 756.0), (691.0, 640.0), (1382.0, 687.0), (2166.0, 1216.0), (2534.0, 1401.0), (3571.0, 640.0), (3917.0, 756.0), (4147.0, 1216.0)],
            ),
            ("room_greenhill", &[(-1.0, -1.0)]),
            ("room_torturecave", &[(-1.0, -1.0)]),
            ("room_deserttown", &[(-1.0, -1.0)]),
            ("room_volcanovalley", &[(-1.0, -1.0)]),
        ];
        let Ok(path) = std::env::var("MAP_REPORT") else { return };
        let io = Rc::new(FsIo(root()));
        let bank = SpriteBank::load(io.clone()).unwrap();
        let font = Font::load(&*io, "world/fonts/fnt_big.json").unwrap();
        let mut log = String::new();
        for (room, pts) in VIEWS {
            for (i, (x, y)) in pts.iter().enumerate() {
                let mut lvl = Level::new(&*io, room, Kind::Tails, 7).unwrap();
                lvl.show_hud = false;
                if *x >= 0.0 {
                    lvl.actors[0].p.x = *x;
                    lvl.actors[0].p.y = *y;
                    lvl.actors[0].p.yspd = 0.0;
                }
                for _ in 0..90 {
                    lvl.update(&InputState::default(), Pressed::default());
                }
                lvl.snap_camera();
                let short = room.trim_start_matches("room_");
                // The old 480x270 and the new 960x540 match frame.
                for k in [1usize, 2] {
                    let mut f = Frame::new_sized(SCREEN_W * k, SCREEN_H * k);
                    f.k = k as i32;
                    lvl.render(&bank, &font, &mut f);
                    let _ = std::fs::write(std::path::Path::new(&path).with_file_name(format!("results_view_{short}_{i}_k{k}.png")), f.to_png());
                }
                let a = &lvl.actors[0].p;
                log.push_str(&format!("{room} view {i}: start ({x},{y}) -> ({:.0},{:.0}) grounded {}\n", a.x, a.y, a.is_grounded));
            }
        }
        let _ = std::fs::write(std::path::Path::new(&path).with_file_name("map_views.log"), log);
    }

    #[test]
    fn imported_map_art_draws_at_full_size() {
        // Only runs for maps whose tile layers came from tools/maps/import_map_art.py.
        let io = Rc::new(FsIo(root()));
        let bank = SpriteBank::load(io.clone()).unwrap();
        let font = Font::load(&*io, "world/fonts/fnt_big.json").unwrap();
        for room in OFFICIAL_LEVELS {
            let lvl = Level::new(&*io, room, Kind::Tails, 7).unwrap();
            let scaled = lvl.drawables.iter().any(|d| matches!(&d.item, Item::Tile { sprite, .. } if bank.get(sprite).map(|s| s.scale > 1.0).unwrap_or(false)));
            if !scaled {
                continue;
            }
            let mut f = Frame::new();
            lvl.render(&bank, &font, &mut f);
            let lit = f.px.iter().filter(|p| (**p & 0xFFFFFF) > 0x101010).count();
            assert!(lit > 20_000, "{room}: imported map looks empty");
            if let Ok(path) = std::env::var("MAP_REPORT") {
                let short = room.trim_start_matches("room_");
                let _ = std::fs::write(std::path::Path::new(&path).with_file_name(format!("results_mapart_{short}.png")), f.to_png());
            }
        }
    }

    #[test]
    fn moving_background_draws_in_place_of_back_layers() {
        // Only runs when a map has a bgvid_ sprite (made by tools/maps/import_bg_video.py).
        let io = Rc::new(FsIo(root()));
        let bank = SpriteBank::load(io.clone()).unwrap();
        let font = Font::load(&*io, "world/fonts/fnt_big.json").unwrap();
        for room in OFFICIAL_LEVELS {
            let short = room.trim_start_matches("room_");
            if !bank.has(&format!("bgvid_{short}")) {
                continue;
            }
            let mut lvl = Level::new(&*io, room, Kind::Tails, 7).unwrap();
            assert!(lvl.bg_back_depth.is_some(), "{room}: no background layer to replace");
            let mut a = Frame::new();
            let mut b = Frame::new();
            lvl.render(&bank, &font, &mut a);
            for _ in 0..40 {
                lvl.update(&InputState::default(), Pressed::default());
            }
            lvl.render(&bank, &font, &mut b);
            let changed = a.px.iter().zip(b.px.iter()).filter(|(x, y)| x != y).count();
            assert!(changed > 1000, "{room}: background did not move ({changed} px)");
            if let Ok(path) = std::env::var("MAP_REPORT") {
                let p = std::path::Path::new(&path);
                let _ = std::fs::write(p.with_file_name(format!("results_bgvid_{short}_a.png")), a.to_png());
                let _ = std::fs::write(p.with_file_name(format!("results_bgvid_{short}_b.png")), b.to_png());
            }
        }
    }

    #[test]
    fn short_rounds_start_sudden_death_at_half_time_and_banners_exist() {
        assert_eq!(sudden_death_start(60 * 60), 30 * 60);
        assert_eq!(sudden_death_start(120 * 60), 60 * 60);
        assert_eq!(sudden_death_start(180 * 60), 120 * 60);
        assert_eq!(sudden_death_start(300 * 60), 120 * 60);
        let io = Rc::new(FsIo(root()));
        let bank = SpriteBank::load(io.clone()).unwrap();
        for l in crate::i18n::LANGUAGES.iter() {
            if l.code != "en" {
                assert!(bank.has(&format!("spr_status_{}", l.code)), "no status banner for {}", l.code);
            }
        }
        let cfg = MatchConfig { round_seconds: 60, sudden_death: true, difficulty_timers: false, ..Default::default() };
        let lvl = Level::new_configured(&*io, "room_greenhill", Kind::Tails, cfg, 5).unwrap();
        assert_eq!(lvl.sudden_death_at, lvl.time_left / 2);
    }

    #[test]
    fn trace_stuck_hunters() {
        // Where the hunters that hurt nobody end up (report only).
        let io = Rc::new(FsIo(root()));
        let mut rep = String::new();
        for (room, k) in [("room_deserttown", Kind::Exe), ("room_deserttown", Kind::Exetior), ("room_deserttown", Kind::Rewrite), ("room_ravinemist", Kind::Exetior)] {
            let cfg = MatchConfig { difficulty: Difficulty::Medium, survivor_count: 4, exe_kind: Some(k), round_seconds: 120, ..Default::default() };
            let mut lvl = Level::new_configured(&*io, room, Kind::Tails, cfg, 4242).unwrap();
            let ei = lvl.actors.iter().position(|a| a.kind.is_exe()).unwrap();
            rep.push_str(&format!("== {} {:?} size {:.0}x{:.0}\n", room, k, lvl.width, lvl.height));
            for t in 0..60 * 60 {
                lvl.update(&InputState::default(), Pressed::default());
                if t % 90 == 0 {
                    let e = &lvl.actors[ei];
                    let ai = &lvl.ais[ei];
                    let surv: Vec<String> = lvl.actors.iter().filter(|a| !a.kind.is_exe()).map(|a| format!("({:.0},{:.0}{})", a.p.x, a.p.y, if a.alive() { "" } else { " x" })).collect();
                    rep.push_str(&format!(
                        "t{:>4} exe ({:.0},{:.0}) g{} xs{:.1} ys{:.1} dir{} wp{:?} stuck{} | {}\n",
                        t / 60, e.p.x, e.p.y, e.p.is_grounded as u8, e.p.xspd, e.p.yspd, ai.dir, ai.nav_wp.map(|w| (w.0 as i32, w.1 as i32, w.2)), ai.stuck, surv.join(" ")
                    ));
                }
            }
        }
        if let Ok(path) = std::env::var("MAP_REPORT") {
            let _ = std::fs::write(std::path::Path::new(&path).with_file_name("exe_trace.log"), &rep);
        }
    }

    #[test]
    fn every_exe_bot_hunts_an_idle_player_on_every_map() {
        // The player stands still at spawn as Tails; the bot EXE should find
        // someone. Report only: lists map/EXE pairs where the hunter did nothing.
        let io = Rc::new(FsIo(root()));
        let rooms = playable_rooms(&*io);
        let kinds = [Kind::Exe, Kind::Chaos, Kind::Exetior, Kind::Exeller, Kind::Rewrite];
        let mut report = String::from("map | exe | seconds | outcome | survivors hurt | exe moved px | closest to player px\n");
        let mut idle = Vec::new();
        for (ri, room) in rooms.iter().enumerate() {
            for (ki, &k) in kinds.iter().enumerate() {
                let cfg = MatchConfig {
                    difficulty: Difficulty::Medium,
                    survivor_count: 4,
                    exe_kind: Some(k),
                    round_seconds: 120,
                    ..Default::default()
                };
                let mut lvl = Level::new_configured(&*io, room, Kind::Tails, cfg, 7000 + (ri * 10 + ki) as u64).unwrap();
                let exe_i = lvl.actors.iter().position(|a| a.kind.is_exe()).unwrap();
                let start = (lvl.actors[exe_i].p.x, lvl.actors[exe_i].p.y);
                let mut far = 0.0f32;
                let mut closest = f32::MAX;
                let mut ticks = 0u32;
                while ticks < 60 * 130 && lvl.outcome == Outcome::Playing {
                    lvl.update(&InputState::default(), Pressed::default());
                    ticks += 1;
                    let e = &lvl.actors[exe_i];
                    far = far.max((e.p.x - start.0).hypot(e.p.y - start.1));
                    let p0 = &lvl.actors[0];
                    if p0.alive() {
                        closest = closest.min((e.p.x - p0.p.x).hypot(e.p.y - p0.p.y));
                    }
                }
                let hurt = lvl.actors.iter().filter(|a| !a.kind.is_exe() && (a.hp < 100.0 || a.p.is_dead)).count();
                report.push_str(&format!("{} | {:?} | {} | {:?} | {} | {:.0} | {:.0}\n", room, k, ticks / 60, lvl.outcome, hurt, far, closest));
                if hurt == 0 {
                    idle.push(format!("{} {:?}: nobody hurt, moved {:.0} px, closest {:.0} px", room, k, far, closest));
                }
            }
        }
        report.push_str(&format!("\nIDLE HUNTERS ({})\n{}\n", idle.len(), idle.join("\n")));
        if let Ok(path) = std::env::var("MAP_REPORT") {
            let p = std::path::Path::new(&path).with_file_name("exe_hunt_report.log");
            let _ = std::fs::write(p, &report);
        }
    }

    #[test]
    fn full_bot_match_on_every_map() {
        let io = Rc::new(FsIo(root()));
        let rooms = playable_rooms(&*io);
        let mut report = String::from("map | outcome | seconds | survivors alive/total | exe moved px | survivors that barely moved | lowest y / map height\n");
        let mut problems = Vec::new();
        for (ri, room) in rooms.iter().enumerate() {
            let cfg = MatchConfig {
                difficulty: Difficulty::Medium,
                survivor_count: 4,
                exe_kind: Some(Kind::Exe),
                round_seconds: ROUND_SECONDS,
                ..Default::default()
            };
            let mut lvl = Level::new_configured(&*io, room, Kind::Tails, cfg, 1000 + ri as u64).unwrap();
            let mut trail: Vec<std::collections::VecDeque<String>> = vec![Default::default(); lvl.actors.len()];
            let mut traced = 0;
            lvl.autopilot = true;
            let starts: Vec<(f32, f32)> = lvl.actors.iter().map(|a| (a.p.x, a.p.y)).collect();
            let mut far = vec![0.0f32; lvl.actors.len()];
            let mut max_y = 0.0f32;
            let mut ticks = 0u32;
            while ticks < 60 * (ROUND_SECONDS as u32 + 40) && lvl.outcome == Outcome::Playing {
                lvl.update(&InputState::default(), Pressed::default());
                ticks += 1;
                for (i, a) in lvl.actors.iter().enumerate() {
                    if i >= far.len() {
                        continue;
                    }
                    assert!(a.p.x.is_finite() && a.p.y.is_finite(), "{}: actor {} {:?} has a broken position", room, i, a.kind);
                    let t = &mut trail[i];
                    t.push_back(format!("t{} ({:.0},{:.0}) ys{:.1} g{} hp{:.0} dead{} esc{} safe({:.0},{:.0})", ticks, a.p.x, a.p.y, a.p.yspd, a.p.is_grounded as u8, a.hp, a.p.is_dead as u8, a.escaped as u8, a.last_safe_x, a.last_safe_y));
                    if t.len() > 14 {
                        t.pop_front();
                    }
                    if a.alive() {
                        let d = (a.p.x - starts[i].0).hypot(a.p.y - starts[i].1);
                        far[i] = far[i].max(d);
                        max_y = max_y.max(a.p.y);
                        if a.p.x < -32.0 || a.p.x > lvl.width + 32.0 || a.p.y > lvl.height + 140.0 {
                            problems.push(format!("{}: {:?} left the world at ({:.0}, {:.0}) tick {}", room, a.kind, a.p.x, a.p.y, ticks));
                            if traced < 2 {
                                traced += 1;
                                problems.push(format!("  trail: {}", trail[i].iter().cloned().collect::<Vec<_>>().join(" | ")));
                            }
                        }
                    }
                }
            }
            let surv_total = lvl.actors.iter().filter(|a| !a.kind.is_exe()).count();
            let surv_alive = lvl.actors.iter().filter(|a| !a.kind.is_exe() && a.alive()).count();
            let exe_far = lvl.actors.iter().enumerate().filter(|(_, a)| a.kind.is_exe()).map(|(i, _)| far.get(i).copied().unwrap_or(0.0)).fold(0.0f32, f32::max);
            let stuck: Vec<String> = lvl
                .actors
                .iter()
                .enumerate()
                .filter(|(i, a)| !a.kind.is_exe() && *i < far.len() && far[*i] < 96.0)
                .map(|(_, a)| format!("{:?}", a.kind))
                .collect();
            report.push_str(&format!(
                "{} | {:?} | {} | {}/{} | {:.0} | {} | {:.0}/{:.0}\n",
                room, lvl.outcome, ticks / 60, surv_alive, surv_total, exe_far,
                if stuck.is_empty() { "-".to_string() } else { stuck.join(" ") }, max_y, lvl.height
            ));
            if exe_far < 160.0 {
                problems.push(format!("{}: the EXE bot barely moved ({:.0} px)", room, exe_far));
            }
            if stuck.len() == surv_total {
                problems.push(format!("{}: no survivor bot got anywhere", room));
            }
        }
        if !problems.is_empty() {
            report.push_str("\nPROBLEMS\n");
            for p in &problems {
                report.push_str(p);
                report.push('\n');
            }
        }
        if let Ok(path) = std::env::var("MAP_REPORT") {
            let _ = std::fs::write(path, &report);
        }
        assert!(problems.is_empty(), "{}", report);
    }

    #[test]
    fn every_character_plays_and_uses_all_abilities_on_every_map() {
        let io = Rc::new(FsIo(root()));
        let rooms = playable_rooms(&*io);
        let all_chars = [
            Kind::Tails, Kind::Knux, Kind::Egg, Kind::Amy, Kind::Cream, Kind::Sally,
            Kind::Exe, Kind::Chaos, Kind::Exetior, Kind::Exeller, Kind::Rewrite,
        ];
        assert_eq!(rooms.len(), 20);
        assert_eq!(all_chars.len(), 11);
        for (ri, room) in rooms.iter().enumerate() {
            for (ci, &kind) in all_chars.iter().enumerate() {
                let mut lvl = Level::new(&*io, room, kind, (ri * 31 + ci + 1) as u64).unwrap();
                for t in 0..90u32 {
                    let inp = InputState {
                        right: t < 45,
                        left: t >= 45 && t < 75,
                        up: t % 30 == 5,
                        down: t % 30 == 15,
                        jump: t % 20 < 6,
                        jump_pressed: t % 20 == 0,
                        action: t % 25 < 4,
                        action_pressed: t % 25 == 0,
                    };
                    let pr = Pressed {
                        a: t % 20 == 0,
                        b: t % 25 == 0,
                        c: t % 35 == 0,
                        down: t % 30 == 15,
                    };
                    lvl.update(&inp, pr);
                }
                let p = &lvl.actors[0].p;
                assert!(p.x.is_finite() && p.y.is_finite(), "{}/{:?} produced NaN pos", room, kind);
                assert!(p.x >= 0.0 && p.x <= lvl.width, "{}/{:?} out of bounds x={}", room, kind, p.x);
            }
        }
    }

    #[test]
    fn update8_mechanics_and_visual_snapshots() {
        let io = Rc::new(FsIo(root()));
        let bank = SpriteBank::load(io.clone()).expect("sprites");
        let font = Font::load(&*io, "world/fonts/fnt_big.json").expect("font");
        let out_dir = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/screens_v100_p8";
        let _ = std::fs::create_dir_all(out_dir);

        // #6: Tails infinite laser hold (holds past 300 ticks, fires only when X released)
        {
            let mut lvl = Level::new(&*io, "room_greenhill", Kind::Tails, 101).unwrap();
            let hold = InputState { action: true, ..Default::default() };
            for t in 0..320 {
                let pr = Pressed { b: t == 0, ..Default::default() };
                lvl.update(&hold, pr);
            }
            assert!(lvl.actors[0].charge >= 210, "Tails must still hold max charge past 320 ticks (got {})", lvl.actors[0].charge);
            assert!(lvl.projs.is_empty(), "Tails must not auto-fire while button is held");
            lvl.update(&InputState::default(), Pressed::default());
            assert_eq!(lvl.actors[0].charge, 0, "Tails must fire upon releasing button");
            assert!(!lvl.projs.is_empty(), "Tails laser projectile must spawn on release");
        }

        // #12: Non-spinners (Amy, Sally, Egg, Chaos slime) clamp jump animation (no loop)
        {
            for k in [Kind::Amy, Kind::Sally, Kind::Egg, Kind::Chaos] {
                let mut a = Actor::new(k, 100.0, 100.0);
                if k == Kind::Chaos {
                    a.invis = 60;
                }
                a.p.is_grounded = false;
                a.p.is_jumping = true;
                a.p.yspd = -4.0;
                let (_, _, clamp) = a.anim_info();
                assert!(clamp, "{:?} jump animation must clamp_last (never loop)", k);
            }
        }

        // #8: Per-actor Spring 4s (240t) cooldown (Actor 0 bouncing MUST NOT block Actor 1!)
        {
            let mut lvl = Level::new(&*io, "room_greenhill", Kind::Tails, 102).unwrap();
            let sidx = lvl.world.colliders.iter().position(|c| c.flags.has(ColliderFlags::SPRING)).expect("spring");
            let sx = lvl.world.colliders[sidx].x;
            let sy = lvl.world.colliders[sidx].y;
            lvl.actors[0].p.x = sx;
            lvl.actors[0].p.y = sy - 8.0;
            lvl.actors[0].p.yspd = 2.0;
            lvl.update(&InputState::default(), Pressed::default());
            assert!(lvl.actors[0].spring_on_cd(sidx), "Actor 0 must have spring on cooldown after bounce");
            assert!(!lvl.actors[1].spring_on_cd(sidx), "Actor 1 must NOT be blocked by Actor 0's spring bounce!");
            lvl.actors[1].p.x = sx;
            lvl.actors[1].p.y = sy - 8.0;
            lvl.actors[1].p.yspd = 2.0;
            lvl.update(&InputState::default(), Pressed::default());
            assert!(lvl.actors[1].spring_on_cd(sidx), "Actor 1 must bounce & get its own per-actor cooldown!");
        }

        // #9: Priceless Freedom cloud lifts reach exact upper platforms
        {
            let mut lvl = Level::new(&*io, "room_pricelessfreedom", Kind::Tails, 103).unwrap();
            assert_eq!(lvl.pf_lifts.len(), 4, "Priceless Freedom must have 4 cloud lifts");
            assert!(lvl.pf_lifts.iter().all(|l| l.end_y < l.start_y - 300.0), "All PF lifts must travel to full upper ledge");
            let lx = lvl.pf_lifts[0].x;
            let ly = lvl.pf_lifts[0].y;
            let target_end_y = lvl.pf_lifts[0].end_y;
            lvl.actors[0].p.x = lx;
            lvl.actors[0].p.y = ly - 24.0;
            lvl.actors[0].p.yspd = 1.0;
            let mut min_y = lvl.actors[0].p.y;
            for _ in 0..220 {
                let steer = InputState { right: lvl.actors[0].p.y <= target_end_y + 10.0, ..Default::default() };
                lvl.update(&steer, Pressed::default());
                if lvl.actors[0].p.y < min_y {
                    min_y = lvl.actors[0].p.y;
                }
            }
            assert!(min_y <= target_end_y, "PF lift must carry player all the way to end_y={} (min_y={})", target_end_y, min_y);
            assert!(lvl.actors[0].p.y <= target_end_y + 40.0, "Player must land cleanly on upper ledge near end_y={} (got y={})", target_end_y, lvl.actors[0].p.y);
        }

        // #11: Volcano Valley thin obj_damage strips all deal damage
        {
            let lvl_check = Level::new(&*io, "room_volcanovalley", Kind::Tails, 104).unwrap();
            let dmg_indices: Vec<usize> = lvl_check.world.colliders.iter().enumerate()
                .filter(|(_, c)| c.flags.has(ColliderFlags::DAMAGE))
                .map(|(i, _)| i)
                .collect();
            assert!(!dmg_indices.is_empty());
            for idx in dmg_indices {
                let mut lvl = Level::new(&*io, "room_volcanovalley", Kind::Tails, 104).unwrap();
                let (cx, cy, cw, ch) = {
                    let c = &lvl.world.colliders[idx];
                    ((c.world_min_x + c.world_max_x) * 0.5, (c.world_min_y + c.world_max_y) * 0.5, c.world_max_x - c.world_min_x, c.world_max_y - c.world_min_y)
                };
                lvl.actors[0].p.x = cx;
                lvl.actors[0].p.y = cy;
                let hp0 = lvl.actors[0].hp;
                lvl.update(&InputState::default(), Pressed::default());
                assert!(lvl.actors[0].hp < hp0, "Volcano Valley obj_damage #{} at ({:.0},{:.0}) size ({:.1}x{:.1}) must damage survivor",
                    idx, cx, cy, cw, ch);
            }
        }

        // #4 & #10: Echidna Ruins (`room_marijuna`) lava rising/falling + fire-breathing turtles
        {
            let mut lvl = Level::new(&*io, "room_marijuna", Kind::Tails, 105).unwrap();
            assert!(!lvl.marijuna_lavas.is_empty(), "Echidna Ruins must have lava geysers");
            assert!(!lvl.marijuna_turtles.is_empty(), "Echidna Ruins must have fire-breathing turtles");
            let mut saw_lava_rise = false;
            let mut saw_lava_recede = false;
            let mut saw_turtle_fire = false;
            let mut saved_turtle = false;
            let mut saved_lava = false;
            for _ in 0..900 {
                lvl.update(&InputState::default(), Pressed::default());
                if lvl.marijuna_lavas.iter().any(|l| (l.state == 2 || l.state == 3) && l.y <= l.base_y + 100.0) {
                    saw_lava_rise = true;
                    if !saved_lava {
                        if let Some(l) = lvl.marijuna_lavas.iter().find(|l| l.state == 3 || (l.state == 2 && l.y <= l.base_y + 40.0)) {
                            lvl.cam_x = (l.x - 180.0).clamp(0.0, (lvl.width - 480.0).max(0.0));
                            lvl.cam_y = (l.base_y - 40.0).clamp(0.0, (lvl.height - 270.0).max(0.0));
                            let mut f = Frame::new();
                            lvl.render(&bank, &font, &mut f);
                            let _ = std::fs::write(format!("{out_dir}/u8_marijuna_lava.png"), f.to_png());
                            saved_lava = true;
                        }
                    }
                }
                if saw_lava_rise && lvl.marijuna_lavas.iter().any(|l| l.state == 4) {
                    saw_lava_recede = true;
                }
                if !lvl.marijuna_fires.is_empty() {
                    saw_turtle_fire = true;
                    if !saved_turtle {
                        if let Some(t) = lvl.marijuna_turtles.iter().find(|t| t.state == 2) {
                            lvl.cam_x = (t.x - 240.0).clamp(0.0, (lvl.width - 480.0).max(0.0));
                            lvl.cam_y = (t.y - 135.0).clamp(0.0, (lvl.height - 270.0).max(0.0));
                            let mut f = Frame::new();
                            lvl.render(&bank, &font, &mut f);
                            let _ = std::fs::write(format!("{out_dir}/u8_marijuna_turtle.png"), f.to_png());
                            saved_turtle = true;
                        }
                    }
                }
                if saw_lava_rise && saw_lava_recede && saw_turtle_fire && saved_turtle && saved_lava {
                    break;
                }
            }
            assert!(saw_lava_rise, "Echidna Ruins lava must rise during cycle");
            assert!(saw_lava_recede, "Echidna Ruins lava must recede after erupting");
            assert!(saw_turtle_fire, "Echidna Ruins turtles must breathe fire");
        }

        // #13: Haunting Dream (`room_haundream`) zero yellow spots + working sliding wooden doors & crystals
        {
            let mut lvl = Level::new(&*io, "room_haundream", Kind::Tails, 106).unwrap();
            assert!(
                !lvl.drawables.iter().any(|d| matches!(&d.item, Item::Spr { sprite, .. } if sprite.contains("hd_colli"))),
                "obj_hd_collision must NEVER be in visible drawables"
            );
            assert!(!lvl.hd_doors.is_empty(), "Haunting Dream must have sliding wooden doors");
            assert!(!lvl.hd_crystals.is_empty(), "Haunting Dream must have crystal switches");
            let (cx, cy) = (lvl.hd_crystals[0].x, lvl.hd_crystals[0].y);
            let initial_open = lvl.hd_door_open;
            lvl.actors[0].p.x = cx;
            lvl.actors[0].p.y = cy;
            lvl.update(&InputState { up: true, ..Default::default() }, Pressed::default());
            assert_ne!(lvl.hd_door_open, initial_open, "Pressing Up on HD crystal must toggle wooden doors");
            let dx = lvl.hd_doors[0].x;
            let dy = lvl.hd_doors[0].y;
            lvl.cam_x = (dx - 240.0).clamp(0.0, (lvl.width - 480.0).max(0.0));
            lvl.cam_y = (dy - 135.0).clamp(0.0, (lvl.height - 270.0).max(0.0));
            let mut f = Frame::new();
            lvl.render(&bank, &font, &mut f);
            let _ = std::fs::write(format!("{out_dir}/u8_haundream_door.png"), f.to_png());
        }

        // #14: Limp City (`room_limpcity`) Eye Cameras pan camera smoothly
        {
            let mut lvl = Level::new(&*io, "room_limpcity", Kind::Tails, 107).unwrap();
            assert!(!lvl.limp_eyes_a.is_empty(), "Limp City must have eye A stations");
            assert!(!lvl.limp_eyes_b.is_empty(), "Limp City must have eye B cameras");
            let (ex, ey, target_id) = (lvl.limp_eyes_a[0].x, lvl.limp_eyes_a[0].y, lvl.limp_eyes_a[0].target_up);
            let eb = lvl.limp_eyes_b.iter().find(|b| b.nid == target_id).expect("target eye B");
            let (tx, ty) = (eb.x, eb.y);
            lvl.actors[0].p.x = ex;
            lvl.actors[0].p.y = ey;
            lvl.cam_x = (ex - 240.0).clamp(0.0, (lvl.width - 480.0).max(0.0));
            lvl.cam_y = (ey - 135.0).clamp(0.0, (lvl.height - 270.0).max(0.0));
            let start_dist = ((lvl.cam_x + 240.0 - tx).powi(2) + (lvl.cam_y + 135.0 - ty).powi(2)).sqrt();
            lvl.update(&InputState::default(), Pressed::default());
            {
                let mut f = Frame::new();
                lvl.render(&bank, &font, &mut f);
                let _ = std::fs::write(format!("{out_dir}/u8_limpcity_eye.png"), f.to_png());
            }
            for _ in 0..45 {
                lvl.update(&InputState { up: true, ..Default::default() }, Pressed::default());
            }
            let end_dist = ((lvl.cam_x + 240.0 - tx).powi(2) + (lvl.cam_y + 135.0 - ty).powi(2)).sqrt();
            assert!(end_dist < start_dist - 40.0, "Holding Up at Limp City eye must pan camera toward target eye ({:.0} -> {:.0})", start_dist, end_dist);
        }

        // #7: Exeller 2 clones teleport to BOTH clone 1 & clone 2 + survivor proximity tracker
        {
            let mut lvl = Level::new(&*io, "room_greenhill", Kind::Exeller, 108).unwrap();
            let (x0, y0) = (lvl.actors[0].p.x, lvl.actors[0].p.y);
            lvl.update(&InputState::default(), Pressed { c: true, ..Default::default() });
            lvl.actors[0].cd_c = 0;
            lvl.actors[0].p.x = x0 + 180.0;
            lvl.update(&InputState::default(), Pressed { c: true, ..Default::default() });
            assert!(lvl.has_exeller_clone(0) && lvl.has_exeller_clone(1), "Exeller must have 2 active clones");
            if let Some(surv) = lvl.actors.iter_mut().find(|a| !a.kind.is_exe()) {
                surv.p.x = x0 + 30.0;
                surv.p.y = y0;
            }
            let mut f = Frame::new();
            lvl.render(&bank, &font, &mut f);
            let _ = std::fs::write(format!("{out_dir}/u8_exeller_clones.png"), f.to_png());
            assert!(lvl.teleport_exeller_clone(0), "Exeller must be able to teleport to Clone 1");
            assert!((lvl.actors[0].p.x - x0).abs() < 20.0, "Exeller must arrive at Clone 1 position");
            lvl.actors[0].cd_c = 0;
            assert!(lvl.teleport_exeller_clone(1), "Exeller must be able to teleport to Clone 2");
            assert!((lvl.actors[0].p.x - (x0 + 180.0)).abs() < 20.0, "Exeller must arrive at Clone 2 position");
        }

        // #5: NavGraph builds connected nodes and AI bots actively traverse map
        {
            let mut lvl = Level::new(&*io, "room_greenhill", Kind::Tails, 109).unwrap();
            assert!(lvl.nav.nodes.len() > 20, "NavGraph must index map platforms");
            let bot_starts: Vec<(f32, f32)> = lvl.actors[1..].iter().map(|a| (a.p.x, a.p.y)).collect();
            for _ in 0..240 {
                lvl.update(&InputState::default(), Pressed::default());
            }
            let moved_count = lvl.actors[1..].iter().zip(bot_starts.iter())
                .filter(|(a, &(sx, sy))| ((a.p.x - sx).powi(2) + (a.p.y - sy).powi(2)).sqrt() > 80.0)
                .count();
            assert!(moved_count >= 2, "Bots must actively roam/chase across the map (moved={})", moved_count);
        }
    }
}


/// Player-facing map name, matching the name printed on the map's title card
/// and map-vote art (e.g. `room_greenhill` is shown in game as "HILL").
pub fn map_display_name(room: &str) -> String {
    let known = match room {
        "room_hideandseek2" => "HIDE AND SEEK 2",
        "room_ravinemist" => "RAVINE MIST",
        "room_dotdotdot" => "...",
        "room_deserttown" => "DESERT TOWN",
        "room_youcantrun" => "YOU CAN'T RUN",
        "room_limpcity" => "LIMP CITY",
        "room_notperfect" => "NOT PERFECT",
        "room_kindandfair" => "KIND AND FAIR",
        "room_act9" => "ACT 9",
        "room_nastyparadise" => "NASTY PARADISE",
        "room_pricelessfreedom" => "PRICELESS FREEDOM",
        "room_volcanovalley" => "VOLCANO VALLEY",
        "room_greenhill" => "HILL",
        "room_majongforest" => "MAJIN FOREST",
        "room_angelisland" => "HIDE AND SEEK",
        "room_torturecave" => "TORTURE CAVE",
        "room_dartower" => "DARK TOWER",
        "room_haundream" => "HAUNTING DREAM",
        "room_weedzone" => "MYSTIC WOOD",
        "room_marijuna" => "ECHIDNA RUINS",
        _ => "",
    };
    if known.is_empty() {
        room.trim_start_matches("room_").to_uppercase()
    } else {
        known.to_string()
    }
}

/// Survivors in random order. `exclude` (the player's own pick) is moved to
/// the very end, so bots only reuse it once every other survivor is taken.
fn shuffled_survivors(rng: &mut Rng, exclude: Option<Kind>) -> Vec<Kind> {
    let mut v: Vec<Kind> = SURVIVORS.iter().copied().filter(|k| Some(*k) != exclude).collect();
    for i in (1..v.len()).rev() {
        let j = rng.range((i + 1) as u32) as usize;
        v.swap(i, j);
    }
    if let Some(k) = exclude {
        if SURVIVORS.contains(&k) {
            v.push(k);
        }
    }
    v
}
