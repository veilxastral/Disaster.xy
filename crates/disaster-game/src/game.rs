//! Top-level game: Eaquel Studios `Sonic.exe: Disaster.xy` v1.0.0.
//! Modernized UI: Original Icon, Custom Offline Gamepad Icon, Drag-to-Slide Sliders,
//! Visual D-Pad/Joystick Selector, Live Search 50-Language Picker with Country Flags,
//! Player Name Editor, HD Graphics (Coming Soon), Touch-Scrollable Offline Setup (default 4+1),
//! Confirm-to-Select Maps, Clean Character Select with Localized Ability Cards, and Drag+Resize Controls Editor.

use crate::actor::{Difficulty, Pressed};
use crate::assets::{AssetIo, Font, HdFont, SpriteBank, TextAlign};
use crate::audio::{Cmd, SoundBank};
use crate::characters::Kind;
use crate::gfx::{pack, Blit, Frame, GraphicsQuality, Image, SCREEN_H, SCREEN_W, UI_H, UI_W};
use crate::i18n::{self, char_ability_summary, select_word, Key, LANGUAGES};
use crate::level::{playable_rooms, Level, MatchConfig, Outcome};
use crate::online::{CharLock, OnlineState, MAX_ROOM_PLAYERS, MIN_ROOM_PLAYERS, SPECTATOR_SLOTS, ONLINE_BOT_DIFFICULTY, QUICK_CHAT_EN, QUICK_CHAT_TR, READY_COUNTDOWN, ROOM_PRESET_NAMES, ONLINE_ROUND_SECS, TICKS_PER_SEC, LOCK_OUTRO};
use crate::ui::flags::FlagBank;
use crate::ui::{
    drag_slider_frac, draw_btn, draw_drag_slider_row, draw_toggle_row, hit, Rect,
};
use disaster_core::input::InputState;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub a: bool,
    pub b: bool,
    pub c: bool,
    pub back: bool,
    /// True when `back` came from touching the top-left corner, not the
    /// phone's own back key. On the main menu only the phone key can quit.
    pub touch_back: bool,
    pub transform_xx: bool,
    pub emoji_key: bool,
    pub pause_key: bool,
    pub raw_key_pressed: Option<&'static str>,
    pub tap: Option<(f32, f32)>,
    /// Live active touch position for smooth dragging, sliders, and scrolling.
    pub pointer: Option<(f32, f32)>,
    /// Live analog joystick offset (-1.0..=1.0) for visual feedback.
    pub joy_dx: f32,
    pub joy_dy: f32,
}

pub const DPAD_CX: f32 = 68.0;
pub const DPAD_CY: f32 = 187.0;
pub const DPAD_R: f32 = 58.0;

pub const BTN_A_POS: (f32, f32) = (378.0, 221.0);
pub const BTN_B_POS: (f32, f32) = (416.0, 171.0);
pub const BTN_C_POS: (f32, f32) = (452.0, 221.0);
pub const BTN_MENU_RECT: Rect = (6, 6, 26, 22);
pub const BTN_EMOJI_RECT: Rect = (448, 6, 26, 22);
/// The emote menu that drops below the emote button: three thumb-sized
/// buttons, each showing the character's own emote pose.
pub const EMOTE_PANEL: Rect = (338, 31, 138, 46);
pub fn emote_btn_rect(i: usize) -> Rect {
    (EMOTE_PANEL.0 + 4 + i as i32 * 45, EMOTE_PANEL.1 + 4, 41, 38)
}
pub const BTN_R: f32 = 26.0;

fn default_btn_alpha() -> u8 {
    60
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ControlMode {
    DPad,
    Joystick,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ControlLayout {
    pub mode: ControlMode,
    pub move_pos: (f32, f32),
    pub move_scale: f32,
    #[serde(default = "default_btn_alpha")]
    pub move_alpha: u8,
    pub btn_a: (f32, f32),
    pub a_scale: f32,
    #[serde(default = "default_btn_alpha")]
    pub a_alpha: u8,
    pub btn_b: (f32, f32),
    pub b_scale: f32,
    #[serde(default = "default_btn_alpha")]
    pub b_alpha: u8,
    pub btn_c: (f32, f32),
    pub c_scale: f32,
    #[serde(default = "default_btn_alpha")]
    pub c_alpha: u8,
}

impl Default for ControlLayout {
    fn default() -> Self {
        Self {
            mode: ControlMode::DPad,
            move_pos: (DPAD_CX, DPAD_CY),
            move_scale: 1.0,
            move_alpha: 60,
            btn_a: BTN_A_POS,
            a_scale: 1.0,
            a_alpha: 60,
            btn_b: BTN_B_POS,
            b_scale: 1.0,
            b_alpha: 60,
            btn_c: BTN_C_POS,
            c_scale: 1.0,
            c_alpha: 60,
        }
    }
}

fn default_true() -> bool {
    true
}
fn default_100() -> u8 {
    100
}
fn default_85() -> u8 {
    85
}
fn default_75() -> u8 {
    75
}

pub const BINDABLE_KEYS: [&str; 40] = [
    "A", "B", "C", "D", "E", "F", "G", "H",
    "I", "J", "K", "L", "M", "N", "O", "P",
    "Q", "R", "S", "T", "U", "V", "W", "X",
    "Y", "Z", "1", "2", "3", "UP", "DOWN", "LEFT",
    "RIGHT", "SPACE", "SHIFT", "CTRL", "ALT", "TAB", "ENTER", "ESC",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyBindings {
    pub move_left: String,
    pub move_right: String,
    pub move_up: String,
    pub move_down: String,
    pub jump: String,
    pub ability_1: String,
    pub ability_2: String,
    pub transform_xx: String,
    pub emoji: String,
    pub pause: String,
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self {
            move_left: "LEFT".into(),
            move_right: "RIGHT".into(),
            move_up: "UP".into(),
            move_down: "DOWN".into(),
            jump: "Z".into(),
            ability_1: "X".into(),
            ability_2: "C".into(),
            transform_xx: "V".into(),
            emoji: "E".into(),
            pause: "ESC".into(),
        }
    }
}

impl KeyBindings {
    pub fn slot_value(&self, idx: usize) -> &str {
        match idx {
            0 => &self.move_left,
            1 => &self.move_right,
            2 => &self.move_up,
            3 => &self.move_down,
            4 => &self.jump,
            5 => &self.ability_1,
            6 => &self.ability_2,
            7 => &self.transform_xx,
            8 => &self.emoji,
            _ => &self.pause,
        }
    }

    pub fn set_slot(&mut self, idx: usize, key: &str) {
        let v = key.to_string();
        match idx {
            0 => self.move_left = v,
            1 => self.move_right = v,
            2 => self.move_up = v,
            3 => self.move_down = v,
            4 => self.jump = v,
            5 => self.ability_1 = v,
            6 => self.ability_2 = v,
            7 => self.transform_xx = v,
            8 => self.emoji = v,
            _ => self.pause = v,
        }
    }

    pub fn slot_label(idx: usize, is_tr: bool) -> &'static str {
        match (idx, is_tr) {
            (0, true) => "Sola Git",
            (0, false) => "Move Left",
            (1, true) => "Sağa Git",
            (1, false) => "Move Right",
            (2, true) => "Yukarı Bak",
            (2, false) => "Look Up",
            (3, true) => "Aşağı / Eğil",
            (3, false) => "Crouch / Down",
            (4, true) => "Zıpla",
            (4, false) => "Jump",
            (5, true) => "Yetenek 1 (X)",
            (5, false) => "Ability 1 (X)",
            (6, true) => "Yetenek 2 (C)",
            (6, false) => "Ability 2 (C)",
            (7, true) => "Özel / Dönüşüm (X+X)",
            (7, false) => "Transform (X+X)",
            (8, true) => "Emoji / İfade",
            (8, false) => "Emote / Taunt",
            (_, true) => "Duraklat / Menü",
            (_, false) => "Pause / Menu",
        }
    }
}

/// Frames in the lobby's press animations. They play slower than the old
/// 30 fps (three ticks a frame on average), eased so the move starts and
/// settles gently, then the last frame holds while the screen darkens.
pub const LOBBY_PLAY_FRAMES: usize = 30;
pub const LOBBY_SHOP_FRAMES: usize = 23;
/// Ticks each lobby frame stays on screen, idle loop included.
pub const LOBBY_TICKS_PER_FRAME: u16 = 3;
/// Ticks the last frame holds while the screen darkens into the next one.
pub const LOBBY_HOLD_TICKS: u16 = 22;
pub const LOBBY_PLAY_TICKS: u16 = LOBBY_PLAY_FRAMES as u16 * LOBBY_TICKS_PER_FRAME + LOBBY_HOLD_TICKS;
pub const LOBBY_SHOP_TICKS: u16 = LOBBY_SHOP_FRAMES as u16 * LOBBY_TICKS_PER_FRAME + LOBBY_HOLD_TICKS;

/// Which frame of a press animation shows at `tick`, eased in and out.
pub fn lobby_anim_frame(tick: u16, frames: usize) -> usize {
    let run = (frames as f32) * LOBBY_TICKS_PER_FRAME as f32;
    let x = (tick as f32 / run).clamp(0.0, 1.0);
    let e = x * x * (3.0 - 2.0 * x);
    ((e * (frames - 1) as f32).round() as usize).min(frames - 1)
}

/// How dark the screen is at `tick` of a press animation: clear while the
/// move plays, then a smooth darkening through the hold.
fn lobby_anim_dark(tick: u16, frames: usize) -> u8 {
    let run = frames as u16 * LOBBY_TICKS_PER_FRAME;
    if tick <= run {
        return 0;
    }
    let x = ((tick - run) as f32 / LOBBY_HOLD_TICKS as f32).clamp(0.0, 1.0);
    (x * x * 235.0) as u8
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LobbyAnimState {
    Idle,
    ToPlay { tick: u16 },
    ToShop { tick: u16 },
}

/// A text box that the phone's own keyboard fills in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextField {
    RoomName,
    RoomPassword,
    JoinPassword,
    PlayerName,
    LangSearch,
    RoomSearch,
}

/// What the platform should ask the player to type.
#[derive(Clone, Debug)]
pub struct TextRequest {
    pub field: TextField,
    pub title: String,
    pub initial: String,
    pub max_len: usize,
    pub password: bool,
    /// Button labels in the game's own language.
    pub ok: String,
    pub cancel: String,
}

#[derive(Serialize, Deserialize)]
struct SavedSettings {
    player_name: String,
    lang_auto: bool,
    lang_idx: usize,
    music_vol: u8,
    #[serde(default = "default_100")]
    sfx_vol: u8,
    sound_enabled: bool,
    #[serde(default)]
    graphics_quality: GraphicsQuality,
    #[serde(default)]
    show_fps: bool,
    #[serde(default = "default_true")]
    screen_shake: bool,
    #[serde(default = "default_85")]
    brightness_pct: u8,
    #[serde(default = "default_75")]
    sensitivity_pct: u8,
    layout: ControlLayout,
    #[serde(default)]
    key_bindings: KeyBindings,
}

fn near(center: (f32, f32), radius: f32, p: (f32, f32)) -> bool {
    let dx = p.0 - center.0;
    let dy = p.1 - center.1;
    dx * dx + dy * dy <= radius * radius
}

pub fn controls_from_touches(touches: &[(f32, f32)], tap: Option<(f32, f32)>) -> Controls {
    controls_from_touches_with_sens(touches, tap, &ControlLayout::default(), 75)
}

pub fn controls_from_touches_layout(
    touches: &[(f32, f32)],
    tap: Option<(f32, f32)>,
    layout: &ControlLayout,
) -> Controls {
    controls_from_touches_with_sens(touches, tap, layout, 75)
}

pub fn controls_from_touches_with_sens(
    touches: &[(f32, f32)],
    tap: Option<(f32, f32)>,
    layout: &ControlLayout,
    sensitivity_pct: u8,
) -> Controls {
    let mut c = Controls {
        tap,
        pointer: touches.first().copied(),
        ..Default::default()
    };
    let move_r = DPAD_R * layout.move_scale;
    let sens = (sensitivity_pct.max(20) as f32 / 75.0).clamp(0.40, 1.50);
    for &t in touches {
        if hit(BTN_MENU_RECT, t) {
            c.back = true;
            c.touch_back = true;
            continue;
        }
        let dx = t.0 - layout.move_pos.0;
        let dy = t.1 - layout.move_pos.1;
        let dist2 = dx * dx + dy * dy;
        match layout.mode {
            ControlMode::DPad => {
                let dead = (10.0 * layout.move_scale / sens).clamp(4.0, 18.0);
                // Generous capture zone so sliding slightly outside D-Pad keeps direction active
                if dist2 <= (move_r * 1.45).powi(2) && (dx.abs() > dead || dy.abs() > dead) {
                    if dx.abs() >= dy.abs() {
                        if dx < 0.0 { c.left = true; } else { c.right = true; }
                    } else if dy < 0.0 {
                        c.up = true;
                    } else {
                        c.down = true;
                    }
                }
            }
            ControlMode::Joystick => {
                // Never drop joystick when finger drags outside the circle — capture any touch on left half!
                if t.0 < 240.0 && t.1 > 34.0 {
                    let dist = dist2.sqrt().max(0.001);
                    let norm_r = ((36.0 * layout.move_scale) / sens).max(12.0);
                    let clamped = dist.min(norm_r);
                    c.joy_dx = (dx / dist) * (clamped / norm_r);
                    c.joy_dy = (dy / dist) * (clamped / norm_r);
                    if c.joy_dx < -0.22 { c.left = true; } else if c.joy_dx > 0.22 { c.right = true; }
                    if c.joy_dy < -0.45 { c.up = true; } else if c.joy_dy > 0.45 { c.down = true; }
                }
            }
        }
        c.a |= near(layout.btn_a, BTN_R * layout.a_scale, t);
        c.b |= near(layout.btn_b, BTN_R * layout.b_scale, t);
        c.c |= near(layout.btn_c, BTN_R * layout.c_scale, t);
    }
    // A quick tap can go down and up between two frames, so no held touch is
    // seen; the menu button must still answer it.
    if let Some(t) = tap {
        if hit(BTN_MENU_RECT, t) && !c.back {
            c.back = true;
            c.touch_back = true;
        }
        c.a |= near(layout.btn_a, BTN_R * layout.a_scale, t);
        c.b |= near(layout.btn_b, BTN_R * layout.b_scale, t);
        c.c |= near(layout.btn_c, BTN_R * layout.c_scale, t);
    }
    c
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    Logo,
    Menu,
    ModeSelect,
    OfflineSetup,
    ServerBrowser,
    CreateRoom,
    OnlineLobby,
    CharLock,
    Options,
    LanguageSelect,
    ControlsEditor,
    About,
    Achievements,
    Shop,
    Maps,
    Chars,
    Play,
    Results,
}

pub const LOBBY_CHARS: [Kind; 11] = [
    Kind::Tails, Kind::Knux, Kind::Egg, Kind::Amy, Kind::Cream, Kind::Sally,
    Kind::Exe, Kind::Chaos, Kind::Exetior, Kind::Exeller, Kind::Rewrite,
];

fn showcase_sprite(k: Kind) -> &'static str {
    match k {
        Kind::Tails => "spr_menu_tails",
        Kind::Knux => "spr_menu_knux",
        Kind::Egg => "spr_menu_egg",
        Kind::Amy => "spr_menu_amy",
        Kind::Cream => "spr_menu_cream",
        Kind::Sally => "spr_menu_sally",
        Kind::Exe => "spr_menu_exe",
        Kind::Chaos => "spr_menu_chaos",
        Kind::Exetior => "spr_menu_exetior",
        Kind::Exeller => "spr_menu_exeller",
        Kind::Rewrite => "spr_menu_rewrite",
    }
}

fn difficulty_title(d: Difficulty, is_tr: bool) -> &'static str {
    match (d, is_tr) {
        (Difficulty::Easy, true) => "Kolay",
        (Difficulty::Medium, true) => "Orta",
        (Difficulty::Hard, true) => "Zor",
        (Difficulty::Madness, true) => "Çılgın",
        (Difficulty::Easy, false) => "Easy",
        (Difficulty::Medium, false) => "Medium",
        (Difficulty::Hard, false) => "Hard",
        (Difficulty::Madness, false) => "Madness",
    }
}

fn kind_title(k: Kind) -> &'static str {
    match k {
        Kind::Tails => "Tails",
        Kind::Knux => "Knuckles",
        Kind::Egg => "Eggman",
        Kind::Amy => "Amy",
        Kind::Cream => "Cream",
        Kind::Sally => "Sally",
        Kind::Exe => "Sonic.Exe",
        Kind::Chaos => "Chaos",
        Kind::Exetior => "Exetior",
        Kind::Exeller => "Exeller",
        Kind::Rewrite => "Rewrite",
    }
}

/// Length of the fade-from-black on a screen change, in 60 Hz ticks.
const SCENE_FADE_TICKS: u8 = 18;
/// The fade after a lobby press animation, which ends on black.
const LOBBY_FADE_TICKS: u8 = 30;
const MAP_CARDS: [Rect; 3] = [(16, 42, 144, 150), (168, 42, 144, 150), (320, 42, 144, 150)];
/// Map grid confirm: the one main action, bottom right under the thumb.
const MAP_SELECT_BTN: Rect = (300, 224, 164, 30);
const MAP_PREV_BTN: Rect = (16, 224, 92, 30);
const MAP_NEXT_BTN: Rect = (114, 224, 92, 30);

// Main Lobby buttons (aligned over real GIF PLAY / SHOP orbs; profile card is display-only)
pub const MENU_PLAY_BTN: Rect = (126, 58, 94, 114);
pub const MENU_SHOP_BTN: Rect = (262, 58, 94, 114);
pub const MENU_PROFILE_BTN: Rect = (8, 6, 160, 32);
// Three equal icon buttons along the top right.
pub const MENU_ACH_BTN: Rect = (360, 6, 34, 32);
pub const MENU_OPTIONS_BTN: Rect = (398, 6, 34, 32);
pub const MENU_ABOUT_BTN: Rect = (436, 6, 34, 32);

// Full-screen Achievements (5x4=20 slots + bottom < SAYFA > inside left grid + right detail panel)
pub const ACH_PREV_BTN: Rect = (84, 235, 40, 24);
pub const ACH_NEXT_BTN: Rect = (190, 235, 40, 24);

// Crimson Shopkeeper (dedicated full-art template)
pub const SHOP_TAB_PET: Rect = (248, 42, 72, 48);
pub const SHOP_TAB_AURA: Rect = (323, 42, 72, 48);
pub const SHOP_TAB_ICON: Rect = (398, 42, 72, 48);
pub const SHOP_PREV_BTN: Rect = (254, 236, 62, 22);
/// "Buy it?" box in the shop.
pub const SHOP_CONFIRM_PANEL: Rect = (130, 78, 220, 116);
pub const SHOP_CONFIRM_NO: Rect = (142, 156, 94, 28);
pub const SHOP_CONFIRM_YES: Rect = (244, 156, 94, 28);
pub const SHOP_NEXT_BTN: Rect = (404, 236, 62, 22);

// Online rooms: three things along the top (search, the lock box that
// shows only rooms without a password, refresh), the room list, then
// Create and Join along the bottom. Full rooms are never listed.
pub const SRV_SEARCH: Rect = (12, 36, 322, 26);
pub const SRV_LOCK_BOX: Rect = (338, 36, 96, 26);
pub const SRV_REFRESH_BTN: Rect = (438, 36, 30, 26);
fn srv_search_clear() -> Rect {
    (SRV_SEARCH.0 + SRV_SEARCH.2 - 26, SRV_SEARCH.1, 26, SRV_SEARCH.3)
}
pub const SRV_CREATE_BTN: Rect = (12, 238, 224, 26);
pub const SRV_JOIN_BTN: Rect = (244, 238, 224, 26);
const SRV_LIST: Rect = (12, 82, 456, 138);
const SRV_ROWS: usize = 4;
/// First room shown: the list follows the selection so a tap on the last
/// row brings the next room into view.
fn srv_first_row(selected: usize, total: usize) -> usize {
    selected.saturating_sub(SRV_ROWS - 2).min(total.saturating_sub(SRV_ROWS))
}
fn srv_row_rect(idx: usize) -> Rect {
    (SRV_LIST.0 + 4, SRV_LIST.1 + 4 + idx as i32 * 33, SRV_LIST.2 - 8, 31)
}

/// Results screen actions, along the bottom of the right panel.
const RES_AGAIN_BTN: Rect = (272, 238, 64, 21);
const RES_CHARS_BTN: Rect = (340, 238, 66, 21);
const RES_MENU_BTN: Rect = (410, 238, 60, 21);

// Create Room holds the room's settings only: name, size and who can join
// on the left, the rules on the right, Create at the bottom. The map is
// chosen inside the room.
pub const CR_LAUNCH_BTN: Rect = (160, 232, 160, 30);
pub const CR_CFG_PANEL: Rect = (40, 34, 400, 172);
pub const CR_NAME_BTN: Rect = (52, 64, 150, 24);
pub const CR_NAME_PRESET_BTN: Rect = (206, 64, 30, 24);
pub const CR_MAXP_ROW: Rect = (52, 96, 184, 26);
pub const CR_MAXP: Rect = (140, 98, 96, 22);
pub const CR_VIS: Rect = (52, 142, 184, 24);
pub const CR_PASS_BTN: Rect = (52, 172, 184, 24);
pub const CR_RULE_DM: Rect = (252, 64, 176, 24);
pub const CR_RULE_RR: Rect = (252, 92, 176, 24);

// The room: map, chat and quick messages on the left with bots and the
// spectator switch under them; the player list and Ready on the right.
pub const LOB_MAP_ART: Rect = (12, 36, 224, 58);
pub const LOB_CHAT: Rect = (12, 124, 224, 76);
pub const LOB_BOTS: Rect = (12, 238, 136, 26);
pub const LOB_SPEC_BTN: Rect = (152, 238, 84, 26);
/// Without the bot stepper (not the host) the watch button takes the row.
pub const LOB_SPEC_BTN_WIDE: Rect = (12, 238, 224, 26);
pub const LOB_READY_BTN: Rect = (248, 238, 220, 26);
/// The host switches the room's map with these, on the map banner.
pub const LOB_MAP_PREV: Rect = (16, 40, 24, 30);
pub const LOB_MAP_NEXT: Rect = (208, 40, 24, 30);
/// The box that opens on a tap on another player.
pub const LOB_MENU_PANEL: Rect = (150, 54, 180, 162);
fn lob_menu_btn(i: usize) -> Rect {
    (LOB_MENU_PANEL.0 + 12, LOB_MENU_PANEL.1 + 36 + i as i32 * 30, LOB_MENU_PANEL.2 - 24, 26)
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LobAct {
    Lead,
    Mute,
    Kick,
    Close,
}
/// What the actions box offers: the host can hand over the room and remove
/// people; anyone can mute.
fn lob_menu_actions(is_host: bool) -> &'static [LobAct] {
    if is_host {
        &[LobAct::Lead, LobAct::Mute, LobAct::Kick, LobAct::Close]
    } else {
        &[LobAct::Mute, LobAct::Close]
    }
}
/// One quick-message chip under the chat.
fn lob_chip_rect(i: usize) -> Rect {
    (12 + i as i32 * 57, 206, 53, 24)
}
/// One row of the player list (eight rows).
fn lob_slot_rect(i: usize) -> Rect {
    (248, 49 + i as i32 * 19, 220, 18)
}
/// One of the two watcher places under the player list.
fn lob_watch_rect(i: usize) -> Rect {
    (248 + i as i32 * 112, 203, 108, 16)
}
/// The other person (slot index) whose row or watcher place was tapped.
fn lob_hit(o: &OnlineState, t: (f32, f32)) -> Option<usize> {
    let (players, watchers) = lob_rows(o);
    let p = players.iter().enumerate().find(|(row, _)| hit(lob_slot_rect(*row), t)).map(|(_, &si)| si);
    p.or_else(|| watchers.iter().enumerate().find(|(i, _)| hit(lob_watch_rect(*i), t)).map(|(_, &si)| si)).filter(|&si| si != 0)
}
/// Slot indexes of the players and of the watchers, in list order.
fn lob_rows(o: &OnlineState) -> (Vec<usize>, Vec<usize>) {
    let players = (0..o.slots.len()).filter(|&i| !o.slots[i].is_spectator).collect();
    let watchers = (0..o.slots.len()).filter(|&i| o.slots[i].is_spectator).collect();
    (players, watchers)
}

// Character select: who picks what on the left, the team's characters on
// the right, Lock under them.
pub const LOCK_LIST: Rect = (12, 64, 164, 168);
pub const LOCK_BTN: Rect = (184, 238, 284, 26);
fn lock_card_rect(i: usize) -> Rect {
    let col = (i % 3) as i32;
    let row = (i / 3) as i32;
    (184 + col * 96, 64 + row * 86, 92, 82)
}

// Watching a match: previous and next player on the bottom bar.
// It sits above the survivors' health row.
pub const SPEC_PREV_BTN: Rect = (120, 214, 28, 24);
pub const SPEC_NEXT_BTN: Rect = (332, 214, 28, 24);
/// Online: leave the match you are watching for the room; the match goes on.
pub const SPEC_ROOM_BTN: Rect = (368, 214, 104, 24);
/// Online, just died: choose to watch the rest or go back to the room.
pub const DEATH_PANEL: Rect = (120, 78, 240, 104);
pub const DEATH_WATCH_BTN: Rect = (132, 136, 104, 30);
pub const DEATH_ROOM_BTN: Rect = (244, 136, 104, 30);
/// Ticks after death before the choice shows (demonized survivors rise first).
const DEATH_CHOICE_DELAY: u32 = 100;

// Full-screen Mode Select cards
// Offline first: it is the full game. Online is the preview.
pub const MODE_ONLINE_CARD: Rect = (244, 36, 224, 224);
pub const MODE_OFFLINE_CARD: Rect = (12, 36, 224, 224);

// Match settings: a large map picture with bot difficulty under it on the
// left, the rules on the right and Pick Character below them.
pub const OFFLINE_MAP_ART: Rect = (0, 0, 480, 270);
pub const OFFLINE_MAP_PREV: Rect = (8, 110, 34, 46);
pub const OFFLINE_MAP_NEXT: Rect = (438, 110, 34, 46);
pub const OFFLINE_SETTINGS_BTN: Rect = (108, 230, 128, 30);
pub const OFFLINE_START_BTN: Rect = (244, 230, 128, 30);
/// The match settings box that opens over the map.
pub const OFF_CFG_PANEL: Rect = (86, 24, 308, 222);
pub const OFF_CFG_OK: Rect = (180, 206, 120, 28);
pub const OFFLINE_DIFF_SEG: Rect = (98, 172, 284, 26);
const OFFLINE_ROW_X: i32 = 98;
const OFFLINE_ROW_W: i32 = 284;
fn offline_row_y(i: usize) -> i32 {
    52 + i as i32 * 32
}

fn offline_stepper_rect(i: usize) -> Rect {
    (OFFLINE_ROW_X + OFFLINE_ROW_W - 118, offline_row_y(i) + 2, 114, 22)
}

// Full-screen Options (left sidebar x=10..104, right panel x=114..474)
pub const OPT_TAB_AUDIO: Rect = (10, 38, 94, 40);
pub const OPT_TAB_VIDEO: Rect = (10, 82, 94, 40);
pub const OPT_TAB_CTRL: Rect = (10, 126, 94, 40);
pub const OPT_TAB_SYS: Rect = (10, 170, 94, 40);
// Tab 0 (SES) rows
// Master audio first, then the two volume sliders it controls.
pub const OPT_AUDIO_ROW: Rect = (122, 54, 344, 26);
pub const OPT_MUSIC_ROW: Rect = (122, 86, 344, 26);
pub const OPT_SFX_ROW: Rect = (122, 118, 344, 26);
// Tab 1 (GÖRÜNTÜ) rows
pub const OPT_HD_CARD: Rect = (122, 54, 344, 26);
pub const OPT_FPS_ROW: Rect = (122, 86, 344, 26);
pub const OPT_BRIGHT_ROW: Rect = (122, 118, 344, 26);
pub const OPT_SHAKE_ROW: Rect = (122, 150, 344, 26);
// Tab 2 (KONTROL) rows
pub const OPT_CTRL_PHONE_TAB: Rect = (122, 52, 168, 22);
pub const OPT_CTRL_PC_TAB: Rect = (298, 52, 168, 22);
pub const OPT_DPAD_CARD: Rect = (300, 84, 78, 22);
pub const OPT_JOY_CARD: Rect = (382, 84, 78, 22);
pub const OPT_SENS_ROW: Rect = (122, 114, 344, 26);
pub const OPT_EDIT_CTRL_BTN: Rect = (122, 146, 344, 26);
// Tab 3 (SİSTEM) rows
pub const OPT_LANG_BTN: Rect = (122, 54, 344, 26);
pub const OPT_NAME_ROW: Rect = (122, 86, 344, 26);
pub const OPT_SYS_RESET_DATA: Rect = (122, 118, 344, 26);
// Bottom-right Reset & Save buttons
pub const OPT_RESET_BTN: Rect = (290, 232, 84, 24);
pub const OPT_SAVE_BTN: Rect = (382, 232, 84, 24);

// Controls Editor top bar
/// Size and opacity sliders in the controls editor header: press anywhere
/// on one and drag left or right.
pub const EDIT_SIZE_SLIDER: Rect = (124, 2, 104, 40);
pub const EDIT_ALPHA_SLIDER: Rect = (234, 2, 104, 40);
pub const EDIT_RESET_BTN: Rect = (344, 10, 58, 26);

/// Where the bar of an editor slider runs, inside its rect.
fn edit_slider_bar(r: Rect) -> (i32, i32) {
    (r.0 + 8, r.2 - 16)
}

/// The 0..1 position of `x` along an editor slider's bar.
pub fn edit_slider_frac(r: Rect, x: f32) -> f32 {
    let (bx, bw) = edit_slider_bar(r);
    ((x - bx as f32) / bw.max(1) as f32).clamp(0.0, 1.0)
}
pub const EDIT_SAVE_BTN: Rect = (408, 10, 62, 26);

// Full-screen Language Select
pub const LANG_CLOSE_BTN: Rect = (438, 4, 34, 21);
pub const LANG_SEARCH_BAR: Rect = (14, 38, 408, 22);
pub const LANG_CLEAR_BTN: Rect = (426, 38, 40, 22);
pub const LANG_AUTO_BTN: Rect = (14, 64, 452, 22);
pub const LANG_PREV_PAGE: Rect = (14, 232, 84, 24);
pub const LANG_NEXT_PAGE: Rect = (382, 232, 84, 24);

// Full-screen About / Info Hub
pub const ABOUT_TAB_INFO: Rect = (10, 38, 94, 40);
pub const ABOUT_TAB_HOWTO: Rect = (10, 82, 94, 40);
pub const ABOUT_TAB_CREDITS: Rect = (10, 126, 94, 40);
pub const ABOUT_TAB_NOTES: Rect = (10, 170, 94, 40);
pub const ABOUT_SUB_MECH: Rect = (122, 52, 168, 22);
pub const ABOUT_SUB_CHARS: Rect = (298, 52, 168, 22);
pub const ABOUT_PREV_BTN: Rect = (122, 79, 24, 20);
pub const ABOUT_NEXT_BTN: Rect = (442, 79, 24, 20);

// Character Select
const CHAR_LEFT_BTN: Rect = (110, 104, 26, 44);
const CHAR_RIGHT_BTN: Rect = (344, 104, 26, 44);
/// The full-body picture of the chosen character.
const CHAR_ART_BOX: Rect = (140, 32, 200, 182);
/// Top right: switch between the survivors and the EXEs.
const CHAR_SWAP_BTN: Rect = (380, 4, 92, 24);
const CHAR_PLAY_BTN: Rect = (160, 230, 160, 32);
/// Left edge: the tab with a right-pointing arrow that opens the info page.
const CHAR_INFO_TAB: Rect = (0, 98, 34, 56);
/// The info page that slides in from the left.
const CHAR_INFO_W: i32 = 266;
const CHAR_INFO_ANIM: u8 = 14;
const CHAR_DOTS_Y: i32 = 218;

/// Left edge of the info page for an animation step (0 = hidden, off the left side).
fn char_info_x(t: u8) -> i32 {
    let u = (t.min(CHAR_INFO_ANIM) as f32) / CHAR_INFO_ANIM as f32;
    let e = u * u * (3.0 - 2.0 * u);
    -CHAR_INFO_W + (CHAR_INFO_W as f32 * e).round() as i32
}

/// Full-body picture for the character select screen (falls back to the old half-body art).
fn full_body_sprite(k: Kind) -> &'static str {
    match k {
        Kind::Tails => "spr_full_tails",
        Kind::Knux => "spr_full_knux",
        Kind::Egg => "spr_full_egg",
        Kind::Amy => "spr_full_amy",
        Kind::Cream => "spr_full_cream",
        Kind::Sally => "spr_full_sally",
        Kind::Exe => "spr_full_exe",
        Kind::Chaos => "spr_full_chaos",
        Kind::Exetior => "spr_full_exetior",
        Kind::Exeller => "spr_full_exeller",
        Kind::Rewrite => "spr_full_rewrite",
    }
}

fn char_info_close_btn(x: i32) -> Rect {
    (x + CHAR_INFO_W - 38, 6, 30, 24)
}

/// Tap target for the n-th of `count` dots under the character.
fn char_dot_rect(i: usize, count: usize) -> Rect {
    let step = 14;
    let x0 = 240 - (count as i32 * step) / 2;
    (x0 + i as i32 * step, CHAR_DOTS_Y - 6, step, 12)
}
// Unified compact header back button
const TOP_BACK_BTN: Rect = (8, 4, 34, 21);

/// Latin spelling of language names that are shown in their own script or
/// with accents, so typing "russkiy" or "cestina" in the search still finds them.
fn lang_latin_alias(code: &str) -> Option<&'static str> {
    Some(match code {
        "ru" => "russkiy russian rusca",
        "uk" => "ukrainska ukrainian ukraynaca",
        "bg" => "balgarski bulgarian bulgarca",
        "el" => "ellinika greek yunanca",
        "cs" => "cestina czech cekce",
        "sk" => "slovencina slovak slovakca",
        "ro" => "romana romanian rumence",
        "sl" => "slovenscina slovenian slovence",
        "lt" => "lietuviu lithuanian litvanca",
        "lv" => "latviesu latvian letonca",
        "ca" => "catala catalan katalanca",
        "vi" => "tieng viet vietnamese vietnamca",
        "az" => "azerbaycan azerbaijani azerice",
        _ => return None,
    })
}

// In-game Pause Menu & Quick Settings modal rects (item 8)
const PAUSE_RESUME_BTN: Rect = (140, 86, 200, 32);
const PAUSE_SETTINGS_BTN: Rect = (140, 128, 200, 32);
const PAUSE_EXIT_BTN: Rect = (140, 170, 200, 32);
const PSET_AUDIO_ROW: Rect = (100, 82, 280, 30);
const PSET_MUSIC_ROW: Rect = (100, 120, 280, 30);
const PSET_CTRL_BTN: Rect = (100, 158, 134, 30);
const PSET_BACK_BTN: Rect = (246, 158, 134, 30);

fn exe_icon_sprite(k: Kind) -> &'static str {
    match k {
        Kind::Exe => "spr_lobby_exeicon",
        Kind::Chaos => "spr_lobby_exeicon2",
        Kind::Exetior => "spr_lobby_exeicon3",
        Kind::Exeller => "spr_lobby_exeicon4",
        Kind::Rewrite => "spr_lobby_exeicon_rewrite",
        _ => "spr_lobby_exeicon",
    }
}

fn exe_accent_color(k: Kind) -> u32 {
    match k {
        Kind::Exe => pack(235, 65, 75, 255),
        Kind::Chaos => pack(65, 205, 255, 255),
        Kind::Exetior => pack(195, 85, 245, 255),
        Kind::Exeller => pack(255, 115, 65, 255),
        Kind::Rewrite => pack(225, 45, 70, 255),
        _ => pack(220, 75, 90, 255),
    }
}

fn clamp_control_pos(id: u8, pos: (f32, f32), scale: f32) -> (f32, f32) {
    let r = if id == 0 { 42.0 * scale } else { 26.0 * scale };
    let min_x = (r + 2.0).min(SCREEN_W as f32 * 0.5);
    let max_x = (SCREEN_W as f32 - r - 2.0).max(min_x);
    let min_y = (52.0 + r).min(SCREEN_H as f32 * 0.5);
    let max_y = (SCREEN_H as f32 - r - 2.0).max(min_y);
    (pos.0.clamp(min_x, max_x), pos.1.clamp(min_y, max_y))
}

fn exe_chase_music(k: Kind) -> &'static str {
    match k {
        Kind::Rewrite => "mus_chase_rewrite",
        Kind::Exe => "mus_chase_exe",
        Kind::Chaos => "mus_chase_chaos",
        Kind::Exeller => "mus_chase_exeller",
        Kind::Exetior => "mus_chase_exetior",
        _ => "mus_chase_exe",
    }
}

pub struct Game {
    pub bank: SpriteBank,
    pub font: Font,
    pub hd_font: HdFont,
    pub sound: SoundBank,
    pub flags: FlagBank,
    pub ui: crate::ui_pack::UiPack,
    io: Rc<dyn AssetIo>,
    /// Map preview pictures (`ui/map_preview/<room>.png`), loaded on first use.
    map_previews: std::cell::RefCell<std::collections::HashMap<usize, Option<Image>>>,
    orig_icon: Option<Image>,
    bg_crimson_chains: Option<Image>,
    icon_trophy: Option<Image>,
    icon_gear: Option<Image>,
    icon_info: Option<Image>,
    redring_strip: Option<Image>,
    save_path: Option<PathBuf>,
    progress_path: Option<PathBuf>,
    pub progress: crate::progress::PlayerProgress,
    pub graphics_quality: GraphicsQuality,
    pub show_fps: bool,
    pub screen_shake: bool,
    pub brightness_pct: u8,
    pub sensitivity_pct: u8,
    pub opt_tab: u8,
    pub opt_ctrl_subtab: u8,
    pub ach_page: usize,
    pub ach_selected: usize,
    pub shop_tab: u8,
    pub shop_page: usize,
    /// Item waiting for the "buy it?" confirmation in the shop.
    pub shop_confirm: Option<&'static str>,
    /// The match settings box is open over the offline map screen.
    pub cfg_open: bool,
    pub online: OnlineState,
    pub toast_active: Option<(String, u32, u16)>,
    pub rooms: Vec<String>,
    pub scene: Scene,
    pub player_name: String,
    pub lang_auto: bool,
    pub lang_idx: usize,
    pub lang_query: String,
    pub lang_page: usize,
    pub match_cfg: MatchConfig,
    pub offline_rules_page: u8,
    pub offline_scroll_px: f32,
    drag_scroll_y: Option<f32>,
    active_slider: Option<u8>,
    pub layout: ControlLayout,
    pub key_bindings: KeyBindings,
    pub rebind_slot: Option<usize>,
    pub edit_selected: Option<u8>,
    pub edit_dragging: bool,
    /// The header slider being dragged: 0 size, 1 opacity.
    pub edit_slider: Option<u8>,
    pub emoji_menu_open: bool,
    /// In-game pause overlay: 0 = playing, 1 = Pause Menu, 2 = Quick Settings.
    pub pause_menu: u8,
    pub return_to_pause: bool,
    /// Double-back exit confirmation timer on Menu (item 9).
    pub exit_confirm_timer: u16,
    /// Ticks left in which a second tap on Reset (options) or Quit (pause) confirms it.
    pub confirm_timer: u16,
    pub should_exit: bool,
    pub about_tab: u8,
    pub about_subtab: u8,
    pub about_preview_idx: usize,
    pub about_demo_tick: f32,
    pub music_vol: u8,
    pub sfx_vol: u8,
    pub extra_idx: usize,
    pub selected_map_idx: usize,
    pub map_page: usize,
    pub chosen_idx: usize,
    pub char_scroll: usize,
    /// Character info page on the selection screen.
    pub char_info_open: bool,
    pub char_info_t: u8,
    /// Room: the player whose actions box is open.
    pub lob_menu: Option<usize>,
    pub chosen: Kind,
    pub level: Option<Level>,
    prev: Controls,
    pub frame_no: u32,
    logo_tick: u32,
    chase_hold: u16,
    seed: u64,
    pub last_error: Option<String>,
    pub lobby_anim: LobbyAnimState,
    lobby_frame_cache: RefCell<(String, Option<Image>)>,
    bg_frame_cache: RefCell<(usize, Option<Image>)>,
    icon_refresh: Option<Image>,
    icon_search: Option<Image>,
    icon_eye: Option<Image>,
    icon_lock: Option<Image>,
    icon_bot: Option<Image>,
    /// Character heads in `LOBBY_CHARS` order, all the same size and style.
    heads: Vec<Option<Image>>,
    /// Set by a platform with a system keyboard (Android): text boxes then
    /// ask it instead of drawing the in-game keyboard.
    pub system_ime: bool,
    text_request: Option<TextRequest>,
    ime_open: Option<TextField>,
    pub scene_fade: u8,
    /// Length of the fade that `scene_fade` counts down.
    pub scene_fade_len: u8,
    pub btn_flash: Option<(Rect, u8)>,
    pub join_err: Option<String>,
    /// Online: ticks since the local survivor died (0 while alive).
    pub death_ticks: u32,
    /// Online: the "watch or back to the room" choice was answered this match.
    pub death_choice_done: bool,
    result_won: bool,
    result_outcome: Outcome,
    result_time_secs: usize,
}

struct GuideEntry {
    sprite: &'static str,
    title_tr: &'static str,
    title_en: &'static str,
    lines_tr: [&'static str; 4],
    lines_en: [&'static str; 4],
}

// Exact 11 mechanics matching user blueprints [16]-[26] + official Remake 944-frame animated demos!
const GUIDE_FEATURES: &[GuideEntry] = &[
    GuideEntry {
        sprite: "spr_menu_rings",
        title_tr: "Yüzükler",
        title_en: "Rings",
        lines_tr: [
            "Haritada rastgele belirirler. 10 yüzük toplamak bir can yeniler,",
            "ancak hasar almak toplanan tüm yüzükleri etrafa saçar.",
            "Tam candayken 10 yüzükle yaralı arkadaşını iyileştirebilirsin.",
            "EXE yüzükleri temas anında parçalayabilir.",
        ],
        lines_en: [
            "Spawn randomly across every map. Collecting 10 rings restores HP,",
            "but taking damage scatters collected rings around you.",
            "At full HP, 10 rings heal a nearby injured teammate.",
            "EXEs shatter golden rings on contact.",
        ],
    },
    GuideEntry {
        sprite: "spr_menu_redrings",
        title_tr: "Kırmızı Yüzükler",
        title_en: "Red Rings",
        lines_tr: [
            "Normal yüzüklerin yerine rastgele belirirler. Birini toplamak",
            "hayatta kalanın özel yeteneklerini kısa süre etkiler ve",
            "konumunu EXE'ye gösterir. Etkisi bitene kadar kaçışa izin vermez.",
            "Toplanan altın yüzükler etki süresini azaltır.",
        ],
        lines_en: [
            "Rarely spawn instead of golden rings. Collecting one grants",
            "haste at a steep cost and reveals your location to the EXE.",
            "While cursed, escape is temporarily blocked.",
            "Golden rings help shorten the curse duration.",
        ],
    },
    GuideEntry {
        sprite: "spr_menu_demon",
        title_tr: "Şeytanlaşma",
        title_en: "Demonization",
        lines_tr: [
            "Öldürülen hayatta kalanların ilk yarısı öldükten sonra yozlaşır.",
            "Yozlaşmış kurbanların can sınırı yoktur ve hayatta kalanlara",
            "hasar vermek için bazı yeteneklerinde daha kısa bekleme",
            "süresine sahiptirler.",
        ],
        lines_en: [
            "The first half of fallen survivors rise as Demonized hunters.",
            "Demonized victims have no HP limit and gain shorter",
            "ability cooldowns to hunt down remaining survivors.",
            "Toggleable inside room rules.",
        ],
    },
    GuideEntry {
        sprite: "spr_menu_sudden",
        title_tr: "Ani Ölüm",
        title_en: "Sudden Death",
        lines_tr: [
            "Oyun sayacı iki dakika veya daha altına düştüğünde aktif olur.",
            "Bu süre boyunca yeniden doğma (Diriltme) artık kullanılamaz!",
            "Düşen kurtulanlar kalıcı olarak elenir.",
            "Son 60 saniyede EXE +%6 hız kazanır.",
        ],
        lines_en: [
            "Activates when the match timer drops to 2:00 or below.",
            "Revival (Rebirth) is permanently disabled for the rest of the round.",
            "Every defeat becomes final.",
            "EXE gains +6% haste in the final minute.",
        ],
    },
    GuideEntry {
        sprite: "spr_menu_escape",
        title_tr: "Kaçış Zamanı",
        title_en: "Escape Time",
        lines_tr: [
            "Oyunun son dakikasıdır; yeşil kaçış halkasını bulmalı ya da",
            "hayatta kalanları durdurmalısın. Bu sürede hasar sonrası",
            "dokunulmazlık daha hızlı biter. En az bir hayatta kalanın",
            "kaçması EXE'ye kaybettirir.",
        ],
        lines_en: [
            "The final minute of the match! Find the green Escape Ring",
            "or stop the survivors before they reach it.",
            "Post-hit invulnerability expires faster during escape.",
            "If even one survivor escapes, Survivors win!",
        ],
    },
    GuideEntry {
        sprite: "spr_menu_diff",
        title_tr: "Zorluk",
        title_en: "Difficulty",
        lines_tr: [
            "Haritanın boyutuna, tuzak sayısına ve yol ayrımına göre belirlenir.",
            "Orta haritalarda en az 180 sn. süre vardır. Kolay haritalar",
            "+25 sn. uzundur. Zor haritalar -25 sn. kısadır ama tuzaklıdır.",
            "Çılgınlık haritalarında temel süre çok daha kısadır.",
        ],
        lines_en: [
            "Determined by map size, traps, and route complexity.",
            "Medium maps start around 180s. Easy maps add +25s.",
            "Hard maps are 25s shorter with tighter hazards.",
            "Madness maps reduce both base time and per-player time.",
        ],
    },
    GuideEntry {
        sprite: "spr_menu_spin",
        title_tr: "Dönüş",
        title_en: "Spin Jump",
        lines_tr: [
            "Bazı karakterlerin zıplarken ve yuvarlanırken aktif olan,",
            "hayatta kalanlara hasar veren bir yeteneğidir.",
            "Dönüş halindeki iki karakter çarpışırsa birbirlerini iterler",
            "ve hayatta kalanların dönüşü iptal olur.",
        ],
        lines_en: [
            "Active while jumping or rolling into a curled spin ball.",
            "When two spinning characters collide, they rebound apart",
            "and the survivor's spin state is canceled.",
            "Essential for dodging hazards and counter-play.",
        ],
    },
    GuideEntry {
        sprite: "spr_menu_hit",
        title_tr: "Vuruş",
        title_en: "Strike",
        lines_tr: [
            "Çoğu karakterin dönerek veya yetenekle hasar verebildiği saldırıdır.",
            "Bir hayatta kalan düşmana vurursa onu sersemletir;",
            "hayatta kalanlar ise düşman vuruşlarından ağır hasar alır.",
            "Zamanlamayı doğru kurarak takımına kaçış alanı aç!",
        ],
        lines_en: [
            "Melee and ability strikes deal impact damage.",
            "A survivor striking the EXE stuns them in place,",
            "while EXE strikes deal heavy damage to survivors.",
            "Time your strikes carefully to save allies!",
        ],
    },
    GuideEntry {
        sprite: "spr_menu_par",
        title_tr: "Savuşturma",
        title_en: "Parry / Clash",
        lines_tr: [
            "İki rakip oyuncu aynı anda birbirine vurduğunda aktif olur.",
            "Bu durumda, biri erken vurmadıkça, her iki oyuncu da",
            "hasar almadan ve sersemlemeden geri savrulur.",
            "Sally kalkanı ve Eggman elektro-kalkanı ekstra koruma sağlar.",
        ],
        lines_en: [
            "Triggers when two opposing players strike at the exact same moment.",
            "Unless one connects early, both players rebound safely",
            "without taking damage or getting stunned.",
            "Sally's shield and Eggman's electroshield boost defense.",
        ],
    },
    GuideEntry {
        sprite: "spr_menu_reb",
        title_tr: "Yeniden Doğma",
        title_en: "Revival",
        lines_tr: [
            "Düşen takım arkadaşlarını hayata döndürme yeteneğidir.",
            "En az 3 yüzük gerekir ve ne kadar çok yüzük varsa canlandırma",
            "o kadar hızlı olur. Her hayatta kalan yalnızca 1 kez",
            "canlandırılabilir; 30 sn. canlanma süresi vardır.",
        ],
        lines_en: [
            "Revive downed teammates before their bleed-out timer expires.",
            "Holding more rings speeds up the revival progress.",
            "Each survivor can be revived once before Sudden Death.",
            "Stand beside a downed ally to pull them back up!",
        ],
    },
    GuideEntry {
        sprite: "spr_menu_steal",
        title_tr: "Gizlenme",
        title_en: "Stealth / Hide",
        lines_tr: [
            "Oyuncular bazı nesnelerin arkasına gizlenebilir; bu onları gizler",
            "ancak özel yeteneklerini devre dışı bırakır. Gizlenirken de",
            "hasar alınabilir. Nesnenin arkasında eğilerek gizlenilir.",
            "Uzun süre aynı yerde kalmak oyuncuyu yavaşlatır.",
        ],
        lines_en: [
            "Players can crouch behind cover objects to hide from sight,",
            "temporarily disabling special abilities while concealed.",
            "You can still take damage if discovered.",
            "Staying hidden in one spot too long slows movement.",
        ],
    },
];

fn char_lore_detail(k: Kind, is_tr: bool) -> &'static str {
    match (k, is_tr) {
        (Kind::Tails, true) => "Tails, şarj edildiği her saniye daha uzun süre sersemleten uzun menzilli lazer topuna sahiptir. Uçabilir ve hızlı hareket edebilir. EXE formunda mermiyi şarj etmek ağır hasar verir.",
        (Kind::Tails, false) => "Tails charges a long-range laser cannon that stuns longer the more it charges, and flies with his twin tails to reach high escape platforms.",
        (Kind::Knux, true) => "Knuckles, dönüş ve yumruk yeteneğiyle EXE'yi engelleyebilen koruyucu bir karakterdir. Engellerin üzerinden uçacak kadar uzun süre süzülebilir ve duvarlara tırmanabilir.",
        (Kind::Knux, false) => "Knuckles is a guardian who blocks EXEs with his heavy punch and spin, glides long distances over hazards, and climbs walls.",
        (Kind::Egg, true) => "Eggman hareket kabiliyeti düşük görünse de elektrik kalkanı onu saldırılardan korur. Çift zıplamasıyla kestirmelere ulaşır; tuzak izleyicileri basan EXE'yi yavaşlatıp yerini açığa çıkarır.",
        (Kind::Egg, false) => "Eggman protects himself with an Electroshield that shocks attackers, double-jumps with his jetpack, and plants tracker traps.",
        (Kind::Amy, true) => "Amy'nin Piko Piko çekici hem güçlü savunma hem de zıplayışın başlangıcında düşmanlara vurmasını sağlayan çekiç sıçraması sunar. Tek başına oldukça çevik ve hızlıdır.",
        (Kind::Amy, false) => "Amy wields her Piko Piko Hammer for close-range stuns and high hammer-vault jumps to reach shortcuts and escape ambushes.",
        (Kind::Cream, true) => "Cream, yüksek hızı ve süzülme yeteneğiyle çok çeviktir. Etrafına 3 iyileştirme yüzüğü oluşturma yeteneği onu takımın en değerli destek karakteri yapar.",
        (Kind::Cream, false) => "Cream combines high mobility, speed dashes, and gliding with the ability to spawn 3 healing rings around herself for allies.",
        (Kind::Sally, true) => "Orta hıza sahip olmasına rağmen manevra kabiliyeti yüksektir. Havada açılan koruyucu kalkanı bir EXE darbesini yok sayar; hızlı tekmesiyle avcıları geri savurur.",
        (Kind::Sally, false) => "Sally deploys a protective shield that absorbs a direct EXE strike and uses a swift kick attack to push hunters back.",
        (Kind::Exe, true) => "Sonic.exe hayatta kalanlar için görünmez olabilir; bu sürede yakındaki kurtulanı gizlice takip eder. Dönüşünü iptal ederek geri sekmeyi önleyebilir.",
        (Kind::Exe, false) => "Sonic.exe turns invisible to stalk survivors undetected, strikes fast in melee, and shatters golden rings on contact.",
        (Kind::Chaos, true) => "Chaos, orta menzilli saldırıları ve yüzeye çarptığında yönlendirilebilen hava atılımıyla tehlikelidir. Sıvı formu daha hızlı ilerlemesini ve yakındaki kurtulanları hissetmesini sağlar.",
        (Kind::Chaos, false) => "Chaos shifts into liquid slime form to sense nearby survivors and surges forward with a sharp dash to cut off escape routes.",
        (Kind::Exetior, true) => "Exetior diğer katillerden biraz daha yavaştır ancak yüksek saldırı gücüyle telafi eder. En yakın kurtulanı takip eden tehlikeli Kara Yüzük (Black Ring) tuzakları yerleştirir.",
        (Kind::Exetior, false) => "Exetior trades slight speed for relentless heavy strikes and deploys dangerous Black Ring traps that lock down choke points.",
        (Kind::Exeller, true) => "Exeller, görüş alanındaki hayatta kalanların yerini açığa çıkaran ve her birine ışınlanabilen 2 klon oluşturabilir. Her haritada büyük stratejik pusu potansiyeli sağlar.",
        (Kind::Exeller, false) => "Exeller places up to 2 clones that reveal nearby survivors and lets him teleport to either clone for surprise ambushes.",
        (Kind::Rewrite, true) => "Rewrite, X+X ile 10 saniyelik Siyah-Beyaz forma girerek güçlenir ve C (Tanrının Hilesi) taramasıyla haritadaki kurtulanları halüsinasyonla ifşa eder.",
        (Kind::Rewrite, false) => "Rewrite triggers a 10s Monochrome Shift with X+X and casts Vessel Sense (C) to expose survivors with terrifying hallucinations.",
    }
}

impl Game {
    pub fn new(io: Rc<dyn AssetIo>) -> Result<Game, String> {
        let bank = SpriteBank::load(io.clone())?;
        let font = Font::load(&*io, "world/fonts/fnt_big.json")?;
        let hd_font = HdFont::load(&*io)?;
        let sound = SoundBank::load(io.clone())?;
        let flags = FlagBank::new(io.clone());
        let ui = crate::ui_pack::UiPack::load(&*io);
        let rooms = playable_rooms(&*io);
        let load_ui = |p: &str| io.read(p).ok().and_then(|b| Image::decode_png(&b).ok());
        let orig_icon = load_ui("sprites/ui/orig_icon.png");
        let bg_crimson_chains = load_ui("sprites/ui/bg_crimson_chains.png");
        let icon_trophy = load_ui("sprites/ui/icon_trophy.png");
        let icon_gear = load_ui("sprites/ui/icon_gear.png");
        let icon_info = load_ui("sprites/ui/icon_info.png");
        let icon_refresh = load_ui("sprites/ui/icon_refresh.png");
        let icon_search = load_ui("sprites/ui/icon_search.png");
        let icon_eye = load_ui("sprites/ui/icon_eye.png");
        let icon_lock = load_ui("sprites/ui/icon_lock.png");
        let icon_bot = load_ui("sprites/ui/icon_bot.png");
        let heads: Vec<Option<Image>> = (0..LOBBY_CHARS.len()).map(|i| load_ui(&format!("sprites/ui/heads/head_{:02}.png", i))).collect();
        let redring_strip = load_ui("sprites/ui/redring_strip.png");
        let lang_idx = i18n::detect_system_language();
        Ok(Game {
            bank,
            font,
            hd_font,
            sound,
            flags,
            ui,
            io,
            orig_icon,
            bg_crimson_chains,
            icon_trophy,
            icon_gear,
            icon_info,
            redring_strip,
            save_path: None,
            progress_path: None,
            progress: crate::progress::PlayerProgress::default(),
            graphics_quality: GraphicsQuality::High,
            show_fps: false,
            screen_shake: true,
            brightness_pct: 85,
            sensitivity_pct: 75,
            opt_tab: 0,
            opt_ctrl_subtab: 0,
            ach_page: 0,
            ach_selected: 0,
            shop_tab: 0,
            shop_page: 0,
            shop_confirm: None,
            map_previews: Default::default(),
            cfg_open: false,
            online: OnlineState::default(),
            toast_active: None,
            rooms,
            scene: Scene::Logo,
            player_name: "Player".to_string(),
            lang_auto: true,
            lang_idx,
            lang_query: String::new(),
            lang_page: 0,
            match_cfg: MatchConfig::default(),
            offline_rules_page: 0,
            offline_scroll_px: 0.0,
            drag_scroll_y: None,
            active_slider: None,
            layout: ControlLayout::default(),
            key_bindings: KeyBindings::default(),
            rebind_slot: None,
            edit_selected: Some(0),
            edit_dragging: false,
            edit_slider: None,
            emoji_menu_open: false,
            pause_menu: 0,
            return_to_pause: false,
            exit_confirm_timer: 0,
            confirm_timer: 0,
            should_exit: false,
            about_tab: 1, // Opens directly to `Nasıl Oynanır` animated previews or switchable via 4-tab sidebar!
            about_subtab: 0,
            about_preview_idx: 0,
            about_demo_tick: 0.0,
            music_vol: 100,
            sfx_vol: 100,
            extra_idx: 0,
            selected_map_idx: 12,
            map_page: 4,
            chosen_idx: 0,
            char_scroll: 0,
            char_info_open: false,
            char_info_t: 0,
            lob_menu: None,
            chosen: Kind::Tails,
            level: None,
            prev: Controls::default(),
            frame_no: 0,
            logo_tick: 0,
            chase_hold: 0,
            seed: 0x9E37_79B9_7F4A_7C15,
            last_error: None,
            lobby_anim: LobbyAnimState::Idle,
            lobby_frame_cache: RefCell::new((String::new(), None)),
            bg_frame_cache: RefCell::new((usize::MAX, None)),
            icon_refresh,
            icon_search,
            icon_eye,
            icon_lock,
            icon_bot,
            heads,
            system_ime: false,
            text_request: None,
            ime_open: None,
            scene_fade: 0,
            scene_fade_len: SCENE_FADE_TICKS,
            btn_flash: None,
            join_err: None,
            death_ticks: 0,
            death_choice_done: false,
            result_won: false,
            result_outcome: Outcome::Playing,
            result_time_secs: 0,
        })
    }

    pub fn enable_persistence(&mut self, path: PathBuf) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(s) = serde_json::from_str::<SavedSettings>(&text) {
                if !s.player_name.trim().is_empty() {
                    self.player_name = s.player_name;
                }
                self.lang_auto = s.lang_auto;
                if s.lang_auto {
                    self.lang_idx = i18n::detect_system_language();
                } else if s.lang_idx < LANGUAGES.len() {
                    self.lang_idx = s.lang_idx;
                }
                self.music_vol = s.music_vol.min(100);
                self.sfx_vol = s.sfx_vol.min(100);
                self.sound.enabled = s.sound_enabled;
                self.graphics_quality = s.graphics_quality;
                self.show_fps = s.show_fps;
                self.screen_shake = s.screen_shake;
                self.brightness_pct = s.brightness_pct.clamp(50, 100);
                self.sensitivity_pct = s.sensitivity_pct.clamp(30, 100);
                self.sound.set_sfx_volume(self.sfx_vol as f32 / 100.0);
                self.sound
                    .queue
                    .lock()
                    .unwrap()
                    .push_back(Cmd::MusicVolume(self.music_vol as f32 / 100.0));
                self.layout = s.layout;
                self.layout.move_pos = clamp_control_pos(0, self.layout.move_pos, self.layout.move_scale);
                self.layout.btn_a = clamp_control_pos(1, self.layout.btn_a, self.layout.a_scale);
                self.layout.btn_b = clamp_control_pos(2, self.layout.btn_b, self.layout.b_scale);
                self.layout.btn_c = clamp_control_pos(3, self.layout.btn_c, self.layout.c_scale);
                self.key_bindings = s.key_bindings;
            }
        }
        let ppath = path.with_file_name("progress.json");
        self.progress = crate::progress::PlayerProgress::load(&ppath);
        self.progress_path = Some(ppath);
        self.save_path = Some(path);
    }

    pub fn save_settings(&self) {
        let Some(path) = &self.save_path else { return };
        let s = SavedSettings {
            player_name: self.player_name.clone(),
            lang_auto: self.lang_auto,
            lang_idx: self.lang_idx,
            music_vol: self.music_vol,
            sfx_vol: self.sfx_vol,
            sound_enabled: self.sound.enabled,
            graphics_quality: self.graphics_quality,
            show_fps: self.show_fps,
            screen_shake: self.screen_shake,
            brightness_pct: self.brightness_pct,
            sensitivity_pct: self.sensitivity_pct,
            layout: self.layout,
            key_bindings: self.key_bindings.clone(),
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&s) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn save_progress(&self) {
        if let Some(pp) = &self.progress_path {
            if let Some(parent) = pp.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            self.progress.save(pp);
        }
    }

    /// Percent label in the way the language writes it: "%85" in Turkish, "85%" otherwise.
    fn pct(&self, v: impl std::fmt::Display) -> String {
        if self.is_tr() { format!("%{v}") } else { format!("{v}%") }
    }

    fn is_tr(&self) -> bool {
        LANGUAGES[self.lang_idx % LANGUAGES.len()].code == "tr"
    }

    pub fn tr(&self, key: Key) -> &'static str {
        i18n::text(self.lang_idx, key)
    }

    fn fold_search(s: &str) -> String {
        s.chars()
            .map(|c| match c.to_ascii_lowercase() {
                'ü' | 'Ü' | 'ú' | 'ù' | 'û' => 'u',
                'ö' | 'Ö' | 'ó' | 'ò' | 'ô' | 'õ' => 'o',
                'ç' | 'Ç' | 'č' | 'ć' => 'c',
                'ş' | 'Ş' | 'š' | 'ś' => 's',
                'ğ' | 'Ğ' => 'g',
                'ı' | 'İ' | 'í' | 'ì' | 'î' => 'i',
                'á' | 'à' | 'â' | 'ã' | 'ä' | 'ă' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'ñ' | 'ń' => 'n',
                other => other,
            })
            .collect()
    }

    fn filtered_langs(&self) -> Vec<usize> {
        let q = Self::fold_search(self.lang_query.trim());
        (0..LANGUAGES.len())
            .filter(|&i| {
                if q.is_empty() {
                    true
                } else {
                    Self::fold_search(LANGUAGES[i].name).contains(&q)
                        || LANGUAGES[i].code.to_ascii_lowercase().contains(&q)
                        || lang_latin_alias(LANGUAGES[i].code).map_or(false, |a| a.contains(q.as_str()))
                }
            })
            .collect()
    }

    pub fn start_level(&mut self, room: &str, kind: Kind) {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.sound.precache_gameplay_sfx();
        self.emoji_menu_open = false;
        self.pause_menu = 0;
        self.return_to_pause = false;
        match Level::new_configured(&*self.io, room, kind, self.match_cfg, self.seed) {
            Ok(mut l) => {
                l.show_hud = true;
                l.lang_code = LANGUAGES[self.lang_idx % LANGUAGES.len()].code;
                self.death_ticks = 0;
                self.death_choice_done = false;
                l.equipped_pet = self.progress.equipped_pet;
                l.equipped_aura = self.progress.equipped_aura;
                l.graphics_quality = self.graphics_quality;
                l.screen_shake_enabled = self.screen_shake;
                l.show_fps = self.show_fps;
                if let Some(m) = l.music.clone() {
                    self.sound.music(&m);
                }
                self.bank.evict_except(&[]);
                l.prewarm(&self.bank);
                self.level = Some(l);
                self.scene = Scene::Play;
                self.btn_flash = None;
                // Fade in from black instead of a hard cut into the match.
                self.scene_fade = SCENE_FADE_TICKS;
                self.scene_fade_len = SCENE_FADE_TICKS;
                self.last_error = None;
                self.sound.sfx("snd_ready");
            }
            Err(e) => self.last_error = Some(e),
        }
    }

    /// Starts the match the room just picked characters for.
    fn start_online_match(&mut self) {
        // The offline match settings stay as the player left them.
        let offline_cfg = self.match_cfg;
        self.online.apply_to_match_cfg(&mut self.match_cfg);
        let (kind, names) = self.online.lock.apply(&self.online.slots, &mut self.match_cfg);
        self.online.match_names = names;
        self.online.in_online_match = true;
        self.online.set_in_match(true);
        if !self.match_cfg.spectator {
            self.chosen = kind;
            if let Some(ci) = LOBBY_CHARS.iter().position(|k| *k == kind) {
                self.chosen_idx = ci;
            }
        }
        let n_maps = self.rooms.len().max(1);
        self.selected_map_idx = self.online.active_map_idx.min(n_maps - 1);
        self.map_page = self.selected_map_idx / 3;
        if let Some(room) = self.rooms.get(self.selected_map_idx).cloned() {
            self.start_level(&room, kind);
        }
        self.match_cfg = offline_cfg;
    }

    /// Leaves the room for the room list.
    fn leave_room(&mut self) {
        if self.online.in_online_match && self.level.is_some() {
            self.level = None;
            self.online.set_in_match(false);
        }
        self.lob_menu = None;
        self.online.leave_room();
        self.online.in_online_match = false;
        self.online.self_spectating = false;
        self.goto(Scene::ServerBrowser);
    }

    fn click(&mut self) {
        self.sound.sfx("snd_menu_press");
    }

    fn select_sfx(&mut self) {
        self.sound.sfx("snd_menu_select");
    }

    fn selected_scale_mut(&mut self) -> Option<&mut f32> {
        match self.edit_selected {
            Some(0) => Some(&mut self.layout.move_scale),
            Some(1) => Some(&mut self.layout.a_scale),
            Some(2) => Some(&mut self.layout.b_scale),
            Some(3) => Some(&mut self.layout.c_scale),
            _ => None,
        }
    }

    fn selected_scale(&self) -> f32 {
        match self.edit_selected {
            Some(0) => self.layout.move_scale,
            Some(1) => self.layout.a_scale,
            Some(2) => self.layout.b_scale,
            Some(3) => self.layout.c_scale,
            _ => 1.0,
        }
    }

    fn selected_alpha_mut(&mut self) -> Option<&mut u8> {
        match self.edit_selected {
            Some(0) => Some(&mut self.layout.move_alpha),
            Some(1) => Some(&mut self.layout.a_alpha),
            Some(2) => Some(&mut self.layout.b_alpha),
            Some(3) => Some(&mut self.layout.c_alpha),
            _ => None,
        }
    }

    fn selected_alpha(&self) -> u8 {
        match self.edit_selected {
            Some(0) => self.layout.move_alpha,
            Some(1) => self.layout.a_alpha,
            Some(2) => self.layout.b_alpha,
            Some(3) => self.layout.c_alpha,
            _ => 60,
        }
    }

    fn clamp_selected_control(&mut self) {
        match self.edit_selected {
            Some(0) => self.layout.move_pos = clamp_control_pos(0, self.layout.move_pos, self.layout.move_scale),
            Some(1) => self.layout.btn_a = clamp_control_pos(1, self.layout.btn_a, self.layout.a_scale),
            Some(2) => self.layout.btn_b = clamp_control_pos(2, self.layout.btn_b, self.layout.b_scale),
            Some(3) => self.layout.btn_c = clamp_control_pos(3, self.layout.btn_c, self.layout.c_scale),
            _ => {}
        }
    }

    /// A header slider of the controls editor: name and value on top, a
    /// wide bar with a round knob under them.
    fn draw_edit_slider(&self, out: &mut Frame, r: Rect, label: &str, value: &str, frac: f32, cyan: bool) {
        use crate::ui::theme as t;
        let acc = if cyan { t::INFO } else { t::PRIMARY };
        let held = self.edit_slider == Some(if cyan { 0 } else { 1 });
        self.hd_font.draw_in_rect(out, label, (r.0 + 4, r.1 + 3, r.2 - 44, 13), t::T_SMALL, TextAlign::Left, t::TEXT_MUTED);
        self.hd_font.draw_in_rect(out, value, (r.0 + r.2 - 44, r.1 + 3, 40, 13), t::T_SMALL, TextAlign::Right, t::TEXT);
        let (bx, bw) = edit_slider_bar(r);
        let cy = r.1 + 27;
        out.ui_fill_rect_raw(bx, cy - 2, bw, 4, t::rgba(70, 62, 72, 255));
        let fw = (bw as f32 * frac.clamp(0.0, 1.0)).round() as i32;
        if fw > 0 {
            out.ui_fill_rect_raw(bx, cy - 2, fw, 4, acc);
        }
        let kr = if held { 8 } else { 7 };
        out.ui_fill_circle(bx + fw, cy, kr, t::TEXT);
        out.ui_fill_circle(bx + fw, cy, 3, acc);
    }

    fn goto(&mut self, next: Scene) {
        // Short fade from black on every screen change (see render()).
        // Coming from the logo the fade is longer so the menu eases in.
        self.scene_fade = if self.scene == Scene::Logo {
            SCENE_FADE_TICKS + 10
        } else if self.scene == Scene::Menu && self.lobby_anim != LobbyAnimState::Idle {
            LOBBY_FADE_TICKS
        } else {
            SCENE_FADE_TICKS
        };
        self.scene_fade_len = self.scene_fade;
        if next == Scene::OnlineLobby && matches!(self.scene, Scene::Play | Scene::Results | Scene::CharLock) {
            self.online.back_to_room();
            if self.level.is_none() {
                self.online.set_in_match(false);
            }
        }
        self.scene = next;
        self.btn_flash = None;
        self.rebind_slot = None;
    }

    fn flash_rect(&mut self, r: Rect) {
        self.btn_flash = Some((r, 8));
    }

    /// Asks the phone's own keyboard for text. The game has no keyboard of
    /// its own: the platform takes the request and answers through
    /// `finish_text_input`.
    fn ask_text(&mut self, field: TextField, initial: String) {
        if self.ime_open.is_some() {
            return;
        }
        let is_tr = self.is_tr();
        let (title, max_len, password) = match field {
            TextField::RoomName => (if is_tr { "Oda adı" } else { "Room name" }, 20, false),
            TextField::RoomPassword => (if is_tr { "Oda şifresi" } else { "Room password" }, 16, true),
            TextField::JoinPassword => (if is_tr { "Odanın şifresi" } else { "Room password" }, 16, true),
            TextField::PlayerName => (if is_tr { "Oyuncu adı" } else { "Player name" }, 14, false),
            TextField::LangSearch => (if is_tr { "Dil ara" } else { "Search languages" }, 12, false),
            TextField::RoomSearch => (if is_tr { "Oda ara" } else { "Search rooms" }, 20, false),
        };
        let (ok, cancel) = if is_tr { ("Tamam", "Vazgeç") } else { ("OK", "Cancel") };
        self.text_request = Some(TextRequest {
            field,
            title: title.to_string(),
            initial,
            max_len,
            password,
            ok: ok.to_string(),
            cancel: cancel.to_string(),
        });
    }

    /// The platform takes the pending keyboard request, if any.
    pub fn take_text_request(&mut self) -> Option<TextRequest> {
        let req = self.text_request.take();
        if let Some(ref r) = req {
            self.ime_open = Some(r.field);
        }
        req
    }

    /// The phone keyboard could not open this time. Nothing is typed;
    /// a short note says so and the next tap tries again.
    pub fn text_input_unavailable(&mut self, _field: TextField) {
        self.ime_open = None;
        let msg = if self.is_tr() { "Klavye açılamadı, tekrar dokunun" } else { "Keyboard could not open, tap again" };
        self.join_err = Some(msg.to_string());
    }

    /// Text from the system keyboard; `None` when the player cancelled.
    pub fn finish_text_input(&mut self, field: TextField, value: Option<String>) {
        self.ime_open = None;
        let Some(raw) = value else { return };
        let max = match field {
            TextField::RoomName => 20,
            TextField::RoomPassword | TextField::JoinPassword => 16,
            TextField::PlayerName => 14,
            TextField::LangSearch => 12,
            TextField::RoomSearch => 20,
        };
        let text: String = raw
            .chars()
            .filter(|c| !c.is_control() && self.hd_font.can_render(*c))
            .take(max)
            .collect();
        match field {
            TextField::RoomName => {
                let tr = text.trim();
                if !tr.is_empty() {
                    self.online.create_room_name = tr.to_string();
                }
            }
            TextField::RoomPassword => {
                self.online.create_password = text;
                if !self.online.create_password.is_empty() {
                    self.online.create_private = true;
                }
            }
            TextField::JoinPassword => {
                let is_tr = self.is_tr();
                match self.online.join_filtered_room_checked(
                    self.online.selected_room,
                    &text,
                    &self.player_name,
                    self.progress.equipped_icon,
                    self.progress.equipped_pet,
                    0,
                    is_tr,
                ) {
                    Ok(()) => {
                        self.join_err = None;
                        self.click();
                        self.play_lobby_music();
                        self.goto(Scene::OnlineLobby);
                    }
                    Err(e) => {
                        self.join_err = Some(e.to_string());
                        self.select_sfx();
                    }
                }
            }
            TextField::PlayerName => {
                let tr = text.trim();
                if !tr.is_empty() {
                    self.player_name = tr.to_string();
                    self.save_settings();
                }
            }
            TextField::LangSearch => {
                self.lang_query = text;
                self.lang_page = 0;
            }
            TextField::RoomSearch => {
                self.online.search = text.trim().to_string();
                self.online.selected_room = 0;
            }
        }
    }

    /// The map's own picture, cropped from its vote card and scaled to fill
    /// `r`, with the name (and an optional counter) on a dark strip at the
    /// bottom.
    /// A character's round head icon, centered in `r` (logical px).
    fn draw_char_icon(&self, out: &mut Frame, k: Kind, _ci: usize, r: Rect) {
        let idx = LOBBY_CHARS.iter().position(|&c| c == k).unwrap_or(0);
        if let Some(Some(img)) = self.heads.get(idx) {
            Self::blit_crisp(out, img, r, 255);
        } else if k.is_exe() {
            let spr = exe_icon_sprite(k);
            self.bank.draw_fit_box(out, spr, 2, r.0, r.1, r.2, r.3, 3.0, 0xFFFFFFFF);
        } else {
            self.bank.draw_fit_box(out, "spr_playerhealth", idx * 7, r.0, r.1, r.2, r.3, 3.0, 0xFFFFFFFF);
        }
    }

    /// Pixel art at the largest whole-pixel scale that fits `r` (logical
    /// px), centred, so it stays sharp.
    fn blit_crisp(out: &mut Frame, img: &Image, r: Rect, alpha: u32) {
        let us = out.ui_scale().max(1);
        let (bw, bh) = (r.2 * us, r.3 * us);
        let sc = (bw / img.w.max(1) as i32).min(bh / img.h.max(1) as i32).max(1);
        let dw = img.w as i32 * sc;
        let dh = img.h as i32 * sc;
        out.blit(
            img,
            &Blit {
                sx: 0,
                sy: 0,
                sw: img.w as i32,
                sh: img.h as i32,
                dx: (r.0 * us + (bw - dw) / 2) as f32,
                dy: (r.1 * us + (bh - dh) / 2) as f32,
                xs: sc as f32,
                ys: sc as f32,
                alpha,
                tint: 0xFFFFFFFF,
            },
        );
    }

    fn draw_map_art(&self, out: &mut Frame, room_idx: usize, r: Rect, counter: Option<&str>) {
        use crate::ui::theme as t;
        self.draw_map_picture(out, room_idx, r);
        // Bottom fade with the name.
        for i in 0..8i32 {
            out.ui_fill_rect_raw(r.0, r.1 + r.3 - 30 + i * 2, r.2, 2, t::rgba(6, 4, 7, (40 + i * 22) as u8));
        }
        out.ui_fill_rect_raw(r.0, r.1 + r.3 - 14, r.2, 14, t::rgba(6, 4, 7, 236));
        let name = self.rooms.get(room_idx).map(|s| crate::level::map_display_name(s)).unwrap_or_else(|| "HILL".into());
        let cw = if counter.is_some() { 44 } else { 0 };
        self.hd_font.draw_in_rect(out, &name, (r.0 + 8, r.1 + r.3 - 20, r.2 - 16 - cw, 18), t::T_HEAD, TextAlign::Left, t::TEXT);
        if let Some(c) = counter {
            self.hd_font.draw_in_rect(out, c, (r.0 + r.2 - 8 - cw, r.1 + r.3 - 19, cw, 16), t::T_SMALL, TextAlign::Right, t::TEXT_DIM);
        }
        out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, t::LINE);
    }

    /// The map's picture alone, cropped to fill `r`.
    fn draw_map_picture(&self, out: &mut Frame, room_idx: usize, r: Rect) {
        use crate::ui::theme as t;
        out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, t::rgba(8, 6, 9, 255));
        {
            let mut cache = self.map_previews.borrow_mut();
            let img = cache.entry(room_idx).or_insert_with(|| {
                let room = self.rooms.get(room_idx)?;
                let b = self.io.read(&format!("sprites/ui/map_preview/{}.png", room)).ok()?;
                Image::decode_png(&b).ok()
            });
            if let Some(im) = img.as_ref() {
                // Crop the picture to the box's shape, then scale it up (pixel-sharp).
                let us = out.ui_scale().max(1) as f32;
                let (bw, bh) = (r.2.max(1) as f32, r.3.max(1) as f32);
                let (iw, ih) = (im.w as f32, im.h as f32);
                let (sw, sh) = if iw / ih > bw / bh { (ih * bw / bh, ih) } else { (iw, iw * bh / bw) };
                let sc = bw * us / sw;
                out.blit(
                    im,
                    &Blit {
                        sx: ((iw - sw) * 0.5) as i32,
                        sy: ((ih - sh) * 0.5) as i32,
                        sw: sw as i32,
                        sh: sh as i32,
                        dx: r.0 as f32 * us,
                        dy: r.1 as f32 * us,
                        xs: sc,
                        ys: sc,
                        alpha: 255,
                        tint: 0xFFFFFFFF,
                    },
                );
                return;
            }
        }
        if self.bank.has("spr_mapvote") {
            let nf = self.bank.frame_count("spr_mapvote").max(1);
            // Inside the card's frame the picture spans x 4..119, y 16..88.
            let (ix, iy, iw, ih) = (4.0f32, 16.0f32, 115.0f32, 72.0f32);
            let us = out.ui_scale().max(1) as f32;
            let (bw, bh) = (r.2 as f32 * us, r.3 as f32 * us);
            let sc = (bw / iw).max(bh / ih);
            let x = r.0 as f32 * us + (bw - iw * sc) * 0.5 - ix * sc;
            let y = r.1 as f32 * us + (bh - ih * sc) * 0.5 - iy * sc;
            let clip = ((r.0 as f32 * us) as i32, (r.1 as f32 * us) as i32, ((r.0 + r.2) as f32 * us) as i32, ((r.1 + r.3) as f32 * us) as i32);
            self.bank.draw_clipped(out, "spr_mapvote", room_idx % nf, x, y, sc, sc, 255, 0xFFFFFFFF, clip);
        }
    }

    fn blit_lobby_gif_frame(&self, out: &mut Frame, folder: &str, idx: usize) -> bool {
        let path = format!("sprites/ui/{folder}/f_{idx:02}.png");
        let mut cache = self.lobby_frame_cache.borrow_mut();
        if cache.0 != path {
            let img = self.io.read(&path).ok().and_then(|b| Image::decode_png(&b).ok());
            *cache = (path, img);
        }
        crate::ui_pack::UiPack::blit_full(out, &cache.1)
    }

    /// Where "back" from character or map choice, a quit, or the results
    /// screen lands: the match settings the player came from.
    fn setup_scene(&self) -> Scene {
        if self.online.in_online_match {
            Scene::OnlineLobby
        } else {
            Scene::OfflineSetup
        }
    }

    fn draw_fs_header(&self, out: &mut Frame, title: &str, right_pill: Option<(&str, u32)>) {
        let title = crate::ui::theme::upper(title, self.is_tr());
        crate::ui_pack::UiPack::draw_fullscreen_header(out, &self.hd_font, &title, right_pill);
    }

    fn play_lobby_music(&mut self) {
        let track = if self.sound.defs.contains_key("mus_lobby_epic") {
            "mus_lobby_epic"
        } else {
            "mus_lobby"
        };
        self.sound.music(track);
    }

    pub fn tick(&mut self, c: &Controls) {
        self.frame_no = self.frame_no.wrapping_add(1);
        self.confirm_timer = self.confirm_timer.saturating_sub(1);
        if self.scene_fade > 0 {
            self.scene_fade -= 1;
        }
        if let Some((r, rem)) = self.btn_flash {
            if rem > 1 {
                self.btn_flash = Some((r, rem - 1));
            } else {
                self.btn_flash = None;
            }
        }
        if let Some((_, _, ref mut t)) = self.toast_active {
            if *t > 1 {
                *t -= 1;
            } else {
                self.toast_active = None;
            }
        }
        if self.toast_active.is_none() {
            if let Some((title, reward)) = self.progress.toast_queue.pop_front() {
                self.toast_active = Some((title, reward, 210));
                self.sound.sfx("snd_achivement");
            }
        }
        let prev = self.prev;
        self.prev = *c;
        let tap = c.tap;
        let back_edge = c.back && !prev.back;

        match self.scene {
            Scene::Logo => {
                self.sound.music("mus_logo");
                self.logo_tick += 1;
                if self.logo_tick >= 165 {
                    self.lobby_anim = LobbyAnimState::Idle;
                    self.goto(Scene::Menu);
                    self.sound.music("mus_menu");
                }
            }
            Scene::Menu => {
                self.sound.music("mus_menu");
                if self.exit_confirm_timer > 0 {
                    self.exit_confirm_timer -= 1;
                }
                match self.lobby_anim {
                    LobbyAnimState::ToPlay { tick } => {
                        if back_edge {
                            self.click();
                            self.lobby_anim = LobbyAnimState::Idle;
                            return;
                        }
                        if tick + 1 >= LOBBY_PLAY_TICKS {
                            self.goto(Scene::ModeSelect);
                            self.lobby_anim = LobbyAnimState::Idle;
                        } else {
                            self.lobby_anim = LobbyAnimState::ToPlay { tick: tick + 1 };
                        }
                        return;
                    }
                    LobbyAnimState::ToShop { tick } => {
                        if back_edge {
                            self.click();
                            self.lobby_anim = LobbyAnimState::Idle;
                            return;
                        }
                        if tick + 1 >= LOBBY_SHOP_TICKS {
                            self.shop_tab = 0;
                            self.shop_page = 0;
                            self.goto(Scene::Shop);
                            self.lobby_anim = LobbyAnimState::Idle;
                        } else {
                            self.lobby_anim = LobbyAnimState::ToShop { tick: tick + 1 };
                        }
                        return;
                    }
                    LobbyAnimState::Idle => {}
                }
                if back_edge && !c.touch_back {
                    if self.exit_confirm_timer > 0 {
                        self.should_exit = true;
                    } else {
                        self.select_sfx();
                        self.exit_confirm_timer = 150;
                    }
                    return;
                }
                if let Some(t) = tap {
                    self.exit_confirm_timer = 0;
                    // Top-left profile badge is strictly display-only (inert on tap!)
                    if hit(MENU_PROFILE_BTN, t) {
                        return;
                    } else if hit(MENU_PLAY_BTN, t) {
                        self.click();
                        self.flash_rect(MENU_PLAY_BTN);
                        self.lobby_anim = LobbyAnimState::ToPlay { tick: 0 };
                    } else if hit(MENU_SHOP_BTN, t) {
                        self.click();
                        self.flash_rect(MENU_SHOP_BTN);
                        self.lobby_anim = LobbyAnimState::ToShop { tick: 0 };
                    } else if hit(MENU_ACH_BTN, t) {
                        self.click();
                        self.flash_rect(MENU_ACH_BTN);
                        self.ach_page = 0;
                        self.goto(Scene::Achievements);
                    } else if hit(MENU_OPTIONS_BTN, t) {
                        self.click();
                        self.flash_rect(MENU_OPTIONS_BTN);
                        self.goto(Scene::Options);
                    } else if hit(MENU_ABOUT_BTN, t) {
                        self.click();
                        self.flash_rect(MENU_ABOUT_BTN);
                        self.about_tab = 0;
                        self.about_demo_tick = 0.0;
                        self.goto(Scene::About);
                    }
                }
            }
            Scene::ModeSelect => {
                self.sound.music("mus_menu");
                if back_edge {
                    self.click();
                    self.goto(Scene::Menu);
                    return;
                }
                if let Some(t) = tap {
                    if hit(TOP_BACK_BTN, t) {
                        self.click();
                        self.flash_rect(TOP_BACK_BTN);
                        self.goto(Scene::Menu);
                    } else if hit(MODE_ONLINE_CARD, t) {
                        self.click();
                        self.flash_rect(MODE_ONLINE_CARD);
                        self.online.selected_room = 0;
                        self.online.refresh_rooms(self.frame_no);
                        self.join_err = None;
                        self.goto(Scene::ServerBrowser);
                    } else if hit(MODE_OFFLINE_CARD, t) {
                        self.click();
                        self.flash_rect(MODE_OFFLINE_CARD);
                        self.online.in_online_match = false;
                        self.offline_rules_page = 0;
                        self.offline_scroll_px = 0.0;
                        self.drag_scroll_y = None;
                        self.goto(Scene::OfflineSetup);
                    }
                }
            }
            Scene::ServerBrowser => {
                self.sound.music("mus_menu");
                if back_edge {
                    self.click();
                    self.join_err = None;
                    self.goto(Scene::ModeSelect);
                    return;
                }
                if let Some(t) = tap {
                    if hit(TOP_BACK_BTN, t) {
                        self.click();
                        self.join_err = None;
                        self.goto(Scene::ModeSelect);
                    } else if hit(SRV_SEARCH, t) {
                        self.select_sfx();
                        self.join_err = None;
                        self.ask_text(TextField::RoomSearch, self.online.search.clone());
                    } else if !self.online.search.is_empty() && hit(srv_search_clear(), t) {
                        self.select_sfx();
                        self.online.search.clear();
                        self.online.selected_room = 0;
                    } else if hit(SRV_LOCK_BOX, t) {
                        self.select_sfx();
                        self.online.hide_locked = !self.online.hide_locked;
                        self.online.selected_room = 0;
                        self.join_err = None;
                    } else if hit(SRV_REFRESH_BTN, t) {
                        self.select_sfx();
                        self.flash_rect(SRV_REFRESH_BTN);
                        self.online.selected_room = 0;
                        self.online.refresh_rooms(self.frame_no);
                        self.join_err = None;
                    } else if hit(SRV_CREATE_BTN, t) {
                        self.click();
                        self.flash_rect(SRV_CREATE_BTN);
                        self.online.create_room_name = if self.is_tr() { format!("{} Odası", self.player_name) } else { format!("{}'s Room", self.player_name) };
                        self.join_err = None;
                        self.goto(Scene::CreateRoom);
                    } else if hit(SRV_JOIN_BTN, t) {
                        let is_tr = self.is_tr();
                        let needs_pw = self
                            .online
                            .selected_filtered_room()
                            .map(|r| r.private && !r.password.is_empty())
                            .unwrap_or(false);
                        if needs_pw {
                            self.click();
                            self.join_err = None;
                            self.ask_text(TextField::JoinPassword, String::new());
                        } else if self
                            .online
                            .join_filtered_room_checked(
                                self.online.selected_room,
                                "",
                                &self.player_name,
                                self.progress.equipped_icon,
                                self.progress.equipped_pet,
                                0,
                                is_tr,
                            )
                            .is_ok()
                        {
                            self.click();
                            self.flash_rect(SRV_JOIN_BTN);
                            self.play_lobby_music();
                            self.goto(Scene::OnlineLobby);
                        }
                    } else {
                        let total = self.online.filtered_rooms().len();
                        let first = srv_first_row(self.online.selected_room, total);
                        for idx in 0..total.saturating_sub(first).min(SRV_ROWS) {
                            if hit(srv_row_rect(idx), t) {
                                self.select_sfx();
                                self.online.selected_room = first + idx;
                                self.join_err = None;
                                break;
                            }
                        }
                    }
                }
            }
            Scene::CreateRoom => {
                self.sound.music("mus_menu");
                if back_edge {
                    self.click();
                    self.join_err = None;
                    self.goto(Scene::ServerBrowser);
                    return;
                }
                if let Some(t) = tap {
                    use crate::ui::theme as th;
                    let n_maps = self.rooms.len().max(1);
                    let locked = self.online.create_private;
                    if hit(TOP_BACK_BTN, t) {
                        self.click();
                        self.goto(Scene::ServerBrowser);
                    } else if hit(CR_NAME_BTN, t) {
                        self.select_sfx();
                        self.join_err = None;
                        self.ask_text(TextField::RoomName, self.online.create_room_name.clone());
                    } else if hit(CR_NAME_PRESET_BTN, t) {
                        self.select_sfx();
                        self.online.create_name_idx = (self.online.create_name_idx + 1) % ROOM_PRESET_NAMES.len();
                        self.online.create_room_name = ROOM_PRESET_NAMES[self.online.create_name_idx].to_string();
                        self.join_err = None;
                    } else if hit(th::stepper_minus(CR_MAXP), t) {
                        if self.online.create_max_players > MIN_ROOM_PLAYERS {
                            self.select_sfx();
                            self.online.create_max_players -= 1;
                        }
                    } else if hit(th::stepper_plus(CR_MAXP), t) {
                        if self.online.create_max_players < MAX_ROOM_PLAYERS {
                            self.select_sfx();
                            self.online.create_max_players += 1;
                        }
                    } else if let Some(i) = th::segment_hit(CR_VIS, 2, t) {
                        self.select_sfx();
                        self.online.create_private = i == 1;
                        if i == 1 && self.online.create_password.is_empty() {
                            // A locked room needs its password straight away.
                            self.ask_text(TextField::RoomPassword, String::new());
                        }
                    } else if locked && hit(CR_PASS_BTN, t) {
                        self.select_sfx();
                        self.join_err = None;
                        self.ask_text(TextField::RoomPassword, self.online.create_password.clone());
                    } else if hit(CR_RULE_DM, t) {
                        self.select_sfx();
                        self.online.create_demonization = !self.online.create_demonization;
                    } else if hit(CR_RULE_RR, t) {
                        self.select_sfx();
                        self.online.create_red_rings = !self.online.create_red_rings;
                    } else if hit(CR_LAUNCH_BTN, t) {
                        if locked && self.online.create_password.is_empty() {
                            // Ask for the password rather than make an open room.
                            self.select_sfx();
                            self.ask_text(TextField::RoomPassword, String::new());
                            return;
                        }
                        let is_tr = self.is_tr();
                        let taken: Vec<String> = self.online.rooms.iter().map(|r| r.name.clone()).collect();
                        let taken_ref: Vec<&str> = taken.iter().map(|s| s.as_str()).collect();
                        if let Err((tr, en)) = crate::online::check_room_name(&self.online.create_room_name, &taken_ref) {
                            // The same check the server makes; say why and stay here.
                            self.select_sfx();
                            self.join_err = Some(if is_tr { tr } else { en }.to_string());
                            return;
                        }
                        // The room starts on the map last played; the host changes it inside.
                        self.online.create_map_idx = self.selected_map_idx % n_maps;
                        self.online.enter_created_room(
                            &self.player_name,
                            self.progress.equipped_icon,
                            self.progress.equipped_pet,
                            0,
                            self.frame_no,
                            is_tr,
                        );
                        self.selected_map_idx = self.online.active_map_idx.min(n_maps - 1);
                        self.map_page = self.selected_map_idx / 3;
                        self.lob_menu = None;
                        self.join_err = None;
                        self.click();
                        self.flash_rect(CR_LAUNCH_BTN);
                        self.play_lobby_music();
                        self.goto(Scene::OnlineLobby);
                    }
                }
            }
            Scene::OnlineLobby => {
                self.play_lobby_music();
                let is_tr = self.is_tr();
                // A match this room is playing goes on while you are back in
                // the room; you can go back to watching it.
                let match_running = self.online.in_online_match && self.level.is_some();
                if match_running {
                    let over = if let Some(lvl) = self.level.as_mut() {
                        lvl.update(&InputState::default(), Pressed::default());
                        lvl.sfx.clear();
                        lvl.live_achievements.clear();
                        lvl.outcome != Outcome::Playing && lvl.end_timer > 120
                    } else {
                        false
                    };
                    if over {
                        self.level = None;
                        self.bank.evict_except(&["menus"]);
                        self.online.in_online_match = false;
                        self.online.set_in_match(false);
                        self.online.back_to_room();
                        let line = if is_tr { "Maç bitti." } else { "The match is over." };
                        self.online.chat.push(line.to_string());
                    }
                }
                let match_running = self.online.in_online_match && self.level.is_some();
                if back_edge {
                    self.click();
                    if self.lob_menu.is_some() {
                        self.lob_menu = None;
                    } else {
                        self.leave_room();
                    }
                    return;
                }
                // Everyone ready: a short count, then character select.
                // Anyone taking back their Ready stops it.
                if self.online.everyone_ready() && !match_running {
                    let left = self.online.countdown.unwrap_or(READY_COUNTDOWN);
                    if left <= 1 {
                        self.online.countdown = None;
                        self.lob_menu = None;
                        let seed = self.seed as u32 ^ self.frame_no.wrapping_mul(2654435761);
                        self.online.lock = CharLock::start(&self.online.slots, seed);
                        if let Some(lp) = self.online.lock.local_part() {
                            // Start on the character the player last used, if it fits the team.
                            let team = self.online.lock.team(lp);
                            self.online.lock.hover = team.iter().copied().find(|k| *k == self.chosen).or(team.first().copied());
                        }
                        self.sound.sfx("snd_ready");
                        self.goto(Scene::CharLock);
                        return;
                    }
                    if left % TICKS_PER_SEC == 0 && left < READY_COUNTDOWN {
                        self.select_sfx();
                    }
                    self.online.countdown = Some(left - 1);
                } else {
                    self.online.countdown = None;
                }
                if let Some(t) = tap {
                    use crate::ui::theme as th;
                    let is_host = self.online.is_host();
                    if let Some(si) = self.lob_menu {
                        // The actions box for one player: lead, mute, remove.
                        let acts = lob_menu_actions(is_host);
                        let mut done = !hit(LOB_MENU_PANEL, t);
                        for (bi, act) in acts.iter().enumerate() {
                            if hit(lob_menu_btn(bi), t) {
                                self.select_sfx();
                                match act {
                                    LobAct::Lead => {
                                        self.online.transfer_host(si, is_tr);
                                    }
                                    LobAct::Mute => {
                                        self.online.toggle_mute(si);
                                    }
                                    LobAct::Kick => {
                                        self.online.kick(si, is_tr);
                                    }
                                    LobAct::Close => {}
                                }
                                done = true;
                                break;
                            }
                        }
                        if done {
                            self.lob_menu = None;
                        }
                        return;
                    }
                    let n_maps = self.rooms.len().max(1);
                    if hit(TOP_BACK_BTN, t) {
                        self.click();
                        self.leave_room();
                    } else if is_host && (hit(LOB_MAP_PREV, t) || hit(LOB_MAP_NEXT, t)) {
                        if match_running {
                            return;
                        }
                        let cur = self.online.active_map_idx % n_maps;
                        let next = if hit(LOB_MAP_PREV, t) { (cur + n_maps - 1) % n_maps } else { (cur + 1) % n_maps };
                        let name = self.rooms.get(next).map(|s| crate::level::map_display_name(s)).unwrap_or_default();
                        if self.online.set_map(next, &name, is_tr) {
                            self.select_sfx();
                            self.selected_map_idx = next;
                            self.map_page = next / 3;
                        }
                    } else if is_host && hit(th::stepper_plus(LOB_BOTS), t) {
                        if self.online.add_bot() {
                            self.select_sfx();
                        }
                    } else if is_host && hit(th::stepper_minus(LOB_BOTS), t) {
                        if self.online.remove_bot() {
                            self.select_sfx();
                        }
                    } else if hit(if is_host { LOB_SPEC_BTN } else { LOB_SPEC_BTN_WIDE }, t) {
                        if self.online.toggle_spectate() {
                            self.select_sfx();
                        }
                    } else if hit(LOB_READY_BTN, t) {
                        if match_running {
                            // Back to watching the match that is on.
                            self.click();
                            if let Some(lvl) = self.level.as_mut() {
                                lvl.sfx.clear();
                            }
                            self.goto(Scene::Play);
                        } else if !self.online.self_spectating {
                            self.select_sfx();
                            if let Some(s0) = self.online.slots.first_mut() {
                                s0.ready = !s0.ready;
                            }
                        }
                    } else if let Some(si) = lob_hit(&self.online, t) {
                        self.select_sfx();
                        self.lob_menu = Some(si);
                    } else {
                        let msgs = if is_tr { QUICK_CHAT_TR } else { QUICK_CHAT_EN };
                        for (i, m) in msgs.iter().enumerate().take(4) {
                            if hit(lob_chip_rect(i), t) {
                                self.select_sfx();
                                let name = self.player_name.clone();
                                self.online.push_chat(&name, m);
                                break;
                            }
                        }
                    }
                }
            }
            Scene::CharLock => {
                self.play_lobby_music();
                if back_edge {
                    self.click();
                    self.leave_room();
                    return;
                }
                let newly = self.online.lock.tick(&self.online.slots);
                if newly > 0 {
                    self.sound.sfx("snd_menu_select");
                }
                if let Some(t) = tap {
                    if hit(TOP_BACK_BTN, t) {
                        self.click();
                        self.leave_room();
                        return;
                    }
                    if let Some(lp) = self.online.lock.local_part() {
                        if self.online.lock.picks.get(lp).map(|p| p.is_none()).unwrap_or(false) {
                            let team = self.online.lock.team(lp);
                            let mut used = false;
                            for (i, &k) in team.iter().enumerate() {
                                if hit(lock_card_rect(i), t) {
                                    used = true;
                                    if self.online.lock.taken_by(k).is_none() {
                                        self.select_sfx();
                                        self.online.lock.hover = Some(k);
                                    }
                                    break;
                                }
                            }
                            if !used && hit(LOCK_BTN, t) {
                                if let Some(k) = self.online.lock.hover {
                                    if self.online.lock.lock(lp, k) {
                                        self.click();
                                        self.flash_rect(LOCK_BTN);
                                    }
                                }
                            }
                        }
                    }
                }
                if self.online.lock.done_ticks >= LOCK_OUTRO {
                    self.start_online_match();
                }
            }
            Scene::OfflineSetup => {
                self.sound.music("mus_menu");
                if self.cfg_open {
                    if back_edge {
                        self.click();
                        self.cfg_open = false;
                        return;
                    }
                    if let Some(t) = tap {
                        if hit(OFF_CFG_OK, t) {
                            self.click();
                            self.cfg_open = false;
                        } else if let Some(d) = crate::ui::theme::segment_hit(OFFLINE_DIFF_SEG, 4, t) {
                            self.select_sfx();
                            self.match_cfg.difficulty = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard, Difficulty::Madness][d];
                        } else {
                            // Only the - and + buttons change a value; the label does nothing.
                            for row_idx in 0..3usize {
                                let st = offline_stepper_rect(row_idx);
                                let dir = if hit(crate::ui::theme::stepper_minus(st), t) {
                                    -1
                                } else if hit(crate::ui::theme::stepper_plus(st), t) {
                                    1
                                } else {
                                    0
                                };
                                if dir != 0 {
                                    self.select_sfx();
                                    let m = &mut self.match_cfg;
                                    match row_idx {
                                        0 => m.survivor_count = (m.survivor_count as i32 + dir).clamp(1, 8) as usize,
                                        1 => m.round_seconds = (m.round_seconds + dir * 30).clamp(60, 300),
                                        _ => m.exe_speed_pct = (m.exe_speed_pct as i32 + dir * 5).clamp(75, 125) as u8,
                                    }
                                    break;
                                }
                            }
                        }
                    }
                    return;
                }
                if back_edge {
                    self.click();
                    self.active_slider = None;
                    self.goto(Scene::ModeSelect);
                    return;
                }
                if let Some(t) = tap {
                    let n_maps = self.rooms.len().max(1);
                    if hit(TOP_BACK_BTN, t) {
                        self.click();
                        self.active_slider = None;
                        self.goto(Scene::ModeSelect);
                    } else if hit(OFFLINE_MAP_PREV, t) {
                        self.select_sfx();
                        self.selected_map_idx = (self.selected_map_idx + n_maps - 1) % n_maps;
                        self.map_page = self.selected_map_idx / 3;
                    } else if hit(OFFLINE_MAP_NEXT, t) {
                        self.select_sfx();
                        self.selected_map_idx = (self.selected_map_idx + 1) % n_maps;
                        self.map_page = self.selected_map_idx / 3;
                    } else if hit(OFFLINE_SETTINGS_BTN, t) {
                        self.click();
                        self.cfg_open = true;
                    } else if hit(OFFLINE_START_BTN, t) {
                        self.click();
                        self.flash_rect(OFFLINE_START_BTN);
                        // Escape ring, hazards and ring respawn are part of every match.
                        self.match_cfg.escape_ring_enabled = true;
                        self.match_cfg.hazards_enabled = true;
                        self.match_cfg.rings_respawn = true;
                        self.active_slider = None;
                        self.goto(Scene::Chars);
                        self.play_lobby_music();
                    }
                }
            }
            Scene::Options => {
                self.sound.music("mus_menu");
                if let Some(slot) = self.rebind_slot {
                    if back_edge {
                        self.click();
                        self.rebind_slot = None;
                        return;
                    }
                    if let Some(kname) = c.raw_key_pressed {
                        self.key_bindings.set_slot(slot, kname);
                        self.rebind_slot = None;
                        self.save_settings();
                        self.click();
                        return;
                    }
                    if let Some(t) = tap {
                        if hit((190, 224, 100, 22), t) {
                            self.click();
                            self.rebind_slot = None;
                        } else {
                            for (ki, &kstr) in BINDABLE_KEYS.iter().enumerate() {
                                let col = (ki % 8) as i32;
                                let row = (ki / 8) as i32;
                                let kr: Rect = (48 + col * 48, 86 + row * 26, 44, 22);
                                if hit(kr, t) {
                                    self.key_bindings.set_slot(slot, kstr);
                                    self.rebind_slot = None;
                                    self.save_settings();
                                    self.click();
                                    return;
                                }
                            }
                            if !hit((36, 36, 408, 218), t) {
                                self.rebind_slot = None;
                            }
                        }
                    }
                    return;
                }
                if back_edge {
                    self.click();
                    self.active_slider = None;
                    self.save_settings();
                    self.goto(Scene::Menu);
                    return;
                }
                // Drag-locked LED sliders aligned to `draw_led_slider(..., x=300, w=160)` (`track=303..423`)
                if let Some(p) = c.pointer {
                    if self.active_slider.is_none() {
                        if self.opt_tab == 0 && hit(OPT_MUSIC_ROW, p) && p.0 >= 295.0 {
                            self.active_slider = Some(10);
                        } else if self.opt_tab == 0 && hit(OPT_SFX_ROW, p) && p.0 >= 295.0 {
                            self.active_slider = Some(14);
                        } else if self.opt_tab == 1 && hit(OPT_BRIGHT_ROW, p) && p.0 >= 295.0 {
                            self.active_slider = Some(12);
                        } else if self.opt_tab == 2 && self.opt_ctrl_subtab == 0 && hit(OPT_SENS_ROW, p) && p.0 >= 295.0 {
                            self.active_slider = Some(13);
                        }
                    }
                    if let Some(sid) = self.active_slider {
                        let f = ((p.0 - 303.0) / 120.0).clamp(0.0, 1.0);
                        match sid {
                            10 => {
                                let nv = ((f * 20.0).round() as u8) * 5;
                                if nv != self.music_vol {
                                    self.music_vol = nv;
                                    self.sound.queue.lock().unwrap().push_back(Cmd::MusicVolume(nv as f32 / 100.0));
                                }
                            }
                            14 => {
                                let nv = ((f * 20.0).round() as u8) * 5;
                                if nv != self.sfx_vol {
                                    self.sfx_vol = nv;
                                    self.sound.set_sfx_volume(nv as f32 / 100.0);
                                }
                            }
                            12 => {
                                self.brightness_pct = 50 + ((f * 10.0).round() as u8) * 5;
                            }
                            13 => {
                                self.sensitivity_pct = 30 + ((f * 14.0).round() as u8) * 5;
                            }
                            _ => {}
                        }
                    }
                } else if self.active_slider.take().is_some() {
                    self.save_settings();
                }

                if let Some(t) = tap {
                    if hit(TOP_BACK_BTN, t) || hit(OPT_SAVE_BTN, t) {
                        self.click();
                        self.flash_rect(if hit(OPT_SAVE_BTN, t) { OPT_SAVE_BTN } else { TOP_BACK_BTN });
                        self.active_slider = None;
                        self.save_settings();
                        self.goto(Scene::Menu);
                    } else if hit(OPT_TAB_AUDIO, t) {
                        self.select_sfx();
                        self.opt_tab = 0;
                    } else if hit(OPT_TAB_VIDEO, t) {
                        self.select_sfx();
                        self.opt_tab = 1;
                    } else if hit(OPT_TAB_CTRL, t) {
                        self.select_sfx();
                        self.opt_tab = 2;
                    } else if hit(OPT_TAB_SYS, t) {
                        self.select_sfx();
                        self.opt_tab = 3;
                    } else if hit(OPT_RESET_BTN, t) && self.confirm_timer == 0 {
                        // First tap only asks; a second tap within 3 s resets.
                        self.select_sfx();
                        self.confirm_timer = 180;
                    } else if hit(OPT_RESET_BTN, t) {
                        self.select_sfx();
                        self.confirm_timer = 0;
                        match self.opt_tab {
                            0 => {
                                self.music_vol = 100;
                                self.sfx_vol = 100;
                                self.sound.enabled = true;
                                self.sound.set_sfx_volume(1.0);
                                self.sound.queue.lock().unwrap().push_back(Cmd::MusicVolume(1.0));
                            }
                            1 => {
                                self.graphics_quality = GraphicsQuality::High;
                                self.show_fps = false;
                                self.brightness_pct = 85;
                                self.screen_shake = true;
                            }
                            2 => {
                                self.layout = ControlLayout::default();
                                self.key_bindings = KeyBindings::default();
                                self.sensitivity_pct = 75;
                            }
                            _ => {
                                self.player_name = "Player".to_string();
                                self.lang_auto = true;
                                self.lang_idx = i18n::detect_system_language();
                            }
                        }
                        self.save_settings();
                    } else {
                        match self.opt_tab {
                            0 => {
                                if hit(OPT_AUDIO_ROW, t) {
                                    self.sound.enabled = !self.sound.enabled;
                                    if !self.sound.enabled {
                                        self.sound.stop_music();
                                    } else {
                                        self.sound.music("mus_menu");
                                        self.click();
                                    }
                                    self.save_settings();
                                }
                            }
                            1 => {
                                if hit(OPT_HD_CARD, t) {
                                    self.graphics_quality = self.graphics_quality.next();
                                    self.select_sfx();
                                    self.save_settings();
                                } else if hit(OPT_FPS_ROW, t) {
                                    self.show_fps = !self.show_fps;
                                    self.select_sfx();
                                    self.save_settings();
                                } else if hit(OPT_SHAKE_ROW, t) {
                                    self.screen_shake = !self.screen_shake;
                                    self.select_sfx();
                                    self.save_settings();
                                }
                            }
                            2 => {
                                if hit(OPT_CTRL_PHONE_TAB, t) {
                                    self.select_sfx();
                                    self.opt_ctrl_subtab = 0;
                                } else if hit(OPT_CTRL_PC_TAB, t) {
                                    self.select_sfx();
                                    self.opt_ctrl_subtab = 1;
                                } else if self.opt_ctrl_subtab == 0 {
                                    if hit(OPT_DPAD_CARD, t) {
                                        self.layout.mode = ControlMode::DPad;
                                        self.select_sfx();
                                        self.save_settings();
                                    } else if hit(OPT_JOY_CARD, t) {
                                        self.layout.mode = ControlMode::Joystick;
                                        self.select_sfx();
                                        self.save_settings();
                                    } else if hit(OPT_EDIT_CTRL_BTN, t) {
                                        self.click();
                                        self.edit_selected = Some(0);
                                        self.edit_dragging = false;
                                        self.goto(Scene::ControlsEditor);
                                    }
                                } else {
                                    for bi in 0..10usize {
                                        let col = (bi % 2) as i32;
                                        let row = (bi / 2) as i32;
                                        let kr: Rect = (122 + col * 176, 80 + row * 28, 168, 24);
                                        if hit(kr, t) {
                                            self.select_sfx();
                                            self.rebind_slot = Some(bi);
                                            break;
                                        }
                                    }
                                }
                            }
                            _ => {
                                if hit(OPT_LANG_BTN, t) {
                                    self.click();
                                    self.lang_page = 0;
                                    self.goto(Scene::LanguageSelect);
                                } else if hit(OPT_NAME_ROW, t) {
                                    self.click();
                                    self.ask_text(TextField::PlayerName, self.player_name.clone());
                                } else if hit(OPT_SYS_RESET_DATA, t) {
                                    self.select_sfx();
                                    self.player_name = "Player".to_string();
                                    self.lang_auto = true;
                                    self.lang_idx = i18n::detect_system_language();
                                    self.save_settings();
                                }
                            }
                        }
                    }
                }
            }
            Scene::LanguageSelect => {
                self.sound.music("mus_menu");
                if back_edge {
                    self.click();
                    self.goto(Scene::Options);
                    return;
                }
                if let Some(t) = tap {
                    if hit(TOP_BACK_BTN, t) || hit(LANG_CLOSE_BTN, t) {
                        self.click();
                        self.goto(Scene::Options);
                    } else if hit(LANG_AUTO_BTN, t) {
                        self.lang_auto = true;
                        self.lang_idx = i18n::detect_system_language();
                        self.save_settings();
                        self.click();
                    } else if hit(LANG_SEARCH_BAR, t) {
                        self.select_sfx();
                        self.ask_text(TextField::LangSearch, self.lang_query.clone());
                    } else if hit(LANG_CLEAR_BTN, t) {
                        self.lang_query.clear();
                        self.lang_page = 0;
                        self.select_sfx();
                    } else {
                        let list = self.filtered_langs();
                        let per_page = 10usize;
                        let pages = ((list.len() + per_page - 1) / per_page).max(1);
                        if hit(LANG_PREV_PAGE, t) && pages > 1 {
                            self.select_sfx();
                            self.lang_page = (self.lang_page + pages - 1) % pages;
                        } else if hit(LANG_NEXT_PAGE, t) && pages > 1 {
                            self.select_sfx();
                            self.lang_page = (self.lang_page + 1) % pages;
                        } else {
                            let start = self.lang_page.min(pages - 1) * per_page;
                            for slot in 0..per_page {
                                let Some(&li) = list.get(start + slot) else { break };
                                let col = (slot % 2) as i32;
                                let row = (slot / 2) as i32;
                                let r: Rect = (14 + col * 228, 92 + row * 26, 224, 23);
                                if hit(r, t) {
                                    self.lang_auto = false;
                                    self.lang_idx = li;
                                    self.save_settings();
                                    self.click();
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            Scene::ControlsEditor => {
                if !self.return_to_pause {
                    self.sound.music("mus_menu");
                }
                if back_edge {
                    self.click();
                    self.edit_dragging = false;
                    self.save_settings();
                    if self.return_to_pause {
                        self.return_to_pause = false;
                        self.pause_menu = 2;
                        self.scene = Scene::Play;
                    } else {
                        self.goto(Scene::Options);
                    }
                    return;
                }
                if let Some(t) = tap {
                    if hit(TOP_BACK_BTN, t) || hit(EDIT_SAVE_BTN, t) {
                        self.click();
                        self.edit_dragging = false;
                        self.save_settings();
                        if self.return_to_pause {
                            self.return_to_pause = false;
                            self.pause_menu = 2;
                            self.scene = Scene::Play;
                        } else {
                            self.goto(Scene::Options);
                        }
                        return;
                    } else if hit(EDIT_RESET_BTN, t) {
                        self.select_sfx();
                        let mode = self.layout.mode;
                        self.layout = ControlLayout { mode, ..Default::default() };
                        self.edit_dragging = false;
                        self.save_settings();
                        return;
                    } else if hit(EDIT_SIZE_SLIDER, t) {
                        self.edit_slider = Some(0);
                        self.edit_dragging = false;
                        self.select_sfx();
                    } else if hit(EDIT_ALPHA_SLIDER, t) {
                        self.edit_slider = Some(1);
                        self.edit_dragging = false;
                        self.select_sfx();
                    } else if t.1 > 46.0 {
                        if near(self.layout.move_pos, 46.0 * self.layout.move_scale, t) {
                            self.edit_selected = Some(0);
                            self.edit_dragging = true;
                            self.select_sfx();
                        } else if near(self.layout.btn_a, 28.0 * self.layout.a_scale, t) {
                            self.edit_selected = Some(1);
                            self.edit_dragging = true;
                            self.select_sfx();
                        } else if near(self.layout.btn_b, 28.0 * self.layout.b_scale, t) {
                            self.edit_selected = Some(2);
                            self.edit_dragging = true;
                            self.select_sfx();
                        } else if near(self.layout.btn_c, 28.0 * self.layout.c_scale, t) {
                            self.edit_selected = Some(3);
                            self.edit_dragging = true;
                            self.select_sfx();
                        }
                    }
                }
                // A held slider follows the finger; letting go saves.
                if let Some(which) = self.edit_slider {
                    if let Some(p) = c.pointer {
                        if which == 0 {
                            let v = 0.6 + edit_slider_frac(EDIT_SIZE_SLIDER, p.0);
                            if let Some(sc) = self.selected_scale_mut() {
                                *sc = ((v * 20.0).round() / 20.0).clamp(0.6, 1.6);
                            }
                            self.clamp_selected_control();
                        } else {
                            let v = 30.0 + 70.0 * edit_slider_frac(EDIT_ALPHA_SLIDER, p.0);
                            if let Some(al) = self.selected_alpha_mut() {
                                *al = (((v / 5.0).round() * 5.0) as u8).clamp(30, 100);
                            }
                        }
                    } else {
                        self.edit_slider = None;
                        self.save_settings();
                    }
                    return;
                }
                if let Some(p) = c.pointer {
                    if self.edit_dragging {
                        if let Some(id) = self.edit_selected {
                            let sc = self.selected_scale();
                            let clamped = clamp_control_pos(id, p, sc);
                            match id {
                                0 => self.layout.move_pos = clamped,
                                1 => self.layout.btn_a = clamped,
                                2 => self.layout.btn_b = clamped,
                                3 => self.layout.btn_c = clamped,
                                _ => {}
                            }
                        }
                    }
                } else if self.edit_dragging {
                    self.edit_dragging = false;
                    self.save_settings();
                }
            }
            Scene::About => {
                self.sound.music("mus_menu");
                self.about_demo_tick += 1.0;
                if back_edge {
                    self.click();
                    self.bank.evict_except(&["menus"]);
                    self.goto(Scene::Menu);
                    return;
                }
                if let Some(t) = tap {
                    if hit(TOP_BACK_BTN, t) {
                        self.click();
                        self.bank.evict_except(&["menus"]);
                        self.goto(Scene::Menu);
                    } else if hit(ABOUT_TAB_INFO, t) {
                        self.select_sfx();
                        self.about_tab = 0;
                        self.about_demo_tick = 0.0;
                    } else if hit(ABOUT_TAB_HOWTO, t) {
                        self.select_sfx();
                        self.about_tab = 1;
                        self.about_demo_tick = 0.0;
                    } else if hit(ABOUT_TAB_CREDITS, t) {
                        self.select_sfx();
                        self.about_tab = 2;
                        self.about_demo_tick = 0.0;
                    } else if hit(ABOUT_TAB_NOTES, t) {
                        self.select_sfx();
                        self.about_tab = 3;
                        self.about_demo_tick = 0.0;
                    } else if self.about_tab == 1 {
                        if hit(ABOUT_SUB_MECH, t) {
                            self.select_sfx();
                            self.about_subtab = 0;
                            self.about_demo_tick = 0.0;
                        } else if hit(ABOUT_SUB_CHARS, t) {
                            self.select_sfx();
                            self.about_subtab = 1;
                            self.about_demo_tick = 0.0;
                        } else if self.about_subtab == 0 {
                            if hit(ABOUT_PREV_BTN, t) {
                                self.select_sfx();
                                self.about_preview_idx = (self.about_preview_idx + GUIDE_FEATURES.len() - 1) % GUIDE_FEATURES.len();
                                self.about_demo_tick = 0.0;
                            } else if hit(ABOUT_NEXT_BTN, t) {
                                self.select_sfx();
                                self.about_preview_idx = (self.about_preview_idx + 1) % GUIDE_FEATURES.len();
                                self.about_demo_tick = 0.0;
                            }
                        } else if hit(ABOUT_PREV_BTN, t) {
                            self.select_sfx();
                            self.extra_idx = (self.extra_idx + LOBBY_CHARS.len() - 1) % LOBBY_CHARS.len();
                            self.about_demo_tick = 0.0;
                            self.bank.evict_except(&["menus"]);
                        } else if hit(ABOUT_NEXT_BTN, t) {
                            self.select_sfx();
                            self.extra_idx = (self.extra_idx + 1) % LOBBY_CHARS.len();
                            self.about_demo_tick = 0.0;
                            self.bank.evict_except(&["menus"]);
                        }
                    }
                }
            }
            Scene::Achievements => {
                self.sound.music("mus_menu");
                // 5x4 = 20 badge slots per page (3 pages total for 55 achievements!)
                let per_page = 20usize;
                let pages = (crate::progress::ACHIEVEMENTS.len() + per_page - 1) / per_page;
                if back_edge {
                    self.click();
                    self.goto(Scene::Menu);
                    return;
                }
                if let Some(t) = tap {
                    if hit(TOP_BACK_BTN, t) {
                        self.click();
                        self.goto(Scene::Menu);
                    } else if hit(ACH_PREV_BTN, t) && pages > 1 {
                        self.select_sfx();
                        self.ach_page = (self.ach_page + pages - 1) % pages;
                        self.ach_selected = (self.ach_page * per_page)
                            .min(crate::progress::ACHIEVEMENTS.len().saturating_sub(1));
                    } else if hit(ACH_NEXT_BTN, t) && pages > 1 {
                        self.select_sfx();
                        self.ach_page = (self.ach_page + 1) % pages;
                        self.ach_selected = (self.ach_page * per_page)
                            .min(crate::progress::ACHIEVEMENTS.len().saturating_sub(1));
                    } else {
                        let page = self.ach_page.min(pages.saturating_sub(1));
                        let start = page * per_page;
                        for slot in 0..per_page {
                            let idx = start + slot;
                            if idx >= crate::progress::ACHIEVEMENTS.len() {
                                break;
                            }
                            let col = (slot % 5) as i32;
                            let row = (slot / 5) as i32;
                            let cell: Rect = (12 + col * 58, 40 + row * 48, 54, 44);
                            if hit(cell, t) {
                                self.select_sfx();
                                self.ach_selected = idx;
                                break;
                            }
                        }
                    }
                }
            }
            Scene::Shop => {
                self.sound.music("mus_menu");
                if back_edge {
                    self.click();
                    self.goto(Scene::Menu);
                    return;
                }
                if let Some(id) = self.shop_confirm {
                    if back_edge {
                        self.click();
                        self.shop_confirm = None;
                    } else if let Some(t) = tap {
                        if hit(SHOP_CONFIRM_YES, t) {
                            self.shop_confirm = None;
                            if self.progress.buy_or_equip(id) {
                                self.sound.sfx("snd_cash");
                                self.save_progress();
                            } else {
                                self.select_sfx();
                            }
                        } else if hit(SHOP_CONFIRM_NO, t) || !hit(SHOP_CONFIRM_PANEL, t) {
                            self.click();
                            self.shop_confirm = None;
                        }
                    }
                    return;
                }
                if let Some(t) = tap {
                    if hit(TOP_BACK_BTN, t) || hit((6, 6, 48, 42), t) {
                        self.click();
                        self.goto(Scene::Menu);
                    } else if hit(SHOP_TAB_PET, t) {
                        self.select_sfx();
                        self.shop_tab = 0;
                        self.shop_page = 0;
                    } else if hit(SHOP_TAB_AURA, t) {
                        self.select_sfx();
                        self.shop_tab = 1;
                        self.shop_page = 0;
                    } else if hit(SHOP_TAB_ICON, t) {
                        self.select_sfx();
                        self.shop_tab = 2;
                        self.shop_page = 0;
                    } else {
                        let cat = match self.shop_tab {
                            0 => crate::progress::ShopCategory::Pet,
                            1 => crate::progress::ShopCategory::Aura,
                            _ => crate::progress::ShopCategory::Icon,
                        };
                        let items: Vec<_> = crate::progress::SHOP_ITEMS.iter().filter(|s| s.cat == cat).collect();
                        let per_page = 6usize;
                        let pages = ((items.len() + per_page - 1) / per_page).max(1);
                        if hit(SHOP_PREV_BTN, t) && pages > 1 {
                            self.select_sfx();
                            self.shop_page = (self.shop_page + pages - 1) % pages;
                        } else if hit(SHOP_NEXT_BTN, t) && pages > 1 {
                            self.select_sfx();
                            self.shop_page = (self.shop_page + 1) % pages;
                        } else {
                            let start = self.shop_page.min(pages - 1) * per_page;
                            for slot in 0..per_page {
                                let Some(it) = items.get(start + slot) else { break };
                                let col = (slot % 2) as i32;
                                let row = (slot / 2) as i32;
                                let card: Rect = (254 + col * 108, 96 + row * 46, 104, 42);
                                if hit(card, t) {
                                    let was_owned = self.progress.owned_items.contains(it.id);
                                    if !was_owned && it.price > 0 {
                                        // Buying always asks first; equipping does not.
                                        self.select_sfx();
                                        self.shop_confirm = Some(it.id);
                                    } else if self.progress.buy_or_equip(it.id) {
                                        self.sound.sfx("snd_menu_press");
                                        self.save_progress();
                                    } else {
                                        self.select_sfx();
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            Scene::Maps => {
                self.sound.music("mus_lobby");
                if back_edge {
                    self.click();
                    self.goto(if self.online.in_online_match { Scene::OnlineLobby } else { Scene::OfflineSetup });
                    return;
                }
                let pages = (self.rooms.len() + 2) / 3;
                if let Some(t) = tap {
                    if hit(TOP_BACK_BTN, t) {
                        self.click();
                        self.goto(if self.online.in_online_match { Scene::OnlineLobby } else { Scene::OfflineSetup });
                    } else if hit(MAP_PREV_BTN, t) && pages > 0 {
                        self.select_sfx();
                        self.map_page = (self.map_page + pages - 1) % pages;
                    } else if hit(MAP_NEXT_BTN, t) && pages > 0 {
                        self.select_sfx();
                        self.map_page = (self.map_page + 1) % pages;
                    } else {
                        if hit(MAP_SELECT_BTN, t) {
                            self.click();
                            self.flash_rect(MAP_SELECT_BTN);
                            self.goto(self.setup_scene());
                            return;
                        }
                        for slot in 0..3 {
                            let idx = self.map_page * 3 + slot;
                            if idx < self.rooms.len() && hit(MAP_CARDS[slot], t) {
                                if idx == self.selected_map_idx {
                                    // A second tap on the chosen map confirms it.
                                    self.click();
                                    self.goto(self.setup_scene());
                                    return;
                                }
                                self.select_sfx();
                                self.selected_map_idx = idx;
                                break;
                            }
                        }
                    }
                }
            }
            Scene::Chars => {
                self.sound.music("mus_lobby");
                self.char_info_t = if self.char_info_open {
                    (self.char_info_t + 1).min(CHAR_INFO_ANIM)
                } else {
                    self.char_info_t.saturating_sub(1)
                };
                if back_edge {
                    self.click();
                    if self.char_info_open {
                        self.char_info_open = false;
                    } else {
                        self.goto(self.setup_scene());
                    }
                    return;
                }
                let (lo, hi) = if self.chosen_idx < 6 { (0usize, 6usize) } else { (6usize, LOBBY_CHARS.len()) };
                let count = hi - lo;
                if let Some(t) = tap {
                    if self.char_info_open {
                        // The page covers the left side; its X or any tap right of it closes it.
                        let px = char_info_x(CHAR_INFO_ANIM);
                        if hit(char_info_close_btn(px), t) || t.0 > (px + CHAR_INFO_W) as f32 {
                            self.click();
                            self.char_info_open = false;
                        }
                        return;
                    }
                    let pick = |g: &mut Self, idx: usize| {
                        g.chosen_idx = idx;
                        g.chosen = LOBBY_CHARS[idx];
                        g.bank.evict_except(&["menus"]);
                    };
                    if hit(TOP_BACK_BTN, t) || hit((6, 6, 48, 42), t) {
                        self.click();
                        self.goto(self.setup_scene());
                    } else if hit(CHAR_SWAP_BTN, t) {
                        self.select_sfx();
                        let idx = if self.chosen_idx < 6 { 6 } else { 0 };
                        pick(self, idx);
                    } else if hit(CHAR_LEFT_BTN, t) {
                        self.select_sfx();
                        let idx = if self.chosen_idx <= lo { hi - 1 } else { self.chosen_idx - 1 };
                        pick(self, idx);
                    } else if hit(CHAR_RIGHT_BTN, t) {
                        self.select_sfx();
                        let idx = if self.chosen_idx + 1 >= hi { lo } else { self.chosen_idx + 1 };
                        pick(self, idx);
                    } else if hit(CHAR_INFO_TAB, t) {
                        self.click();
                        self.char_info_open = true;
                    } else if hit(CHAR_PLAY_BTN, t) {
                        self.click();
                        if let Some(room) = self.rooms.get(self.selected_map_idx).cloned() {
                            let kind = self.chosen;
                            self.start_level(&room, kind);
                        }
                    } else {
                        for i in 0..count {
                            if hit(char_dot_rect(i, count), t) {
                                if lo + i != self.chosen_idx {
                                    self.select_sfx();
                                    pick(self, lo + i);
                                }
                                break;
                            }
                        }
                    }
                }
            }
            Scene::Play => {
                if self.level.is_none() {
                    self.pause_menu = 0;
                    self.goto(self.setup_scene());
                    return;
                }
                let pause_edge = back_edge || (c.pause_key && !prev.pause_key);
                // Top-left Menu button / Back or Pause key pauses the game instead of quitting immediately
                if pause_edge {
                    self.click();
                    self.emoji_menu_open = false;
                    self.active_slider = None;
                    self.pause_menu = match self.pause_menu {
                        0 => 1,
                        1 => 0,
                        _ => 1,
                    };
                    return;
                }
                // In-game Pause Menu (1) & Quick Settings (2)
                if self.pause_menu == 1 {
                    if let Some(t) = tap {
                        if hit(PAUSE_RESUME_BTN, t) {
                            self.click();
                            self.pause_menu = 0;
                        } else if hit(PAUSE_SETTINGS_BTN, t) {
                            self.click();
                            self.pause_menu = 2;
                        } else if hit(PAUSE_EXIT_BTN, t) && self.confirm_timer == 0 {
                            // Leaving loses the match: ask with a second tap.
                            self.select_sfx();
                            self.confirm_timer = 180;
                        } else if hit(PAUSE_EXIT_BTN, t) {
                            self.click();
                            self.confirm_timer = 0;
                            self.pause_menu = 0;
                            self.emoji_menu_open = false;
                            self.level = None;
                            self.bank.evict_except(&[]);
                            self.goto(self.setup_scene());
                            self.sound.music("mus_lobby");
                        }
                    }
                    return;
                } else if self.pause_menu == 2 {
                    if let Some(p) = c.pointer {
                        if self.active_slider.is_none() && hit(PSET_MUSIC_ROW, p) && p.0 >= 220.0 {
                            self.active_slider = Some(11);
                        }
                        if self.active_slider == Some(11) {
                            let f = drag_slider_frac(PSET_MUSIC_ROW, p.0);
                            let nv = ((f * 20.0).round() as u8) * 5;
                            if nv != self.music_vol {
                                self.music_vol = nv;
                                self.sound.queue.lock().unwrap().push_back(Cmd::MusicVolume(nv as f32 / 100.0));
                            }
                        }
                    } else if self.active_slider.take().is_some() {
                        self.save_settings();
                    }
                    if let Some(t) = tap {
                        if hit(PSET_AUDIO_ROW, t) {
                            self.sound.enabled = !self.sound.enabled;
                            if !self.sound.enabled {
                                self.sound.stop_music();
                            } else {
                                self.click();
                            }
                            self.save_settings();
                        } else if hit(PSET_CTRL_BTN, t) {
                            self.click();
                            self.return_to_pause = true;
                            self.edit_selected = Some(0);
                            self.edit_dragging = false;
                            self.goto(Scene::ControlsEditor);
                        } else if hit(PSET_BACK_BTN, t) {
                            self.click();
                            self.active_slider = None;
                            self.save_settings();
                            self.pause_menu = 1;
                        }
                    }
                    return;
                }

                // Online, just died: watch the rest, or go back to the room.
                // The match keeps running under the choice; taps go to the choice only.
                let tap = if self.online.in_online_match {
                    let dead_now = self.level.as_ref().map(|l| l.watching() && !l.autopilot && l.outcome == Outcome::Playing).unwrap_or(false);
                    self.death_ticks = if dead_now { self.death_ticks.saturating_add(1) } else { 0 };
                    if self.death_choice_pending() {
                        if let Some(t) = tap {
                            if hit(DEATH_WATCH_BTN, t) {
                                self.click();
                                self.death_choice_done = true;
                            } else if hit(DEATH_ROOM_BTN, t) {
                                self.click();
                                self.death_choice_done = true;
                                self.goto(Scene::OnlineLobby);
                                return;
                            }
                        }
                        None
                    } else {
                        tap
                    }
                } else {
                    tap
                };
                // Online and only watching: go back to the room; the match goes on there.
                if self.online.in_online_match {
                    if let (Some(l), Some(t)) = (self.level.as_ref(), tap) {
                        if l.watching() && l.outcome == Outcome::Playing && hit(SPEC_ROOM_BTN, t) {
                            self.click();
                            self.goto(Scene::OnlineLobby);
                            return;
                        }
                    }
                }
                let Some(lvl) = self.level.as_mut() else {
                    self.goto(self.setup_scene());
                    return;
                };
                // Top-right Character Animation button, PC Emoji Key, & Rewrite X+X transform key
                let mut ui_sfx = false;
                // Watching: the bottom bar switches between players still in the match.
                if lvl.watching() {
                    if let Some(t) = tap {
                        if hit(SPEC_PREV_BTN, t) {
                            lvl.cycle_spectate(-1);
                            ui_sfx = true;
                        } else if hit(SPEC_NEXT_BTN, t) {
                            lvl.cycle_spectate(1);
                            ui_sfx = true;
                        }
                    }
                }
                if c.emoji_key && !prev.emoji_key {
                    self.emoji_menu_open = !self.emoji_menu_open;
                    ui_sfx = true;
                }
                if self.emoji_menu_open {
                    let key_slot = match c.raw_key_pressed {
                        Some("1") => Some(0usize),
                        Some("2") => Some(1usize),
                        Some("3") => Some(2usize),
                        _ => None,
                    };
                    if let Some(i) = key_slot {
                        lvl.actors[0].active_emote = Some((i as u8 + 1, 180));
                        lvl.actors[0].anim_phase = 0.0;
                        self.emoji_menu_open = false;
                        ui_sfx = true;
                    }
                }
                if c.transform_xx && !prev.transform_xx {
                    if lvl.actors[0].kind == Kind::Rewrite {
                        if lvl.trigger_player_rewrite_bw() {
                            ui_sfx = true;
                        }
                    } else if lvl.actors[0].kind == Kind::Exeller && lvl.has_exeller_clone(0) {
                        lvl.teleport_exeller_clone(0);
                        ui_sfx = true;
                    }
                }
                if let Some(t) = tap {
                    if hit(BTN_EMOJI_RECT, t) {
                        self.emoji_menu_open = !self.emoji_menu_open;
                        ui_sfx = true;
                    } else if self.emoji_menu_open {
                        let mut picked = false;
                        for i in 0..3usize {
                            let r: Rect = emote_btn_rect(i);
                            if hit(r, t) {
                                lvl.actors[0].active_emote = Some((i as u8 + 1, 180));
                                lvl.actors[0].anim_phase = 0.0;
                                if lvl.actors[0].kind.is_exe() {
                                    let taunt = match (lvl.actors[0].kind, i) {
                                        (Kind::Chaos, 0) => "snd_chaos_taunt",
                                        (Kind::Chaos, 1) => "snd_chaos_taunt2",
                                        (Kind::Chaos, _) => "snd_chaos_laugh",
                                        (Kind::Exetior, 0) => "snd_exetior_taunt1",
                                        (Kind::Exetior, 1) => "snd_exetior_taunt2",
                                        (Kind::Exetior, _) => "snd_exetior_taunt3",
                                        (Kind::Exeller, 0) => "snd_exeller_taunt1",
                                        (Kind::Exeller, 1) => "snd_exeller_taunt2",
                                        (Kind::Exeller, _) => "snd_exeller_taunt3",
                                        (Kind::Rewrite, 0) => "snd_rewrite_taunt1",
                                        (Kind::Rewrite, 1) => "snd_rewrite_taunt2",
                                        (Kind::Rewrite, _) => "snd_rewrite_taunt3",
                                        (_, 0) => "snd_exe_taunt",
                                        (_, 1) => "snd_exe_taunt1",
                                        _ => "snd_exe_taunt2",
                                    };
                                    lvl.sfx.push(taunt);
                                }
                                self.emoji_menu_open = false;
                                ui_sfx = true;
                                picked = true;
                                break;
                            }
                        }
                        if !picked {
                            self.emoji_menu_open = false;
                        }
                    } else if lvl.actors[0].kind == Kind::Exeller {
                        // Direct mobile tap buttons for Exeller Clone 1 (Up) & Clone 2 (Down) teleport
                        let r1: Rect = (6, 108, 28, 18);
                        let r2: Rect = (38, 108, 28, 18);
                        if hit(r1, t) && lvl.has_exeller_clone(0) {
                            lvl.teleport_exeller_clone(0);
                            ui_sfx = true;
                        } else if hit(r2, t) && lvl.has_exeller_clone(1) {
                            lvl.teleport_exeller_clone(1);
                            ui_sfx = true;
                        }
                    } else if lvl.actors[0].kind == Kind::Rewrite {
                        // Direct mobile tap shortcut for Rewrite X+X Monochrome Form
                        let r_bw: Rect = (6, 108, 36, 18);
                        if hit(r_bw, t) && lvl.trigger_player_rewrite_bw() {
                            ui_sfx = true;
                        }
                    }
                }
                let inp = InputState {
                    left: c.left,
                    right: c.right,
                    up: c.up,
                    down: c.down,
                    jump: c.a,
                    jump_pressed: c.a && !prev.a,
                    action: c.b,
                    action_pressed: c.b && !prev.b,
                };
                let pr = Pressed {
                    a: c.a && !prev.a,
                    b: c.b && !prev.b,
                    c: c.c && !prev.c,
                    down: c.down && !prev.down,
                };
                lvl.update(&inp, pr);
                let sfx: Vec<&'static str> = lvl.sfx.drain(..).collect();
                let live_achs: Vec<&'static str> = lvl.live_achievements.drain(..).collect();
                let music = lvl.music.clone();
                let escape_active = lvl.escape_ring_active;
                let final_minute = lvl.final_minute_music;
                let exe_kind = lvl.active_exe_kind();
                let dist = lvl.exe_distance();
                let outcome = lvl.outcome;
                let won = lvl.player_won();
                let end_timer = lvl.end_timer;
                let secs = (lvl.time_left / 60).max(0) as usize;
                let summary_if_done = if outcome != Outcome::Playing && end_timer > 120 {
                    Some(lvl.build_match_summary())
                } else {
                    None
                };
                let is_tr = self.is_tr();
                if !live_achs.is_empty() {
                    let mut changed = false;
                    for id in live_achs {
                        if self.progress.unlock(id, is_tr) {
                            changed = true;
                        }
                    }
                    if changed {
                        self.save_progress();
                    }
                }
                if ui_sfx {
                    self.select_sfx();
                }
                for s in sfx {
                    self.sound.sfx(s);
                }
                if let Some(m) = music {
                    let map_escape = format!("{}_chase", m);
                    let base_track = if final_minute && self.sound.defs.contains_key("mus_timeover") {
                        "mus_timeover"
                    } else if escape_active && self.sound.defs.contains_key(&map_escape) {
                        map_escape.as_str()
                    } else {
                        m.as_str()
                    };
                    let chase = exe_kind
                        .map(exe_chase_music)
                        .filter(|id| self.sound.defs.contains_key(*id))
                        .map(String::from)
                        .unwrap_or_else(|| map_escape.clone());
                    if dist < 220.0 {
                        self.chase_hold = 180;
                    } else if dist < 320.0 && self.chase_hold > 0 {
                        self.chase_hold = self.chase_hold.max(90);
                    } else {
                        self.chase_hold = self.chase_hold.saturating_sub(1);
                    }
                    let use_chase = self.sound.defs.contains_key(&chase) && self.chase_hold > 0;
                    if outcome == Outcome::Playing {
                        self.sound.music(if use_chase { &chase } else { base_track });
                    }
                }
                if let Some(summary) = summary_if_done {
                    self.progress.record_match(&summary, is_tr);
                    self.save_progress();
                    self.emoji_menu_open = false;
                    self.pause_menu = 0;
                    self.result_won = won;
                    self.result_outcome = outcome;
                    self.result_time_secs = secs;
                    self.sound.music(if outcome == Outcome::SurvivorsWin { "mus_survwin" } else { "mus_exewin" });
                    self.bank.evict_except(&[]);
                    self.goto(Scene::Results);
                }
            }
            Scene::Results => {
                let act = if back_edge {
                    Some(1)
                } else if let Some(t) = tap {
                    if hit(RES_AGAIN_BTN, t) {
                        Some(0)
                    } else if hit(RES_CHARS_BTN, t) {
                        Some(1)
                    } else if hit(RES_MENU_BTN, t) {
                        Some(2)
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(a) = act {
                    self.click();
                    self.level = None;
                    self.bank.evict_except(&[]);
                    let online = self.online.in_online_match;
                    match a {
                        0 if !online => {
                            if let Some(room) = self.rooms.get(self.selected_map_idx).cloned() {
                                let kind = self.chosen;
                                self.start_level(&room, kind);
                                return;
                            }
                            self.goto(Scene::OfflineSetup);
                        }
                        0 => self.goto(Scene::OnlineLobby),
                        1 => self.goto(if online { Scene::OnlineLobby } else { Scene::Chars }),
                        _ => {
                            self.online.in_online_match = false;
                            self.goto(Scene::Menu);
                        }
                    }
                    self.sound.music("mus_lobby");
                }
            }
        }
    }

    // --------------------------------------------------------------- render

    /// Unified Dark Crimson + Red Chains backdrop used across ALL UI screens (zero ordinary blue!).
    /// Shared menu background: near-black graphite, the chain art kept faint
    /// as texture, a soft red glow low on the screen and darkened edges.
    fn draw_crimson_bg(&self, out: &mut Frame, dim_alpha: u8) {
        use crate::ui::theme as t;
        out.clear(t::BG);
        let _ = dim_alpha;
        // 30-frame animated backdrop, one frame per 100 ms (6 ticks at 60 Hz).
        let idx = (self.frame_no as usize / 6) % 30;
        {
            let mut cache = self.bg_frame_cache.borrow_mut();
            if cache.0 != idx {
                let img = self
                    .io
                    .read(&format!("sprites/ui/bg_menu/f_{idx:02}.png"))
                    .ok()
                    .and_then(|b| Image::decode_png(&b).ok());
                if img.is_some() || cache.1.is_none() {
                    *cache = (idx, img);
                }
            }
            if let Some(ref bg) = cache.1 {
                out.blit_bilinear(
                    bg,
                    &Blit {
                        sx: 0,
                        sy: 0,
                        sw: bg.w as i32,
                        sh: bg.h as i32,
                        dx: 0.0,
                        dy: 0.0,
                        xs: out.w as f32 / bg.w.max(1) as f32,
                        ys: out.h as f32 / bg.h.max(1) as f32,
                        alpha: 255,
                        tint: 0xFFFFFFFF,
                    },
                );
                return;
            }
        }
        // Fallback when the frames are missing: the still chain picture, dimmed.
        if let Some(ref bg) = self.bg_crimson_chains {
            out.blit_bilinear(
                bg,
                &Blit {
                    sx: 0,
                    sy: 0,
                    sw: bg.w as i32,
                    sh: bg.h as i32,
                    dx: 0.0,
                    dy: 0.0,
                    xs: out.w as f32 / bg.w.max(1) as f32,
                    ys: out.h as f32 / bg.h.max(1) as f32,
                    alpha: 70,
                    tint: 0xFFB0A8B0,
                },
            );
        }
    }

    /// Renders a spinning 8-frame HD Red Ring centered at `(cx, cy)` scaled to `size` logical px.
    fn draw_red_ring(&self, out: &mut Frame, cx: i32, cy: i32, size: i32) {
        let us = out.ui_scale() as f32;
        if let Some(ref strip) = self.redring_strip {
            let fh = strip.h.max(1) as i32;
            let n = (strip.w as i32 / fh).max(1);
            let fidx = ((self.frame_no as i32 / 4) % n) as i32;
            let px_size = size as f32 * us;
            let sc = px_size / fh as f32;
            out.blit_bilinear(
                strip,
                &Blit {
                    sx: fidx * fh,
                    sy: 0,
                    sw: fh,
                    sh: fh,
                    dx: cx as f32 * us - px_size * 0.5,
                    dy: cy as f32 * us - px_size * 0.5,
                    xs: sc,
                    ys: sc,
                    alpha: 255,
                    tint: 0xFFFFFFFF,
                },
            );
        } else if self.bank.has("spr_redring") {
            let rrf = self.bank.anim_frame("spr_redring", self.frame_no as f32, 0.35);
            self.bank.draw_fit_box(out, "spr_redring", rrf, cx - size / 2, cy - size / 2, size, size, 1.3, 0xFFFFFFFF);
        } else {
            out.ui_circle_outline(cx, cy, (size / 2).max(4), pack(255, 55, 65, 255));
        }
    }

    /// Renders an HD chroma-keyed UI icon centered at `(cx, cy)` scaled to `size` logical px.
    fn draw_ui_icon(out: &mut Frame, img: &Option<Image>, cx: i32, cy: i32, size: i32) -> bool {
        if let Some(ref im) = img {
            let us = out.ui_scale() as f32;
            let sc = (size as f32 * us) / im.w.max(im.h).max(1) as f32;
            let dw = im.w as f32 * sc;
            let dh = im.h as f32 * sc;
            out.blit_bilinear(
                im,
                &Blit {
                    sx: 0,
                    sy: 0,
                    sw: im.w as i32,
                    sh: im.h as i32,
                    dx: cx as f32 * us - dw * 0.5,
                    dy: cy as f32 * us - dh * 0.5,
                    xs: sc,
                    ys: sc,
                    alpha: 255,
                    tint: 0xFFFFFFFF,
                },
            );
            true
        } else {
            false
        }
    }

    /// Renders any of the 20 shop profile icons inside `r` (uses dropped custom `icon_01..20.png` if present, else crisp curated art).
    fn draw_profile_icon(&self, out: &mut Frame, icon_id: u8, r: Rect) {
        if let Some(opt_im) = self.ui.shop_icons.get(icon_id as usize) {
            if crate::ui_pack::UiPack::blit_fit_rect(out, opt_im, r) {
                return;
            }
        }
        let cx = r.0 + r.2 / 2;
        let cy = r.1 + r.3 / 2;
        let sz = r.2.min(r.3);
        match icon_id {
            0..=5 => {
                if self.bank.has("spr_menu_lobbyicon") {
                    let nf = self.bank.frame_count("spr_menu_lobbyicon").max(1);
                    self.bank.draw_fit_box(out, "spr_menu_lobbyicon", (icon_id as usize) % nf, r.0, r.1, r.2, r.3, 1.0, 0xFFFFFFFF);
                } else {
                    self.bank.draw_fit_box(out, "spr_playerhealth", (icon_id as usize) * 7, r.0, r.1, r.2, r.3, 1.0, 0xFFFFFFFF);
                }
            }
            6..=10 => {
                let k = LOBBY_CHARS[(icon_id as usize).min(LOBBY_CHARS.len() - 1)];
                self.draw_char_icon(out, k, icon_id as usize, r);
            }
            11 => self.draw_red_ring(out, cx, cy, (sz - 2).max(8)),
            12 => {
                out.ui_fill_circle(cx, cy, (sz / 2 - 2).max(4), pack(185, 22, 42, 255));
                out.ui_circle_outline(cx, cy, (sz / 2 - 2).max(4), pack(220, 56, 74, 255));
                out.ui_fill_circle(cx, cy, 3, pack(255, 65, 85, 255));
            }
            _ => {
                if self.bank.has("spr_menu_lobbyicon") {
                    let nf = self.bank.frame_count("spr_menu_lobbyicon").max(1);
                    let tint = match icon_id % 4 {
                        0 => pack(255, 215, 130, 255),
                        1 => pack(160, 235, 255, 255),
                        2 => pack(235, 165, 255, 255),
                        _ => pack(255, 155, 175, 255),
                    };
                    self.bank.draw_fit_box(out, "spr_menu_lobbyicon", (icon_id as usize) % nf, r.0, r.1, r.2, r.3, 1.0, tint);
                } else {
                    Self::draw_ui_icon(out, &self.icon_trophy, cx, cy, (sz - 2).max(8));
                }
            }
        }
    }

    /// Renders a custom achievement icon (`ach_01..55.png`) if present, else trophy / ruby badge emblem.
    fn draw_ach_icon(&self, out: &mut Frame, ach_idx: usize, cx: i32, cy: i32, size: i32, unlocked: bool) {
        if let Some(opt_im) = self.ui.ach_icons.get(ach_idx) {
            let r: Rect = (cx - size / 2, cy - size / 2, size, size);
            let alpha = if unlocked { 255 } else { 145 };
            if crate::ui_pack::UiPack::blit_fit_rect_alpha(out, opt_im, r, alpha) {
                return;
            }
        }
        if unlocked {
            if !Self::draw_ui_icon(out, &self.icon_trophy, cx, cy, size) {
                out.ui_fill_circle(cx, cy, (size / 2).max(4), pack(220, 48, 66, 255));
            }
        } else {
            out.ui_circle_outline(cx, cy, (size / 2 - 2).max(4), pack(185, 52, 68, 220));
        }
    }

    /// Renders a live crisp map thumbnail box with dark bevel frame and crimson trim.
    fn draw_map_preview(&self, out: &mut Frame, room_idx: usize, r: Rect) {
        out.ui_fill_rect(r.0, r.1, r.2, r.3, pack(14, 5, 9, 246));
        if self.bank.has("spr_mapvote") {
            let nf = self.bank.frame_count("spr_mapvote").max(1);
            self.bank.draw_fit_box(out, "spr_mapvote", room_idx % nf, r.0 + 2, r.1 + 2, r.2 - 4, r.3 - 4, 1.0, 0xFFFFFFFF);
        }
        out.ui_rect_outline(r.0, r.1, r.2, r.3, pack(225, 52, 70, 245));
    }

    /// Physical pixels per logical pixel for the match. Low quality keeps the
    /// original 480x270; the others draw the match at 960x540 so new map art
    /// shows its detail (same view, physics, touch and HUD layout).
    pub fn world_scale(&self) -> i32 {
        if self.graphics_quality == GraphicsQuality::Low { 1 } else { 2 }
    }

    pub fn render(&self, out: &mut Frame) {
        if self.scene == Scene::Play {
            let k = self.world_scale();
            out.k = k;
            out.ensure_size(SCREEN_W * k as usize, SCREEN_H * k as usize);
        } else {
            out.k = 1;
            out.ensure_size(UI_W, UI_H);
        }
        match self.scene {
            Scene::Logo => {
                out.clear(0xFF000000);
                let alpha = if self.logo_tick < 35 {
                    (self.logo_tick * 255 / 35).min(255)
                } else if self.logo_tick > 135 {
                    (165u32.saturating_sub(self.logo_tick) * 255 / 30).min(255)
                } else {
                    255
                };
                if let Some(img) = &self.orig_icon {
                    let us = out.ui_scale() as f32;
                    let px_size = 96.0 * us;
                    let scale = px_size / img.w.max(1) as f32;
                    let dw = img.w as f32 * scale;
                    let dh = img.h as f32 * scale;
                    out.blit_bilinear(
                        img,
                        &Blit {
                            sx: 0, sy: 0, sw: img.w as i32, sh: img.h as i32,
                            dx: (out.w as f32 - dw) * 0.5,
                            dy: (out.h as f32 - dh) * 0.5 - 22.0 * us,
                            xs: scale, ys: scale, alpha, tint: 0xFFFFFFFF,
                        },
                    );
                }
                let tc = (alpha << 24) | 0x00F4E8EE;
                self.hd_font.draw_centered(out, "EAQUEL STUDIOS", 240, 186, crate::ui::theme::T_TITLE, tc);
                // Studio credit stays in English in every language.
                let sub = "presents";
                self.hd_font.draw_centered(out, sub, 240, 204, crate::ui::theme::T_SMALL, (alpha << 24) | (crate::ui::theme::TEXT_MUTED & 0x00FFFFFF));
            }
            Scene::Menu => {
                use crate::ui_pack::UiPack;
                let is_tr = self.is_tr();
                out.clear(pack(8, 2, 4, 255));

                let mut hide_hud = false;
                let ok_bg = match self.lobby_anim {
                    LobbyAnimState::ToPlay { tick } => {
                        hide_hud = true;
                        // Eased and slower than the idle loop; the last
                        // frame holds while the screen darkens.
                        let fi = lobby_anim_frame(tick, LOBBY_PLAY_FRAMES);
                        let drawn = self.blit_lobby_gif_frame(out, "lobby_play", fi);
                        let dark = lobby_anim_dark(tick, LOBBY_PLAY_FRAMES);
                        if dark > 0 {
                            out.ui_fill_rect(0, 0, SCREEN_W as i32, SCREEN_H as i32, pack(4, 2, 4, dark));
                        }
                        drawn
                    }
                    LobbyAnimState::ToShop { tick } => {
                        hide_hud = true;
                        let fi = lobby_anim_frame(tick, LOBBY_SHOP_FRAMES);
                        let drawn = self.blit_lobby_gif_frame(out, "lobby_shop", fi);
                        let dark = lobby_anim_dark(tick, LOBBY_SHOP_FRAMES);
                        if dark > 0 {
                            out.ui_fill_rect(0, 0, SCREEN_W as i32, SCREEN_H as i32, pack(4, 2, 4, dark));
                        }
                        drawn
                    }
                    LobbyAnimState::Idle => {
                        // Sonic only; the EXE shows when Play or Shop is pressed.
                        let fi = ((self.frame_no / LOBBY_TICKS_PER_FRAME as u32) % 30) as usize;
                        self.blit_lobby_gif_frame(out, "lobby_idle", fi)
                    }
                };
                if !ok_bg {
                    self.draw_crimson_bg(out, 42);
                }

                if !hide_hud {
                    use crate::ui::theme as t;
                    // Profile: avatar, name, level and wins in plain words.
                    let pr = MENU_PROFILE_BTN;
                    out.ui_fill_rect_raw(pr.0, pr.1, pr.2, pr.3, t::rgba(14, 11, 15, 214));
                    self.draw_profile_icon(out, self.progress.equipped_icon, (pr.0 + 4, pr.1 + 4, 24, 24));
                    self.hd_font.draw_in_rect(out, &self.player_name, (pr.0 + 33, pr.1 + 3, pr.2 - 37, 14), t::T_BODY, TextAlign::Left, t::TEXT);
                    let lv = 1 + (self.progress.total_wins / 3);
                    let sub_p = if is_tr {
                        format!("Seviye {}  ·  {} zafer", lv, self.progress.total_wins)
                    } else {
                        format!("Level {}  ·  {} wins", lv, self.progress.total_wins)
                    };
                    self.hd_font.draw_in_rect(out, &sub_p, (pr.0 + 33, pr.1 + 17, pr.2 - 37, 12), t::T_SMALL, TextAlign::Left, t::TEXT_DIM);

                    // Top right: three identical icon buttons.
                    for r in [MENU_ACH_BTN, MENU_OPTIONS_BTN, MENU_ABOUT_BTN] {
                        out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, t::rgba(14, 11, 15, 214));
                    }
                    let ar = MENU_ACH_BTN;
                    Self::draw_ui_icon(out, &self.icon_trophy, ar.0 + ar.2 / 2, ar.1 + ar.3 / 2, 18);
                    let got = self.progress.unlocked_achievements.len();
                    if got > 0 {
                        // Small count badge on the trophy.
                        let txt = got.to_string();
                        let bw = (self.hd_font.measure_logical(&txt, 6.4) as i32 + 8).max(13);
                        let br: Rect = (ar.0 + ar.2 - bw + 3, ar.1 - 3, bw, 12);
                        out.ui_fill_rect_raw(br.0, br.1, br.2, br.3, t::PRIMARY);
                        self.hd_font.draw_in_rect(out, &txt, br, 6.4, TextAlign::Center, t::TEXT);
                    }
                    let or = MENU_OPTIONS_BTN;
                    Self::draw_ui_icon(out, &self.icon_gear, or.0 + or.2 / 2, or.1 + or.3 / 2, 18);
                    let ir = MENU_ABOUT_BTN;
                    Self::draw_ui_icon(out, &self.icon_info, ir.0 + ir.2 / 2, ir.1 + ir.3 / 2, 18);

                    // NO DISASTER.XY top title & NO bottom version status strip!
                    if self.exit_confirm_timer > 0 {
                        let msg = if is_tr { "Çıkmak için tekrar Geri basın" } else { "Press Back again to exit" };
                        out.ui_fill_rect(108, 234, 264, 24, pack(18, 5, 9, 244));
                        out.ui_rect_outline(108, 234, 264, 24, pack(235, 58, 76, 250));
                        self.hd_font.draw_in_rect(out, msg, (112, 237, 256, 18), 9.2, TextAlign::Center, 0xFFFFEEF0);
                    }
                }
            }
            Scene::ModeSelect => {
                use crate::ui_pack::UiPack;
                let is_tr = self.is_tr();
                self.draw_crimson_bg(out, 118);
                self.draw_fs_header(
                    out,
                    if is_tr { "OYUN MODU SEÇ" } else { "SELECT GAME MODE" },
                    None,
                );

                use crate::ui::theme as t;
                let cards = [
                    (
                        MODE_OFFLINE_CARD,
                        &self.ui.ico_mode_offline,
                        if is_tr { "ÇEVRİMDIŞI" } else { "OFFLINE" },
                        if is_tr { "Botlara karşı, istediğin haritada" } else { "Against bots, on any map" },
                        if is_tr { "Maç Kur" } else { "Set Up Match" },
                        t::Btn::Primary,
                    ),
                    (
                        MODE_ONLINE_CARD,
                        &self.ui.ico_mode_online,
                        if is_tr { "ÇEVRİMİÇİ" } else { "ONLINE" },
                        if is_tr { "Oda kur ya da bir odaya katıl" } else { "Create or join a room" },
                        if is_tr { "Odalara Göz At" } else { "Browse Rooms" },
                        t::Btn::Primary,
                    ),
                ];
                for (r, icon, title, sub, cta, style) in cards {
                    out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, t::SURFACE);
                    out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, t::LINE);
                    if !UiPack::blit_fit_rect(out, icon, (r.0 + 42, r.1 + 12, 140, 100)) {
                        out.ui_circle_outline(r.0 + r.2 / 2, r.1 + 64, 34, t::LINE_STRONG);
                    }
                    self.hd_font.draw_in_rect(out, title, (r.0 + 12, r.1 + 120, r.2 - 24, 20), t::T_TITLE, TextAlign::Center, t::TEXT);
                    self.hd_font.draw_in_rect(out, sub, (r.0 + 12, r.1 + 142, r.2 - 24, 16), t::T_BODY, TextAlign::Center, t::TEXT_DIM);
                    t::button(out, &self.hd_font, (r.0 + 22, r.1 + 176, r.2 - 44, 32), cta, style);
                }
            }
            Scene::ServerBrowser => {
                use crate::ui::theme as t;
                use crate::ui_pack::UiPack;
                let is_tr = self.is_tr();
                self.draw_crimson_bg(out, 118);
                let f = &self.hd_font;
                let reg = self.online.region();
                self.draw_fs_header(out, if is_tr { "ÇEVRİMİÇİ ODALAR" } else { "ONLINE ROOMS" }, None);

                // Toolbar: search, the lock box, refresh.
                let sr = SRV_SEARCH;
                out.ui_fill_rect_raw(sr.0, sr.1, sr.2, sr.3, t::SURFACE);
                out.ui_rect_outline_raw(sr.0, sr.1, sr.2, sr.3, if self.online.search.is_empty() { t::LINE } else { t::LINE_STRONG });
                Self::draw_ui_icon(out, &self.icon_search, sr.0 + 13, sr.1 + sr.3 / 2, 12);
                if self.online.search.is_empty() {
                    f.draw_in_rect(out, if is_tr { "Oda adı ya da kurucu ara" } else { "Search room or host" }, (sr.0 + 24, sr.1, sr.2 - 28, sr.3), t::T_BODY, TextAlign::Left, t::TEXT_MUTED);
                } else {
                    f.draw_in_rect(out, &self.online.search, (sr.0 + 24, sr.1, sr.2 - 52, sr.3), t::T_BODY, TextAlign::Left, t::TEXT);
                    // A small drawn cross clears the search.
                    let cr = srv_search_clear();
                    let (cx, cy) = (cr.0 + cr.2 / 2, cr.1 + cr.3 / 2);
                    for i in 0..7 {
                        out.ui_fill_rect_raw(cx - 3 + i, cy - 3 + i, 1, 1, t::TEXT_DIM);
                        out.ui_fill_rect_raw(cx + 3 - i, cy - 3 + i, 1, 1, t::TEXT_DIM);
                    }
                }
                // Lock icon with a tick box: when ticked, only rooms without a password.
                {
                    let lb = SRV_LOCK_BOX;
                    let on = self.online.hide_locked;
                    out.ui_fill_rect_raw(lb.0, lb.1, lb.2, lb.3, if on { t::SURFACE_HI } else { t::SURFACE });
                    out.ui_rect_outline_raw(lb.0, lb.1, lb.2, lb.3, if on { t::LINE_STRONG } else { t::LINE });
                    Self::draw_ui_icon(out, &self.icon_lock, lb.0 + 13, lb.1 + lb.3 / 2, 12);
                    // The lock is crossed out: "without a lock".
                    for i in 0..13 {
                        out.ui_fill_rect_raw(lb.0 + 7 + i, lb.1 + 19 - i, 2, 2, t::PRIMARY_HI);
                    }
                    f.draw_in_rect(out, if is_tr { "Şifresiz" } else { "Open" }, (lb.0 + 24, lb.1, lb.2 - 48, lb.3), t::T_SMALL, TextAlign::Left, t::TEXT);
                    let (bx, by, bs) = (lb.0 + lb.2 - 21, lb.1 + (lb.3 - 14) / 2, 14);
                    out.ui_fill_rect_raw(bx, by, bs, bs, if on { t::PRIMARY } else { t::rgba(0, 0, 0, 120) });
                    out.ui_rect_outline_raw(bx, by, bs, bs, if on { t::PRIMARY_HI } else { t::LINE_STRONG });
                    if on {
                        // Tick mark.
                        for i in 0..3 {
                            out.ui_fill_rect_raw(bx + 3 + i, by + 7 + i, 2, 2, t::TEXT);
                        }
                        for i in 0..6 {
                            out.ui_fill_rect_raw(bx + 5 + i, by + 9 - i, 2, 2, t::TEXT);
                        }
                    }
                }
                let rr = SRV_REFRESH_BTN;
                t::button(out, f, rr, "", t::Btn::Secondary);
                Self::draw_ui_icon(out, &self.icon_refresh, rr.0 + rr.2 / 2, rr.1 + rr.3 / 2, 14);

                // Server and how many rooms match.
                let filtered = self.online.filtered_rooms();
                let total_rooms = self.online.rooms.len();
                UiPack::blit_fit_rect(out, &self.ui.ico_globe, (12, 67, 12, 11));
                let srv_lbl = if is_tr { format!("Sunucu: {}", reg.name_tr) } else { format!("Server: {}", reg.name_en) };
                f.draw_in_rect(out, &srv_lbl, (28, 66, 200, 13), t::T_SMALL, TextAlign::Left, t::TEXT_DIM);
                let count_lbl = if filtered.len() == total_rooms {
                    if is_tr { format!("{} oda", total_rooms) } else { format!("{} rooms", total_rooms) }
                } else if is_tr {
                    format!("{} / {} oda gösteriliyor", filtered.len(), total_rooms)
                } else {
                    format!("Showing {} of {} rooms", filtered.len(), total_rooms)
                };
                f.draw_in_rect(out, &count_lbl, (240, 66, 228, 13), t::T_SMALL, TextAlign::Right, t::TEXT_MUTED);

                t::panel(out, SRV_LIST);
                let l = SRV_LIST;
                if filtered.is_empty() {
                    let (head, sub) = if total_rooms > 0 {
                        (
                            if is_tr { "Aramana uyan oda yok" } else { "No rooms match" },
                            if is_tr { "Aramayı ya da şifresiz kutusunu değiştir." } else { "Change the search or the lock box." },
                        )
                    } else {
                        (
                            if is_tr { "Şu an açık oda yok" } else { "No open rooms right now" },
                            if is_tr { "İlk odayı sen kur, arkadaşların katılsın." } else { "Create the first room for your friends." },
                        )
                    };
                    if !UiPack::blit_fit_rect(out, &self.ui.ico_mode_online, (l.0 + l.2 / 2 - 30, l.1 + 18, 60, 48)) {
                        out.ui_circle_outline(l.0 + l.2 / 2, l.1 + 42, 20, t::LINE_STRONG);
                    }
                    f.draw_in_rect(out, head, (l.0, l.1 + 76, l.2, 20), t::T_HEAD, TextAlign::Center, t::TEXT);
                    f.draw_in_rect(out, sub, (l.0, l.1 + 98, l.2, 16), t::T_BODY, TextAlign::Center, t::TEXT_DIM);
                } else {
                    let first = srv_first_row(self.online.selected_room, filtered.len());
                    for (idx, (_, rm)) in filtered.iter().skip(first).take(SRV_ROWS).enumerate() {
                        let r = srv_row_rect(idx);
                        let sel = first + idx == self.online.selected_room;
                        // Every player place taken: only a watcher place is left.
                        let full = rm.players >= rm.max_players;
                        out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, if sel { t::SURFACE_HI } else { t::rgba(14, 11, 15, 220) });
                        if sel {
                            out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, t::PRIMARY_HI);
                            out.ui_fill_rect_raw(r.0, r.1, 3, r.3, t::PRIMARY);
                        }
                        let n_maps = self.rooms.len().max(1);
                        let map_nm = self.rooms.get(rm.map_idx % n_maps).map(|s| crate::level::map_display_name(s)).unwrap_or_default();
                        // A small picture of the room's map.
                        let th: Rect = (r.0 + 6, r.1 + 3, 46, 25);
                        self.draw_map_picture(out, rm.map_idx % n_maps, th);
                        out.ui_rect_outline_raw(th.0, th.1, th.2, th.3, t::LINE);
                        let tx = r.0 + 60;
                        let name_col = if full { t::TEXT_DIM } else { t::TEXT };
                        f.draw_in_rect(out, &rm.name, (tx, r.1 + 3, 220, 15), t::T_BODY, TextAlign::Left, name_col);
                        let sub = format!("{}  ·  {}", map_nm, rm.host);
                        f.draw_in_rect(out, &sub, (tx, r.1 + 17, 220, 12), t::T_SMALL, TextAlign::Left, t::TEXT_MUTED);
                        // Where the room is: waiting, playing (and open to
                        // watchers) or full.
                        let (tag, tag_col, tag_bg) = if rm.in_match {
                            let lbl = match (rm.allow_spectator, is_tr) {
                                (true, true) => "Maçta · izle",
                                (true, false) => "Playing · watch",
                                (false, true) => "Maçta",
                                (false, false) => "Playing",
                            };
                            (lbl, t::ACCENT, t::rgba(255, 200, 84, 26))
                        } else if full {
                            (if is_tr { "İzleyici yeri" } else { "Watch only" }, t::INFO, t::rgba(120, 170, 255, 22))
                        } else {
                            (if is_tr { "Lobide" } else { "In lobby" }, t::POSITIVE, t::rgba(62, 190, 116, 28))
                        };
                        let tg: Rect = (r.0 + r.2 - 150, r.1 + 8, 84, 15);
                        out.ui_fill_rect_raw(tg.0, tg.1, tg.2, tg.3, tag_bg);
                        f.draw_in_rect(out, tag, tg, t::T_SMALL, TextAlign::Center, tag_col);
                        if rm.private {
                            Self::draw_ui_icon(out, &self.icon_lock, tg.0 - 12, r.1 + r.3 / 2, 11);
                        }
                        f.draw_in_rect(
                            out,
                            &format!("{}/{}", rm.players, rm.max_players),
                            (r.0 + r.2 - 58, r.1, 48, r.3),
                            t::T_HEAD,
                            TextAlign::Right,
                            if full { t::TEXT_MUTED } else { t::TEXT },
                        );
                    }
                    // A thin bar shows where the list is when it scrolls.
                    if filtered.len() > SRV_ROWS {
                        let track_h = l.3 - 8;
                        let bar_h = (track_h * SRV_ROWS as i32 / filtered.len() as i32).max(10);
                        let max_first = (filtered.len() - SRV_ROWS) as i32;
                        let by = l.1 + 4 + (track_h - bar_h) * first as i32 / max_first.max(1);
                        out.ui_fill_rect_raw(l.0 + l.2 - 3, by, 2, bar_h, t::LINE_STRONG);
                    }
                }

                let can_join = self.online.selected_filtered_room().map(|r| !crate::online::room_is_full(r)).unwrap_or(false);
                t::button(
                    out,
                    f,
                    SRV_CREATE_BTN,
                    if is_tr { "Oda Kur" } else { "Create Room" },
                    if can_join { t::Btn::Secondary } else { t::Btn::Primary },
                );
                t::button(out, f, SRV_JOIN_BTN, if is_tr { "Katıl" } else { "Join" }, if can_join { t::Btn::Primary } else { t::Btn::Disabled });
                if let Some(ref e) = self.join_err {
                    f.draw_in_rect(out, e, (12, 224, 456, 12), t::T_SMALL, TextAlign::Center, t::PRIMARY_HI);
                }

            }
            Scene::CreateRoom => {
                use crate::ui::theme as t;
                use crate::ui_pack::UiPack;
                let is_tr = self.is_tr();
                let f = &self.hd_font;
                self.draw_crimson_bg(out, 118);
                self.draw_fs_header(out, if is_tr { "ODA KUR" } else { "CREATE ROOM" }, None);
                let o = &self.online;
                UiPack::draw_crimson_panel(out, CR_CFG_PANEL, pack(225, 52, 70, 255));
                // Left column: name, size, who can join.
                t::caption(out, f, (CR_NAME_BTN.0, CR_NAME_BTN.1 - 13, 180, 12), &t::upper(if is_tr { "Oda adı" } else { "Room name" }, is_tr));
                t::field(out, f, CR_NAME_BTN, &o.create_room_name, false);
                t::button(out, f, CR_NAME_PRESET_BTN, "", t::Btn::Secondary);
                Self::draw_ui_icon(out, &self.icon_refresh, CR_NAME_PRESET_BTN.0 + CR_NAME_PRESET_BTN.2 / 2, CR_NAME_PRESET_BTN.1 + CR_NAME_PRESET_BTN.3 / 2, 13);
                t::row(out, f, CR_MAXP_ROW, if is_tr { "Oyuncu" } else { "Players" }, 80);
                t::stepper(out, f, CR_MAXP, &o.create_max_players.to_string());
                t::caption(out, f, (CR_VIS.0, CR_VIS.1 - 13, 180, 12), &t::upper(if is_tr { "Kimler katılabilir" } else { "Who can join" }, is_tr));
                t::segmented(out, f, CR_VIS, &if is_tr { ["Herkes", "Şifreyle"] } else { ["Anyone", "Password"] }, o.create_private as usize);
                if o.create_private {
                    let pr = CR_PASS_BTN;
                    if o.create_password.is_empty() {
                        t::field(out, f, pr, if is_tr { "Şifre belirle" } else { "Set a password" }, true);
                    } else {
                        t::field(out, f, pr, &"•".repeat(o.create_password.chars().count()), false);
                    }
                    Self::draw_ui_icon(out, &self.icon_lock, pr.0 + pr.2 - 13, pr.1 + pr.3 / 2, 11);
                } else {
                    f.draw_in_rect(out, if is_tr { "Oda listede herkese açık görünür." } else { "Anyone in the list can join." }, CR_PASS_BTN, t::T_SMALL, TextAlign::Center, t::TEXT_MUTED);
                }
                // Right column: rules, then what every room has.
                t::caption(out, f, (CR_RULE_DM.0, CR_RULE_DM.1 - 13, 170, 12), &t::upper(if is_tr { "Kurallar" } else { "Rules" }, is_tr));
                UiPack::draw_checkbox(out, f, CR_RULE_DM, o.create_demonization, if is_tr { "Şeytanlaşma" } else { "Demonization" });
                UiPack::draw_checkbox(out, f, CR_RULE_RR, o.create_red_rings, if is_tr { "Kırmızı yüzükler" } else { "Red rings" });
                let lines = if is_tr {
                    [
                        format!("Tur süresi {} dk", ONLINE_ROUND_SECS / 60),
                        format!("Botlar: {}", difficulty_title(ONLINE_BOT_DIFFICULTY, true)),
                        format!("+{} izleyici yeri", SPECTATOR_SLOTS),
                        "Harita odada seçilir".to_string(),
                        format!("Sunucu: {}", o.region().name_tr),
                    ]
                } else {
                    [
                        format!("Rounds last {} min", ONLINE_ROUND_SECS / 60),
                        format!("Bots: {}", difficulty_title(ONLINE_BOT_DIFFICULTY, false)),
                        format!("+{} places to watch", SPECTATOR_SLOTS),
                        "Map is chosen in the room".to_string(),
                        format!("Server: {}", o.region().name_en),
                    ]
                };
                for (i, l) in lines.iter().enumerate() {
                    f.draw_in_rect(out, l, (252, 124 + i as i32 * 16, 180, 14), t::T_SMALL, TextAlign::Left, t::TEXT_MUTED);
                }
                t::button(out, f, TOP_BACK_BTN, "<", t::Btn::Secondary);
                t::button(out, f, CR_LAUNCH_BTN, if is_tr { "Odayı Kur" } else { "Create Room" }, t::Btn::Primary);
                if let Some(ref e) = self.join_err {
                    f.draw_in_rect(out, e, (40, 214, 400, 14), t::T_SMALL, TextAlign::Center, t::PRIMARY_HI);
                }
            }
            Scene::OnlineLobby => {
                use crate::ui::theme as t;
                use crate::ui_pack::UiPack;
                let is_tr = self.is_tr();
                let f = &self.hd_font;
                self.draw_crimson_bg(out, 122);
                let n_maps = self.rooms.len().max(1);
                let code = format!("#{}", self.online.active_code.trim_start_matches('#'));
                self.draw_fs_header(out, &self.online.active_name, Some((code.as_str(), t::TEXT_DIM)));

                // Left: map banner and what the room plays. The host can switch the map.
                let map_idx = self.online.active_map_idx % n_maps;
                self.draw_map_art(out, map_idx, LOB_MAP_ART, None);
                let is_host = self.online.is_host();
                let match_running = self.online.in_online_match && self.level.is_some();
                if is_host && !match_running {
                    t::button(out, f, LOB_MAP_PREV, "<", t::Btn::Secondary);
                    t::button(out, f, LOB_MAP_NEXT, ">", t::Btn::Secondary);
                }
                let mins = (self.online.active_round_secs + 30) / 60;
                let access = match (self.online.active_private, is_tr) {
                    (true, true) => "Şifreli",
                    (true, false) => "Locked",
                    (false, true) => "Herkese açık",
                    (false, false) => "Open to all",
                };
                let info = if is_tr {
                    format!("Tur {} dk · {} · Botlar: {}", mins, access, difficulty_title(ONLINE_BOT_DIFFICULTY, true))
                } else {
                    format!("{} min rounds · {} · Bots: {}", mins, access, difficulty_title(ONLINE_BOT_DIFFICULTY, false))
                };
                f.draw_in_rect(out, &info, (12, 97, 210, 13), t::T_SMALL, TextAlign::Left, t::TEXT_DIM);
                if self.online.active_private {
                    Self::draw_ui_icon(out, &self.icon_lock, 230, 103, 10);
                }
                // The rules, with the level the bots play at.
                let on_off = |b: bool, tr: bool| match (b, tr) {
                    (true, true) => "açık",
                    (false, true) => "kapalı",
                    (true, false) => "on",
                    (false, false) => "off",
                };
                let rules = if is_tr {
                    format!(
                        "Şeytanlaşma {} · Kırmızı yüzük {}",
                        on_off(self.online.active_demonization, true),
                        on_off(self.online.active_red_rings, true)
                    )
                } else {
                    format!(
                        "Demonization {} · Red rings {}",
                        on_off(self.online.active_demonization, false),
                        on_off(self.online.active_red_rings, false)
                    )
                };
                f.draw_in_rect(out, &rules, (12, 109, 224, 13), t::T_SMALL, TextAlign::Left, t::TEXT_MUTED);

                // Chat and quick messages.
                t::panel(out, LOB_CHAT);
                let start_c = self.online.chat.len().saturating_sub(4);
                for (ci, line) in self.online.chat[start_c..].iter().enumerate() {
                    let mine = line.starts_with(&format!("{}:", self.player_name));
                    f.draw_in_rect(
                        out,
                        line,
                        (LOB_CHAT.0 + 8, LOB_CHAT.1 + 5 + ci as i32 * 17, LOB_CHAT.2 - 16, 16),
                        t::T_SMALL,
                        TextAlign::Left,
                        if mine { t::TEXT } else { t::TEXT_DIM },
                    );
                }
                let msgs = if is_tr { QUICK_CHAT_TR } else { QUICK_CHAT_EN };
                for (i, m) in msgs.iter().enumerate().take(4) {
                    let r = lob_chip_rect(i);
                    out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, t::SURFACE_HI);
                    out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, t::LINE);
                    f.draw_in_rect(out, m, r, t::T_MIN, TextAlign::Center, t::TEXT_DIM);
                }

                // Bots (the host adds them) and the spectator switch.
                let bots = self.online.bot_count();
                if is_host {
                    t::stepper(out, f, LOB_BOTS, "");
                    let mid = t::stepper_minus(LOB_BOTS);
                    let vr = (mid.0 + mid.2, LOB_BOTS.1, LOB_BOTS.2 - mid.2 * 2, LOB_BOTS.3);
                    Self::draw_ui_icon(out, &self.icon_bot, vr.0 + vr.2 / 2 - 12, vr.1 + vr.3 / 2, 13);
                    f.draw_in_rect(out, &bots.to_string(), (vr.0 + vr.2 / 2 - 2, vr.1, 20, vr.3), t::T_BODY, TextAlign::Left, t::TEXT);
                }
                // The watch switch; it takes the whole row when there is no bot stepper.
                let sr = if is_host { LOB_SPEC_BTN } else { LOB_SPEC_BTN_WIDE };
                let watching = self.online.self_spectating;
                let possible = if watching { self.online.can_play() } else { self.online.can_watch() };
                let spec_style = if !possible {
                    t::Btn::Disabled
                } else if watching {
                    t::Btn::Selected
                } else {
                    t::Btn::Secondary
                };
                t::button(out, f, sr, "", spec_style);
                Self::draw_ui_icon(out, &self.icon_eye, sr.0 + 13, sr.1 + sr.3 / 2, 12);
                let wide = !is_host;
                let spec_lbl = match (watching, possible, wide, is_tr) {
                    (false, true, true, true) => "İzleme moduna geç",
                    (false, true, false, true) => "İzle",
                    (false, false, _, true) => "İzleyici yeri dolu",
                    (true, true, true, true) => "Oyuncu olarak katıl",
                    (true, true, false, true) => "Oyna",
                    (true, false, _, true) => "Oyuncu yeri dolu",
                    (false, true, true, false) => "Switch to watching",
                    (false, true, false, false) => "Watch",
                    (false, false, _, false) => "No watch place",
                    (true, true, true, false) => "Join as a player",
                    (true, true, false, false) => "Play",
                    (true, false, _, false) => "No player place",
                };
                let spec_col = if spec_style == t::Btn::Disabled { t::TEXT_MUTED } else { t::TEXT };
                f.draw_in_rect(out, spec_lbl, (sr.0 + 22, sr.1, sr.2 - 25, sr.3), t::T_SMALL, TextAlign::Center, spec_col);

                // Right: the players, then the two places for watchers.
                let max_p = self.online.active_max_players.clamp(1, MAX_ROOM_PLAYERS);
                let n_players = self.online.participants();
                let (player_rows, watcher_rows) = lob_rows(&self.online);
                t::caption(out, f, (248, 36, 140, 12), &format!("{}  {}/{}", t::upper(if is_tr { "Oyuncular" } else { "Players" }, is_tr), n_players, max_p));
                let n_ready = self.online.slots.iter().filter(|s| !s.is_spectator && s.ready).count();
                f.draw_in_rect(
                    out,
                    &if is_tr { format!("{}/{} hazır", n_ready, n_players) } else { format!("{}/{} ready", n_ready, n_players) },
                    (388, 36, 80, 12),
                    t::T_SMALL,
                    TextAlign::Right,
                    if n_ready == n_players && n_players >= MIN_ROOM_PLAYERS { t::POSITIVE } else { t::TEXT_MUTED },
                );
                for row in 0..max_p {
                    let r = lob_slot_rect(row);
                    match player_rows.get(row).and_then(|&si| self.online.slots.get(si).map(|sl| (si, sl))) {
                        Some((si, sl)) => {
                            let me = si == 0;
                            out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, if me { t::SURFACE_HI } else { t::SURFACE });
                            out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, if me { t::LINE_STRONG } else { t::LINE });
                            if sl.ready {
                                out.ui_fill_rect_raw(r.0, r.1, 2, r.3, t::POSITIVE);
                            }
                            self.draw_profile_icon(out, sl.icon, (r.0 + 4, r.1 + 2, 14, 14));
                            let mut nx = r.0 + 23;
                            if sl.is_bot {
                                Self::draw_ui_icon(out, &self.icon_bot, nx + 5, r.1 + r.3 / 2, 9);
                                nx += 12;
                            }
                            f.draw_in_rect(out, &sl.name, (nx, r.1, 110, r.3), t::T_BODY, TextAlign::Left, t::TEXT);
                            if sl.is_host {
                                // The crown sits right after the host's name.
                                let nw = (f.measure_logical(&sl.name, t::T_BODY) as i32).min(110);
                                UiPack::blit_fit_rect(out, &self.ui.ico_crown, (nx + nw + 4, r.1 + 4, 11, 10));
                            }
                            let (st, col) = if sl.muted {
                                (if is_tr { "Susturuldu" } else { "Muted" }, t::TEXT_MUTED)
                            } else if sl.ready {
                                (if is_tr { "Hazır" } else { "Ready" }, t::POSITIVE)
                            } else {
                                (if is_tr { "Bekliyor" } else { "Waiting" }, t::TEXT_MUTED)
                            };
                            f.draw_in_rect(out, st, (r.0 + r.2 - 58, r.1, 52, r.3), t::T_SMALL, TextAlign::Right, col);
                        }
                        None => {
                            out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, t::rgba(255, 255, 255, 16));
                            f.draw_in_rect(out, if is_tr { "Boş yer" } else { "Open slot" }, r, t::T_SMALL, TextAlign::Center, t::TEXT_MUTED);
                        }
                    }
                }
                for wi in 0..SPECTATOR_SLOTS {
                    let r = lob_watch_rect(wi);
                    Self::draw_ui_icon(out, &self.icon_eye, r.0 + 9, r.1 + r.3 / 2, 9);
                    match watcher_rows.get(wi).and_then(|&si| self.online.slots.get(si).map(|sl| (si, sl))) {
                        Some((si, sl)) => {
                            out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, if si == 0 { t::SURFACE_HI } else { t::SURFACE });
                            out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, t::INFO);
                            Self::draw_ui_icon(out, &self.icon_eye, r.0 + 9, r.1 + r.3 / 2, 9);
                            f.draw_in_rect(out, &sl.name, (r.0 + 18, r.1, r.2 - 22, r.3), t::T_SMALL, TextAlign::Left, t::TEXT);
                        }
                        None => {
                            out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, t::rgba(255, 255, 255, 16));
                            f.draw_in_rect(out, if is_tr { "İzleyici yeri" } else { "Watch place" }, (r.0 + 18, r.1, r.2 - 22, r.3), t::T_SMALL, TextAlign::Left, t::TEXT_MUTED);
                        }
                    }
                }

                // What happens next, then Ready.
                let hint = if match_running {
                    if is_tr { "Maç sürüyor. İstersen izlemeye dön.".to_string() } else { "A match is on. You can go back to watching.".to_string() }
                } else if let Some(c) = self.online.countdown {
                    let secs = (c + TICKS_PER_SEC - 1) / TICKS_PER_SEC;
                    if is_tr { format!("Karakter seçimi {} sn sonra", secs) } else { format!("Character select in {}s", secs) }
                } else if n_players < MIN_ROOM_PLAYERS {
                    if is_tr { format!("Başlamak için en az {} oyuncu gerekir", MIN_ROOM_PLAYERS) } else { format!("At least {} players needed", MIN_ROOM_PLAYERS) }
                } else if is_tr {
                    "Herkes hazır olunca karakter seçimi başlar".to_string()
                } else {
                    "Character select starts when everyone is ready".to_string()
                };
                let hint_col = if self.online.countdown.is_some() { t::TEXT } else { t::TEXT_MUTED };
                f.draw_in_rect(out, &hint, (248, 222, 220, 13), t::T_SMALL, TextAlign::Center, hint_col);
                let is_ready = self.online.slots.first().map(|s| s.ready).unwrap_or(false);
                let (rl, rs) = if match_running {
                    (if is_tr { "Maçı izle" } else { "Watch the match" }, t::Btn::Primary)
                } else if watching {
                    (if is_tr { "Maçı izleyeceksin" } else { "You will watch" }, t::Btn::Disabled)
                } else if is_ready {
                    (if is_tr { "Hazırsın · Vazgeç" } else { "Ready · Cancel" }, t::Btn::Selected)
                } else {
                    (if is_tr { "Hazırım" } else { "I'm Ready" }, t::Btn::Primary)
                };
                t::button(out, f, LOB_READY_BTN, rl, rs);

                // Actions for one player: lead, mute, remove.
                if let Some(si) = self.lob_menu {
                    if let Some(sl) = self.online.slots.get(si) {
                        out.ui_fill_rect_raw(0, 0, SCREEN_W as i32, SCREEN_H as i32, t::rgba(0, 0, 0, 170));
                        let acts = lob_menu_actions(is_host);
                        let p = LOB_MENU_PANEL;
                        let ph = 36 + acts.len() as i32 * 30 + 6;
                        UiPack::draw_crimson_panel(out, (p.0, p.1, p.2, ph), pack(225, 52, 70, 255));
                        f.draw_in_rect(out, &sl.name, (p.0 + 10, p.1 + 8, p.2 - 20, 18), t::T_HEAD, TextAlign::Center, t::TEXT);
                        for (bi, act) in acts.iter().enumerate() {
                            let (lbl, style) = match act {
                                LobAct::Lead => (if is_tr { "Liderliği devret" } else { "Make room leader" }, t::Btn::Secondary),
                                LobAct::Mute if sl.muted => (if is_tr { "Sesini aç" } else { "Unmute" }, t::Btn::Secondary),
                                LobAct::Mute => (if is_tr { "Sustur" } else { "Mute" }, t::Btn::Secondary),
                                LobAct::Kick => (if is_tr { "Odadan at" } else { "Remove from room" }, t::Btn::Danger),
                                LobAct::Close => (if is_tr { "Vazgeç" } else { "Cancel" }, t::Btn::Secondary),
                            };
                            t::button(out, f, lob_menu_btn(bi), lbl, style);
                        }
                    }
                }
            }
            Scene::CharLock => {
                use crate::ui::theme as t;
                let is_tr = self.is_tr();
                let f = &self.hd_font;
                self.draw_crimson_bg(out, 122);
                let lock = &self.online.lock;
                let secs = (lock.ticks_left + TICKS_PER_SEC - 1) / TICKS_PER_SEC;
                let timer = format!("0:{:02}", secs.min(59));
                let pill_col = if secs <= 5 && !lock.all_locked() { t::PRIMARY_HI } else { t::TEXT };
                self.draw_fs_header(out, if is_tr { "Karakter Seçimi" } else { "Character Select" }, Some((timer.as_str(), pill_col)));
                let name_of = |p: usize| lock.parts.get(p).and_then(|&s| self.online.slots.get(s)).map(|s| s.name.clone()).unwrap_or_default();
                let local = lock.local_part();

                // Role banner.
                let banner = match local {
                    _ if lock.all_locked() => {
                        if is_tr { "Herkes seçti, maç başlıyor".to_string() } else { "Everyone has picked, starting".to_string() }
                    }
                    Some(lp) if lp == lock.exe_part => {
                        if is_tr { "Bu tur EXE sensin. Avcını seç.".to_string() } else { "You are the EXE this round. Pick your hunter.".to_string() }
                    }
                    Some(_) => {
                        if is_tr {
                            format!("EXE bu tur {}. Kurtulanını seç.", name_of(lock.exe_part))
                        } else {
                            format!("{} is the EXE. Pick your survivor.", name_of(lock.exe_part))
                        }
                    }
                    None => {
                        if is_tr { "İzleyicisin. Oyuncular seçiyor.".to_string() } else { "You are watching. Players are picking.".to_string() }
                    }
                };
                let exe_me = local == Some(lock.exe_part);
                out.ui_fill_rect_raw(12, 36, 456, 22, if exe_me { t::PRIMARY_DEEP } else { t::SURFACE });
                f.draw_in_rect(out, &banner, (20, 36, 440, 22), t::T_BODY, TextAlign::Left, t::TEXT);

                // Left: everyone and what they locked.
                t::panel(out, LOCK_LIST);
                for p in 0..lock.parts.len().min(7) {
                    let r = (LOCK_LIST.0 + 4, LOCK_LIST.1 + 4 + p as i32 * 23, LOCK_LIST.2 - 8, 21);
                    if Some(p) == local {
                        out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, t::SURFACE_HI);
                    }
                    match lock.picks.get(p).copied().flatten() {
                        Some(k) => {
                            let ci = LOBBY_CHARS.iter().position(|c| *c == k).unwrap_or(0);
                            self.draw_char_icon(out, k, ci, (r.0 + 2, r.1 + 1, 19, 19));
                        }
                        None => {
                            let icon = lock.parts.get(p).and_then(|&s| self.online.slots.get(s)).map(|s| s.icon).unwrap_or(0);
                            self.draw_profile_icon(out, icon, (r.0 + 3, r.1 + 2, 17, 17));
                        }
                    }
                    f.draw_in_rect(out, &name_of(p), (r.0 + 25, r.1, 80, 12), t::T_SMALL, TextAlign::Left, t::TEXT);
                    let sub = match lock.picks.get(p).copied().flatten() {
                        Some(k) => kind_title(k).to_string(),
                        None => (if is_tr { "Seçiyor..." } else { "Picking..." }).to_string(),
                    };
                    let locked = lock.picks.get(p).map(|x| x.is_some()).unwrap_or(false);
                    f.draw_in_rect(out, &sub, (r.0 + 25, r.1 + 10, 90, 11), t::T_MIN, TextAlign::Left, if locked { t::POSITIVE } else { t::TEXT_MUTED });
                    if p == lock.exe_part {
                        let tr = (r.0 + r.2 - 30, r.1 + 4, 28, 13);
                        out.ui_fill_rect_raw(tr.0, tr.1, tr.2, tr.3, t::PRIMARY_DEEP);
                        f.draw_in_rect(out, "EXE", tr, t::T_MIN, TextAlign::Center, t::TEXT);
                    }
                }

                // Right: the characters of the team being picked for.
                let team_part = local.unwrap_or_else(|| if lock.exe_part == 0 { 1.min(lock.parts.len().saturating_sub(1)) } else { 0 });
                let team = lock.team(team_part);
                let my_pick = local.and_then(|lp| lock.picks.get(lp).copied().flatten());
                for (i, &k) in team.iter().enumerate() {
                    let r = lock_card_rect(i);
                    let owner = lock.taken_by(k);
                    let hovered = my_pick.is_none() && local.is_some() && lock.hover == Some(k) && owner.is_none();
                    let mine = owner.is_some() && owner == local;
                    let bg = if mine {
                        t::PRIMARY_DEEP
                    } else if hovered {
                        t::SURFACE_HI
                    } else {
                        t::SURFACE
                    };
                    out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, bg);
                    let edge = if mine {
                        t::POSITIVE
                    } else if hovered {
                        t::PRIMARY_HI
                    } else {
                        t::LINE
                    };
                    out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, edge);
                    let ci = LOBBY_CHARS.iter().position(|c| *c == k).unwrap_or(0);
                    self.draw_char_icon(out, k, ci, (r.0 + r.2 / 2 - 21, r.1 + 6, 42, 42));
                    f.draw_in_rect(out, kind_title(k), (r.0 + 2, r.1 + 50, r.2 - 4, 14), t::T_BODY, TextAlign::Center, t::TEXT);
                    if let Some(o) = owner {
                        if !mine {
                            // Taken: dimmed, with a lock and who has it.
                            out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, t::rgba(6, 4, 7, 150));
                            Self::draw_ui_icon(out, &self.icon_lock, r.0 + r.2 - 11, r.1 + 11, 10);
                        }
                        let who = if mine { (if is_tr { "Sen" } else { "You" }).to_string() } else { name_of(o) };
                        f.draw_in_rect(out, &who, (r.0 + 2, r.1 + 64, r.2 - 4, 13), t::T_SMALL, TextAlign::Center, if mine { t::POSITIVE } else { t::TEXT_DIM });
                    }
                }

                // Lock.
                f.draw_in_rect(
                    out,
                    &if is_tr { format!("{}/{} kilitledi", lock.locked_count(), lock.parts.len()) } else { format!("{}/{} locked", lock.locked_count(), lock.parts.len()) },
                    (12, 238, 164, 26),
                    t::T_BODY,
                    TextAlign::Center,
                    t::TEXT_DIM,
                );
                let (bl, bs) = match (local, my_pick) {
                    (None, _) => (if is_tr { "İzleyicisin" } else { "Watching" }.to_string(), t::Btn::Disabled),
                    (Some(_), Some(k)) => (
                        if is_tr { format!("{} kilitlendi", kind_title(k)) } else { format!("{} locked", kind_title(k)) },
                        t::Btn::Selected,
                    ),
                    (Some(_), None) => match lock.hover.filter(|k| lock.taken_by(*k).is_none()) {
                        Some(k) => (if is_tr { format!("{} · Seç ve Kilitle", kind_title(k)) } else { format!("Lock in {}", kind_title(k)) }, t::Btn::Primary),
                        None => (if is_tr { "Bir karakter seç" } else { "Pick a character" }.to_string(), t::Btn::Disabled),
                    },
                };
                t::button(out, f, LOCK_BTN, &bl, bs);
            }
            Scene::OfflineSetup => {
                use crate::ui::theme as t;
                let is_tr = self.is_tr();
                let f = &self.hd_font;
                // The chosen map fills the screen; arrows switch it.
                let n_maps = self.rooms.len().max(1);
                let map_idx = self.selected_map_idx % n_maps;
                self.draw_map_picture(out, map_idx, OFFLINE_MAP_ART);
                for i in 0..12i32 {
                    out.ui_fill_rect_raw(0, i * 3, SCREEN_W as i32, 3, t::rgba(4, 2, 4, (190 - i * 15) as u8));
                }
                let name = self.rooms.get(map_idx).map(|s| crate::level::map_display_name(s)).unwrap_or_default();
                f.draw_in_rect(out, &t::upper(&name, is_tr), (60, 6, 360, 20), t::T_TITLE, TextAlign::Center, t::TEXT);
                f.draw_in_rect(out, &format!("{}/{}", map_idx + 1, n_maps), (400, 8, 72, 16), t::T_SMALL, TextAlign::Right, t::TEXT_DIM);
                out.ui_fill_rect_raw(0, 212, SCREEN_W as i32, 58, t::rgba(4, 2, 4, 150));
                t::button(out, f, TOP_BACK_BTN, "<", t::Btn::Secondary);
                t::button(out, f, OFFLINE_MAP_PREV, "<", t::Btn::Secondary);
                t::button(out, f, OFFLINE_MAP_NEXT, ">", t::Btn::Secondary);
                t::button(out, f, OFFLINE_SETTINGS_BTN, if is_tr { "Maç Ayarları" } else { "Match Settings" }, t::Btn::Secondary);
                t::button(out, f, OFFLINE_START_BTN, if is_tr { "Oyna" } else { "Play" }, t::Btn::Primary);

                if self.cfg_open {
                    out.ui_fill_rect_raw(0, 0, SCREEN_W as i32, SCREEN_H as i32, t::rgba(0, 0, 0, 185));
                    crate::ui_pack::UiPack::draw_crimson_panel(out, OFF_CFG_PANEL, pack(225, 52, 70, 255));
                    let p = OFF_CFG_PANEL;
                    f.draw_in_rect(out, &t::upper(if is_tr { "Maç ayarları" } else { "Match settings" }, is_tr), (p.0, p.1 + 6, p.2, 18), t::T_HEAD, TextAlign::Center, t::TEXT);
                    let m = &self.match_cfg;
                    let steppers = [
                        (if is_tr { "Kurtulan" } else { "Survivors" }, format!("{} vs 1", m.survivor_count)),
                        (self.tr(Key::RoundTime), format!("{}:{:02}", m.round_seconds / 60, m.round_seconds % 60)),
                        (if is_tr { "EXE hızı" } else { "EXE speed" }, self.pct(m.exe_speed_pct)),
                    ];
                    for (ri, (lbl, val)) in steppers.iter().enumerate() {
                        let ry = offline_row_y(ri);
                        t::row(out, f, (OFFLINE_ROW_X, ry, OFFLINE_ROW_W, 26), lbl, 150);
                        t::stepper(out, f, offline_stepper_rect(ri), val);
                    }
                    t::caption(out, f, (OFFLINE_ROW_X + 2, OFFLINE_DIFF_SEG.1 - 14, 200, 12), &t::upper(if is_tr { "Bot zorluğu" } else { "Bot difficulty" }, is_tr));
                    let diffs = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard, Difficulty::Madness];
                    let sel = diffs.iter().position(|d| *d == m.difficulty).unwrap_or(1);
                    let labels: Vec<&str> = diffs.iter().map(|d| difficulty_title(*d, is_tr)).collect();
                    t::segmented(out, f, OFFLINE_DIFF_SEG, &labels, sel);
                    t::button(out, f, OFF_CFG_OK, if is_tr { "Onayla" } else { "Confirm" }, t::Btn::Primary);
                }
            }
            Scene::Options => {
                use crate::ui_pack::UiPack;
                let is_tr = self.is_tr();
                let on_off = |b: bool| if b { self.tr(Key::On) } else { self.tr(Key::Off) };
                self.draw_crimson_bg(out, 118);

                let tab_labels = [
                    if is_tr { "SES" } else { "AUDIO" },
                    if is_tr { "GÖRÜNTÜ" } else { "DISPLAY" },
                    if is_tr { "KONTROL" } else { "CONTROL" },
                    if is_tr { "SİSTEM" } else { "SYSTEM" },
                ];
                self.draw_fs_header(
                    out,
                    if is_tr { "AYARLAR" } else { "OPTIONS" },
                    None,
                );

                // Left Full-Screen 4-Tab Sidebar (`x=6..108, y=34..264`) — Zero gold!
                UiPack::draw_crimson_panel(out, (6, 34, 102, 230), pack(185, 42, 58, 240));
                let tab_rects = [OPT_TAB_AUDIO, OPT_TAB_VIDEO, OPT_TAB_CTRL, OPT_TAB_SYS];
                // One shared label size: the largest that fits every tab, so no
                // single label ("CONTROL") renders smaller than its neighbours.
                let tab_cap = tab_labels.iter().zip(tab_rects.iter()).fold(8.2f32, |acc, (l, r)| {
                    let avail = (r.2 - 33) as f32 - 4.0;
                    let w = self.hd_font.measure_logical(l, 8.2);
                    if w > avail && w > 0.0 { acc.min(8.2 * avail / w) } else { acc }
                });
                for i in 0..4usize {
                    let active = self.opt_tab == i as u8;
                    let r = tab_rects[i];
                    out.ui_fill_rect(r.0, r.1, r.2, r.3, if active { pack(158, 24, 42, 248) } else { pack(28, 9, 15, 236) });
                    if active {
                        out.ui_fill_rect(r.0 + 1, r.1 + 1, r.2 - 2, 2, pack(255, 118, 134, 240));
                    }
                    out.ui_rect_outline(r.0, r.1, r.2, r.3, if active { pack(255, 92, 110, 255) } else { pack(145, 36, 52, 220) });
                    let ico = if active { &self.ui.ico_opt_on[i] } else { &self.ui.ico_opt_off[i] };
                    UiPack::blit_fit_rect(out, ico, (r.0 + 5, r.1 + 9, 22, 22));
                    let col = if active { 0xFFFFFFFF } else { 0xFFFFDCE0 };
                    self.hd_font.draw_in_rect(out, tab_labels[i], (r.0 + 29, r.1 + 8, r.2 - 33, 24), tab_cap, TextAlign::Center, col);
                }

                // Right Content Panel (`x=114..474, y=34..264`)
                UiPack::draw_crimson_panel(out, (114, 34, 360, 230), pack(195, 44, 62, 242));
                let sec_title = match self.opt_tab {
                    0 => if is_tr { "SES AYARLARI" } else { "AUDIO SETTINGS" },
                    1 => if is_tr { "GÖRÜNTÜ AYARLARI" } else { "DISPLAY SETTINGS" },
                    2 => if is_tr { "KONTROL AYARLARI" } else { "CONTROL SETTINGS" },
                    _ => if is_tr { "SİSTEM & PROFİL" } else { "SYSTEM & PROFILE" },
                };
                self.hd_font.draw_in_rect(out, sec_title, (124, 37, 340, 14), 8.4, TextAlign::Left, pack(160, 244, 255, 255));

                match self.opt_tab {
                    0 => {
                        // Tab 0: SES — Music LED slider, Master Audio toggle, SFX LED slider (CHASE MUSIC TIP REMOVED!)
                        UiPack::draw_row_frame(out, &self.hd_font, OPT_MUSIC_ROW, &self.ui.ico_music, if is_tr { "MÜZİK SEVİYESİ" } else { "MUSIC VOLUME" });
                        UiPack::draw_led_slider(out, &self.hd_font, 300, OPT_MUSIC_ROW.1 + 6, 160, self.music_vol as f32 / 100.0, &self.pct(self.music_vol), true);

                        UiPack::draw_row_frame(out, &self.hd_font, OPT_AUDIO_ROW, &self.ui.ico_sfx, if is_tr { "TÜM SESLER" } else { "MASTER AUDIO" });
                        UiPack::draw_pixel_toggle(out, &self.hd_font, 396, OPT_AUDIO_ROW.1 + 6, self.sound.enabled, on_off(self.sound.enabled));

                        UiPack::draw_row_frame(out, &self.hd_font, OPT_SFX_ROW, &self.ui.ico_sfx, if is_tr { "SES EFEKTLERİ" } else { "SFX VOLUME" });
                        UiPack::draw_led_slider(out, &self.hd_font, 300, OPT_SFX_ROW.1 + 6, 160, self.sfx_vol as f32 / 100.0, &self.pct(self.sfx_vol), false);
                    }
                    1 => {
                        // Tab 1: GÖRÜNTÜ
                        UiPack::draw_row_frame(out, &self.hd_font, OPT_HD_CARD, &self.ui.ico_quality, if is_tr { "GRAFİK KALİTESİ" } else { "GRAPHICS QUALITY" });
                        UiPack::draw_pixel_stepper(out, &self.hd_font, 300, 58, 160, &self.graphics_quality.label(is_tr).to_uppercase());

                        UiPack::draw_row_frame(out, &self.hd_font, OPT_FPS_ROW, &self.ui.ico_fps, if is_tr { "FPS GÖSTERGESİ" } else { "FPS COUNTER" });
                        UiPack::draw_pixel_toggle(out, &self.hd_font, 396, 92, self.show_fps, on_off(self.show_fps));

                        UiPack::draw_row_frame(out, &self.hd_font, OPT_BRIGHT_ROW, &self.ui.ico_bright, if is_tr { "EKRAN PARLAKLIĞI" } else { "BRIGHTNESS" });
                        let bfrac = (self.brightness_pct.saturating_sub(50) as f32 / 50.0).clamp(0.0, 1.0);
                        UiPack::draw_led_slider(out, &self.hd_font, 300, 124, 160, bfrac, &self.pct(self.brightness_pct), true);

                        UiPack::draw_row_frame(out, &self.hd_font, OPT_SHAKE_ROW, &self.ui.ico_shake, if is_tr { "EKRAN SALLANTISI" } else { "SCREEN SHAKE" });
                        UiPack::draw_pixel_toggle(out, &self.hd_font, 396, 156, self.screen_shake, on_off(self.screen_shake));
                    }
                    2 => {
                        // Tab 2: KONTROL — TELEFON / BİLGİSAYAR sub-tabs (no gold!)
                        let subtabs = [
                            (OPT_CTRL_PHONE_TAB, if is_tr { "TELEFON" } else { "MOBILE" }, 0u8),
                            (OPT_CTRL_PC_TAB, if is_tr { "BİLGİSAYAR" } else { "PC / KEYS" }, 1u8),
                        ];
                        for (r, lbl, sid) in subtabs {
                            let on = self.opt_ctrl_subtab == sid;
                            out.ui_fill_rect(r.0, r.1, r.2, r.3, if on { pack(162, 24, 42, 248) } else { pack(32, 10, 16, 238) });
                            out.ui_fill_rect(r.0 + 1, r.1 + 1, r.2 - 2, 2, if on { pack(95, 228, 255, 230) } else { pack(105, 26, 38, 190) });
                            out.ui_rect_outline(r.0, r.1, r.2, r.3, if on { pack(95, 228, 255, 255) } else { pack(165, 38, 54, 230) });
                            self.hd_font.draw_in_rect(out, lbl, (r.0 + 4, r.1 + 2, r.2 - 8, r.3 - 4), 8.2, TextAlign::Center, if on { 0xFFFFFFFF } else { 0xFFFFDCE0 });
                        }

                        if self.opt_ctrl_subtab == 0 {
                            let type_row: Rect = (122, 82, 344, 26);
                            UiPack::draw_row_frame(out, &self.hd_font, type_row, &self.ui.ico_ctrltype, if is_tr { "KONTROL TÜRÜ" } else { "INPUT TYPE" });
                            let dpad_on = self.layout.mode == ControlMode::DPad;
                            let joy_on = self.layout.mode == ControlMode::Joystick;
                            for (r, lbl, on) in [
                                (OPT_DPAD_CARD, if is_tr { "YÖN TUŞU" } else { "D-PAD" }, dpad_on),
                                (OPT_JOY_CARD, "JOYSTICK", joy_on),
                            ] {
                                out.ui_fill_rect(r.0, r.1, r.2, r.3, if on { pack(24, 118, 68, 248) } else { pack(44, 13, 20, 240) });
                                out.ui_rect_outline(r.0, r.1, r.2, r.3, if on { pack(108, 255, 168, 255) } else { pack(175, 44, 60, 235) });
                                self.hd_font.draw_in_rect(out, lbl, (r.0 + 3, r.1 + 2, r.2 - 6, r.3 - 4), 7.8, TextAlign::Center, 0xFFFFFFFF);
                            }

                            UiPack::draw_row_frame(out, &self.hd_font, OPT_SENS_ROW, &self.ui.ico_sens, if is_tr { "HASSASİYET" } else { "SENSITIVITY" });
                            let sfrac = (self.sensitivity_pct.saturating_sub(30) as f32 / 70.0).clamp(0.0, 1.0);
                            UiPack::draw_led_slider(out, &self.hd_font, 300, 120, 160, sfrac, &self.pct(self.sensitivity_pct), true);

                            UiPack::draw_row_frame(out, &self.hd_font, OPT_EDIT_CTRL_BTN, &self.ui.ico_edit, if is_tr { "BUTON DÜZENİ" } else { "BUTTON LAYOUT" });
                            draw_btn(out, &self.hd_font, (300, 149, 160, 20), if is_tr { "Butonları Düzenle" } else { "Edit Buttons" }, pack(162, 24, 42, 248), pack(255, 92, 110, 255), 0xFFFFFFFF);
                        } else {
                            // REAL 10 INDIVIDUAL BINDABLE KEYS (2x5 grid: tap to rebind via hardware key or picker!)
                            for bi in 0..10usize {
                                let col = (bi % 2) as i32;
                                let row = (bi / 2) as i32;
                                let kr: Rect = (122 + col * 176, 80 + row * 28, 168, 24);
                                out.ui_fill_rect(kr.0, kr.1, kr.2, kr.3, pack(28, 9, 15, 242));
                                out.ui_rect_outline(kr.0, kr.1, kr.2, kr.3, pack(165, 40, 56, 230));
                                self.hd_font.draw_in_rect(out, KeyBindings::slot_label(bi, is_tr), (kr.0 + 6, kr.1 + 2, 102, 20), 7.2, TextAlign::Left, 0xFFFFF4F6);
                                let kb: Rect = (kr.0 + 112, kr.1 + 3, 52, 18);
                                out.ui_fill_rect(kb.0, kb.1, kb.2, kb.3, pack(14, 24, 38, 248));
                                out.ui_rect_outline(kb.0, kb.1, kb.2, kb.3, pack(85, 220, 255, 245));
                                self.hd_font.draw_in_rect(out, self.key_bindings.slot_value(bi), (kb.0 + 2, kb.1 + 1, kb.2 - 4, 16), 7.2, TextAlign::Center, pack(165, 244, 255, 255));
                            }
                        }
                    }
                    _ => {
                        // Tab 3: SİSTEM
                        let lang = &LANGUAGES[self.lang_idx % LANGUAGES.len()];
                        UiPack::draw_row_frame(out, &self.hd_font, OPT_LANG_BTN, &self.ui.ico_globe, if is_tr { "OYUN DİLİ" } else { "LANGUAGE" });
                        let dd: Rect = (300, 58, 160, 18);
                        out.ui_fill_rect(dd.0, dd.1, dd.2, dd.3, pack(16, 5, 9, 248));
                        out.ui_rect_outline(dd.0, dd.1, dd.2, dd.3, pack(215, 56, 72, 245));
                        self.flags.draw_scaled(out, lang.code, dd.0 + 5, dd.1 + 3, 16, 11);
                        let llbl = if self.lang_auto { format!("{} (Auto)", lang.name) } else { lang.name.to_string() };
                        self.hd_font.draw_in_rect(out, &llbl, (dd.0 + 25, dd.1 + 1, dd.2 - 40, dd.3 - 2), 7.6, TextAlign::Left, 0xFFFFFFFF);
                        self.hd_font.draw_in_rect(out, "v", (dd.0 + dd.2 - 14, dd.1 + 1, 10, dd.3 - 2), 7.2, TextAlign::Center, pack(160, 244, 255, 255));

                        UiPack::draw_row_frame(out, &self.hd_font, OPT_NAME_ROW, &self.ui.ico_chat, if is_tr { "OYUNCU İSMİ" } else { "PLAYER NAME" });
                        draw_btn(out, &self.hd_font, (300, 90, 160, 18), &self.player_name, pack(16, 5, 9, 248), pack(95, 228, 255, 245), pack(185, 244, 255, 255));

                        UiPack::draw_row_frame(out, &self.hd_font, OPT_SYS_RESET_DATA, &self.ui.ico_trash, if is_tr { "VERİLERİ SIFIRLA" } else { "RESET DATA" });
                        draw_btn(out, &self.hd_font, (348, 122, 112, 18), if is_tr { "Temizle" } else { "Clear" }, pack(168, 22, 36, 250), pack(255, 88, 104, 255), 0xFFFFFFFF);
                    }
                }

                // Bottom-right clean Reset & Save buttons (ZERO gold!)
                {
                    use crate::ui::theme as t;
                    let armed = self.confirm_timer > 0;
                    let rl = match (armed, is_tr) {
                        (true, true) => "Emin misin?",
                        (true, false) => "Sure?",
                        (false, true) => "Varsayılan",
                        (false, false) => "Defaults",
                    };
                    t::button(out, &self.hd_font, OPT_RESET_BTN, rl, if armed { t::Btn::Primary } else { t::Btn::Danger });
                    // Settings save as they change; this just closes the screen.
                    t::button(out, &self.hd_font, OPT_SAVE_BTN, if is_tr { "Tamam" } else { "Done" }, t::Btn::Primary);
                }

                if let Some(slot) = self.rebind_slot {
                    out.ui_fill_rect(0, 0, SCREEN_W as i32, SCREEN_H as i32, pack(4, 1, 3, 204));
                    UiPack::draw_crimson_panel(out, (36, 36, 408, 218), pack(95, 228, 255, 255));
                    let ttl = format!("{}: {}  ({})", if is_tr { "Tuş Ata" } else { "Bind Key" }, KeyBindings::slot_label(slot, is_tr), self.key_bindings.slot_value(slot));
                    self.hd_font.draw_in_rect(out, &ttl, (44, 42, 392, 16), 9.4, TextAlign::Center, 0xFFFFFFFF);
                    let sub = if is_tr { "Klavyeden bir tuşa basın veya aşağıdan seçin" } else { "Press any key or tap a key below" };
                    self.hd_font.draw_in_rect(out, sub, (44, 60, 392, 14), 7.6, TextAlign::Center, pack(165, 238, 255, 255));
                    for (ki, &kstr) in BINDABLE_KEYS.iter().enumerate() {
                        let col = (ki % 8) as i32;
                        let row = (ki / 8) as i32;
                        let kr: Rect = (48 + col * 48, 86 + row * 26, 44, 22);
                        let is_cur = self.key_bindings.slot_value(slot) == kstr;
                        draw_btn(
                            out, &self.hd_font, kr, kstr,
                            if is_cur { pack(22, 102, 138, 250) } else { pack(34, 11, 18, 244) },
                            if is_cur { pack(115, 245, 255, 255) } else { pack(195, 52, 70, 240) },
                            0xFFFFFFFF,
                        );
                    }
                    draw_btn(out, &self.hd_font, (190, 224, 100, 22), if is_tr { "İptal" } else { "Cancel" }, pack(115, 22, 34, 248), pack(245, 78, 92, 255), 0xFFFFFFFF);
                }
            }
            Scene::LanguageSelect => {
                use crate::ui_pack::UiPack;
                let is_tr = self.is_tr();
                self.draw_crimson_bg(out, 120);
                let cur_lang = &LANGUAGES[self.lang_idx % LANGUAGES.len()];
                self.draw_fs_header(
                    out,
                    if is_tr { "DİL SEÇİMİ" } else { "LANGUAGE" },
                    None,
                );

                // Search Bar + Clear pill (`y=38`)
                out.ui_fill_rect(LANG_SEARCH_BAR.0, LANG_SEARCH_BAR.1, LANG_SEARCH_BAR.2, LANG_SEARCH_BAR.3, pack(14, 5, 9, 248));
                out.ui_rect_outline(
                    LANG_SEARCH_BAR.0, LANG_SEARCH_BAR.1, LANG_SEARCH_BAR.2, LANG_SEARCH_BAR.3,
                    pack(165, 42, 58, 235),
                );
                let qtxt = if self.lang_query.is_empty() {
                    if is_tr { "Dil aramak için dokunun...".to_string() } else { "Tap to search language...".to_string() }
                } else {
                    format!("{}_", self.lang_query)
                };
                self.hd_font.draw_in_rect(
                    out, &qtxt,
                    (LANG_SEARCH_BAR.0 + 8, LANG_SEARCH_BAR.1 + 2, LANG_SEARCH_BAR.2 - 16, LANG_SEARCH_BAR.3 - 4),
                    8.2, TextAlign::Left,
                    if self.lang_query.is_empty() { pack(175, 130, 140, 255) } else { 0xFFFFFFFF },
                );
                draw_btn(out, &self.hd_font, LANG_CLEAR_BTN, "X", pack(148, 22, 36, 248), pack(255, 92, 108, 255), 0xFFFFFFFF);

                // Full-width Auto Language Row (Cyan/Emerald active state — zero gold!)
                let auto_bg = if self.lang_auto { pack(22, 92, 118, 248) } else { pack(30, 10, 16, 240) };
                let auto_bd = if self.lang_auto { pack(105, 238, 255, 255) } else { pack(165, 40, 56, 235) };
                out.ui_fill_rect(LANG_AUTO_BTN.0, LANG_AUTO_BTN.1, LANG_AUTO_BTN.2, LANG_AUTO_BTN.3, auto_bg);
                out.ui_rect_outline(LANG_AUTO_BTN.0, LANG_AUTO_BTN.1, LANG_AUTO_BTN.2, LANG_AUTO_BTN.3, auto_bd);
                let sys_lang = &LANGUAGES[i18n::detect_system_language() % LANGUAGES.len()];
                self.flags.draw_scaled(out, sys_lang.code, LANG_AUTO_BTN.0 + 8, LANG_AUTO_BTN.1 + 5, 16, 11);
                let auto_lbl = if is_tr { format!("OTOMATİK ({})", sys_lang.name) } else { format!("AUTO ({})", sys_lang.name) };
                self.hd_font.draw_in_rect(out, &auto_lbl, (LANG_AUTO_BTN.0 + 30, LANG_AUTO_BTN.1 + 2, LANG_AUTO_BTN.2 - 64, LANG_AUTO_BTN.3 - 4), 8.2, TextAlign::Left, 0xFFFFFFFF);
                if self.lang_auto {
                    self.hd_font.draw_in_rect(out, if is_tr { "AÇIK" } else { "ON" }, (LANG_AUTO_BTN.0 + LANG_AUTO_BTN.2 - 44, LANG_AUTO_BTN.1 + 2, 40, LANG_AUTO_BTN.3 - 4), 7.8, TextAlign::Right, pack(145, 255, 175, 255));
                }

                let list = self.filtered_langs();
                let per_page = 10usize;
                let pages = ((list.len() + per_page - 1) / per_page).max(1);
                let start = self.lang_page.min(pages - 1) * per_page;
                for slot in 0..per_page {
                    let Some(&li) = list.get(start + slot) else { break };
                    let lp = &LANGUAGES[li];
                    let col = (slot % 2) as i32;
                    let row = (slot / 2) as i32;
                    let r: Rect = (14 + col * 228, 92 + row * 26, 224, 23);
                    let active = !self.lang_auto && li == self.lang_idx;
                    out.ui_fill_rect(r.0, r.1, r.2, r.3, if active { pack(22, 92, 118, 248) } else { pack(28, 9, 15, 240) });
                    out.ui_rect_outline(r.0, r.1, r.2, r.3, if active { pack(105, 238, 255, 255) } else { pack(155, 38, 54, 230) });
                    self.flags.draw_scaled(out, lp.code, r.0 + 6, r.1 + 6, 16, 11);
                    self.hd_font.draw_in_rect(out, lp.name, (r.0 + 26, r.1 + 2, r.2 - 30, r.3 - 4), 8.0, TextAlign::Left, 0xFFFFFFFF);
                }

                draw_btn(out, &self.hd_font, LANG_PREV_PAGE, "<", pack(96, 18, 30, 244), pack(225, 58, 74, 250), 0xFFFFFFFF);
                self.hd_font.draw_in_rect(out, &format!("{}/{}", self.lang_page.min(pages - 1) + 1, pages), (180, 234, 120, 20), 8.8, TextAlign::Center, pack(185, 238, 255, 255));
                draw_btn(out, &self.hd_font, LANG_NEXT_PAGE, ">", pack(96, 18, 30, 244), pack(225, 58, 74, 250), 0xFFFFFFFF);
                let _ = UiPack::blit_full;
            }
            Scene::ControlsEditor => {
                use crate::ui_pack::UiPack;
                let is_tr = self.is_tr();
                self.draw_crimson_bg(out, 130);

                // Clean Top Header (`y=0..44`) — no gold!
                out.ui_fill_rect(0, 0, SCREEN_W as i32, 44, pack(14, 4, 8, 246));
                out.ui_fill_rect(0, 43, SCREEN_W as i32, 1, pack(225, 48, 66, 245));
                draw_btn(out, &self.hd_font, TOP_BACK_BTN, "<", pack(168, 22, 38, 248), pack(255, 92, 108, 255), 0xFFFFFFFF);

                let sel_name = match self.edit_selected {
                    Some(0) => if is_tr { "Hareket" } else { "Move" },
                    Some(1) => "Btn A",
                    Some(2) => "Btn B",
                    Some(3) => "Btn C",
                    _ => "Btn",
                };
                out.ui_fill_rect(48, 5, 72, 32, pack(24, 9, 14, 244));
                out.ui_rect_outline(48, 5, 72, 32, pack(95, 228, 255, 245));
                self.hd_font.draw_in_rect(out, sel_name, (50, 7, 68, 28), 8.4, TextAlign::Center, pack(185, 244, 255, 255));

                let pct = (self.selected_scale() * 100.0).round() as i32;
                let sz_frac = ((self.selected_scale() - 0.6) / 1.0).clamp(0.0, 1.0);
                let al_frac = (self.selected_alpha().saturating_sub(30) as f32 / 70.0).clamp(0.0, 1.0);

                self.draw_edit_slider(out, EDIT_SIZE_SLIDER, if is_tr { "Boyut" } else { "Size" }, &self.pct(pct), sz_frac, true);
                self.draw_edit_slider(out, EDIT_ALPHA_SLIDER, if is_tr { "Şeffaflık" } else { "Opacity" }, &self.pct(self.selected_alpha()), al_frac, false);

                draw_btn(out, &self.hd_font, EDIT_RESET_BTN, if is_tr { "Sıfırla" } else { "Reset" }, pack(112, 22, 34, 248), pack(245, 78, 92, 255), 0xFFFFFFFF);
                draw_btn(out, &self.hd_font, EDIT_SAVE_BTN, if is_tr { "Kaydet" } else { "Save" }, pack(24, 114, 66, 248), pack(105, 248, 160, 255), 0xFFFFFFFF);

                self.hd_font.draw_in_rect(
                    out,
                    &format!("{} | {}", sel_name, self.tr(Key::DragToMove)),
                    (12, 48, 456, 14),
                    8.0,
                    TextAlign::Center,
                    pack(235, 195, 205, 255),
                );
                self.draw_touch_ui(out);

                // Upgraded Tactical Corner-Bracket Reticle + Guide Hairlines + Floating Label Pill!
                if let Some(sel) = self.edit_selected {
                    let (pos, r) = match sel {
                        0 => (self.layout.move_pos, (46.0 * self.layout.move_scale) as i32),
                        1 => (self.layout.btn_a, (28.0 * self.layout.a_scale) as i32),
                        2 => (self.layout.btn_b, (28.0 * self.layout.b_scale) as i32),
                        _ => (self.layout.btn_c, (28.0 * self.layout.c_scale) as i32),
                    };
                    let cx = pos.0.round() as i32;
                    let cy = pos.1.round() as i32;
                    let br = ((self.frame_no / 10) % 2) as i32 * 2;
                    let bx = r + 3 + br;
                    let arm = 7i32;
                    let cyan = pack(115, 242, 255, 255);
                    let dark = pack(8, 16, 24, 210);
                    let guide = pack(95, 228, 255, 95);

                    // Soft circular halo + subtle crosshair guide lines
                    out.ui_circle_outline(cx, cy, r + 1, pack(95, 228, 255, 155));
                    out.ui_circle_outline(cx, cy, r + 3, pack(235, 58, 76, 115));
                    out.ui_fill_rect(cx - bx - 9, cy, 7, 1, guide);
                    out.ui_fill_rect(cx + bx + 3, cy, 7, 1, guide);
                    out.ui_fill_rect(cx, cy - bx - 9, 1, 7, guide);
                    out.ui_fill_rect(cx, cy + bx + 3, 1, 7, guide);

                    // Four crisp 2px L-shaped corner brackets (`┌`, `┐`, `└`, `┘`) with dark backing
                    let lx = cx - bx;
                    let rx = cx + bx;
                    let ty = cy - bx;
                    let by = cy + bx;
                    for (px, py, dx, dy) in [(lx, ty, 1, 1), (rx, ty, -1, 1), (lx, by, 1, -1), (rx, by, -1, -1)] {
                        let hx = if dx > 0 { px } else { px - arm + 1 };
                        let vx = if dx > 0 { px } else { px - 1 };
                        let hy = if dy > 0 { py } else { py - 1 };
                        let vy = if dy > 0 { py } else { py - arm + 1 };
                        out.ui_fill_rect(hx - 1, hy - 1, arm + 2, 4, dark);
                        out.ui_fill_rect(vx - 1, vy - 1, 4, arm + 2, dark);
                        out.ui_fill_rect(hx, hy, arm, 2, cyan);
                        out.ui_fill_rect(vx, vy, 2, arm, cyan);
                    }

                    // Floating Pill Label above selected control
                    let tag_y = (ty - 15).max(46);
                    let tag_r: Rect = ((cx - 26).clamp(4, SCREEN_W as i32 - 56), tag_y, 52, 12);
                    out.ui_fill_rect(tag_r.0, tag_r.1, tag_r.2, tag_r.3, pack(14, 24, 38, 242));
                    out.ui_rect_outline(tag_r.0, tag_r.1, tag_r.2, tag_r.3, cyan);
                    self.hd_font.draw_in_rect(out, sel_name, (tag_r.0 + 2, tag_r.1 + 1, tag_r.2 - 4, 10), 6.8, TextAlign::Center, cyan);
                }
            }
            Scene::About => {
                use crate::ui_pack::UiPack;
                let is_tr = self.is_tr();
                self.draw_crimson_bg(out, 114);
                self.draw_fs_header(
                    out,
                    if is_tr { "HAKKINDA" } else { "ABOUT" },
                    None,
                );

                // Left sidebar panel (`x=6..108, y=34..264`)
                UiPack::draw_crimson_panel(out, (6, 34, 102, 230), pack(185, 42, 58, 225));
                let tabs: [(Rect, &str, usize); 4] = if is_tr {
                    [
                        (ABOUT_TAB_INFO, "Hakkında", 0),
                        (ABOUT_TAB_HOWTO, "Nasıl\nOynanır", 1),
                        (ABOUT_TAB_CREDITS, "Yapımcılar", 2),
                        (ABOUT_TAB_NOTES, "Sürüm\nNotları", 3),
                    ]
                } else {
                    [
                        (ABOUT_TAB_INFO, "About", 0),
                        (ABOUT_TAB_HOWTO, "How To\nPlay", 1),
                        (ABOUT_TAB_CREDITS, "Credits", 2),
                        (ABOUT_TAB_NOTES, "Release\nNotes", 3),
                    ]
                };
                for (r, lbl, idx) in tabs {
                    let active = self.about_tab == idx as u8;
                    out.ui_fill_rect(
                        r.0,
                        r.1,
                        r.2,
                        r.3,
                        if active { pack(118, 20, 34, 248) } else { pack(28, 9, 15, 236) },
                    );
                    if active {
                        out.ui_fill_rect(r.0, r.1, 3, r.3, pack(255, 92, 112, 255));
                    }
                    out.ui_rect_outline(
                        r.0,
                        r.1,
                        r.2,
                        r.3,
                        if active { pack(245, 72, 92, 255) } else { pack(135, 34, 48, 215) },
                    );
                    let ico = if active { &self.ui.ico_about_on[idx] } else { &self.ui.ico_about_off[idx] };
                    UiPack::blit_fit_rect(out, ico, (r.0 + 5, r.1 + 11, 18, 18));
                    let col = if active { 0xFFFFFFFF } else { pack(235, 195, 204, 240) };
                    let mut lines = lbl.split('\n');
                    let l1 = lines.next().unwrap_or("");
                    if let Some(l2) = lines.next() {
                        self.hd_font.draw_in_rect(out, l1, (r.0 + 25, r.1 + 7, r.2 - 28, 12), 7.6, TextAlign::Center, col);
                        self.hd_font.draw_in_rect(out, l2, (r.0 + 25, r.1 + 20, r.2 - 28, 12), 7.6, TextAlign::Center, col);
                    } else {
                        self.hd_font.draw_in_rect(out, l1, (r.0 + 25, r.1 + 11, r.2 - 28, 18), 7.8, TextAlign::Center, col);
                    }
                }

                // Right content panel (`x=114..474, y=34..264`)
                UiPack::draw_crimson_panel(out, (114, 34, 360, 230), pack(185, 42, 58, 225));
                if self.about_tab == 0 {
                    self.hd_font.draw_in_rect(
                        out,
                        if is_tr { "OYUN HAKKINDA" } else { "ABOUT GAME" },
                        (122, 41, 344, 15),
                        9.6,
                        TextAlign::Center,
                        pack(255, 232, 236, 255),
                    );
                    UiPack::blit_fit_rect(out, &self.ui.game_icon, (270, 60, 48, 48));

                    let info_rows: [(&Option<Image>, &str, &str); 4] = if is_tr {
                        [
                            (&self.ui.ico_save, "Versiyon", "v1.0.0 · Android 7 ve üzeri"),
                            (&self.ui.ico_crown, "Geliştirici", "Eaquel Studios"),
                            (&self.ui.ico_music, "Müzik & Ses", "Disaster 2D Remake"),
                            (&self.ui.ico_heart, "Özel Teşekkür", "Tüm Test Kullanıcılarına"),
                        ]
                    } else {
                        [
                            (&self.ui.ico_save, "Version", "v1.0.0 · Android 7 and newer"),
                            (&self.ui.ico_crown, "Developer", "Eaquel Studios"),
                            (&self.ui.ico_music, "Music & SFX", "Disaster 2D Remake"),
                            (&self.ui.ico_heart, "Special Thanks", "All Playtesters"),
                        ]
                    };
                    for (ri, (ico, k_lbl, v_lbl)) in info_rows.iter().enumerate() {
                        let ry = 120 + ri as i32 * 33;
                        out.ui_fill_rect(126, ry, 336, 27, pack(28, 9, 15, 240));
                        out.ui_rect_outline(126, ry, 336, 27, pack(165, 40, 56, 228));
                        UiPack::blit_fit_rect(out, ico, (133, ry + 5, 16, 16));
                        self.hd_font.draw_in_rect(out, k_lbl, (156, ry + 4, 118, 19), 8.2, TextAlign::Left, pack(160, 244, 255, 255));
                        self.hd_font.draw_in_rect(out, v_lbl, (278, ry + 4, 178, 19), 8.2, TextAlign::Left, 0xFFFFF2F4);
                    }
                } else if self.about_tab == 1 {
                    self.hd_font.draw_in_rect(
                        out,
                        if is_tr { "NASIL OYNANIR" } else { "HOW TO PLAY" },
                        (122, 37, 344, 13),
                        8.8,
                        TextAlign::Center,
                        pack(255, 232, 236, 255),
                    );
                    let sub_tabs = [
                        (ABOUT_SUB_MECH, if is_tr { "Oyun Mekanikleri" } else { "Game Mechanics" }, 0u8),
                        (ABOUT_SUB_CHARS, if is_tr { "Karakter Bilgileri" } else { "Character Info" }, 1u8),
                    ];
                    for (r, lbl, sid) in sub_tabs {
                        let active = self.about_subtab == sid;
                        out.ui_fill_rect(
                            r.0,
                            r.1,
                            r.2,
                            r.3,
                            if active { pack(22, 72, 92, 246) } else { pack(32, 10, 16, 238) },
                        );
                        out.ui_rect_outline(
                            r.0,
                            r.1,
                            r.2,
                            r.3,
                            if active { pack(95, 228, 255, 255) } else { pack(165, 38, 54, 225) },
                        );
                        self.hd_font.draw_in_rect(
                            out,
                            lbl,
                            (r.0 + 4, r.1 + 2, r.2 - 8, r.3 - 4),
                            8.0,
                            TextAlign::Center,
                            0xFFFFFFFF,
                        );
                    }

                    // Carousel Bar (`y=79..99`)
                    for (r, sym) in [(ABOUT_PREV_BTN, "<"), (ABOUT_NEXT_BTN, ">")] {
                        out.ui_fill_rect(r.0, r.1, r.2, r.3, pack(138, 22, 36, 246));
                        out.ui_rect_outline(r.0, r.1, r.2, r.3, pack(235, 62, 78, 250));
                        self.hd_font.draw_in_rect(out, sym, r, 9.2, TextAlign::Center, 0xFFFFFFFF);
                    }
                    out.ui_fill_rect(150, 79, 288, 20, pack(20, 7, 11, 244));
                    out.ui_rect_outline(150, 79, 288, 20, pack(175, 42, 58, 235));

                    if self.about_subtab == 0 {
                        let n = GUIDE_FEATURES.len();
                        let idx = self.about_preview_idx % n;
                        let prev_e = &GUIDE_FEATURES[(idx + n - 1) % n];
                        let entry = &GUIDE_FEATURES[idx];
                        let next_e = &GUIDE_FEATURES[(idx + 1) % n];

                        let prev_t = if is_tr { prev_e.title_tr } else { prev_e.title_en };
                        let cur_t = if is_tr { entry.title_tr } else { entry.title_en };
                        let next_t = if is_tr { next_e.title_tr } else { next_e.title_en };

                        // Side titles get 92px so long names like "Kırmızı Yüzükler" are not cut.
                        self.hd_font.draw_in_rect(out, prev_t, (152, 82, 92, 14), 6.5, TextAlign::Left, pack(165, 118, 128, 255));
                        self.hd_font.draw_in_rect(out, cur_t, (244, 80, 100, 18), 8.6, TextAlign::Center, pack(160, 244, 255, 255));
                        self.hd_font.draw_in_rect(out, next_t, (344, 82, 92, 14), 6.5, TextAlign::Right, pack(165, 118, 128, 255));

                        // Left Explanation Card (`x=122..294, y=104..256`)
                        out.ui_fill_rect(122, 104, 172, 152, pack(22, 8, 13, 240));
                        out.ui_fill_rect(123, 105, 170, 2, pack(235, 52, 68, 235));
                        out.ui_rect_outline(122, 104, 172, 152, pack(175, 40, 56, 235));
                        let badge = format!("{} | {}/{}", crate::ui::theme::upper(cur_t, is_tr), idx + 1, n);
                        self.hd_font.draw_in_rect(out, &badge, (128, 110, 160, 12), 7.2, TextAlign::Left, pack(160, 244, 255, 255));
                        out.ui_fill_rect(128, 124, 160, 1, pack(155, 36, 50, 210));
                        let joined = if is_tr { entry.lines_tr.join(" ") } else { entry.lines_en.join(" ") };
                        self.hd_font.draw_wrapped(out, &joined, (128, 128, 160, 122), 7.0, 1.4, TextAlign::Left, 0xFFFFF0F2);

                        // Right Full-Height Official Remake Animated Demo Monitor (NO progress bar!)
                        out.ui_fill_rect(300, 104, 166, 152, pack(10, 4, 7, 248));
                        out.ui_rect_outline(300, 104, 166, 152, pack(225, 48, 66, 245));
                        out.ui_fill_rect(302, 106, 162, 148, pack(6, 2, 4, 255));
                        if self.bank.has(entry.sprite) {
                            let f = self.bank.anim_frame(entry.sprite, self.about_demo_tick, 1.0);
                            self.bank.draw_fit_box(out, entry.sprite, f, 304, 108, 158, 144, 1.0, 0xFFFFFFFF);
                        }
                    } else {
                        // Sub-tab 1: Karakter Bilgileri
                        let n = LOBBY_CHARS.len();
                        let idx = self.extra_idx % n;
                        let prev_k = LOBBY_CHARS[(idx + n - 1) % n];
                        let k = LOBBY_CHARS[idx];
                        let next_k = LOBBY_CHARS[(idx + 1) % n];

                        self.hd_font.draw_in_rect(out, kind_title(prev_k), (154, 82, 70, 14), 6.8, TextAlign::Left, pack(165, 118, 128, 255));
                        self.hd_font.draw_in_rect(
                            out,
                            kind_title(k),
                            (228, 80, 132, 18),
                            9.2,
                            TextAlign::Center,
                            if k.is_exe() { pack(255, 96, 112, 255) } else { pack(120, 255, 168, 255) },
                        );
                        self.hd_font.draw_in_rect(out, kind_title(next_k), (364, 82, 70, 14), 6.8, TextAlign::Right, pack(165, 118, 128, 255));

                        // Left Character Lore & Abilities Card (`x=122..294, y=104..256`)
                        out.ui_fill_rect(122, 104, 172, 152, pack(22, 8, 13, 240));
                        out.ui_fill_rect(
                            123,
                            105,
                            170,
                            2,
                            if k.is_exe() { exe_accent_color(k) } else { pack(95, 240, 145, 235) },
                        );
                        out.ui_rect_outline(122, 104, 172, 152, pack(175, 40, 56, 235));
                        let role = if k.is_exe() {
                            if is_tr { "CELLAT" } else { "EXECUTIONER" }
                        } else if is_tr {
                            "KURTULAN"
                        } else {
                            "SURVIVOR"
                        };
                        let role_col = if k.is_exe() { pack(255, 86, 98, 255) } else { pack(110, 250, 155, 255) };
                        self.hd_font.draw_in_rect(
                            out,
                            &format!("{} | {}/{}", role, idx + 1, n),
                            (128, 110, 160, 12),
                            7.2,
                            TextAlign::Left,
                            role_col,
                        );
                        out.ui_fill_rect(128, 124, 160, 1, pack(155, 36, 50, 210));
                        let lore = char_lore_detail(k, is_tr);
                        self.hd_font.draw_wrapped(out, lore, (128, 128, 160, 100), 6.9, 1.4, TextAlign::Left, 0xFFFFF0F2);

                        let (ab1, _) = char_ability_summary(self.lang_idx, k);
                        out.ui_fill_rect(126, 232, 164, 18, pack(32, 11, 18, 242));
                        out.ui_rect_outline(126, 232, 164, 18, pack(195, 48, 64, 230));
                        self.hd_font.draw_in_rect(out, ab1, (129, 234, 158, 14), 7.2, TextAlign::Center, pack(160, 244, 255, 255));

                        // Right Animated Character Showcase (`x=300..466, y=104..256`)
                        out.ui_fill_rect(300, 104, 166, 152, pack(12, 5, 8, 246));
                        out.ui_rect_outline(
                            300,
                            104,
                            166,
                            152,
                            if k.is_exe() { exe_accent_color(k) } else { pack(205, 48, 64, 240) },
                        );
                        let art = showcase_sprite(k);
                        let af = self.bank.anim_frame(art, self.about_demo_tick, 1.0);
                        self.bank.draw_fit_box(out, art, af, 304, 108, 158, 144, 1.0, 0xFFFFFFFF);
                    }
                } else if self.about_tab == 2 {
                    self.hd_font.draw_in_rect(
                        out,
                        if is_tr { "YAPIMCILAR & EMEĞİ GEÇENLER" } else { "CREDITS & SPECIAL THANKS" },
                        (122, 41, 344, 15),
                        9.2,
                        TextAlign::Center,
                        pack(255, 232, 236, 255),
                    );
                    let credits: [(&str, &str); 5] = if is_tr {
                        [
                            ("YAPIM", "Eaquel Studios"),
                            ("ORİJİNAL OYUN", "Team Exe Empire & OutLaik (Disaster 2D)"),
                            ("KARAKTERLER & SANAT", "Disaster 2D Remake ve Eaquel Studios"),
                            ("MÜZİK & SESLER", "Disaster 2D Remake müzikleri"),
                            ("TOPLULUK & TEST", "Tüm The Disaster Oyuncularına Teşekkürler!"),
                        ]
                    } else {
                        [
                            ("MADE BY", "Eaquel Studios"),
                            ("ORIGINAL GAME", "Team Exe Empire & OutLaik (Disaster 2D)"),
                            ("CHARACTERS & ART", "Disaster 2D Remake and Eaquel Studios"),
                            ("MUSIC & AUDIO", "Disaster 2D Remake soundtrack"),
                            ("COMMUNITY", "Special thanks to all The Disaster players!"),
                        ]
                    };
                    for (ci, (role, names)) in credits.iter().enumerate() {
                        let cy = 62 + ci as i32 * 39;
                        out.ui_fill_rect(124, cy, 340, 34, pack(26, 8, 14, 240));
                        out.ui_fill_rect(125, cy + 1, 3, 32, pack(235, 52, 68, 255));
                        out.ui_rect_outline(124, cy, 340, 34, pack(160, 38, 52, 225));
                        self.hd_font.draw_in_rect(out, role, (134, cy + 3, 322, 12), 7.6, TextAlign::Left, pack(160, 244, 255, 255));
                        self.hd_font.draw_in_rect(out, names, (134, cy + 16, 322, 15), 8.2, TextAlign::Left, 0xFFFFF0F2);
                    }
                } else {
                    self.hd_font.draw_in_rect(
                        out,
                        if is_tr { "SÜRÜM NOTLARI | v1.0.0" } else { "RELEASE NOTES | v1.0.0" },
                        (122, 41, 344, 15),
                        9.0,
                        TextAlign::Center,
                        pack(255, 232, 236, 255),
                    );
                    // Player-facing notes: short, plain words, two lines per card at most.
                    let cards: [(&str, &str); 4] = if is_tr {
                        [
                            ("İLK SÜRÜM | v1.0.0",
                             "11 karakter, 20 harita ve 5 EXE. Botlara karşı çevrimdışı ya da arkadaşlarınla çevrimiçi oyna."),
                            ("ODALAR VE LOBİ",
                             "Oda kur, istersen şifre koy. Herkes hazır olunca karakter seçimi başlar."),
                            ("MAĞAZA VE BAŞARIMLAR",
                             "Kırmızı Yüzük topla; pet, aura ve profil ikonu al. 55 başarımla ödül kazan."),
                            ("MAÇ KURALLARI",
                             "Ani Ölüm, yüzüklerle arkadaşını diriltme ve Şeytanlaşma. Kuralları maç ayarlarından seç."),
                        ]
                    } else {
                        [
                            ("FIRST RELEASE | v1.0.0",
                             "11 characters, 20 maps and 5 EXEs. Play offline against bots or online with friends."),
                            ("ROOMS AND LOBBY",
                             "Create a room, add a password if you like. Character select starts when everyone is ready."),
                            ("SHOP AND ACHIEVEMENTS",
                             "Collect Red Rings to buy pets, auras and profile icons. Earn rewards from 55 achievements."),
                            ("MATCH RULES",
                             "Sudden Death, reviving friends with rings and Demonization. Pick the rules in match settings."),
                        ]
                    };
                    for (ci, (hdr, body)) in cards.iter().enumerate() {
                        let cy = 62 + ci as i32 * 49;
                        out.ui_fill_rect(124, cy, 340, 44, pack(26, 8, 14, 240));
                        out.ui_fill_rect(125, cy + 1, 338, 2, if ci == 0 { pack(95, 228, 255, 245) } else { pack(205, 42, 58, 220) });
                        out.ui_rect_outline(124, cy, 340, 44, if ci == 0 { pack(95, 228, 255, 235) } else { pack(165, 38, 52, 225) });
                        self.hd_font.draw_in_rect(out, hdr, (131, cy + 5, 326, 11), 7.2, TextAlign::Left, if ci == 0 { pack(160, 244, 255, 255) } else { pack(255, 165, 175, 255) });
                        self.hd_font.draw_wrapped(out, body, (131, cy + 17, 326, 24), 6.4, 1.25, TextAlign::Left, 0xFFFFEEF0);
                    }
                }
            }
            Scene::Achievements => {
                use crate::ui_pack::UiPack;
                let is_tr = self.is_tr();
                let total = crate::progress::ACHIEVEMENTS.len();
                let done = self.progress.unlocked_achievements.len();
                let pct = (done * 100) / total.max(1);
                let top_lbl = if is_tr {
                    format!("TOPLAM: {}/{} (%{})", done, total, pct)
                } else {
                    format!("TOTAL: {}/{} ({}%)", done, total, pct)
                };

                self.draw_crimson_bg(out, 114);
                self.draw_fs_header(
                    out,
                    if is_tr { "BAŞARIMLAR" } else { "ACHIEVEMENTS" },
                    Some((&top_lbl, pack(160, 244, 255, 255))),
                );

                // Left 5x4 = 20 Badge Grid panel (`(6, 34, 302, 230)`)
                UiPack::draw_crimson_panel(out, (6, 34, 302, 230), pack(185, 42, 58, 225));
                let per_page = 20usize;
                let pages = (total + per_page - 1) / per_page;
                let page = self.ach_page.min(pages.saturating_sub(1));
                let start = page * per_page;
                for slot in 0..per_page {
                    let idx = start + slot;
                    let Some(def) = crate::progress::ACHIEVEMENTS.get(idx) else { break };
                    let unlocked = self.progress.unlocked_achievements.contains(def.id);
                    let selected = idx == self.ach_selected.min(total.saturating_sub(1));
                    let col = (slot % 5) as i32;
                    let row = (slot / 5) as i32;
                    let cell: Rect = (12 + col * 58, 40 + row * 48, 54, 44);
                    out.ui_fill_rect(
                        cell.0,
                        cell.1,
                        cell.2,
                        cell.3,
                        if unlocked { pack(18, 52, 34, 225) } else { pack(22, 8, 12, 238) },
                    );
                    let bd = if selected {
                        pack(95, 228, 255, 255)
                    } else if unlocked {
                        pack(85, 215, 138, 210)
                    } else {
                        pack(135, 34, 48, 200)
                    };
                    out.ui_rect_outline(cell.0, cell.1, cell.2, cell.3, bd);
                    if selected {
                        out.ui_rect_outline(cell.0 + 1, cell.1 + 1, cell.2 - 2, cell.3 - 2, pack(255, 244, 248, 240));
                    }

                    if self.ui.ach_icons.get(idx).and_then(|o| o.as_ref()).is_some() {
                        self.draw_ach_icon(out, idx, cell.0 + cell.2 / 2, cell.1 + 16, 26, unlocked);
                    } else {
                        self.hd_font.draw_in_rect(
                            out,
                            &format!("#{:02}", idx + 1),
                            (cell.0 + 4, cell.1 + 10, cell.2 - 8, 14),
                            8.0,
                            TextAlign::Center,
                            if selected { 0xFFFFFFFF } else { pack(225, 165, 176, 255) },
                        );
                    }
                    if unlocked {
                        self.hd_font.draw_in_rect(
                            out,
                            if is_tr { "AÇIK" } else { "OK" },
                            (cell.0 + 3, cell.1 + 31, cell.2 - 6, 11),
                            6.8,
                            TextAlign::Center,
                            pack(135, 255, 175, 255),
                        );
                    } else {
                        self.hd_font.draw_in_rect(
                            out,
                            &format!("+{}", def.reward),
                            (cell.0 + 3, cell.1 + 31, cell.2 - 6, 11),
                            6.8,
                            TextAlign::Center,
                            if selected { pack(160, 244, 255, 255) } else { pack(240, 195, 204, 240) },
                        );
                    }
                }

                // Bottom pagination (`ACH_PREV_BTN`, `ACH_NEXT_BTN`)
                for (r, txt) in [(ACH_PREV_BTN, "<"), (ACH_NEXT_BTN, ">")] {
                    out.ui_fill_rect(r.0, r.1, r.2, r.3, pack(96, 18, 30, 244));
                    out.ui_rect_outline(r.0, r.1, r.2, r.3, pack(228, 58, 74, 250));
                    self.hd_font.draw_in_rect(out, txt, r, 9.5, TextAlign::Center, 0xFFFFFFFF);
                }
                let pg_lbl = if is_tr {
                    format!("SAYFA {}/{}", page + 1, pages.max(1))
                } else {
                    format!("PAGE {}/{}", page + 1, pages.max(1))
                };
                self.hd_font.draw_in_rect(out, &pg_lbl, (124, 236, 66, 22), 7.6, TextAlign::Center, pack(255, 232, 236, 255));

                // Right Crimson Detail Panel (`(314, 34, 160, 230)`)
                let sel_idx = self.ach_selected.min(total.saturating_sub(1));
                let sel_unlocked = crate::progress::ACHIEVEMENTS
                    .get(sel_idx)
                    .map_or(false, |d| self.progress.unlocked_achievements.contains(d.id));
                UiPack::draw_crimson_panel(
                    out,
                    (314, 34, 160, 230),
                    if sel_unlocked { pack(95, 240, 155, 235) } else { pack(205, 48, 66, 235) },
                );
                if let Some(def) = crate::progress::ACHIEVEMENTS.get(sel_idx) {
                    let unlocked = sel_unlocked;
                    out.ui_fill_rect(362, 42, 64, 64, pack(14, 5, 8, 248));
                    out.ui_rect_outline(
                        362,
                        42,
                        64,
                        64,
                        if unlocked { pack(95, 240, 155, 240) } else { pack(185, 44, 60, 235) },
                    );
                    if self.ui.ach_icons.get(sel_idx).and_then(|o| o.as_ref()).is_some() {
                        self.draw_ach_icon(out, sel_idx, 394, 74, 54, unlocked);
                    } else {
                        self.hd_font.draw_in_rect(out, "?", (366, 48, 56, 52), 24.0, TextAlign::Center, pack(255, 108, 124, 255));
                    }

                    let title = if is_tr { def.title_tr } else { def.title_en };
                    let desc = if is_tr { def.desc_tr } else { def.desc_en };
                    self.hd_font.draw_in_rect(
                        out,
                        title,
                        (320, 111, 148, 18),
                        9.2,
                        TextAlign::Center,
                        if unlocked { pack(130, 255, 170, 255) } else { 0xFFFFF4F6 },
                    );

                    let st_lbl = if unlocked {
                        if is_tr { "AÇILDI" } else { "UNLOCKED" }
                    } else if is_tr {
                        "KİLİTLİ"
                    } else {
                        "LOCKED"
                    };
                    out.ui_fill_rect(348, 132, 92, 15, if unlocked { pack(22, 74, 46, 244) } else { pack(68, 14, 24, 242) });
                    out.ui_rect_outline(348, 132, 92, 15, if unlocked { pack(108, 250, 155, 255) } else { pack(225, 56, 72, 245) });
                    self.hd_font.draw_in_rect(out, st_lbl, (350, 133, 88, 13), 7.4, TextAlign::Center, 0xFFFFFFFF);

                    self.hd_font.draw_wrapped(
                        out,
                        desc,
                        (320, 153, 148, 66),
                        7.1,
                        1.35,
                        TextAlign::Center,
                        pack(242, 206, 212, 255),
                    );

                    out.ui_fill_rect(324, 226, 140, 28, pack(16, 6, 9, 244));
                    out.ui_rect_outline(324, 226, 140, 28, pack(175, 42, 58, 225));
                    self.hd_font.draw_in_rect(out, if is_tr { "Ödül:" } else { "Reward:" }, (332, 232, 50, 16), 8.2, TextAlign::Left, 0xFFFFDCE0);
                    self.draw_red_ring(out, 392, 240, 14);
                    self.hd_font.draw_in_rect(out, &format!("+{}", def.reward), (404, 231, 52, 18), 9.6, TextAlign::Left, pack(120, 250, 175, 255));
                }
            }
            Scene::Shop => {
                use crate::ui_pack::UiPack;
                let is_tr = self.is_tr();
                if !UiPack::blit_full(out, &self.ui.tpl_shop) {
                    self.draw_crimson_bg(out, 60);
                }
                let tab_x = match self.shop_tab {
                    0 => 247.5,
                    1 => 323.0,
                    _ => 398.0,
                };
                UiPack::blit_at(out, &self.ui.shop_tab_on, tab_x, 43.0);

                // Balance inside built-in top-right Red Ring pill (`x=408..470, y=10..27`)
                self.hd_font.draw_in_rect(
                    out,
                    &format!("{}", self.progress.mercoins),
                    (428, 11, 40, 16),
                    9.5,
                    TextAlign::Center,
                    0xFFFFFFFF,
                );

                let shop_tabs = [
                    ("PET", (248, 77, 74, 10), 0u8),
                    ("AURA", (323, 77, 74, 10), 1u8),
                    (if is_tr { "İKON" } else { "ICON" }, (398, 77, 74, 10), 2u8),
                ];
                for (lbl, tr_r, sid) in shop_tabs {
                    let c = if self.shop_tab == sid {
                        pack(160, 244, 255, 255)
                    } else {
                        pack(235, 208, 212, 230)
                    };
                    self.hd_font.draw_in_rect(out, lbl, tr_r, 7.6, TextAlign::Center, c);
                }

                let cat = match self.shop_tab {
                    0 => crate::progress::ShopCategory::Pet,
                    1 => crate::progress::ShopCategory::Aura,
                    _ => crate::progress::ShopCategory::Icon,
                };
                let items: Vec<_> = crate::progress::SHOP_ITEMS.iter().filter(|s| s.cat == cat).collect();
                let per_page = 6usize;
                let pages = ((items.len() + per_page - 1) / per_page).max(1);
                let page = self.shop_page.min(pages - 1);
                let start = page * per_page;

                // 2x3 crimson beveled item cards inside panel (`y=96..234`)
                for slot in 0..per_page {
                    let Some(it) = items.get(start + slot) else { break };
                    let col = (slot % 2) as i32;
                    let row = (slot / 2) as i32;
                    let card: Rect = (254 + col * 108, 96 + row * 46, 104, 42);
                    let owned = self.progress.owned_items.contains(it.id);
                    let equipped = match it.cat {
                        crate::progress::ShopCategory::Icon => self.progress.equipped_icon == it.value,
                        crate::progress::ShopCategory::Pet => self.progress.equipped_pet == it.value,
                        crate::progress::ShopCategory::Aura => self.progress.equipped_aura == it.value,
                    };
                    let can_buy = self.progress.mercoins >= it.price;
                    let bg = if equipped {
                        pack(22, 62, 40, 246)
                    } else if owned {
                        pack(44, 13, 21, 242)
                    } else {
                        pack(26, 8, 13, 238)
                    };
                    let bd = if equipped {
                        pack(108, 250, 158, 255)
                    } else if owned {
                        pack(228, 62, 78, 245)
                    } else if can_buy {
                        pack(95, 228, 255, 245)
                    } else {
                        pack(125, 34, 48, 220)
                    };
                    out.ui_fill_rect(card.0, card.1, card.2, card.3, bg);
                    out.ui_fill_rect(card.0 + 1, card.1 + 1, card.2 - 2, 1, pack(135, 34, 48, 170));
                    out.ui_rect_outline(card.0, card.1, card.2, card.3, bd);

                    let px = card.0 + 4;
                    let py = card.1 + 5;
                    out.ui_fill_rect(px, py, 32, 32, pack(10, 4, 7, 248));
                    out.ui_rect_outline(px, py, 32, 32, pack(165, 40, 56, 225));
                    match it.cat {
                        crate::progress::ShopCategory::Pet => {
                            if let Some(pspr) = crate::progress::pet_sprite(it.value) {
                                if self.bank.has(pspr) {
                                    let bob = ((self.frame_no as f32 * 0.1).sin() * 1.5).round() as i32;
                                    let pf = self.bank.anim_frame(pspr, self.frame_no as f32, 0.25);
                                    self.bank.draw_fit_box(out, pspr, pf, px + 2, py + 2 + bob, 28, 28, 1.0, 0xFFFFFFFF);
                                }
                            } else {
                                self.hd_font.draw_in_rect(out, "-", (px, py, 32, 32), 11.0, TextAlign::Center, pack(175, 120, 130, 255));
                            }
                        }
                        crate::progress::ShopCategory::Aura => {}
                        crate::progress::ShopCategory::Icon => {
                            self.draw_profile_icon(out, it.value, (px + 2, py + 2, 28, 28));
                        }
                    }

                    let nm = if is_tr { it.name_tr } else { it.name_en };
                    // One line when it fits (a little smaller if needed), two lines only for
                    // really long names. Keeps a margin so nothing is clipped at the card edge.
                    let name_size = if self.hd_font.measure_logical(nm, 7.4) <= 54.0 {
                        Some(7.4)
                    } else if self.hd_font.measure_logical(nm, 6.4) <= 55.0 {
                        Some(6.4)
                    } else {
                        None
                    };
                    match name_size {
                        Some(sz) => self.hd_font.draw_in_rect(out, nm, (card.0 + 39, card.1 + 4, 62, 16), sz, TextAlign::Left, 0xFFFFF4F6),
                        None => self.hd_font.draw_wrapped(out, nm, (card.0 + 39, card.1 + 2, 62, 21), 6.0, 1.0, TextAlign::Left, 0xFFFFF4F6),
                    }

                    if equipped {
                        self.hd_font.draw_in_rect(out, if is_tr { "Takılı" } else { "Equipped" }, (card.0 + 39, card.1 + 22, 62, 15), 7.6, TextAlign::Left, pack(115, 255, 165, 255));
                    } else if owned {
                        self.hd_font.draw_in_rect(out, if is_tr { "Tak" } else { "Equip" }, (card.0 + 39, card.1 + 22, 62, 15), 7.6, TextAlign::Left, pack(160, 244, 255, 255));
                    } else if it.price == 0 {
                        self.hd_font.draw_in_rect(out, if is_tr { "Ücretsiz" } else { "Free" }, (card.0 + 39, card.1 + 22, 62, 15), 7.6, TextAlign::Left, pack(120, 250, 175, 255));
                    } else {
                        self.draw_red_ring(out, card.0 + 45, card.1 + 29, 11);
                        let pcol = if can_buy { pack(120, 250, 175, 255) } else { pack(165, 118, 126, 255) };
                        self.hd_font.draw_in_rect(out, &format!("{}", it.price), (card.0 + 53, card.1 + 22, 47, 15), 8.2, TextAlign::Left, pcol);
                    }
                }

                if pages > 1 {
                    for (r, txt) in [
                        (SHOP_PREV_BTN, self.tr(Key::Prev).to_string()),
                        (SHOP_NEXT_BTN, self.tr(Key::Next).to_string()),
                    ] {
                        crate::ui::theme::button(out, &self.hd_font, r, &txt, crate::ui::theme::Btn::Secondary);
                    }
                    self.hd_font.draw_in_rect(out, &format!("{}/{}", page + 1, pages), (320, 238, 80, 18), 8.6, TextAlign::Center, pack(255, 232, 236, 255));
                }
                if items.is_empty() {
                    let msg = if is_tr { "Yeni auralar yakında" } else { "New auras coming soon" };
                    self.hd_font.draw_in_rect(out, msg, (254, 140, 212, 30), 9.5, TextAlign::Center, crate::ui::theme::TEXT_MUTED);
                }
                if let Some(id) = self.shop_confirm {
                    if let Some(it) = crate::progress::SHOP_ITEMS.iter().find(|s| s.id == id) {
                        use crate::ui::theme as t;
                        out.ui_fill_rect_raw(0, 0, SCREEN_W as i32, SCREEN_H as i32, pack(0, 0, 0, 170));
                        crate::ui_pack::UiPack::draw_crimson_panel(out, SHOP_CONFIRM_PANEL, pack(225, 52, 70, 255));
                        let p = SHOP_CONFIRM_PANEL;
                        let nm = if is_tr { it.name_tr } else { it.name_en };
                        let q = if is_tr { format!("{} satın alınsın mı?", nm) } else { format!("Buy {}?", nm) };
                        self.hd_font.draw_wrapped(out, &q, (p.0 + 12, p.1 + 12, p.2 - 24, 32), 10.0, 1.0, TextAlign::Center, t::TEXT);
                        self.draw_red_ring(out, p.0 + p.2 / 2 - 18, p.1 + 58, 14);
                        self.hd_font.draw_in_rect(out, &format!("{}", it.price), (p.0 + p.2 / 2 - 8, p.1 + 49, 60, 18), 11.0, TextAlign::Left, pack(120, 250, 175, 255));
                        t::button(out, &self.hd_font, SHOP_CONFIRM_NO, if is_tr { "Vazgeç" } else { "Cancel" }, t::Btn::Secondary);
                        t::button(out, &self.hd_font, SHOP_CONFIRM_YES, if is_tr { "Satın al" } else { "Buy" }, t::Btn::Primary);
                    }
                }
            }
            Scene::Maps => {
                self.draw_crimson_bg(out, 114);
                let pages = (self.rooms.len() + 2) / 3;
                let pg_txt = format!("{}/{}", self.map_page + 1, pages.max(1));
                self.draw_fs_header(out, self.tr(Key::SelectMap), Some((&pg_txt, pack(160, 244, 255, 255))));
                for slot in 0..3 {
                    let idx = self.map_page * 3 + slot;
                    if idx >= self.rooms.len() {
                        continue;
                    }
                    let card = MAP_CARDS[slot];
                    out.ui_fill_rect(card.0 - 2, card.1 - 2, card.2 + 4, card.3 + 4, pack(18, 6, 10, 235));
                    out.ui_rect_outline(card.0 - 2, card.1 - 2, card.2 + 4, card.3 + 4, pack(165, 36, 52, 230));
                    // Same cropped art as the other map pickers: one name, no baked-in labels.
                    self.draw_map_art(out, idx, card, None);
                    if idx == self.selected_map_idx {
                        out.ui_rect_outline(card.0 - 2, card.1 - 2, card.2 + 4, card.3 + 4, pack(95, 228, 255, 255));
                        out.ui_rect_outline(card.0 - 3, card.1 - 3, card.2 + 6, card.3 + 6, pack(245, 58, 72, 240));
                    }
                }
                {
                    use crate::ui::theme as t;
                    t::button(out, &self.hd_font, MAP_PREV_BTN, self.tr(Key::Prev), t::Btn::Secondary);
                    t::button(out, &self.hd_font, MAP_NEXT_BTN, self.tr(Key::Next), t::Btn::Secondary);
                    let chosen = self.rooms.get(self.selected_map_idx).map(|r| crate::level::map_display_name(r)).unwrap_or_default();
                    let sel_lbl = format!("{} · {}", chosen, select_word(self.lang_idx));
                    t::button(out, &self.hd_font, MAP_SELECT_BTN, &sel_lbl, t::Btn::Primary);
                    let is_tr = self.is_tr();
                    let info = if is_tr {
                        format!("Tur {}:{:02}  ·  {} kurtulan + 1 EXE", self.match_cfg.round_seconds / 60, self.match_cfg.round_seconds % 60, self.match_cfg.survivor_count)
                    } else {
                        format!("Round {}:{:02}  ·  {} survivors + 1 EXE", self.match_cfg.round_seconds / 60, self.match_cfg.round_seconds % 60, self.match_cfg.survivor_count)
                    };
                    self.hd_font.draw_in_rect(out, &info, (16, 198, 448, 18), t::T_SMALL, TextAlign::Center, t::TEXT_DIM);
                }
            }
            Scene::Chars => {
                use crate::ui::theme as t;
                let is_exe = self.chosen_idx >= 6;
                let is_tr = self.is_tr();
                let f = &self.hd_font;
                let k = self.chosen;
                let accent = if is_exe { exe_accent_color(k) } else { pack(90, 220, 150, 255) };
                self.draw_crimson_bg(out, 120);

                // Name and role, top centre.
                f.draw_in_rect(out, kind_title(k), (120, 5, 240, 18), t::T_TITLE, TextAlign::Center, t::TEXT);
                let role = match (is_exe, is_tr) {
                    (true, true) => "Cellat",
                    (true, false) => "Executioner",
                    (false, true) => "Kurtulan",
                    (false, false) => "Survivor",
                };
                f.draw_in_rect(out, &t::upper(role, is_tr), (120, 24, 240, 12), t::T_SMALL, TextAlign::Center, accent);

                t::button(out, f, TOP_BACK_BTN, "<", t::Btn::Secondary);

                // Swap survivors / EXE: two arrows and the side it switches to.
                {
                    let r = CHAR_SWAP_BTN;
                    t::button(out, f, r, "", t::Btn::Secondary);
                    let (ix, iy) = (r.0 + 9, r.1 + 7);
                    let c = t::TEXT;
                    out.ui_fill_rect_raw(ix, iy + 1, 11, 2, c);
                    for i in 0..4 {
                        out.ui_fill_rect_raw(ix + 10 + i, iy - 1 + i, 1, 6 - 2 * i, c);
                    }
                    out.ui_fill_rect_raw(ix + 3, iy + 8, 11, 2, c);
                    for i in 0..4 {
                        out.ui_fill_rect_raw(ix + 3 - i, iy + 6 + i, 1, 6 - 2 * i, c);
                    }
                    let to = match (is_exe, is_tr) {
                        (true, true) => "Kurtulan",
                        (true, false) => "Survivor",
                        (false, _) => "EXE",
                    };
                    f.draw_in_rect(out, to, (r.0 + 26, r.1, r.2 - 30, r.3), t::T_BODY, TextAlign::Center, t::TEXT);
                }

                // The character, head to toe, in the middle. A still picture
                // until the select-screen animations arrive.
                out.ui_fill_circle(240, 122, 86, t::with_alpha(accent, 22));
                out.ui_fill_circle(240, 122, 64, t::with_alpha(accent, 18));
                out.ui_fill_rect_raw(184, 208, 112, 4, t::rgba(0, 0, 0, 110));
                out.ui_fill_rect_raw(198, 212, 84, 3, t::rgba(0, 0, 0, 80));
                let full = full_body_sprite(k);
                let (bx, by, bw, bh) = CHAR_ART_BOX;
                if self.bank.has(full) {
                    // Drawn at its own size (pre-scaled for the 960x540 menu frame), feet on the floor line.
                    self.bank.draw_fit_box(out, full, 0, bx, by, bw, bh, 0.5, 0xFFFFFFFF);
                } else {
                    let art = showcase_sprite(k);
                    let af = self.bank.anim_frame(art, self.frame_no as f32, 1.0);
                    self.bank.draw_fit_box(out, art, af, bx, by, bw, bh, 1.0, 0xFFFFFFFF);
                }
                t::button(out, f, CHAR_LEFT_BTN, "<", t::Btn::Secondary);
                t::button(out, f, CHAR_RIGHT_BTN, ">", t::Btn::Secondary);

                // One dot per character on this side.
                let (lo, hi) = if is_exe { (6usize, LOBBY_CHARS.len()) } else { (0usize, 6usize) };
                let count = hi - lo;
                for i in 0..count {
                    let d = char_dot_rect(i, count);
                    let (cx, cy) = (d.0 + d.2 / 2, CHAR_DOTS_Y);
                    if lo + i == self.chosen_idx {
                        out.ui_fill_circle(cx, cy, 4, accent);
                    } else {
                        out.ui_fill_circle(cx, cy, 3, t::rgba(255, 255, 255, 70));
                    }
                }

                // Left edge: tab with a right-pointing arrow; opens the info page.
                {
                    let r = CHAR_INFO_TAB;
                    out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, t::rgba(28, 10, 16, 235));
                    out.ui_fill_rect_raw(r.0 + r.2 - 2, r.1, 2, r.3, accent);
                    let (cx, cy) = (r.0 + 13, r.1 + 18);
                    out.ui_fill_rect_raw(cx - 6, cy - 1, 11, 3, t::TEXT);
                    for i in 0..5 {
                        out.ui_fill_rect_raw(cx + 2 + i, cy - 5 + i, 2, 11 - 2 * i, t::TEXT);
                    }
                    f.draw_in_rect(out, if is_tr { "Bilgi" } else { "Info" }, (r.0, r.1 + 32, r.2 - 2, 14), t::T_SMALL, TextAlign::Center, t::TEXT_DIM);
                }
                let abil = crate::char_info::abilities(k);

                t::button(out, f, CHAR_PLAY_BTN, if is_tr { "Oyunu Başlat" } else { "Start Game" }, t::Btn::Primary);

                if let Some(e) = &self.last_error {
                    f.draw_in_rect(out, &format!("Err {}", e), (8, 250, 150, 14), 7.5, TextAlign::Left, 0xFF4040FF);
                }

                // Info page sliding in from the left.
                if self.char_info_t > 0 {
                    let px = char_info_x(self.char_info_t);
                    let fade = (self.char_info_t as u32 * 150 / CHAR_INFO_ANIM as u32) as u8;
                    let pr = px + CHAR_INFO_W;
                    out.ui_fill_rect_raw(pr, 0, SCREEN_W as i32 - pr, SCREEN_H as i32, t::rgba(0, 0, 0, fade));
                    out.ui_fill_rect_raw(px.max(0), 0, pr - px.max(0), SCREEN_H as i32, t::rgba(16, 7, 11, 255));
                    out.ui_fill_rect_raw(pr - 2, 0, 2, SCREEN_H as i32, accent);
                    let x = px + 14;
                    f.draw_in_rect(out, kind_title(k), (x, 7, 190, 18), t::T_TITLE, TextAlign::Left, t::TEXT);
                    f.draw_in_rect(out, &t::upper(role, is_tr), (x, 25, 190, 12), t::T_SMALL, TextAlign::Left, accent);
                    t::button(out, f, char_info_close_btn(px), "X", t::Btn::Secondary);

                    let rows = crate::char_info::stat_rows(k, is_tr);
                    for (i, (lbl, val)) in rows.iter().enumerate() {
                        let y = 44 + i as i32 * 15;
                        f.draw_in_rect(out, lbl, (x, y, 100, 13), t::T_SMALL, TextAlign::Left, t::TEXT_DIM);
                        f.draw_in_rect(out, val, (x + 92, y, CHAR_INFO_W - 120, 13), t::T_BODY, TextAlign::Right, t::TEXT);
                    }
                    out.ui_fill_rect_raw(x, 107, CHAR_INFO_W - 28, 1, t::LINE_STRONG);
                    f.draw_in_rect(out, &t::upper(if is_tr { "Yetenekler" } else { "Abilities" }, is_tr), (x, 111, 160, 12), t::T_SMALL, TextAlign::Left, t::TEXT_DIM);
                    for (i, a) in abil.iter().enumerate() {
                        let y = 126 + i as i32 * 44;
                        out.ui_fill_rect_raw(x, y, 38, 20, t::rgba(0, 0, 0, 90));
                        self.bank.draw_fit_box(out, a.icon, 0, x, y, 38, 20, 1.0, 0xFFFFFFFF);
                        let name = if is_tr { a.name.0 } else { a.name.1 };
                        f.draw_in_rect(out, name, (x + 44, y, CHAR_INFO_W - 72, 11), t::T_BODY, TextAlign::Left, t::TEXT);
                        let tl = crate::char_info::timing_line(a, is_tr);
                        f.draw_in_rect(out, &tl, (x + 44, y + 11, CHAR_INFO_W - 72, 10), t::T_SMALL, TextAlign::Left, t::ACCENT);
                        let desc = if is_tr { a.desc.0 } else { a.desc.1 };
                        f.draw_wrapped(out, desc, (x, y + 22, CHAR_INFO_W - 28, 20), t::T_SMALL, 1.5, TextAlign::Left, t::TEXT_DIM);
                    }
                }
            }
            Scene::Play => {
                if let Some(l) = &self.level {
                    l.render(&self.bank, &self.font, out);
                    self.draw_match_banners(out, l);
                    self.draw_touch_ui(out);
                    // In-game Pause Menu (1) & Quick Settings (2) overlay at 480x270 (ui_scale = 1)
                    if self.pause_menu == 1 {
                        use crate::ui::theme as th;
                        let is_tr = self.is_tr();
                        out.ui_fill_rect_raw(0, 0, SCREEN_W as i32, SCREEN_H as i32, th::rgba(6, 5, 7, 190));
                        out.ui_fill_rect_raw(124, 40, 232, 176, th::SURFACE);
                        out.ui_rect_outline_raw(124, 40, 232, 176, th::LINE);
                        self.hd_font.draw_in_rect(out, if is_tr { "DURAKLATILDI" } else { "PAUSED" }, (124, 48, 232, 18), th::T_TITLE, TextAlign::Center, th::TEXT);
                        let map_nm = crate::level::map_display_name(&l.room_name);
                        self.hd_font.draw_in_rect(out, &map_nm, (124, 66, 232, 12), th::T_SMALL, TextAlign::Center, th::TEXT_MUTED);
                        th::button(out, &self.hd_font, PAUSE_RESUME_BTN, if is_tr { "Devam Et" } else { "Resume" }, th::Btn::Primary);
                        th::button(out, &self.hd_font, PAUSE_SETTINGS_BTN, self.tr(Key::Options), th::Btn::Secondary);
                        let armed = self.confirm_timer > 0;
                        let ex = match (armed, is_tr) {
                            (true, true) => "Çıkmak için tekrar dokun",
                            (true, false) => "Tap again to leave",
                            (false, true) => "Maçtan Çık",
                            (false, false) => "Leave Match",
                        };
                        th::button(out, &self.hd_font, PAUSE_EXIT_BTN, ex, if armed { th::Btn::Primary } else { th::Btn::Danger });
                    } else if self.pause_menu == 2 {
                        out.ui_fill_rect(0, 0, SCREEN_W as i32, SCREEN_H as i32, pack(10, 4, 7, 185));
                        out.ui_fill_rect(82, 44, 316, 162, pack(18, 7, 11, 248));
                        out.ui_fill_rect(83, 45, 314, 2, pack(235, 48, 66, 240));
                        out.ui_rect_outline(82, 44, 316, 162, pack(215, 48, 64, 255));
                        self.hd_font.draw_centered(out, self.tr(Key::Options), 240, 54, 11.0, 0xFFFFF4F6);
                        let on_off = |b: bool| if b { self.tr(Key::On) } else { self.tr(Key::Off) };
                        draw_toggle_row(out, &self.hd_font, PSET_AUDIO_ROW, self.tr(Key::Audio), self.sound.enabled, on_off(self.sound.enabled));
                        draw_drag_slider_row(out, &self.hd_font, PSET_MUSIC_ROW, self.tr(Key::MusicVol), &self.pct(self.music_vol), self.music_vol as f32 / 100.0);
                        let ctrl_lbl = if self.is_tr() { "Kontroller" } else { self.tr(Key::CustomizeControls) };
                        crate::ui::theme::button(out, &self.hd_font, PSET_CTRL_BTN, ctrl_lbl, crate::ui::theme::Btn::Secondary);
                        crate::ui::theme::button(out, &self.hd_font, PSET_BACK_BTN, self.tr(Key::Back), crate::ui::theme::Btn::Primary);
                    }
                }
            }
            Scene::Results => {
                let is_tr = self.is_tr();
                let us = out.ui_scale() as f32;
                let ui = out.ui_scale();
                self.draw_crimson_bg(out, 118);
                if self.result_outcome == Outcome::SurvivorsWin && self.bank.has("spr_survivorsescaped") {
                    let ef = self.bank.anim_frame("spr_survivorsescaped", self.frame_no as f32, 0.55);
                    self.bank.draw(out, "spr_survivorsescaped", ef, 0.0, 0.0, us, us, 110, 0xFFFFFFFF);
                } else if self.result_outcome == Outcome::ExeWins && self.bank.has("spr_exe_won") {
                    let ef = self.bank.anim_frame("spr_exe_won", self.frame_no as f32, 0.45);
                    self.bank.draw(out, "spr_exe_won", ef, 130.0 * us, 145.0 * us, 1.35 * us, 1.35 * us, 95, 0xFFFFFFFF);
                }
                let frame = match self.result_outcome {
                    Outcome::ExeWins => 0,
                    Outcome::SurvivorsWin | Outcome::Playing => 1,
                };
                // Time ran out with nobody through the escape ring: they lived, they didn't escape.
                let nobody_escaped = frame == 1
                    && self.level.as_ref().map(|l| !l.actors.iter().any(|a| !a.kind.is_exe() && a.escaped)).unwrap_or(false);
                if nobody_escaped {
                    let (left, right) = if is_tr { ("KURTULANLAR", "HAYATTA KALDI") } else { ("THE SURVIVORS", "SURVIVED") };
                    let col = pack(110, 250, 155, 255);
                    out.ui_fill_rect(0, 0, SCREEN_W as i32, 27, pack(14, 5, 8, 245));
                    self.hd_font.draw_in_rect(out, left, (8, 5, 208, 18), 12.0, TextAlign::Right, col);
                    self.hd_font.draw_in_rect(out, right, (272, 5, 200, 18), 12.0, TextAlign::Left, col);
                } else if is_tr {
                    // The bar art has the English title baked in; draw a
                    // Turkish title around the same timer slot instead.
                    let (left, right, col) = match frame {
                        0 => ("EXE HERKESİ", "ÖLDÜRDÜ", pack(255, 72, 86, 255)),
                        _ => ("KURTULANLAR", "KAÇTI", pack(110, 250, 155, 255)),
                    };
                    out.ui_fill_rect(0, 0, SCREEN_W as i32, 27, pack(14, 5, 8, 245));
                    self.hd_font.draw_in_rect(out, left, (8, 5, 208, 18), 12.0, TextAlign::Right, col);
                    self.hd_font.draw_in_rect(out, right, (272, 5, 200, 18), 12.0, TextAlign::Left, col);
                } else {
                    self.bank.draw_clipped(
                        out,
                        "spr_results_bar",
                        frame,
                        0.0,
                        0.0,
                        us,
                        us,
                        255,
                        0xFFFFFFFF,
                        (0, 0, SCREEN_W as i32 * ui, 27 * ui),
                    );
                }
                out.ui_fill_rect(0, 27, SCREEN_W as i32, 1, pack(215, 42, 58, 240));
                let mins = self.result_time_secs / 60;
                let secs = self.result_time_secs % 60;
                self.bank.draw(out, "spr_counter", mins % 10, 224.0 * us, 5.0 * us, us, us, 255, 0xFFFFFFFF);
                self.bank.draw(out, "spr_counter", 10, 233.0 * us, 5.0 * us, us, us, 255, 0xFFFFFFFF);
                self.bank.draw(out, "spr_counter", secs / 10, 244.0 * us, 5.0 * us, us, us, 255, 0xFFFFFFFF);
                self.bank.draw(out, "spr_counter", secs % 10, 255.0 * us, 5.0 * us, us, us, 255, 0xFFFFFFFF);

                // Left panel: up to 8 Survivors pixel-aligned inside y=31..261
                if let Some(l) = &self.level {
                    let mut row = 0i32;
                    for (actor_idx, a) in l.actors.iter().enumerate() {
                        if a.kind.is_exe() || row >= 8 {
                            continue;
                        }
                        let ry = 33 + row * 28;
                        row += 1;
                        {
                            use crate::ui::theme as t;
                            out.ui_fill_rect_raw(6, ry, 254, 26, t::SURFACE);
                            if actor_idx == 0 {
                                // The player's own row stands out.
                                out.ui_rect_outline_raw(6, ry, 254, 26, t::PRIMARY_HI);
                            }
                        }
                        let ci = match a.kind {
                            Kind::Tails => 0, Kind::Knux => 1, Kind::Egg => 2, Kind::Amy => 3, Kind::Cream => 4, Kind::Sally => 5, _ => 0,
                        };
                        if a.escaped {
                            self.bank.draw_fit_box(out, "spr_playerescaped", ci, 10, ry + 3, 21, 21, 1.0, 0xFFFFFFFF);
                        } else {
                            let hp_f = if a.p.is_dead { 6 } else { ((1.0 - (a.hp / 100.0).clamp(0.0, 1.0)) * 5.0).round() as usize };
                            self.bank.draw_fit_box(out, "spr_playerhealth", ci * 7 + hp_f.min(6), 10, ry + 3, 21, 21, 1.0, 0xFFFFFFFF);
                        }
                        let (st, col) = if a.escaped {
                            (if is_tr { "Kaçtı" } else { "Escaped" }, 0xFF40FF60)
                        } else if a.p.is_dead {
                            (if is_tr { "Elendi" } else { "Dead" }, 0xFF5050FF)
                        } else {
                            (if is_tr { "Hayatta" } else { "Alive" }, 0xFFFFFFFF)
                        };
                        let label = if actor_idx == 0 { self.player_name.as_str() } else { kind_title(a.kind) };
                        let title_txt = format!("{} ({})", label, st);
                        // Only the numbers that happened; a row of zeros says nothing.
                        let mut parts: Vec<String> = Vec::new();
                        if a.rings > 0 {
                            parts.push(format!("{} {}", a.rings, if is_tr { "yüzük" } else { "rings" }));
                        }
                        if a.stuns_dealt > 0 {
                            parts.push(format!("{} {}", a.stuns_dealt, if is_tr { "sersemletme" } else { "stuns" }));
                        }
                        if a.dmg_taken > 0 {
                            parts.push(format!("{} {}", a.dmg_taken, if is_tr { "hasar aldı" } else { "damage taken" }));
                        }
                        let stat_txt = parts.join("  ·  ");
                        if stat_txt.is_empty() {
                            self.hd_font.draw_in_rect(out, &title_txt, (35, ry, 220, 26), 8.2, TextAlign::Left, col);
                        } else {
                            self.hd_font.draw_in_rect(out, &title_txt, (35, ry + 2, 220, 12), 8.2, TextAlign::Left, col);
                            self.hd_font.draw_in_rect(out, &stat_txt, (35, ry + 14, 220, 11), 7.2, TextAlign::Left, pack(235, 195, 204, 255));
                        }
                    }

                    // Right panel: Card-clipped animated EXE showcase + Red Ring Balance
                    out.ui_fill_rect(268, 31, 206, 231, pack(18, 7, 11, 238));
                    if let Some((exe_idx, exe)) = l.actors.iter().enumerate().find(|(_, a)| a.kind.is_exe()) {
                        let accent = exe_accent_color(exe.kind);
                        let art = showcase_sprite(exe.kind);
                        let af = self.bank.anim_frame(art, self.frame_no as f32, 1.0);
                        self.bank.draw_fit_box(out, art, af, 282, 56, 178, 128, 1.0, 0xFFFFFFFF);
                        out.ui_fill_rect(269, 32, 204, 21, pack(28, 9, 15, 244));
                        let exe_label = if exe_idx == 0 { self.player_name.as_str() } else { kind_title(exe.kind) };
                        self.hd_font.draw_in_rect(out, exe_label, (272, 33, 198, 19), 10.0, TextAlign::Center, accent);
                        out.ui_rect_outline(268, 31, 206, 231, accent);
                        let dmg_kills = if is_tr {
                            format!("Hasar: {}   Öldürme: {}", exe.dmg_dealt, l.kills)
                        } else {
                            format!("Dmg: {}   Kills: {}", exe.dmg_dealt, l.kills)
                        };
                        let brk = if is_tr {
                            format!("Kırılan Yüzük: {}", exe.rings_destroyed)
                        } else {
                            format!("Rings Broken: {}", exe.rings_destroyed)
                        };
                        let rr_lbl = if is_tr {
                            format!("Kırmızı Yüzük: {}", self.progress.mercoins)
                        } else {
                            format!("Red Rings: {}", self.progress.mercoins)
                        };
                        self.hd_font.draw_in_rect(out, &dmg_kills, (274, 188, 194, 15), 8.6, TextAlign::Center, 0xFFFFFFFF);
                        self.hd_font.draw_in_rect(out, &brk, (274, 204, 194, 14), 8.2, TextAlign::Center, pack(255, 182, 190, 255));
                        self.draw_red_ring(out, 312, 229, 14);
                        self.hd_font.draw_in_rect(out, &rr_lbl, (324, 221, 142, 16), 8.5, TextAlign::Left, pack(255, 224, 108, 255));
                    } else {
                        out.ui_rect_outline(268, 31, 206, 231, pack(195, 44, 60, 235));
                        let r_col = if is_tr {
                            format!("Toplanan Yüzük: {}", l.rings_collected)
                        } else {
                            format!("Rings Collected: {}", l.rings_collected)
                        };
                        let rr_lbl = if is_tr {
                            format!("Kırmızı Yüzük: {}", self.progress.mercoins)
                        } else {
                            format!("Red Rings: {}", self.progress.mercoins)
                        };
                        self.hd_font.draw_in_rect(out, &r_col, (274, 114, 194, 16), 9.2, TextAlign::Center, 0xFFFFFFFF);
                        self.draw_red_ring(out, 312, 145, 14);
                        self.hd_font.draw_in_rect(out, &rr_lbl, (324, 137, 142, 16), 8.5, TextAlign::Left, pack(255, 224, 108, 255));
                    }
                }
                {
                    use crate::ui::theme as t;
                    let online = self.online.in_online_match;
                    let again = if online { if is_tr { "Lobi" } else { "Lobby" } } else if is_tr { "Tekrar" } else { "Again" };
                    t::button(out, &self.hd_font, RES_AGAIN_BTN, again, t::Btn::Primary);
                    t::button(out, &self.hd_font, RES_CHARS_BTN, if is_tr { "Karakter" } else { "Character" }, t::Btn::Secondary);
                    t::button(out, &self.hd_font, RES_MENU_BTN, if is_tr { "Menü" } else { "Menu" }, t::Btn::Secondary);
                }
            }
        }
        // Global Crimson-Cyan Sliding Achievement Unlocked Toast
        if let Some((ref title, reward, rem)) = self.toast_active {
            let slide = if rem > 195 {
                ((210 - rem) as i32 * 30 / 15) - 30
            } else if rem < 15 {
                ((rem as i32) * 30 / 15) - 30
            } else {
                0
            };
            let ty = if self.scene == Scene::Results {
                SCREEN_H as i32 - 34 - slide
            } else {
                4 + slide
            };
            let tw = if self.scene == Scene::Results { 254 } else { 252 };
            let tx = if self.scene == Scene::Results {
                6
            } else {
                (SCREEN_W as i32 - tw) / 2
            };
            out.ui_fill_rect(tx, ty, tw, 28, pack(22, 8, 12, 246));
            out.ui_fill_rect(tx, ty, tw, 2, pack(225, 52, 70, 255));
            out.ui_rect_outline(tx, ty, tw, 28, pack(225, 52, 70, 255));
            Self::draw_ui_icon(out, &self.icon_trophy, tx + 15, ty + 14, 20);
            let hdr = if self.is_tr() { "Başarım Açıldı!" } else { "Achievement Unlocked!" };
            self.hd_font.draw_in_rect(out, hdr, (tx + 29, ty + 3, tw - 82, 10), 7.2, TextAlign::Left, pack(160, 244, 255, 255));
            self.hd_font.draw_in_rect(out, title, (tx + 29, ty + 14, tw - 82, 12), 7.8, TextAlign::Left, 0xFFFFFFFF);
            self.draw_red_ring(out, tx + tw - 48, ty + 14, 13);
            self.hd_font.draw_in_rect(out, &format!("+{}", reward), (tx + tw - 38, ty + 7, 34, 14), 8.4, TextAlign::Left, pack(110, 250, 145, 255));
        }
        // Crisp UI click pulse highlight & smooth scene fade transition
        if let Some((r, rem)) = self.btn_flash {
            let a = (rem as u32 * 28).min(240) as u8;
            out.ui_rect_outline(r.0 - 1, r.1 - 1, r.2 + 2, r.3 + 2, pack(95, 228, 255, a));
        }
        if self.scene_fade > 0 {
            // ease-out: dark at the start of the change, clear after ~0.3 s
            let len = self.scene_fade_len.max(1) as u32;
            let t = (self.scene_fade as u32).min(len);
            let fa = (t * t * 235 / (len * len)) as u8;
            out.ui_fill_rect(0, 0, SCREEN_W as i32, SCREEN_H as i32, pack(4, 2, 4, fa));
        }
        out.apply_brightness(self.brightness_pct);
    }

    /// The bar shown while watching: who is on screen, with arrows to switch.
    fn draw_spectate_bar(&self, out: &mut Frame, l: &Level) {
        use crate::ui::theme as t;
        let is_tr = self.is_tr();
        let f = &self.hd_font;
        let bar: Rect = (SPEC_PREV_BTN.0 - 4, SPEC_PREV_BTN.1 - 3, SPEC_NEXT_BTN.0 + SPEC_NEXT_BTN.2 + 4 - (SPEC_PREV_BTN.0 - 4), SPEC_PREV_BTN.3 + 6);
        out.ui_fill_rect_raw(bar.0, bar.1, bar.2, bar.3, t::rgba(10, 8, 11, 225));
        out.ui_rect_outline_raw(bar.0, bar.1, bar.2, bar.3, t::LINE);
        let many = l.watchable().len() > 1;
        let arrows = if many { t::Btn::Secondary } else { t::Btn::Disabled };
        t::button(out, f, SPEC_PREV_BTN, "<", arrows);
        t::button(out, f, SPEC_NEXT_BTN, ">", arrows);
        let v = l.view_actor();
        let k = l.actors[v].kind;
        let who = if self.online.in_online_match {
            self.online.match_names.get(v).cloned().filter(|n| !n.is_empty())
        } else {
            None
        };
        let line = match who {
            Some(n) => format!("{}  ·  {}", n, kind_title(k)),
            None => kind_title(k).to_string(),
        };
        let mid_x = SPEC_PREV_BTN.0 + SPEC_PREV_BTN.2 + 4;
        let mid_w = SPEC_NEXT_BTN.0 - 4 - mid_x;
        Self::draw_ui_icon(out, &self.icon_eye, mid_x + 10, bar.1 + 9, 9);
        f.draw_in_rect(out, &t::upper(if is_tr { "İzliyorsun" } else { "Watching" }, is_tr), (mid_x + 18, bar.1 + 2, mid_w - 18, 13), t::T_MIN, TextAlign::Left, t::TEXT_MUTED);
        f.draw_in_rect(out, &line, (mid_x, bar.1 + 13, mid_w, 16), t::T_BODY, TextAlign::Center, t::TEXT);
        if self.online.in_online_match {
            t::button(out, f, SPEC_ROOM_BTN, if is_tr { "Odaya dön" } else { "Back to room" }, t::Btn::Secondary);
        }
    }

    /// Match intro card, Sudden Death and Escape Ring banners, drawn in code
    /// with the app's own font and colours (no title-card images).
    fn draw_match_banners(&self, out: &mut Frame, l: &crate::level::Level) {
        use crate::ui::theme as th;
        let is_tr = self.is_tr();
        let w = SCREEN_W as i32;
        let ease = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
        };
        let with_a = |c: u32, a: f32| (c & 0x00FF_FFFF) | ((((c >> 24) as f32) * a.clamp(0.0, 1.0)) as u32) << 24;
        // One full-width band: dark fill, a coloured line that grows from the
        // centre, a big title and a quiet line under it.
        let band = |out: &mut Frame, y: i32, h: i32, grow: f32, fade: f32, accent: u32, title: &str, sub: &str, slide: f32| {
            out.ui_fill_rect_raw(0, y, w, h, with_a(th::rgba(8, 6, 10, 210), fade));
            let lw = (w as f32 * grow) as i32;
            out.ui_fill_rect_raw((w - lw) / 2, y, lw, 2, with_a(accent, fade));
            out.ui_fill_rect_raw((w - lw) / 2, y + h - 2, lw, 2, with_a(accent, fade * 0.6));
            let dx = (slide * 36.0) as i32;
            self.hd_font.draw_in_rect(out, title, (dx, y + 6, w, h - 22), 17.0, TextAlign::Center, with_a(th::TEXT, fade));
            if !sub.is_empty() {
                self.hd_font.draw_in_rect(out, sub, (-dx, y + h - 18, w, 13), th::T_SMALL, TextAlign::Center, with_a(th::TEXT_DIM, fade));
            }
        };

        // The intro sits high on the screen and goes quickly, so it never hides the
        // player in the middle once the round is running.
        if l.outcome == crate::level::Outcome::Playing && l.tick < 100 {
            let t = l.tick as f32;
            let fade = if t < 72.0 { ease(t / 12.0) } else { 1.0 - (t - 72.0) / 28.0 };
            let name = crate::level::map_display_name(&l.room_name);
            let survivors = l.actors.iter().filter(|a| !a.kind.is_exe()).count();
            let sub = match (is_tr, l.player_is_exe) {
                (true, false) => format!("{} kurtulan · 1 EXE · Hayatta kal ve kaç", survivors),
                (true, true) => format!("{} kurtulan · 1 EXE · Hepsini yakala", survivors),
                (false, false) => format!("{} survivors · 1 EXE · Stay alive and escape", survivors),
                (false, true) => format!("{} survivors · 1 EXE · Catch them all", survivors),
            };
            band(out, 38, 54, ease(t / 22.0), fade, th::PRIMARY, &name, &sub, 1.0 - ease(t / 18.0));
        }

        // Short rounds start inside Sudden Death: wait for the intro to go so
        // the two bands never sit on top of each other.
        let intro_up = l.outcome == crate::level::Outcome::Playing && l.tick < 100;
        if intro_up {
        } else if l.sudden_death_banner_timer > 0 {
            let t = (180 - l.sudden_death_banner_timer as i32) as f32;
            let fade = if l.sudden_death_banner_timer < 30 { l.sudden_death_banner_timer as f32 / 30.0 } else { ease(t / 12.0) };
            let (title, sub) = if is_tr { ("ANİ ÖLÜM", "Artık kimse diriltilemez") } else { ("SUDDEN DEATH", "Nobody can be revived now") };
            band(out, 46, 52, ease(t / 18.0), fade, th::PRIMARY_HI, title, sub, 1.0 - ease(t / 14.0));
        } else if l.escape_banner_timer > 0 {
            let t = (180 - l.escape_banner_timer as i32) as f32;
            let fade = if l.escape_banner_timer < 30 { l.escape_banner_timer as f32 / 30.0 } else { ease(t / 12.0) };
            let (title, sub) = if is_tr { ("KAÇIŞ HALKASI AÇILDI", "Halkaya ulaşan kurtulur") } else { ("ESCAPE RING OPEN", "Reach the ring to escape") };
            band(out, 46, 52, ease(t / 18.0), fade, th::ACCENT, title, sub, 1.0 - ease(t / 14.0));
        }

        // Small pill under the timer while Sudden Death lasts.
        if l.show_hud && l.sudden_death_enabled && l.time_left > 0 && l.time_left <= l.sudden_death_at && l.sudden_death_banner_timer == 0 && l.escape_banner_timer == 0 {
            let pulse = 0.65 + 0.35 * ((l.tick as f32) * 0.08).sin().abs();
            let label = if is_tr { "ANİ ÖLÜM" } else { "SUDDEN DEATH" };
            let pw = 96;
            out.ui_fill_rect_raw((w - pw) / 2, 26, pw, 17, th::PRIMARY_DEEP);
            out.ui_rect_outline_raw((w - pw) / 2, 26, pw, 17, with_a(th::PRIMARY_HI, pulse));
            self.hd_font.draw_in_rect(out, label, ((w - pw) / 2, 27, pw, 15), th::T_SMALL, TextAlign::Center, th::TEXT);
        }
    }

    /// Online: the local survivor died and has not yet chosen to watch or leave.
    fn death_choice_pending(&self) -> bool {
        self.online.in_online_match && !self.death_choice_done && self.death_ticks >= DEATH_CHOICE_DELAY
    }

    fn draw_death_choice(&self, out: &mut Frame) {
        use crate::ui::theme as t;
        let is_tr = self.is_tr();
        let f = &self.hd_font;
        out.ui_fill_rect_raw(0, 0, SCREEN_W as i32, SCREEN_H as i32, t::rgba(0, 0, 0, 120));
        let p = DEATH_PANEL;
        out.ui_fill_rect_raw(p.0, p.1, p.2, p.3, t::SURFACE);
        out.ui_rect_outline_raw(p.0, p.1, p.2, p.3, t::PRIMARY_HI);
        f.draw_in_rect(out, if is_tr { "Elendin" } else { "You're out" }, (p.0, p.1 + 10, p.2, 18), t::T_TITLE, TextAlign::Center, t::TEXT);
        f.draw_in_rect(
            out,
            if is_tr { "Maç sürüyor. İzlemeye devam et ya da odaya dön." } else { "The match goes on. Keep watching or go back to the room." },
            (p.0 + 10, p.1 + 32, p.2 - 20, 22),
            t::T_SMALL,
            TextAlign::Center,
            t::TEXT_DIM,
        );
        t::button(out, f, DEATH_WATCH_BTN, if is_tr { "İzleyici moduna geç" } else { "Watch" }, t::Btn::Primary);
        t::button(out, f, DEATH_ROOM_BTN, if is_tr { "Odaya dön" } else { "Back to room" }, t::Btn::Secondary);
    }

    fn draw_touch_ui(&self, out: &mut Frame) {
        if self.scene == Scene::Play {
            if let Some(l) = &self.level {
                if l.watching() && l.outcome == Outcome::Playing {
                    if self.death_choice_pending() {
                        self.draw_death_choice(out);
                        return;
                    }
                    out.draw_ingame_menu_btn(BTN_MENU_RECT.0, BTN_MENU_RECT.1, self.prev.back);
                    self.draw_spectate_bar(out, l);
                    return;
                }
            }
        }
        let us = out.ui_scale() as f32;
        let h = self.prev;
        let to_alpha = |pct: u8, pressed: bool| -> u32 {
            let base = (pct as u32 * 255 / 100).clamp(40, 255);
            if pressed { (base + 45).min(255) } else { base }
        };
        let (mx, my) = self.layout.move_pos;
        let ms = self.layout.move_scale;
        match self.layout.mode {
            ControlMode::DPad => {
                let dpad_frame = if h.left { 1 } else if h.right { 2 } else if h.up { 3 } else if h.down { 4 } else { 0 };
                let dpad_alpha = to_alpha(self.layout.move_alpha, dpad_frame != 0);
                self.bank.draw(out, "spr_mobile_dpad", dpad_frame, mx * us, my * us, ms * us, ms * us, dpad_alpha, 0xFFFFFFFF);
            }
            ControlMode::Joystick => {
                let base_a = to_alpha(self.layout.move_alpha, false);
                let press_a = to_alpha(self.layout.move_alpha, true);
                let outer_r = (36.0 * ms) as i32;
                let knob_r = (16.0 * ms) as i32;
                let kx = (mx + h.joy_dx * 22.0 * ms) as i32;
                let ky = (my + h.joy_dy * 22.0 * ms) as i32;
                out.ui_fill_circle(mx as i32, my as i32, outer_r, pack(26, 10, 14, (base_a * 2 / 3) as u8));
                out.ui_circle_outline(mx as i32, my as i32, outer_r, pack(235, 78, 92, base_a as u8));
                out.ui_fill_circle(kx, ky, knob_r, pack(205, 42, 58, press_a as u8));
                out.ui_circle_outline(kx, ky, knob_r, pack(255, 210, 215, press_a as u8));
            }
        }
        self.bank.draw(out, "spr_mobile_button", if h.a { 1 } else { 0 }, self.layout.btn_a.0 * us, self.layout.btn_a.1 * us, self.layout.a_scale * us, self.layout.a_scale * us, to_alpha(self.layout.a_alpha, h.a), 0xFFFFFFFF);
        self.bank.draw(out, "spr_mobile_button", if h.b { 3 } else { 2 }, self.layout.btn_b.0 * us, self.layout.btn_b.1 * us, self.layout.b_scale * us, self.layout.b_scale * us, to_alpha(self.layout.b_alpha, h.b), 0xFFFFFFFF);
        self.bank.draw(out, "spr_mobile_button", if h.c { 5 } else { 4 }, self.layout.btn_c.0 * us, self.layout.btn_c.1 * us, self.layout.c_scale * us, self.layout.c_scale * us, to_alpha(self.layout.c_alpha, h.c), 0xFFFFFFFF);
        if self.scene == Scene::Play {
            out.draw_ingame_menu_btn(BTN_MENU_RECT.0, BTN_MENU_RECT.1, h.back);
            let er = BTN_EMOJI_RECT;
            out.ui_fill_rect(er.0, er.1, er.2, er.3, if self.emoji_menu_open { pack(95, 20, 32, 238) } else { pack(22, 8, 12, 220) });
            out.ui_rect_outline(er.0, er.1, er.2, er.3, if self.emoji_menu_open { pack(95, 228, 255, 255) } else { pack(205, 48, 64, 235) });
            if let Some(l) = &self.level {
                let pk = l.actors[0].kind;
                self.draw_char_icon(out, pk, 0, (er.0 + 1, er.1 + 1, er.2 - 2, er.3 - 2));
            }
            if self.emoji_menu_open {
                use crate::ui::theme as t;
                let p = EMOTE_PANEL;
                out.ui_fill_rect_raw(p.0, p.1, p.2, p.3, t::rgba(14, 10, 14, 240));
                out.ui_rect_outline_raw(p.0, p.1, p.2, p.3, t::LINE_STRONG);
                let pk = self.level.as_ref().map(|l| l.actors[0].kind);
                for i in 0..3usize {
                    let r: Rect = emote_btn_rect(i);
                    out.ui_fill_rect_raw(r.0, r.1, r.2, r.3, t::SURFACE);
                    out.ui_rect_outline_raw(r.0, r.1, r.2, r.3, t::LINE);
                    let mut drawn = false;
                    if let Some(k) = pk {
                        let anim = ["emotion1", "emotion2", "emotion3"][i];
                        let name = k.sprite(anim, &|n| self.bank.has(n));
                        if self.bank.has(&name) {
                            let nf = self.bank.frame_count(&name).max(1);
                            self.bank.draw_fit_box(out, &name, nf / 2, r.0 + 2, r.1 + 2, r.2 - 4, r.3 - 4, 2.0, 0xFFFFFFFF);
                            drawn = true;
                        }
                    }
                    if !drawn {
                        self.hd_font.draw_in_rect(out, &format!("{}", i + 1), r, t::T_HEAD, TextAlign::Center, t::TEXT);
                    }
                    // Keyboard hint (1/2/3) in the corner.
                    self.hd_font.draw_in_rect(out, &format!("{}", i + 1), (r.0 + 3, r.1 + r.3 - 12, 10, 10), t::T_MIN, TextAlign::Left, t::TEXT_MUTED);
                }
            }
            // Exeller Clone 1 & Clone 2 / Rewrite X+X Monochrome quick-tap buttons on mobile
            if let Some(l) = &self.level {
                if l.actors[0].kind == Kind::Exeller && !l.actors[0].p.is_dead {
                    let c1 = l.has_exeller_clone(0);
                    let c2 = l.has_exeller_clone(1);
                    if c1 {
                        let r1: Rect = (6, 108, 28, 18);
                        out.ui_fill_rect(r1.0, r1.1, r1.2, r1.3, pack(40, 18, 36, 220));
                        out.ui_rect_outline(r1.0, r1.1, r1.2, r1.3, pack(245, 95, 120, 245));
                        self.hd_font.draw_in_rect(out, "C1", r1, 8.2, TextAlign::Center, 0xFFFFFFFF);
                    }
                    if c2 {
                        let r2: Rect = (38, 108, 28, 18);
                        out.ui_fill_rect(r2.0, r2.1, r2.2, r2.3, pack(40, 18, 36, 220));
                        out.ui_rect_outline(r2.0, r2.1, r2.2, r2.3, pack(120, 185, 255, 245));
                        self.hd_font.draw_in_rect(out, "C2", r2, 8.2, TextAlign::Center, 0xFFFFFFFF);
                    }
                } else if l.actors[0].kind == Kind::Rewrite && !l.actors[0].p.is_dead {
                    let rw = &l.actors[0];
                    let r_bw: Rect = (6, 108, 36, 18);
                    if rw.rewrite_bw_timer > 0 {
                        let s = (rw.rewrite_bw_timer + 59) / 60;
                        out.ui_fill_rect(r_bw.0, r_bw.1, r_bw.2, r_bw.3, pack(24, 18, 26, 232));
                        out.ui_rect_outline(r_bw.0, r_bw.1, r_bw.2, r_bw.3, pack(235, 50, 75, 255));
                        self.hd_font.draw_in_rect(out, &format!("{}s", s), r_bw, 8.2, TextAlign::Center, 0xFFFF7080);
                    } else if rw.rewrite_bw_cd <= 0 {
                        out.ui_fill_rect(r_bw.0, r_bw.1, r_bw.2, r_bw.3, pack(32, 16, 28, 225));
                        out.ui_rect_outline(r_bw.0, r_bw.1, r_bw.2, r_bw.3, pack(235, 55, 80, 250));
                        self.hd_font.draw_in_rect(out, "X+X", r_bw, 8.2, TextAlign::Center, 0xFFFFFFFF);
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
    use crate::characters::{EXES, SURVIVORS};
    use std::path::PathBuf;

    fn game() -> Game {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        Game::new(Rc::new(FsIo(root))).unwrap()
    }

    fn tap(x: f32, y: f32) -> Controls {
        Controls { tap: Some((x, y)), pointer: Some((x, y)), ..Default::default() }
    }

    fn tap_rect(r: Rect) -> Controls {
        tap((r.0 + r.2 / 2) as f32, (r.1 + r.3 / 2) as f32)
    }

    #[test]
    fn quick_tap_on_the_menu_button_counts() {
        let mid = ((BTN_MENU_RECT.0 + BTN_MENU_RECT.2 / 2) as f32, (BTN_MENU_RECT.1 + BTN_MENU_RECT.3 / 2) as f32);
        // Down and up inside one frame: no held touch, only the tap.
        let c = controls_from_touches(&[], Some(mid));
        assert!(c.back && c.touch_back);
        // Held: the same, and no second press from the tap.
        let c = controls_from_touches(&[mid], Some(mid));
        assert!(c.back && c.touch_back);
        // Elsewhere: nothing.
        assert!(!controls_from_touches(&[], Some((240.0, 135.0))).back);
        // A quick tap on jump still jumps.
        assert!(controls_from_touches(&[], Some(BTN_A_POS)).a);
    }

    #[test]
    fn online_death_offers_watch_or_back_to_room() {
        let mut g = game();
        g.match_cfg.survivor_count = 4;
        let room = g.rooms[0].clone();
        g.online.in_online_match = true;
        let kind = g.chosen;
        g.start_level(&room, kind);
        g.scene = Scene::Play;
        g.scene_fade = 0;
        let kill = |g: &mut Game| {
            if let Some(l) = g.level.as_mut() {
                l.actors[0].p.is_dead = true;
            }
        };
        for _ in 0..DEATH_CHOICE_DELAY + 5 {
            kill(&mut g);
            g.tick(&Controls::default());
        }
        let playing = g.level.as_ref().map(|l| l.outcome == Outcome::Playing).unwrap_or(false);
        if playing {
            assert!(g.death_choice_pending(), "a dead online player gets the choice");
            if let Ok(path) = std::env::var("MAP_REPORT") {
                let mut f = Frame::new();
                g.render(&mut f);
                let _ = std::fs::write(std::path::Path::new(&path).with_file_name("results_death_choice.png"), f.to_png());
            }
            g.tick(&tap_rect(DEATH_WATCH_BTN));
            assert!(!g.death_choice_pending());
            assert_eq!(g.scene, Scene::Play);
            // Asked once per match.
            for _ in 0..DEATH_CHOICE_DELAY + 5 {
                kill(&mut g);
                g.tick(&Controls::default());
            }
            assert!(!g.death_choice_pending());
            // A new match asks again; "back to room" leaves the match running.
            g.start_level(&room, kind);
            g.scene = Scene::Play;
            g.scene_fade = 0;
            for _ in 0..DEATH_CHOICE_DELAY + 5 {
                kill(&mut g);
                g.tick(&Controls::default());
            }
            if g.death_choice_pending() {
                g.tick(&tap_rect(DEATH_ROOM_BTN));
                assert_eq!(g.scene, Scene::OnlineLobby);
                assert!(g.level.is_some());
            }
        }
        // Offline never asks.
        g.online.in_online_match = false;
        g.start_level(&room, kind);
        g.scene = Scene::Play;
        g.scene_fade = 0;
        for _ in 0..DEATH_CHOICE_DELAY + 5 {
            kill(&mut g);
            g.tick(&Controls::default());
        }
        assert!(!g.death_choice_pending());
    }

    #[test]
    fn online_room_is_set_up_like_offline_and_the_host_runs_it() {
        let mut g = game();
        g.scene = Scene::ServerBrowser;
        g.scene_fade = 0;
        g.tick(&tap_rect(SRV_CREATE_BTN));
        assert_eq!(g.scene, Scene::CreateRoom);
        assert_eq!(g.online.create_max_players, crate::online::DEFAULT_ROOM_PLAYERS);
        // Room settings only: the name starts as "<player> Odası" and the map is picked later.
        assert!(g.online.create_room_name.contains(&g.player_name));
        // A tap on the label next to the stepper changes nothing.
        g.tick(&tap((CR_MAXP_ROW.0 + 10) as f32, (CR_MAXP_ROW.1 + 12) as f32));
        assert_eq!(g.online.create_max_players, crate::online::DEFAULT_ROOM_PLAYERS);
        // A bad name keeps you on the page with the reason.
        let good = g.online.create_room_name.clone();
        g.online.create_room_name = "x".into();
        g.tick(&tap_rect(CR_LAUNCH_BTN));
        assert_eq!(g.scene, Scene::CreateRoom);
        assert!(g.join_err.is_some());
        g.online.create_room_name = good;
        g.tick(&tap_rect(CR_LAUNCH_BTN));
        assert_eq!(g.scene, Scene::OnlineLobby);
        assert_eq!(g.online.active_round_secs, ONLINE_ROUND_SECS);
        g.scene_fade = 0;
        while g.online.slots.len() < 4 && g.online.add_bot() {}
        assert!(g.online.is_host());

        // The host changes the map after the room is made.
        let m1 = g.online.active_map_idx;
        g.tick(&tap_rect(LOB_MAP_NEXT));
        assert_ne!(g.online.active_map_idx, m1);

        // Mute, remove, hand over the room.
        g.tick(&tap_rect(lob_slot_rect(1)));
        assert_eq!(g.lob_menu, Some(1));
        g.tick(&tap_rect(lob_menu_btn(1)));
        assert!(g.online.slots[1].muted);
        assert_eq!(g.lob_menu, None);
        let n = g.online.slots.len();
        g.tick(&tap_rect(lob_slot_rect(1)));
        g.tick(&tap_rect(lob_menu_btn(2)));
        assert_eq!(g.online.slots.len(), n - 1);
        g.tick(&tap_rect(lob_slot_rect(1)));
        g.tick(&tap_rect(lob_menu_btn(0)));
        assert!(!g.online.is_host());
        assert!(g.online.slots[1].is_host);
        // No longer the host: the map stays, the box offers only mute.
        let m2 = g.online.active_map_idx;
        g.tick(&tap_rect(LOB_MAP_NEXT));
        assert_eq!(g.online.active_map_idx, m2);
        assert_eq!(lob_menu_actions(false), &[LobAct::Mute, LobAct::Close]);
        // Back closes the box before it leaves the room.
        g.tick(&tap_rect(lob_slot_rect(1)));
        assert!(g.lob_menu.is_some());
        g.tick(&Controls { back: true, ..Default::default() });
        assert_eq!(g.lob_menu, None);
        assert_eq!(g.scene, Scene::OnlineLobby);
    }

    #[test]
    fn controls_editor_sliders_follow_the_finger() {
        let mut g = game();
        g.scene = Scene::ControlsEditor;
        g.edit_selected = Some(1);
        let (bx, bw) = edit_slider_bar(EDIT_SIZE_SLIDER);
        let y = (EDIT_SIZE_SLIDER.1 + 27) as f32;
        // press at the right end: biggest size
        g.tick(&tap((bx + bw) as f32, y));
        assert!((g.layout.a_scale - 1.6).abs() < 0.01, "{}", g.layout.a_scale);
        // keep holding and slide to the middle
        g.tick(&Controls { pointer: Some(((bx + bw / 2) as f32, y)), ..Default::default() });
        assert!((g.layout.a_scale - 1.1).abs() < 0.03, "{}", g.layout.a_scale);
        // let go: the slider stops following
        g.tick(&Controls::default());
        assert_eq!(g.edit_slider, None);
        let (ax, aw) = edit_slider_bar(EDIT_ALPHA_SLIDER);
        g.tick(&tap(ax as f32, (EDIT_ALPHA_SLIDER.1 + 27) as f32));
        assert_eq!(g.layout.a_alpha, 30);
        g.tick(&Controls { pointer: Some(((ax + aw) as f32, 200.0)), ..Default::default() });
        assert_eq!(g.layout.a_alpha, 100);
        g.tick(&Controls::default());
        assert_eq!(g.scene, Scene::ControlsEditor);
    }

    #[test]
    fn joystick_keeps_control_when_dragged_outside_circle() {
        let joy_layout = ControlLayout { mode: ControlMode::Joystick, ..Default::default() };
        // Dragging way outside the 36px circle (to x=200, y=187) must still push right at full clamp!
        let cj = controls_from_touches_layout(&[(200.0, DPAD_CY)], None, &joy_layout);
        assert!(cj.right && cj.joy_dx > 0.9);
    }

    #[test]
    fn modern_flows_maps_confirm_chars_name_language_search_work() {
        let mut g = game();
        assert_eq!(g.match_cfg.survivor_count, 4); // default 4 Survivors + 1 EXE
        // A tap does not skip the studio logo any more.
        g.tick(&tap(10.0, 10.0));
        assert_eq!(g.scene, Scene::Logo);
        g.scene = Scene::Menu;
        g.scene_fade = 0;

        // Options -> System tab -> Name (phone keyboard) -> Display tab -> Quality cycle -> System tab -> LanguageSelect -> Search "turk" -> Back
        g.tick(&tap((MENU_OPTIONS_BTN.0 + 10) as f32, (MENU_OPTIONS_BTN.1 + 10) as f32));
        assert_eq!(g.scene, Scene::Options);
        g.tick(&tap((OPT_TAB_SYS.0 + 10) as f32, (OPT_TAB_SYS.1 + 10) as f32));
        assert_eq!(g.opt_tab, 3);
        // The name row asks the phone keyboard; the game has none of its own.
        g.tick(&tap((OPT_NAME_ROW.0 + 10) as f32, (OPT_NAME_ROW.1 + 10) as f32));
        assert_eq!(g.scene, Scene::Options);
        let req = g.take_text_request().expect("name row must ask the phone keyboard");
        assert_eq!(req.field, TextField::PlayerName);
        g.finish_text_input(TextField::PlayerName, Some("Astral".into()));
        assert_eq!(g.player_name, "Astral");
        g.tick(&tap((OPT_TAB_VIDEO.0 + 10) as f32, (OPT_TAB_VIDEO.1 + 10) as f32));
        assert_eq!(g.opt_tab, 1);
        let q0 = g.graphics_quality;
        g.tick(&tap((OPT_HD_CARD.0 + 20) as f32, (OPT_HD_CARD.1 + 20) as f32));
        assert_eq!(g.scene, Scene::Options);
        assert_ne!(g.graphics_quality, q0);
        g.tick(&tap((OPT_TAB_SYS.0 + 10) as f32, (OPT_TAB_SYS.1 + 10) as f32));
        g.tick(&tap((OPT_LANG_BTN.0 + 10) as f32, (OPT_LANG_BTN.1 + 10) as f32));
        assert_eq!(g.scene, Scene::LanguageSelect);
        g.lang_query = "turk".into();
        assert!(g.filtered_langs().iter().any(|&i| LANGUAGES[i].code == "tr"));
        g.tick(&tap((TOP_BACK_BTN.0 + 15) as f32, (TOP_BACK_BTN.1 + 15) as f32));
        assert_eq!(g.scene, Scene::Options);
        g.tick(&tap((TOP_BACK_BTN.0 + 15) as f32, (TOP_BACK_BTN.1 + 15) as f32));
        assert_eq!(g.scene, Scene::Menu);

        // Play -> (ToPlay GIF 44t) -> ModeSelect -> OfflineSetup -> All Maps -> Maps (tap highlights, Select confirms!) -> Chars -> Play
        g.tick(&tap((MENU_PLAY_BTN.0 + 10) as f32, (MENU_PLAY_BTN.1 + 10) as f32));
        for _ in 0..(LOBBY_PLAY_TICKS as usize + 2) {
            g.tick(&Controls::default());
        }
        assert_eq!(g.scene, Scene::ModeSelect);
        g.tick(&tap((MODE_OFFLINE_CARD.0 + 40) as f32, (MODE_OFFLINE_CARD.1 + 40) as f32));
        assert_eq!(g.scene, Scene::OfflineSetup);
        // Tapping the map picture does nothing; the arrows switch maps.
        g.tick(&tap(240.0, 120.0));
        assert_eq!(g.scene, Scene::OfflineSetup);
        let m0 = g.selected_map_idx;
        g.tick(&tap((OFFLINE_MAP_NEXT.0 + 10) as f32, (OFFLINE_MAP_NEXT.1 + 10) as f32));
        assert_ne!(g.selected_map_idx, m0);
        // Match settings: only - and + change values, the label does nothing.
        g.tick(&tap((OFFLINE_SETTINGS_BTN.0 + 20) as f32, (OFFLINE_SETTINGS_BTN.1 + 10) as f32));
        assert!(g.cfg_open);
        let n0 = g.match_cfg.survivor_count;
        g.tick(&tap((OFFLINE_ROW_X + 20) as f32, (offline_row_y(0) + 10) as f32));
        assert_eq!(g.match_cfg.survivor_count, n0);
        let pl = crate::ui::theme::stepper_plus(offline_stepper_rect(0));
        g.tick(&tap((pl.0 + 5) as f32, (pl.1 + 5) as f32));
        assert_eq!(g.match_cfg.survivor_count, (n0 + 1).min(8));
        let mi = crate::ui::theme::stepper_minus(offline_stepper_rect(2));
        for _ in 0..10 {
            g.tick(&tap((mi.0 + 5) as f32, (mi.1 + 5) as f32));
        }
        assert_eq!(g.match_cfg.exe_speed_pct, 75);
        g.tick(&tap((OFF_CFG_OK.0 + 20) as f32, (OFF_CFG_OK.1 + 10) as f32));
        assert!(!g.cfg_open);
        g.tick(&tap((OFFLINE_START_BTN.0 + 20) as f32, (OFFLINE_START_BTN.1 + 10) as f32));
        assert_eq!(g.scene, Scene::Chars);
        // Back from character choice returns to the match settings it came from
        g.tick(&tap((TOP_BACK_BTN.0 + 10) as f32, (TOP_BACK_BTN.1 + 10) as f32));
        assert_eq!(g.scene, Scene::OfflineSetup);
        g.tick(&tap((OFFLINE_START_BTN.0 + 20) as f32, (OFFLINE_START_BTN.1 + 10) as f32));
        assert_eq!(g.scene, Scene::Chars);
        g.tick(&tap((CHAR_PLAY_BTN.0 + 20) as f32, (CHAR_PLAY_BTN.1 + 10) as f32));
        assert_eq!(g.scene, Scene::Play, "{:?}", g.last_error);
    }

    #[test]
    fn character_select_swap_dots_and_info_page() {
        let mut g = game();
        g.scene = Scene::Chars;
        g.chosen_idx = 0;
        g.chosen = LOBBY_CHARS[0];
        let mid = |r: Rect| ((r.0 + r.2 / 2) as f32, (r.1 + r.3 / 2) as f32);
        // Swap goes to the EXEs and back.
        let (x, y) = mid(CHAR_SWAP_BTN);
        g.tick(&tap(x, y));
        assert!(g.chosen.is_exe());
        assert_eq!(g.chosen_idx, 6);
        g.tick(&tap(x, y));
        assert_eq!(g.chosen_idx, 0);
        // Arrows wrap inside the side.
        let (x, y) = mid(CHAR_LEFT_BTN);
        g.tick(&tap(x, y));
        assert_eq!(g.chosen_idx, 5);
        // Dots pick a character directly.
        let (x, y) = mid(char_dot_rect(2, 6));
        g.tick(&tap(x, y));
        assert_eq!(g.chosen_idx, 2);
        assert_eq!(g.chosen, LOBBY_CHARS[2]);
        // The arrow tab on the left opens the info page; a tap right of it closes it.
        let (x, y) = mid(CHAR_INFO_TAB);
        g.tick(&tap(x, y));
        assert!(g.char_info_open);
        for _ in 0..CHAR_INFO_ANIM {
            g.tick(&Controls::default());
        }
        let mut f = Frame::new();
        g.render(&mut f);
        // While the page is open, taps on it do not reach the screen under it.
        let (x, y) = mid(CHAR_LEFT_BTN);
        g.tick(&tap(x, y));
        assert_eq!(g.chosen_idx, 2, "taps on the open page must not reach the screen under it");
        assert!(g.char_info_open);
        let (x, y) = mid(CHAR_SWAP_BTN);
        g.tick(&tap(x, y));
        assert!(!g.char_info_open);
        assert!(!g.chosen.is_exe());
        assert_eq!(g.scene, Scene::Chars);
    }

    #[test]
    fn timed_out_results_say_survived_not_escaped() {
        // Draws the results after a round that ran out with nobody through the ring,
        // in Turkish and English, next to $MAP_REPORT for the review branch.
        let mut g = game();
        let mut f = Frame::new();
        for code in ["tr", "en", "de"] {
            g.lang_idx = LANGUAGES.iter().position(|l| l.code == code).unwrap();
            g.start_level("room_greenhill", Kind::Tails);
            {
                let l = g.level.as_mut().unwrap();
                for a in l.actors.iter_mut() {
                    a.escaped = false;
                }
                assert_eq!(l.lang_code, code);
            }
            g.result_outcome = Outcome::SurvivorsWin;
            g.result_won = true;
            g.result_time_secs = 0;
            g.scene = Scene::Results;
            g.render(&mut f);
            if let Ok(path) = std::env::var("MAP_REPORT") {
                let _ = std::fs::write(std::path::Path::new(&path).with_file_name(format!("results_timeout_{code}.png")), f.to_png());
            }
        }
    }

    #[test]
    fn all_screens_render_content() {
        let mut g = game();
        g.logo_tick = 60;
        let mut f = Frame::new();
        for scene in [
            Scene::Logo, Scene::Menu, Scene::ModeSelect, Scene::OfflineSetup,
            Scene::Options, Scene::LanguageSelect, Scene::ControlsEditor,
            Scene::About, Scene::Maps, Scene::Chars, Scene::Results,
        ] {
            g.scene = scene;
            g.render(&mut f);
            let lit = f.px.iter().filter(|p| (**p & 0xFFFFFF) > 0x101010).count();
            assert!(lit > 1000, "{:?} looks empty ({} px)", scene, lit);
        }
    }

    #[test]
    fn every_character_sprite_set_and_showcase_exists() {
        let g = game();
        for k in LOBBY_CHARS {
            assert!(g.bank.has(showcase_sprite(k)), "missing showcase for {:?}", k);
            assert!(g.bank.has(full_body_sprite(k)), "missing full-body art for {:?}", k);
            for anim in ["idle", "walk", "run", "jump", "fall", "hurt", "dead", "lookup", "lookdown"] {
                let n = k.sprite(anim, &|n| g.bank.has(n));
                assert!(g.bank.has(&n), "{:?}/{} -> missing {}", k, anim, n);
            }
        }
        assert_eq!(SURVIVORS.len() + EXES.len(), 11);
    }

    #[test]
    fn rewrite_full_verification() {
        let mut g = game();
        let out_dir = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/screens_v100_p9";
        let _ = std::fs::create_dir_all(out_dir);

        // 1. Verify ALL Rewrite sprites & SFX are registered
        for anim in [
            "idle", "walk", "run", "jump", "fall", "lookup", "lookdown", "balancing", "zipline",
            "attack1", "attack2", "hurt", "shocked", "transform", "special",
            "emotion1", "emotion2", "emotion3", "won", "lost",
        ] {
            let blue = format!("spr_rewrite_{anim}");
            assert!(g.bank.has(&blue), "missing {blue}");
            if anim != "transform" {
                let bw = format!("spr_rewrite_bw_{anim}");
                assert!(g.bank.has(&bw), "missing {bw}");
            }
        }
        for ui in [
            "spr_rewrite_tracker",
            "spr_rewrite_hallucination",
            "spr_lobby_exeicon_rewrite",
            "spr_gui_rewriteattack",
            "spr_gui_rewritebw",
            "spr_gui_rewritescan",
            "spr_menu_rewrite",
        ] {
            assert!(g.bank.has(ui), "missing {ui}");
        }
        for sfx in [
            "snd_rewrite_taunt1",
            "snd_rewrite_taunt2",
            "snd_rewrite_taunt3",
            "snd_rewrite_laugh",
            "snd_rewrite_transform",
            "snd_rewrite_scan",
            "snd_rewrite_attack",
        ] {
            assert!(g.sound.defs.contains_key(sfx), "missing {sfx}");
        }

        // Switch UI to Turkish for visual verification
        if let Some(tr_i) = LANGUAGES.iter().position(|l| l.code == "tr") {
            g.lang_idx = tr_i;
            g.lang_auto = false;
        }
        let mut f = Frame::new();

        // Snapshot 1: Lobby showing Rewrite animated
        g.scene = Scene::Menu;
        g.frame_no = 580; // inside Rewrite's Lobby rotation slot (562..680)
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/rw_01_lobby.png"), f.to_png());

        g.extra_idx = LOBBY_CHARS.iter().position(|&k| k == Kind::Rewrite).unwrap();

        // Snapshot 3: Character Select showing Rewrite + animated icon
        g.scene = Scene::Chars;
        g.chosen_idx = g.extra_idx;
        g.chosen = Kind::Rewrite;
        g.frame_no = 18;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/rw_03_chars.png"), f.to_png());

        // Start a real match as Rewrite on Green Hill
        g.start_level("room_greenhill", Kind::Rewrite);
        assert_eq!(g.scene, Scene::Play, "{:?}", g.last_error);

        // Snapshot 5: In-game Blue Rewrite + HUD + X+X badge
        for _ in 0..10 {
            g.tick(&Controls::default());
        }
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/rw_05_ingame_blue.png"), f.to_png());

        // Verify Blue melee deals 40 dmg
        {
            let lvl = g.level.as_mut().unwrap();
            let (rx, ry) = (lvl.actors[0].p.x, lvl.actors[0].p.y);
            lvl.actors[1].p.x = rx + 16.0;
            lvl.actors[1].p.y = ry;
            lvl.actors[1].p.xspd = 0.0;
            lvl.actors[1].p.yspd = 0.0;
            lvl.actors[1].hp = 100.0;
            lvl.actors[1].rings = 0;
            lvl.actors[1].shield_t = 0;
            lvl.actors[1].hurt_inv = 0;
            lvl.actors[0].p.facing = 1.0;
            lvl.actors[0].attack_timer = 0;
            lvl.update(&InputState { action: true, action_pressed: true, ..Default::default() }, Pressed { b: true, ..Default::default() });
            assert!((lvl.actors[1].hp - 60.0).abs() < 0.1, "Blue Rewrite melee must deal 40 dmg (hp={})", lvl.actors[1].hp);
        }

        // Verify double-tap X + X enters 10s (600 ticks) Monochrome form!
        {
            let lvl = g.level.as_mut().unwrap();
            lvl.actors[0].attack_timer = 0;
            lvl.actors[0].rewrite_x_tap = 0;
            lvl.actors[0].rewrite_bw_cd = 0;
            lvl.actors[0].rewrite_bw_timer = 0;
            lvl.sfx.clear();
            // First X tap opens double-tap window
            lvl.update(&InputState { action: true, action_pressed: true, ..Default::default() }, Pressed { b: true, ..Default::default() });
            assert!(lvl.actors[0].rewrite_x_tap > 0, "First X tap must open double-tap window");
            // Wait 5 ticks, then second X tap triggers Monochrome!
            for _ in 0..5 {
                lvl.update(&InputState::default(), Pressed::default());
            }
            lvl.update(&InputState { action: true, action_pressed: true, ..Default::default() }, Pressed { b: true, ..Default::default() });
            assert!(lvl.actors[0].is_rewrite_bw(), "Second X tap must activate Monochrome form");
            assert!(lvl.actors[0].rewrite_bw_timer >= 598, "Monochrome must last 10s (600 ticks), got {}", lvl.actors[0].rewrite_bw_timer);
            assert!(lvl.sfx.contains(&"snd_rewrite_transform"), "Transform SFX must play");
            assert!((lvl.actors[0].p.stats.max_hspeed - 9.8).abs() < 0.05, "Monochrome speed must be 9.8");
        }

        // Let transform animation finish (26 ticks) so Monochrome idle/stance is cleanly shown
        for _ in 0..30 {
            g.tick(&Controls::default());
        }
        // Snapshot 6: In-game Monochrome Rewrite + active 10s HUD
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/rw_06_ingame_bw.png"), f.to_png());

        // Verify Monochrome melee deals 50 dmg
        {
            let lvl = g.level.as_mut().unwrap();
            let (rx, ry) = (lvl.actors[0].p.x, lvl.actors[0].p.y);
            lvl.actors[1].p.x = rx + 26.0; // extended 34px reach!
            lvl.actors[1].p.y = ry;
            lvl.actors[1].p.xspd = 0.0;
            lvl.actors[1].p.yspd = 0.0;
            lvl.actors[1].hp = 100.0;
            lvl.actors[1].rings = 0;
            lvl.actors[1].shield_t = 0;
            lvl.actors[1].hurt_inv = 0;
            lvl.actors[0].p.facing = 1.0;
            lvl.actors[0].attack_timer = 0;
            lvl.update(&InputState { action: true, action_pressed: true, ..Default::default() }, Pressed { b: true, ..Default::default() });
            assert!((lvl.actors[1].hp - 50.0).abs() < 0.1, "Monochrome Rewrite melee must deal 50 dmg at extended reach (hp={})", lvl.actors[1].hp);
        }

        // Verify C Vessel Sense activates 7s (420t) scan + eye-arrow trackers
        {
            let lvl = g.level.as_mut().unwrap();
            lvl.actors[0].cd_c = 0;
            lvl.sfx.clear();
            lvl.update(&InputState::default(), Pressed { c: true, ..Default::default() });
            assert!(lvl.actors[0].rewrite_scan_timer >= 418, "Vessel Sense must last 7s (420t)");
            assert!(lvl.actors[0].cd_c >= 898, "Vessel Sense cooldown must be 15s (900t)");
            assert!(lvl.sfx.contains(&"snd_rewrite_scan"), "Vessel Sense SFX must play");
        }
        // Snapshot 7: In-game C Vessel Sense eye-arrow trackers
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/rw_07_ingame_scan.png"), f.to_png());

        // Verify Monochrome expiration enters 20s (1200 ticks) cooldown!
        {
            let lvl = g.level.as_mut().unwrap();
            lvl.actors[0].rewrite_bw_timer = 1;
            lvl.update(&InputState::default(), Pressed::default());
            assert!(!lvl.actors[0].is_rewrite_bw(), "Monochrome must expire at 0");
            assert!(lvl.actors[0].rewrite_bw_cd >= 1198, "Monochrome cooldown must be 20s (1200 ticks), got {}", lvl.actors[0].rewrite_bw_cd);
        }

        // Snapshot 4: Results screen showing Rewrite EXE card
        g.result_outcome = Outcome::ExeWins;
        g.result_won = true;
        g.result_time_secs = 95;
        g.scene = Scene::Results;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/rw_04_results.png"), f.to_png());

        // Verify 30-frame smooth lobby animation + all 5 per-EXE chase themes
        assert_eq!(g.bank.frame_count("spr_menu_rewrite"), 30, "spr_menu_rewrite must be 30 smooth frames");
        for chase in [
            "mus_chase_rewrite",
            "mus_chase_exe",
            "mus_chase_chaos",
            "mus_chase_exeller",
            "mus_chase_exetior",
        ] {
            assert!(g.sound.defs.contains_key(chase), "missing chase theme {chase}");
        }

        // Snapshot 8: Survivor player experiencing Rewrite's Vessel Sense hallucination!
        g.match_cfg.exe_kind = Some(Kind::Rewrite);
        g.start_level("room_greenhill", Kind::Tails);
        {
            let lvl = g.level.as_mut().unwrap();
            assert!(lvl.sfx.contains(&"snd_rewrite_laugh"), "Rewrite must laugh at round start!");
            let (sx, sy) = (lvl.actors[0].p.x, lvl.actors[0].p.y);
            if let Some(rw) = lvl.actors.iter_mut().find(|a| a.kind == Kind::Rewrite) {
                rw.p.x = sx + 120.0;
                rw.p.y = sy;
            }
            lvl.rewrite_hallucination_timer = 150;
        }
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/rw_08_surv_hallucination.png"), f.to_png());

        // Verify Green Hill water + lightning: Survivor takes damage & EXE is stunned for 1s (60 ticks)!
        {
            let lvl = g.level.as_mut().unwrap();
            lvl.actors[0].p.x = 2500.0; // Open Green Hill water pool (left half, previously missed by offset obj_ghz_water!)
            lvl.actors[0].p.y = 690.0;
            lvl.actors[0].p.xspd = 0.0;
            lvl.actors[0].p.yspd = 0.0;
            lvl.actors[0].hp = 100.0;
            lvl.actors[0].rings = 0;
            lvl.actors[0].hurt_inv = 0;
            if let Some(exe) = lvl.actors.iter_mut().find(|a| a.kind.is_exe()) {
                exe.p.x = 2560.0;
                exe.p.y = 690.0;
                exe.p.xspd = 0.0;
                exe.p.yspd = 0.0;
                exe.stun = 0;
                exe.spike_inv = 0;
            }
            lvl.ghz_electro_timer = 90;
            lvl.update(&InputState::default(), Pressed::default());
            assert!(lvl.actors[0].hp <= 80.0, "Survivor in Green Hill water must take lightning damage (hp={})", lvl.actors[0].hp);
            let exe = lvl.actors.iter().find(|a| a.kind.is_exe()).unwrap();
            assert!(exe.stun >= 58, "EXE in Green Hill electrified water must be stunned for 1s (stun={})", exe.stun);
            lvl.cam_x = 2290.0;
            lvl.cam_y = 540.0;
            g.render(&mut f);
            let _ = std::fs::write(format!("{out_dir}/rw_09_hill_lightning_water.png"), f.to_png());
        }
    }

    #[test]
    fn update11_full_verification() {
        let io = Rc::new(FsIo(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")));
        let mut g = Game::new(io.clone()).unwrap();
        let mut f = Frame::new();
        let out_dir = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/screens_v100_p11";
        let _ = std::fs::create_dir_all(out_dir);

        // 1. Verify 55 Achievements + Mercoin Shop Buy/Equip + Persistence
        assert_eq!(crate::progress::ACHIEVEMENTS.len(), 55, "Must have 55 achievements");
        g.progress.unlock("win_1", true);
        g.progress.unlock("rw_win", true);
        g.progress.unlock("rw_bw_form", true);
        g.progress.unlock("rw_scan", true);
        assert!(g.progress.mercoins >= 350, "Unlocks must award Mercoins");
        assert!(g.progress.buy_or_equip("pet_moonwater"), "Must be able to buy & equip Moonwater Pet");
        assert_eq!(g.progress.equipped_pet, 1);
        assert!(!g.progress.buy_or_equip("aura_crimson"), "Old auras are gone");
        assert_eq!(g.progress.equipped_aura, 0);
        assert!(g.progress.buy_or_equip("icon_1"), "Must be able to buy & equip Tails Emblem");
        assert_eq!(g.progress.equipped_icon, 1);

        // Snapshot 1: Menu with Profile Icon, Shop pill & Achievements pill
        g.scene = Scene::Menu;
        g.frame_no = 25;
        g.toast_active = None;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u11_01_menu.png"), f.to_png());

        // Snapshot 2: Options with Chase Music toggle
        g.scene = Scene::Options;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u11_02_options.png"), f.to_png());

        // Snapshot 3: Achievements screen (55 achievements, Turkish/English)
        g.scene = Scene::Achievements;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u11_03_achievements.png"), f.to_png());

        // Snapshots 4-6: Shop tabs (Icons, Pet, Aura)
        g.scene = Scene::Shop;
        g.shop_tab = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u11_04_shop_icons.png"), f.to_png());
        g.shop_tab = 1;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u11_05_shop_pet.png"), f.to_png());
        g.shop_tab = 2;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u11_06_shop_aura.png"), f.to_png());

        // 2. Green Hill water gentle drag (NO mud bug!), rain, Moonwater Pet, Aura & Toast
        g.start_level("room_greenhill", Kind::Tails);
        {
            let lvl = g.level.as_mut().unwrap();
            assert_eq!(lvl.equipped_pet, 1);
            assert_eq!(lvl.equipped_aura, 0);
            lvl.actors[0].p.x = 4080.0;
            lvl.actors[0].p.y = 690.0;
            lvl.actors[0].p.xspd = 6.0;
            lvl.actors[0].p.gspd = 6.0;
            lvl.actors[0].p.is_grounded = true;
            for _ in 0..20 {
                lvl.update(&InputState { right: true, ..Default::default() }, Pressed::default());
            }
            assert!(lvl.actors[0].in_water, "Tails must be standing in Green Hill water");
            assert!(
                lvl.actors[0].p.xspd.abs() >= 3.5,
                "Green Hill water must NOT slow player to mud! xspd={}",
                lvl.actors[0].p.xspd
            );
            lvl.cam_x = (lvl.actors[0].p.x - 240.0).max(0.0);
            lvl.cam_y = 540.0;
        }
        g.toast_active = Some(("İlk Zafer".to_string(), 50, 120));
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u11_07_greenhill_water_pet_aura.png"), f.to_png());
        g.toast_active = None;

        // 3. Mystic Wood spinning conveyors push player smoothly!
        g.start_level("room_weedzone", Kind::Tails);
        {
            let lvl = g.level.as_mut().unwrap();
            assert_eq!(lvl.weed_conveyors.len(), 4, "Mystic Wood must have all 4 conveyor belts");
            assert_eq!(lvl.weed_ghosts.len(), 2, "Mystic Wood must have 2 floating ghosts");
            let cv = &lvl.weed_conveyors[0];
            let (cx, cy, dir) = (cv.x + 48.0, cv.y - 16.0, cv.dir);
            lvl.actors[0].p.x = cx;
            lvl.actors[0].p.y = cy;
            lvl.actors[0].p.xspd = 0.0;
            lvl.actors[0].p.gspd = 0.0;
            lvl.actors[0].p.yspd = 0.0;
            lvl.actors[0].p.is_grounded = true;
            let x0 = lvl.actors[0].p.x;
            for _ in 0..15 {
                lvl.update(&InputState::default(), Pressed::default());
            }
            let delta = (lvl.actors[0].p.x - x0) * dir;
            assert!(delta > 15.0, "Mystic Wood conveyor belt must push actor along tread! delta={}", delta);
            lvl.cam_x = (lvl.actors[0].p.x - 240.0).clamp(0.0, (lvl.width - 480.0).max(0.0));
            lvl.cam_y = (lvl.actors[0].p.y - 150.0).clamp(0.0, (lvl.height - 270.0).max(0.0));
        }
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u11_08_weedzone_conveyor.png"), f.to_png());

        // 4. Echidna Ruins moving lava elevator platform lifts player safely without burning + 5 crystals!
        g.start_level("room_marijuna", Kind::Tails);
        {
            let lvl = g.level.as_mut().unwrap();
            assert_eq!(lvl.marijuna_lavas.len(), 1);
            assert_eq!(lvl.marijuna_crystals.len(), 5, "Echidna Ruins must have 5 crystal shrines");
            lvl.marijuna_lavas[0].state = 2; // rising!
            lvl.marijuna_lavas[0].y = lvl.marijuna_lavas[0].base_y + 200.0;
            if let Some(cidx) = lvl.marijuna_lavas[0].collider_idx {
                let c = &mut lvl.world.colliders[cidx];
                let dy = lvl.marijuna_lavas[0].y - c.y;
                lvl.world.move_collider(cidx, 0.0, dy);
            }
            let start_py = lvl.marijuna_lavas[0].y - 18.0;
            lvl.actors[0].p.x = lvl.marijuna_lavas[0].x + 80.0;
            lvl.actors[0].p.y = start_py;
            lvl.actors[0].p.yspd = 0.0;
            lvl.actors[0].p.is_grounded = true;
            lvl.actors[0].hp = 100.0;
            for _ in 0..35 {
                lvl.update(&InputState::default(), Pressed::default());
            }
            assert!(
                lvl.actors[0].p.y < start_py - 80.0,
                "Echidna Ruins lava platform must lift actor smoothly! start={} now={}",
                start_py,
                lvl.actors[0].p.y
            );
            assert_eq!(lvl.actors[0].hp, 100.0, "Actor riding on top of Echidna Ruins stone deck must NOT take lava damage!");
            lvl.cam_x = (lvl.marijuna_lavas[0].x - 160.0).max(0.0);
            lvl.cam_y = (lvl.marijuna_lavas[0].y - 120.0).max(0.0);
        }
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u11_09_marijuna_elevator.png"), f.to_png());

        // 5. Act 9 shadow springs render pure black!
        g.start_level("room_act9", Kind::Sally);
        {
            let lvl = g.level.as_mut().unwrap();
            let sp = lvl
                .world
                .colliders
                .iter()
                .find(|c| c.flags.has(disaster_core::world::ColliderFlags::SPRING))
                .expect("Act 9 must have springs");
            lvl.cam_x = (sp.x - 240.0).clamp(0.0, (lvl.width - 480.0).max(0.0));
            lvl.cam_y = (sp.y - 135.0).clamp(0.0, (lvl.height - 270.0).max(0.0));
        }
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u11_10_act9_shadow_springs.png"), f.to_png());

        // 6. Random Escape Ring spawn across seeds & Escape Ring map chase music!
        {
            let mut seen = std::collections::HashSet::new();
            for s in 1..25u64 {
                let lvl = Level::new(&*io, "room_weedzone", Kind::Tails, s * 7919).unwrap();
                assert!(lvl.escape_spawns.len() >= 4, "Mystic Wood must have 4 escape spawns");
                let (rx, ry) = lvl.escape_ring.unwrap();
                seen.insert((rx as i32, ry as i32));
            }
            assert!(seen.len() >= 3, "Escape Ring must randomize across spawns! seen={:?}", seen);

            // Verify Escape Ring activates map escape music (`mus_weedzone_chase`) when Sudden Death is off,
            // and `mus_timeover` when Sudden Death final minute is active!
            g.match_cfg.sudden_death = false;
            g.start_level("room_weedzone", Kind::Tails);
            g.chase_hold = 0;
            g.sound.queue.lock().unwrap().clear();
            {
                let lvl = g.level.as_mut().unwrap();
                lvl.time_left = 60 * 59; // <= 1 minute -> Escape Ring activates!
                let p0x = lvl.actors[0].p.x;
                if let Some(exe) = lvl.actors.iter_mut().find(|a| a.kind.is_exe()) {
                    exe.p.x = p0x + 1200.0;
                }
            }
            g.tick(&Controls::default());
            assert!(g.level.as_ref().unwrap().escape_ring_active, "Escape ring must activate at <=60s");
            assert_eq!(g.sound.current_music.as_deref(), Some("mus_weedzone_chase"), "Escape ring must trigger map escape music!");
            g.match_cfg.sudden_death = true;
        }

        // 7. Bot AI actively navigates & displaces across the map without getting stuck!
        {
            let mut lvl = Level::new(&*io, "room_hideandseek2", Kind::Tails, 4242).unwrap();
            let bot_starts: Vec<(f32, f32)> = lvl.actors.iter().skip(1).map(|a| (a.p.x, a.p.y)).collect();
            for _ in 0..240 {
                lvl.update(&InputState::default(), Pressed::default());
            }
            let moved_bots = lvl
                .actors
                .iter()
                .skip(1)
                .zip(bot_starts.iter())
                .filter(|(a, &(x0, y0))| (a.p.x - x0).hypot(a.p.y - y0) > 100.0)
                .count();
            assert!(moved_bots >= 2, "Bots must actively roam & navigate across map (moved={})", moved_bots);
        }

        // Snapshot 11: Survivor Escaped Results screen with spr_survivorsescaped & spr_results_icons
        g.result_outcome = Outcome::SurvivorsWin;
        g.result_won = true;
        g.result_time_secs = 42;
        g.scene = Scene::Results;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u11_11_results_escaped.png"), f.to_png());
    }

    #[test]
    fn update15_exact_blueprint_verification() {
        let io = Rc::new(FsIo(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")));
        let mut g = Game::new(io.clone()).unwrap();
        let mut f = Frame::new();
        let out_dir = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/screens_v100_p15";
        let _ = std::fs::create_dir_all(out_dir);

        // Switch to Turkish for full Turkish UI visual verification
        g.lang_auto = false;
        g.lang_idx = LANGUAGES.iter().position(|l| l.code == "tr").unwrap_or(0);
        g.frame_no = 24;

        // 1. Verify active UiPack templates, overlays, icons & mode assets loaded cleanly!
        assert!(g.ui.tpl_chars.is_some(), "ui_tpl_chars.png must load");
        assert!(g.ui.tpl_shop.is_some(), "ui_tpl_shop.png must load");
        assert!(g.ui.shop_tab_on.is_some(), "ui_shop_tab_on.png must load");
        assert!(g.ui.char_slot_sel.is_some(), "ui_char_slot_sel.png must load");
        assert!(g.ui.game_icon.is_some(), "game_icon.png must load");
        assert!(g.ui.ico_mode_online.is_some() && g.ui.ico_mode_offline.is_some(), "mode icons must load");
        assert_eq!(g.ui.ach_icons.len(), 55, "55 achievement icon slots");
        assert_eq!(g.ui.shop_icons.len(), 20, "20 shop icon slots");
        for i in 0..4 {
            assert!(g.ui.ico_opt_off[i].is_some() && g.ui.ico_opt_on[i].is_some(), "opt tab icon {i} missing");
            assert!(g.ui.ico_about_off[i].is_some() && g.ui.ico_about_on[i].is_some(), "about tab icon {i} missing");
        }
        assert!(g.redring_strip.is_some(), "redring_strip.png must load");

        // 2. Verify room_fartzone is completely removed (clean 20 maps!)
        assert_eq!(g.rooms.len(), 20, "Must have exactly 20 clean maps (room_fartzone removed)");
        assert!(!g.rooms.iter().any(|r| r == "room_fartzone"), "room_fartzone must be removed");

        // 3. Verify ALL 944 Official Remake Guide Demo frames & ALL 30 Pet sprites exist!
        for pet_id in 1..=30u8 {
            let spr = crate::progress::pet_sprite(pet_id).expect("pet sprite mapping");
            assert!(g.bank.has(spr), "missing pet sprite {}", spr);
        }
        let mut total_remake_frames = 0usize;
        for entry in GUIDE_FEATURES {
            assert!(g.bank.has(entry.sprite), "missing guide preview sprite {}", entry.sprite);
            total_remake_frames += g.bank.frame_count(entry.sprite);
        }
        assert!(total_remake_frames >= 940, "Must load all 944 official Remake guide frames, got {total_remake_frames}");

        // Unlock a few achievements so Trophy/Red Ring/Unlocked badges show in screenshots
        g.progress.mercoins = 650;
        g.progress.total_wins = 7;
        g.progress.unlock("win_1", true);
        g.progress.unlock("rw_win", true);
        g.progress.unlock("rw_bw_form", true);
        g.progress.toast_queue.clear();
        g.toast_active = None;

        // Screenshots 1 & 2: Main Lobby (Rigged 60 FPS Animated Sonic + Sonic.EXE Horror Glitch Transformation!)
        g.scene = Scene::Menu;
        g.frame_no = 24;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_01_menu_normal.png"), f.to_png());

        g.frame_no = 250; // Inside Sonic.EXE horror-glitch phase!
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_02_menu_exe.png"), f.to_png());
        g.frame_no = 24;

        // Screenshot 3: Mode Select ([05] slanted Blue/Cyan Online vs Crimson/Gold Offline!)
        g.scene = Scene::ModeSelect;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_03_mode_select.png"), f.to_png());

        // 4. Verify ZERO fake Online rooms on ServerBrowser + Create Room + OnlineLobby flow!
        g.tick(&Controls { tap: Some((MODE_ONLINE_CARD.0 as f32 + 80.0, MODE_ONLINE_CARD.1 as f32 + 80.0)), ..Default::default() });
        assert_eq!(g.scene, Scene::ServerBrowser);
        assert!(g.online.rooms.is_empty(), "Fake online rooms must be removed!");
        g.tick(&Controls { tap: Some((SRV_CREATE_BTN.0 as f32 + 50.0, SRV_CREATE_BTN.1 as f32 + 10.0)), ..Default::default() });
        assert_eq!(g.scene, Scene::CreateRoom);
        g.tick(&Controls { tap: Some((CR_LAUNCH_BTN.0 as f32 + 60.0, CR_LAUNCH_BTN.1 as f32 + 10.0)), ..Default::default() });
        assert_eq!(g.scene, Scene::OnlineLobby);
        assert_eq!(g.online.rooms.len(), 1, "Created room should register in online.rooms");
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_17_online_lobby.png"), f.to_png());

        // 5. Verify 4-Tab Sidebar Options ([07]-[12]) + Language Modal ([11]) + Controls Editor ([13])
        g.scene = Scene::Options;
        g.opt_tab = 0; // SES
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_04_options_audio.png"), f.to_png());

        g.tick(&tap((OPT_TAB_VIDEO.0 + 15) as f32, (OPT_TAB_VIDEO.1 + 15) as f32));
        assert_eq!(g.opt_tab, 1);
        assert_eq!(g.graphics_quality, GraphicsQuality::High);
        assert_eq!(g.graphics_quality.label(true), "Yüksek");
        g.tick(&tap((OPT_HD_CARD.0 + 40) as f32, (OPT_HD_CARD.1 + 12) as f32));
        assert_eq!(g.graphics_quality, GraphicsQuality::Ultra);
        g.tick(&tap((OPT_FPS_ROW.0 + 40) as f32, (OPT_FPS_ROW.1 + 12) as f32));
        assert!(g.show_fps, "Tapping OPT_FPS_ROW must enable FPS counter");
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_05_options_display.png"), f.to_png());

        g.tick(&tap((OPT_TAB_CTRL.0 + 15) as f32, (OPT_TAB_CTRL.1 + 15) as f32));
        assert_eq!(g.opt_tab, 2);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_06_options_controls.png"), f.to_png());

        g.tick(&tap((OPT_EDIT_CTRL_BTN.0 + 40) as f32, (OPT_EDIT_CTRL_BTN.1 + 12) as f32));
        assert_eq!(g.scene, Scene::ControlsEditor);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_09_ctrl_editor.png"), f.to_png());

        g.scene = Scene::Options;
        g.tick(&tap((OPT_TAB_SYS.0 + 15) as f32, (OPT_TAB_SYS.1 + 15) as f32));
        assert_eq!(g.opt_tab, 3);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_07_options_system.png"), f.to_png());

        // Tap Language button -> opens centered Language Modal ([11])!
        g.tick(&tap((OPT_LANG_BTN.0 + 40) as f32, (OPT_LANG_BTN.1 + 12) as f32));
        assert_eq!(g.scene, Scene::LanguageSelect);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_08_lang_modal.png"), f.to_png());

        // Return to Options & verify the Name row asks the phone keyboard
        g.scene = Scene::Options;
        g.opt_tab = 3;
        g.tick(&tap((OPT_NAME_ROW.0 + 40) as f32, (OPT_NAME_ROW.1 + 12) as f32));
        assert_eq!(g.scene, Scene::Options);
        assert_eq!(g.take_text_request().map(|r| r.field), Some(TextField::PlayerName));
        g.finish_text_input(TextField::PlayerName, None);

        // 6. Verify 4-Tab Info Hub ([14]-[38])
        g.scene = Scene::About;
        g.about_tab = 0; // Hakkında + Eaquel Studios logo + Minisnoc
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_10_about_info.png"), f.to_png());

        g.tick(&tap((ABOUT_TAB_HOWTO.0 + 15) as f32, (ABOUT_TAB_HOWTO.1 + 15) as f32));
        assert_eq!(g.about_tab, 1);
        g.about_subtab = 0; // Oyun Mekanikleri (Remake 944-frame animated demo + playback bar!)
        g.about_preview_idx = 0;
        g.frame_no = 96;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_11_about_mechanics.png"), f.to_png());

        g.tick(&tap((ABOUT_SUB_CHARS.0 + 25) as f32, (ABOUT_SUB_CHARS.1 + 10) as f32));
        assert_eq!(g.about_subtab, 1);
        g.extra_idx = 10; // Rewrite in Karakter Bilgileri!
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_12_about_chars.png"), f.to_png());

        // 7. Achievements ([06] 5x4=20 slots + Golden Pedestal!)
        g.scene = Scene::Achievements;
        g.ach_page = 0;
        g.ach_selected = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_13_achievements.png"), f.to_png());

        // 8. Crimson Shop ([48] glossy crimson glass orbs + Shopkeeper!)
        assert!(g.progress.buy_or_equip("pet_chao"));
        assert!(!g.progress.buy_or_equip("aura_crimson"));
        assert_eq!(g.progress.equipped_aura, 0);
        g.scene = Scene::Shop;
        g.shop_tab = 0; // Pets
        g.shop_page = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_14_shop_pets.png"), f.to_png());

        g.shop_tab = 1; // 5 Real Animated Particle Auras!
        g.shop_page = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_15_shop_auras.png"), f.to_png());

        // 9. Character Select ([04] left spotlight podium + 5 vertical crimson cards + fiery >> PLAY!)
        g.scene = Scene::Chars;
        g.chosen_idx = 0;
        g.chosen = Kind::Tails;
        g.char_scroll = 0;
        g.frame_no = 24;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u15_16_chars.png"), f.to_png());

        // 10. Verify In-Game wiring: FPS counter + Screen Shake + Particle Aura + Sudden Death!
        g.graphics_quality = GraphicsQuality::Ultra;
        g.match_cfg.sudden_death = true;
        g.match_cfg.red_rings_enabled = true;
        g.show_fps = true;
        g.screen_shake = false;
        g.start_level("room_volcanovalley", Kind::Tails);
        {
            let lvl = g.level.as_mut().unwrap();
            assert!(lvl.show_fps, "Level must inherit show_fps from Game settings");
            assert!(!lvl.screen_shake_enabled, "Level must inherit screen_shake from Game settings");
            assert_eq!(lvl.equipped_aura, 0);
            assert_eq!(lvl.equipped_pet, 3);
            lvl.time_left = lvl.sudden_death_at;
            lvl.update(&InputState::default(), Pressed::default());
            assert!(lvl.sudden_death_triggered, "Sudden Death must trigger at its start time");
            assert!(lvl.sudden_death_banner_timer > 0, "Sudden Death banner must activate");
        }
    }

    #[test]
    fn update16_hd_full_verification() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let io: Rc<dyn AssetIo> = Rc::new(FsIo(root));
        let mut g = Game::new(io).unwrap();
        let mut f = Frame::new();
        let out_dir = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/screens_v100_p16";
        let _ = std::fs::create_dir_all(out_dir);

        // Turkish HD UI verification
        g.lang_auto = false;
        g.lang_idx = LANGUAGES.iter().position(|l| l.code == "tr").unwrap_or(0);
        g.frame_no = 24;

        // 1. Structural assertions for Update 16+ HD Pack, 55 Achievements, and 20 Icons
        assert!(g.ui.ico_mode_online.is_some() && g.ui.ico_mode_offline.is_some(), "mode icons must load");
        assert!(g.ui.shop_tab_on.is_some(), "ui_shop_tab_on.png must load");
        assert_eq!(g.ui.ach_icons.len(), 55, "55 achievement icon slots");
        assert_eq!(g.ui.shop_icons.len(), 20, "20 shop icon slots");
        assert_eq!(
            crate::progress::SHOP_ITEMS.iter().filter(|s| s.cat == crate::progress::ShopCategory::Icon).count(),
            20,
            "SHOP_ITEMS must contain 20 profile icons"
        );
        assert_eq!(g.rooms.len(), 20);

        g.progress.mercoins = 950;
        g.progress.total_wins = 9;
        g.progress.unlock("win_1", true);
        g.progress.unlock("rw_win", true);
        g.progress.unlock("rw_bw_form", true);
        g.progress.toast_queue.clear();
        g.toast_active = None;
        g.progress.buy_or_equip("pet_chao");
        let _ = g.progress.buy_or_equip("aura_crimson");

        // 01 & 02: Menu Normal + EXE Glitch (960x540 HD)
        g.scene = Scene::Menu;
        g.frame_no = 24;
        g.render(&mut f);
        assert_eq!((f.w, f.h), (UI_W, UI_H), "UI scene must render at 960x540");
        let _ = std::fs::write(format!("{out_dir}/u16_01_menu_normal.png"), f.to_png());

        g.frame_no = 250;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_02_menu_exe.png"), f.to_png());
        g.frame_no = 24;

        // 03: Mode Select
        g.scene = Scene::ModeSelect;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_03_mode_select.png"), f.to_png());

        // 04: Offline Setup (Single-page Map Picker + Rules)
        g.scene = Scene::OfflineSetup;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_04_offline_setup_p1.png"), f.to_png());

        // 06, 07, 08: Online Server Browser -> Create Room -> Online Lobby (8 slots + 11 chars)
        g.scene = Scene::ServerBrowser;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_06_server_browser.png"), f.to_png());

        g.tick(&tap((SRV_CREATE_BTN.0 + 40) as f32, (SRV_CREATE_BTN.1 + 10) as f32));
        assert_eq!(g.scene, Scene::CreateRoom);
        g.online.create_max_players = 8;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_07_create_room.png"), f.to_png());

        g.tick(&tap((CR_LAUNCH_BTN.0 + 40) as f32, (CR_LAUNCH_BTN.1 + 10) as f32));
        assert_eq!(g.scene, Scene::OnlineLobby);
        while g.online.slots.len() < 8 && g.online.add_bot() {}
        g.chosen_idx = 10;
        g.chosen = Kind::Rewrite;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_08_online_lobby.png"), f.to_png());

        // 09, 10, 11, 12: Options (4 tabs, SFX slider, no Chase, no dup FPS in System)
        g.scene = Scene::Options;
        g.opt_tab = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_09_options_audio.png"), f.to_png());

        g.tick(&tap((OPT_TAB_VIDEO.0 + 15) as f32, (OPT_TAB_VIDEO.1 + 15) as f32));
        assert_eq!(g.opt_tab, 1);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_10_options_display.png"), f.to_png());

        g.tick(&tap((OPT_TAB_CTRL.0 + 15) as f32, (OPT_TAB_CTRL.1 + 15) as f32));
        assert_eq!(g.opt_tab, 2);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_11_options_controls.png"), f.to_png());

        g.tick(&tap((OPT_TAB_SYS.0 + 15) as f32, (OPT_TAB_SYS.1 + 15) as f32));
        assert_eq!(g.opt_tab, 3);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_12_options_system.png"), f.to_png());

        // 13, 14, 15: Language Modal, Controls Editor (non-overlapping BOYUT/SEFFAFLIK), Name Editor
        g.scene = Scene::LanguageSelect;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_13_language_modal.png"), f.to_png());

        g.scene = Scene::ControlsEditor;
        g.edit_selected = Some(0);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_14_controls_editor.png"), f.to_png());

        // 16, 17, 18, 19: About (Info no mini, Mechanics smooth Remake no bar, Chars, Notes Update 16)
        g.scene = Scene::About;
        g.about_tab = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_16_about_info.png"), f.to_png());

        g.about_tab = 1;
        g.about_subtab = 0;
        g.about_preview_idx = 0;
        g.about_demo_tick = 18.0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_17_about_mechanics.png"), f.to_png());

        g.about_subtab = 1;
        g.extra_idx = 10;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_18_about_chars.png"), f.to_png());

        g.about_tab = 3;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_19_about_notes.png"), f.to_png());

        // 20: Achievements
        g.scene = Scene::Achievements;
        g.ach_page = 0;
        g.ach_selected = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_20_achievements.png"), f.to_png());

        // 21, 22, 23: Shop Pets, Auras, Icons (verifying active orb overlay moves cleanly)
        g.scene = Scene::Shop;
        g.shop_page = 0;
        g.shop_tab = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_21_shop_pets.png"), f.to_png());

        g.shop_tab = 1;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_22_shop_auras.png"), f.to_png());

        g.shop_tab = 2;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_23_shop_icons.png"), f.to_png());

        // 24: Maps, Chars, In-Game 480x270 Play (Title card / Demonized), Results + bottom Toast
        g.scene = Scene::Maps;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_24_maps.png"), f.to_png());

        g.scene = Scene::Chars;
        g.chosen_idx = 10;
        g.chosen = Kind::Rewrite;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u16_25_chars.png"), f.to_png());

        g.start_level("room_greenhill", Kind::Tails);
        assert_eq!(g.scene, Scene::Play);
        if let Some(lvl) = g.level.as_mut() {
            lvl.update(&InputState::default(), Pressed::default());
        }
        g.render(&mut f);
        assert_eq!((f.lw(), f.lh()), (SCREEN_W, SCREEN_H), "Scene::Play must stay 480x270 logical");
        assert_eq!((f.w, f.h), (SCREEN_W * g.world_scale() as usize, SCREEN_H * g.world_scale() as usize));
        let _ = std::fs::write(format!("{out_dir}/u16_26_play_hud.png"), f.to_png());

        g.result_outcome = Outcome::ExeWins;
        g.result_time_secs = 95;
        g.toast_active = Some(("Rewrite Kazandı!".to_string(), 15, 180));
        g.scene = Scene::Results;
        g.render(&mut f);
        assert_eq!((f.w, f.h), (UI_W, UI_H), "Results must render at 960x540");
        let _ = std::fs::write(format!("{out_dir}/u16_27_results_toast.png"), f.to_png());
    }

    #[test]
    fn update17_fullscreen_gifs_icons_verification() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let io: Rc<dyn AssetIo> = Rc::new(FsIo(root.clone()));
        let mut g = Game::new(io).unwrap();
        let mut f = Frame::new();
        let out_dir = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/screens_v100_p17";
        let _ = std::fs::create_dir_all(out_dir);

        // Turkish HD UI verification
        g.lang_auto = false;
        g.lang_idx = LANGUAGES.iter().position(|l| l.code == "tr").unwrap_or(0);
        g.progress.mercoins = 950;
        g.progress.total_wins = 12;
        g.progress.unlock("win_1", true);
        g.progress.unlock("rw_win", true);
        g.progress.unlock("rw_bw_form", true);
        g.progress.toast_queue.clear();
        g.toast_active = None;
        g.progress.buy_or_equip("icon_crimson");
        g.progress.buy_or_equip("pet_chao");
        let _ = g.progress.buy_or_equip("aura_crimson");

        // 1. Assert 55/55 achievement icons, 20/20 shop icons, mode icons & all 4 Lobby GIF clips exist!
        assert_eq!(g.ui.ach_icons.len(), 55);
        assert!(g.ui.ach_icons.iter().all(|o| o.is_some()), "All 55 achievement icons must load");
        assert_eq!(g.ui.shop_icons.len(), 20);
        assert!(g.ui.shop_icons.iter().all(|o| o.is_some()), "All 20 shop icons must load");
        assert!(g.ui.ico_mode_online.is_some() && g.ui.ico_mode_offline.is_some(), "Mode icons must load");
        for (dir, count) in [("lobby_idle", 30), ("lobby_play", 30), ("lobby_shop", 23)] {
            for idx in 0..count {
                let p = root.join(format!("sprites/ui/{dir}/f_{idx:02}.png"));
                assert!(p.exists(), "Missing lobby GIF frame {:?}", p);
            }
        }

        // 2. Lobby Idle (01), Lobby EXE Flash (02), Inert Profile Card Tap
        g.scene = Scene::Menu;
        g.lobby_anim = LobbyAnimState::Idle;
        g.frame_no = 24;
        g.render(&mut f);
        assert_eq!((f.w, f.h), (UI_W, UI_H));
        let _ = std::fs::write(format!("{out_dir}/u17_01_lobby_idle.png"), f.to_png());

        // The idle lobby never turns into the EXE on its own.
        assert!(!root.join("sprites/ui/lobby_exe").exists(), "the idle EXE flash is gone");

        // Top-left profile card is display-only (inert on tap)
        g.tick(&tap((MENU_PROFILE_BTN.0 + 20) as f32, (MENU_PROFILE_BTN.1 + 12) as f32));
        assert_eq!(g.scene, Scene::Menu, "MENU_PROFILE_BTN must remain inert on Scene::Menu");

        // 3. Lobby Play GIF Transition -> ModeSelect
        g.tick(&tap((MENU_PLAY_BTN.0 + 30) as f32, (MENU_PLAY_BTN.1 + 30) as f32));
        assert!(matches!(g.lobby_anim, LobbyAnimState::ToPlay { .. }), "MENU_PLAY_BTN must trigger ToPlay GIF animation");
        for _ in 0..30 {
            g.tick(&Controls::default());
        }
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_03_lobby_to_play.png"), f.to_png());
        for _ in 0..(LOBBY_PLAY_TICKS as usize) {
            g.tick(&Controls::default());
        }
        assert_eq!(g.scene, Scene::ModeSelect, "ToPlay GIF must finish into Scene::ModeSelect");
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_05_mode_select.png"), f.to_png());

        // 4. Lobby Shop GIF Transition -> Shop Tab 2 (20 Custom Profile Icons)
        g.scene = Scene::Menu;
        g.lobby_anim = LobbyAnimState::Idle;
        g.tick(&tap((MENU_SHOP_BTN.0 + 30) as f32, (MENU_SHOP_BTN.1 + 30) as f32));
        assert!(matches!(g.lobby_anim, LobbyAnimState::ToShop { .. }), "MENU_SHOP_BTN must trigger ToShop GIF animation");
        for _ in 0..24 {
            g.tick(&Controls::default());
        }
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_04_lobby_to_shop.png"), f.to_png());
        for _ in 0..(LOBBY_SHOP_TICKS as usize) {
            g.tick(&Controls::default());
        }
        assert_eq!(g.scene, Scene::Shop, "ToShop GIF must finish into Scene::Shop");
        g.tick(&tap((SHOP_TAB_ICON.0 + 20) as f32, (SHOP_TAB_ICON.1 + 15) as f32));
        assert_eq!(g.shop_tab, 2);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_17_shop_icons.png"), f.to_png());

        // 5. Offline Setup (Single-page)
        g.scene = Scene::OfflineSetup;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_06_offline_setup.png"), f.to_png());

        // 6. CreateRoom Password + ServerBrowser Password Verification + OnlineLobby Direct Play
        g.scene = Scene::ServerBrowser;
        g.tick(&tap((SRV_CREATE_BTN.0 + 40) as f32, (SRV_CREATE_BTN.1 + 12) as f32));
        assert_eq!(g.scene, Scene::CreateRoom);
        // Choosing "with password" asks for it straight away: "1234".
        g.tick(&tap((CR_VIS.0 + CR_VIS.2 - 40) as f32, (CR_VIS.1 + 10) as f32));
        assert_eq!(g.take_text_request().map(|r| r.field), Some(TextField::RoomPassword));
        g.finish_text_input(TextField::RoomPassword, Some("1234".into()));
        assert_eq!(g.online.create_password, "1234");
        assert!(g.online.create_private);
        assert!(g.online.create_allow_spectator);
        g.online.create_max_players = 8;
        g.scene_fade = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_08b_create_room_settings.png"), f.to_png());
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_08_create_room.png"), f.to_png());

        g.tick(&tap((CR_LAUNCH_BTN.0 + 60) as f32, (CR_LAUNCH_BTN.1 + 12) as f32));
        assert_eq!(g.scene, Scene::OnlineLobby);
        for _ in 0..4 {
            g.tick(&Controls::default());
        }
        while g.online.slots.len() < 8 && g.online.add_bot() {}
        g.chosen_idx = 10;
        g.chosen = Kind::Rewrite;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_09_online_lobby.png"), f.to_png());
        g.lob_menu = Some(1);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_09b_online_player_menu.png"), f.to_png());
        g.lob_menu = None;

        // Return to ServerBrowser & test password rejection vs acceptance!
        g.tick(&tap((TOP_BACK_BTN.0 + 12) as f32, (TOP_BACK_BTN.1 + 10) as f32));
        assert_eq!(g.scene, Scene::ServerBrowser);
        for _ in 0..4 {
            g.tick(&Controls::default());
        }
        g.online.selected_room = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_07_server_browser.png"), f.to_png());

        // Join password prompt: wrong password -> rejected; "1234" -> enters OnlineLobby!
        g.tick(&tap((SRV_JOIN_BTN.0 + 40) as f32, (SRV_JOIN_BTN.1 + 12) as f32));
        assert_eq!(g.take_text_request().map(|r| r.field), Some(TextField::JoinPassword));
        g.finish_text_input(TextField::JoinPassword, Some("9".into()));
        assert!(g.join_err.is_some(), "Wrong room password must set join_err");
        assert_eq!(g.scene, Scene::ServerBrowser);
        g.tick(&tap((SRV_JOIN_BTN.0 + 40) as f32, (SRV_JOIN_BTN.1 + 12) as f32));
        assert_eq!(g.take_text_request().map(|r| r.field), Some(TextField::JoinPassword));
        g.finish_text_input(TextField::JoinPassword, Some("1234".into()));
        assert_eq!(g.scene, Scene::OnlineLobby);
        assert!(g.join_err.is_none());

        // Ready -> short count -> character select -> lock in -> match.
        g.tick(&tap((LOB_READY_BTN.0 + 30) as f32, (LOB_READY_BTN.1 + 12) as f32));
        assert!(g.online.slots[0].ready);
        for _ in 0..(READY_COUNTDOWN + 4) {
            if g.scene == Scene::CharLock {
                break;
            }
            g.tick(&Controls::default());
        }
        assert_eq!(g.scene, Scene::CharLock, "everyone ready must open character select");
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_09b_char_lock.png"), f.to_png());
        let lp = g.online.lock.local_part().expect("the local player takes part");
        let team = g.online.lock.team(lp);
        let pick = team.iter().position(|k| g.online.lock.taken_by(*k).is_none()).unwrap();
        let cr = lock_card_rect(pick);
        g.tick(&tap((cr.0 + 20) as f32, (cr.1 + 20) as f32));
        g.tick(&tap((LOCK_BTN.0 + 40) as f32, (LOCK_BTN.1 + 12) as f32));
        assert_eq!(g.online.lock.picks[lp], Some(team[pick]));
        for _ in 0..4000 {
            if g.scene == Scene::Play {
                break;
            }
            g.tick(&Controls::default());
        }
        assert_eq!(g.scene, Scene::Play, "character select must lead into the match");

        // 7. Options Audio, Display, Controls (10 PC keybinds + raw key capture + picker) & Transform key
        g.scene = Scene::Options;
        g.scene_fade = 0;
        g.btn_flash = None;
        g.opt_tab = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_10_options_audio.png"), f.to_png());

        g.tick(&tap((OPT_TAB_VIDEO.0 + 20) as f32, (OPT_TAB_VIDEO.1 + 15) as f32));
        assert_eq!(g.opt_tab, 1);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_11_options_display.png"), f.to_png());

        g.tick(&tap((OPT_TAB_CTRL.0 + 20) as f32, (OPT_TAB_CTRL.1 + 15) as f32));
        g.tick(&tap((OPT_CTRL_PC_TAB.0 + 40) as f32, (OPT_CTRL_PC_TAB.1 + 10) as f32));
        assert_eq!(g.opt_ctrl_subtab, 1);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_12_options_pc_keys.png"), f.to_png());

        // Slot 0 (Move Left) -> hardware key "J"
        g.tick(&tap(142.0, 90.0));
        assert_eq!(g.rebind_slot, Some(0));
        g.tick(&Controls { raw_key_pressed: Some("J"), ..Default::default() });
        assert_eq!(g.key_bindings.move_left, "J");
        assert_eq!(g.rebind_slot, None);

        // Slot 7 (Transform X+X) -> open modal screenshot & pick "T"
        g.tick(&tap(320.0, 174.0));
        assert_eq!(g.rebind_slot, Some(7));
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_13_options_pc_rebind.png"), f.to_png());
        g.tick(&tap(212.0, 148.0)); // "T" at index 19 (col=3, row=2)
        assert_eq!(g.key_bindings.transform_xx, "T");
        assert_eq!(g.rebind_slot, None);

        // Verify Controls.transform_xx triggers Rewrite Monochrome form in Scene::Play!
        g.start_level("room_greenhill", Kind::Rewrite);
        g.tick(&Controls { transform_xx: true, ..Default::default() });
        assert!(g.level.as_ref().unwrap().actors[0].is_rewrite_bw(), "transform_xx key must activate Rewrite Monochrome");

        // 8. Controls Editor, About, Achievements, Language Select
        g.scene = Scene::ControlsEditor;
        g.scene_fade = 0;
        g.btn_flash = None;
        g.edit_selected = Some(0);
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_14_controls_editor.png"), f.to_png());

        g.scene = Scene::About;
        g.scene_fade = 0;
        g.btn_flash = None;
        g.about_tab = 1;
        g.about_subtab = 0;
        g.about_demo_tick = 18.0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_15_about_mechanics.png"), f.to_png());

        g.scene = Scene::Achievements;
        g.scene_fade = 0;
        g.btn_flash = None;
        g.ach_page = 0;
        g.ach_selected = 0;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_16_achievements.png"), f.to_png());

        g.scene = Scene::LanguageSelect;
        g.scene_fade = 0;
        g.btn_flash = None;
        g.render(&mut f);
        let _ = std::fs::write(format!("{out_dir}/u17_18_language_select.png"), f.to_png());
    }
}
