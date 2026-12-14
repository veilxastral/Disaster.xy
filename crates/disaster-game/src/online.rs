//! Online Server Browser, Room Creation (full-screen 1:1 blueprint), and Multiplayer Lobby
//! Architecture (ready for live backend networking, playable immediately with AI Bots).

use crate::level::MatchConfig;

#[derive(Clone, Copy, Debug)]
pub struct RegionInfo {
    pub code: &'static str,
    pub name_en: &'static str,
    pub name_tr: &'static str,
    pub endpoint: &'static str,
    pub est_ping_ms: u16,
}

pub const REGIONS: &[RegionInfo] = &[
    RegionInfo { code: "TR", name_en: "EU-East / TR", name_tr: "TR / Avrupa Doğu", endpoint: "tr.disaster-xy.net:8606", est_ping_ms: 36 },
    RegionInfo { code: "EU", name_en: "EU-West", name_tr: "Avrupa Batı", endpoint: "eu.disaster-xy.net:8606", est_ping_ms: 54 },
    RegionInfo { code: "US", name_en: "US-East", name_tr: "Amerika Doğu", endpoint: "us.disaster-xy.net:8606", est_ping_ms: 118 },
    RegionInfo { code: "AS", name_en: "Asia", name_tr: "Asya", endpoint: "as.disaster-xy.net:8606", est_ping_ms: 164 },
];

pub const ROOM_PRESET_NAMES: &[&str] = &[
    "Eaquel Arena",
    "TR Pro Lobi",
    "Rewrite Kabus",
    "Disaster Classic",
    "Hızlı Maç",
];

pub const QUICK_CHAT_TR: &[&str] = &["Hazırım!", "Başlayalım!", "Harita Seç!", "GG!"];
pub const QUICK_CHAT_EN: &[&str] = &["Ready!", "Let's go!", "Pick map!", "GG!"];

#[derive(Clone, Debug)]
pub struct OnlineRoomEntry {
    pub code: String,
    pub region_code: String,
    pub name: String,
    pub host: String,
    pub map_idx: usize,
    pub players: usize,
    pub max_players: usize,
    pub private: bool,
    pub password: String,
    pub allow_spectator: bool,
    pub bot_diff: u8,
    pub round_secs: u32,
    pub sudden_death: bool,
    pub demonization: bool,
    pub red_rings: bool,
    pub difficulty_timers: bool,
    pub escape_ring: bool,
    pub hazards: bool,
}

#[derive(Clone, Debug)]
pub struct LobbySlot {
    pub name: String,
    pub icon: u8,
    pub pet: u8,
    pub skin: u8,
    pub char_idx: usize,
    pub ready: bool,
    pub is_bot: bool,
    pub is_host: bool,
    pub is_spectator: bool,
}

#[derive(Clone, Debug)]
pub struct OnlineState {
    pub region_idx: usize,
    pub rooms: Vec<OnlineRoomEntry>,
    pub selected_room: usize,
    // Create Room form state (100% separate from OfflineSetup!)
    pub create_name_idx: usize,
    pub create_room_name: String,
    pub create_password: String,
    pub create_allow_spectator: bool,
    pub create_max_players: usize,
    pub create_map_idx: usize,
    pub create_bot_diff: u8,
    pub create_round_secs: u32,
    pub create_private: bool,
    pub create_sudden_death: bool,
    pub create_demonization: bool,
    pub create_red_rings: bool,
    pub create_diff_timers: bool,
    pub create_escape_ring: bool,
    pub create_hazards: bool,
    pub create_bots_fill: bool,
    // Active Lobby state
    pub active_code: String,
    pub active_name: String,
    pub active_max_players: usize,
    pub active_private: bool,
    pub active_password: String,
    pub active_allow_spectator: bool,
    pub active_bot_diff: u8,
    pub active_round_secs: u32,
    pub active_sudden_death: bool,
    pub active_demonization: bool,
    pub active_red_rings: bool,
    pub active_diff_timers: bool,
    pub active_escape_ring: bool,
    pub active_hazards: bool,
    pub active_map_idx: usize,
    pub self_spectating: bool,
    pub slots: Vec<LobbySlot>,
    pub chat: Vec<String>,
    pub in_online_match: bool,
    pub refresh_tick: u32,
}

impl Default for OnlineState {
    fn default() -> Self {
        let mut s = Self {
            region_idx: 0,
            rooms: Vec::new(),
            selected_room: 0,
            create_name_idx: 0,
            create_room_name: "Player Odası".to_string(),
            create_password: String::new(),
            create_allow_spectator: true,
            create_max_players: 8,
            create_map_idx: 12,
            create_bot_diff: 1,
            create_round_secs: 180,
            create_private: false,
            create_sudden_death: true,
            create_demonization: true,
            create_red_rings: true,
            create_diff_timers: true,
            create_escape_ring: true,
            create_hazards: true,
            create_bots_fill: true,
            active_code: "#TR-1001".to_string(),
            active_name: "Eaquel Arena".to_string(),
            active_max_players: 8,
            active_private: false,
            active_password: String::new(),
            active_allow_spectator: true,
            active_bot_diff: 1,
            active_round_secs: 180,
            active_sudden_death: true,
            active_demonization: true,
            active_red_rings: true,
            active_diff_timers: true,
            active_escape_ring: true,
            active_hazards: true,
            active_map_idx: 12,
            self_spectating: false,
            slots: Vec::new(),
            chat: Vec::new(),
            in_online_match: false,
            refresh_tick: 0,
        };
        s.refresh_rooms(0);
        s
    }
}

impl OnlineState {
    pub fn region(&self) -> &'static RegionInfo {
        &REGIONS[self.region_idx % REGIONS.len()]
    }

    pub fn filtered_rooms(&self) -> Vec<(usize, &OnlineRoomEntry)> {
        let rc = self.region().code;
        self.rooms
            .iter()
            .enumerate()
            .filter(|(_, r)| r.region_code == rc)
            .collect()
    }

    pub fn selected_filtered_room(&self) -> Option<&OnlineRoomEntry> {
        let rc = self.region().code;
        self.rooms
            .iter()
            .filter(|r| r.region_code == rc)
            .nth(self.selected_room)
    }

    pub fn refresh_rooms(&mut self, seed: u32) {
        self.refresh_tick = seed;
        let vis_len = self.filtered_rooms().len();
        if self.selected_room >= vis_len {
            self.selected_room = 0;
        }
    }

    pub fn enter_created_room(
        &mut self,
        player_name: &str,
        icon: u8,
        pet: u8,
        skin: u8,
        char_idx: usize,
        frame_no: u32,
        is_tr: bool,
    ) {
        let rc = self.region().code.to_string();
        let num = 1000 + ((frame_no.wrapping_mul(37) + 4821) % 8999);
        self.active_code = format!("#{}-{}", rc, num);
        let trimmed = self.create_room_name.trim();
        self.active_name = if !trimmed.is_empty() {
            trimmed.to_string()
        } else {
            ROOM_PRESET_NAMES[self.create_name_idx % ROOM_PRESET_NAMES.len()].to_string()
        };
        self.active_max_players = self.create_max_players.clamp(2, 8);
        self.active_private = self.create_private;
        self.active_password = if self.create_private {
            self.create_password.clone()
        } else {
            String::new()
        };
        self.active_allow_spectator = self.create_allow_spectator;
        self.active_bot_diff = self.create_bot_diff.min(3);
        self.active_round_secs = self.create_round_secs.clamp(90, 300);
        self.active_sudden_death = self.create_sudden_death;
        self.active_demonization = self.create_demonization;
        self.active_red_rings = self.create_red_rings;
        self.active_diff_timers = self.create_diff_timers;
        self.active_escape_ring = self.create_escape_ring;
        self.active_hazards = self.create_hazards;
        self.active_map_idx = self.create_map_idx;
        self.self_spectating = false;
        self.build_lobby_slots(player_name, icon, pet, skin, char_idx, true, self.create_bots_fill, is_tr);
        self.rooms.retain(|r| r.code != self.active_code);
        self.rooms.insert(
            0,
            OnlineRoomEntry {
                code: self.active_code.clone(),
                region_code: rc,
                name: self.active_name.clone(),
                host: player_name.to_string(),
                map_idx: self.active_map_idx,
                players: self.slots.len(),
                max_players: self.active_max_players,
                private: self.active_private,
                password: self.active_password.clone(),
                allow_spectator: self.active_allow_spectator,
                bot_diff: self.active_bot_diff,
                round_secs: self.active_round_secs,
                sudden_death: self.active_sudden_death,
                demonization: self.active_demonization,
                red_rings: self.active_red_rings,
                difficulty_timers: self.active_diff_timers,
                escape_ring: self.active_escape_ring,
                hazards: self.active_hazards,
            },
        );
        self.selected_room = 0;
    }

    pub fn join_filtered_room_checked(
        &mut self,
        filtered_pos: usize,
        password_attempt: &str,
        player_name: &str,
        icon: u8,
        pet: u8,
        skin: u8,
        char_idx: usize,
        is_tr: bool,
    ) -> Result<(), &'static str> {
        let rc = self.region().code;
        let Some(r) = self.rooms.iter().filter(|r| r.region_code == rc).nth(filtered_pos).cloned() else {
            return Err(if is_tr { "Oda bulunamadı" } else { "Room not found" });
        };
        if r.private && !r.password.is_empty() && password_attempt != r.password {
            return Err(if is_tr { "Oda şifresi hatalı!" } else { "Incorrect room password!" });
        }
        self.active_code = r.code;
        self.active_name = r.name;
        self.active_max_players = r.max_players.clamp(2, 8);
        self.active_private = r.private;
        self.active_password = r.password;
        self.active_allow_spectator = r.allow_spectator;
        self.active_bot_diff = r.bot_diff;
        self.active_round_secs = r.round_secs;
        self.active_sudden_death = r.sudden_death;
        self.active_demonization = r.demonization;
        self.active_red_rings = r.red_rings;
        self.active_diff_timers = r.difficulty_timers;
        self.active_escape_ring = r.escape_ring;
        self.active_hazards = r.hazards;
        self.active_map_idx = r.map_idx;
        self.self_spectating = false;
        self.build_lobby_slots(player_name, icon, pet, skin, char_idx, false, true, is_tr);
        Ok(())
    }

    pub fn join_filtered_room(&mut self, filtered_pos: usize, player_name: &str, icon: u8, pet: u8, skin: u8, is_tr: bool) -> bool {
        self.join_filtered_room_checked(filtered_pos, "", player_name, icon, pet, skin, 0, is_tr).is_ok()
    }

    pub fn set_player_char(&mut self, char_idx: usize) {
        if let Some(s0) = self.slots.first_mut() {
            s0.char_idx = char_idx;
        }
    }

    pub fn toggle_spectate(&mut self) -> bool {
        if !self.active_allow_spectator {
            self.self_spectating = false;
            return false;
        }
        self.self_spectating = !self.self_spectating;
        if let Some(s0) = self.slots.first_mut() {
            s0.is_spectator = self.self_spectating;
        }
        true
    }

    fn build_lobby_slots(
        &mut self,
        player_name: &str,
        icon: u8,
        pet: u8,
        skin: u8,
        char_idx: usize,
        is_host: bool,
        fill_bots: bool,
        is_tr: bool,
    ) {
        self.slots.clear();
        self.slots.push(LobbySlot {
            name: player_name.to_string(),
            icon,
            pet,
            skin,
            char_idx,
            ready: is_host,
            is_bot: false,
            is_host,
            is_spectator: false,
        });
        const BOT_NAMES: &[(&str, u8, u8, u8, usize)] = &[
            ("Tails_AI", 1, 2, 1, 0),
            ("Knux_AI", 2, 3, 5, 1),
            ("Amy_AI", 4, 6, 2, 3),
            ("Sally_AI", 6, 4, 3, 5),
            ("Cream_AI", 5, 1, 8, 4),
            ("Egg_AI", 3, 7, 4, 2),
            ("Exe_AI", 7, 5, 6, 6),
        ];
        if fill_bots {
            let bot_cnt = self.active_max_players.saturating_sub(1).min(BOT_NAMES.len());
            for &(bn, bi, bp, bs, bc) in BOT_NAMES.iter().take(bot_cnt) {
                self.slots.push(LobbySlot {
                    name: bn.to_string(),
                    icon: bi,
                    pet: bp,
                    skin: bs,
                    char_idx: bc,
                    ready: true,
                    is_bot: true,
                    is_host: false,
                    is_spectator: false,
                });
            }
        }
        self.chat.clear();
        if is_tr {
            self.chat.push(format!("Oda {} ({}) hazır!", self.active_code, self.region().code));
            self.chat.push(if self.active_allow_spectator {
                "Seyirci modu açık • Karakterini seç!".into()
            } else {
                "Sunucu Hazır • Karakterini seç!".into()
            });
        } else {
            self.chat.push(format!("Room {} ({}) ready!", self.active_code, self.region().code));
            self.chat.push(if self.active_allow_spectator {
                "Spectator allowed • Pick your character!".into()
            } else {
                "Server Ready • Pick your character!".into()
            });
        }
    }

    pub fn sync_room_meta(&mut self) {
        if let Some(r) = self.rooms.iter_mut().find(|r| r.code == self.active_code) {
            r.players = self.slots.len();
            r.map_idx = self.active_map_idx;
        }
    }

    pub fn add_bot(&mut self) -> bool {
        if self.slots.len() >= self.active_max_players.min(8) {
            return false;
        }
        let idx = self.slots.len();
        self.slots.push(LobbySlot {
            name: format!("Bot_{}", idx),
            icon: (idx as u8) % 20,
            pet: ((idx as u8) * 3) % 10 + 1,
            skin: (idx as u8) % 9,
            char_idx: idx % 11,
            ready: true,
            is_bot: true,
            is_host: false,
            is_spectator: false,
        });
        self.sync_room_meta();
        true
    }

    pub fn remove_bot(&mut self) -> bool {
        if let Some(pos) = self.slots.iter().rposition(|s| s.is_bot) {
            self.slots.remove(pos);
            self.sync_room_meta();
            return true;
        }
        false
    }

    pub fn push_chat(&mut self, sender: &str, msg: &str) {
        self.chat.push(format!("{}: {}", sender, msg));
        if self.chat.len() > 6 {
            self.chat.remove(0);
        }
    }

    pub fn apply_to_match_cfg(&self, cfg: &mut MatchConfig) {
        let total = self.slots.len().max(2);
        cfg.survivor_count = (total - 1).clamp(1, 7);
        cfg.round_seconds = self.active_round_secs.clamp(90, 300) as i32;
        cfg.difficulty = match self.active_bot_diff {
            0 => crate::actor::Difficulty::Easy,
            1 => crate::actor::Difficulty::Medium,
            2 => crate::actor::Difficulty::Hard,
            _ => crate::actor::Difficulty::Madness,
        };
        cfg.sudden_death = self.active_sudden_death;
        cfg.demonization_enabled = self.active_demonization;
        cfg.red_rings_enabled = self.active_red_rings;
        cfg.difficulty_timers = self.active_diff_timers;
        cfg.escape_ring_enabled = self.active_escape_ring;
        cfg.hazards_enabled = self.active_hazards;
    }
}
