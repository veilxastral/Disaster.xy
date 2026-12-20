//! Online rooms: the room list with search and filters, room setup, the room
//! lobby and the character lock screen.
//!
//! There is no live server yet. Rooms live on this device and bots stand in
//! for other players, so the whole flow (create, ready up, lock characters,
//! play or watch) can be played end to end and is ready for real networking.

use crate::characters::{Kind, EXES, SURVIVORS};
use crate::level::MatchConfig;

#[derive(Clone, Copy, Debug)]
pub struct RegionInfo {
    pub code: &'static str,
    pub name_en: &'static str,
    pub name_tr: &'static str,
    pub endpoint: &'static str,
}

/// The game's one server, in Germany.
pub const REGIONS: &[RegionInfo] = &[RegionInfo { code: "DE", name_en: "Germany", name_tr: "Almanya", endpoint: "de.disaster-xy.net:8606" }];

pub const ROOM_PRESET_NAMES: &[&str] = &["Eaquel Arena", "Gece Kaçışı", "Rewrite Kabusu", "Disaster Klasik", "Hızlı Maç"];

pub const QUICK_CHAT_TR: &[&str] = &["Selam!", "Hazırım!", "Hadi!", "Bol şans!"];
pub const QUICK_CHAT_EN: &[&str] = &["Hi!", "Ready!", "Let's go!", "Good luck!"];

/// Players in a match: one EXE and up to seven survivors. With only six
/// survivor characters, the seventh survivor repeats one of them.
pub const MAX_ROOM_PLAYERS: usize = 8;
/// Every room also has this many places for people who only watch,
/// whatever its player count is set to.
pub const SPECTATOR_SLOTS: usize = 2;
/// Bots in online rooms always play at this level.
pub const ONLINE_BOT_DIFFICULTY: crate::actor::Difficulty = crate::actor::Difficulty::Medium;
/// Room names: length limits a server will check too.
pub const ROOM_NAME_MIN: usize = 3;
pub const ROOM_NAME_MAX: usize = 24;
pub const MIN_ROOM_PLAYERS: usize = 2;
/// Every online round lasts this long; rooms can't change it.
pub const ONLINE_ROUND_SECS: u32 = 180;
/// Player count a new room starts with.
pub const DEFAULT_ROOM_PLAYERS: usize = 4;

pub const TICKS_PER_SEC: u32 = 60;
/// Seconds on the character lock clock.
pub const LOCK_SECONDS: u32 = 30;
/// Ticks of "everyone is ready" before the lock screen opens.
pub const READY_COUNTDOWN: u32 = 3 * TICKS_PER_SEC;
/// Ticks between "everyone locked" and the match.
pub const LOCK_OUTRO: u32 = 90;

#[derive(Clone, Debug)]
pub struct OnlineRoomEntry {
    pub code: String,
    pub region_code: String,
    pub name: String,
    pub host: String,
    pub map_idx: usize,
    pub players: usize,
    pub max_players: usize,
    /// People only watching (at most `SPECTATOR_SLOTS`).
    pub spectators: usize,
    pub private: bool,
    pub password: String,
    pub allow_spectator: bool,
    pub round_secs: u32,
    pub demonization: bool,
    pub red_rings: bool,
    /// A match is being played right now; people who join can watch it.
    pub in_match: bool,
}

#[derive(Clone, Debug)]
pub struct LobbySlot {
    pub name: String,
    pub icon: u8,
    pub pet: u8,
    pub skin: u8,
    pub ready: bool,
    pub is_bot: bool,
    pub is_host: bool,
    pub is_spectator: bool,
    /// Muted by the local player: their chat lines are hidden.
    pub muted: bool,
}

/// The character lock screen: one random participant hunts as the EXE, the
/// rest pick survivors; each character can be locked by one player only.
#[derive(Clone, Debug, Default)]
pub struct CharLock {
    /// Slot index of each participant (spectators take no part).
    pub parts: Vec<usize>,
    /// Which participant (index into `parts`) is the EXE this round.
    pub exe_part: usize,
    /// The character each participant locked.
    pub picks: Vec<Option<Kind>>,
    /// The local player's highlighted, not yet locked, character.
    pub hover: Option<Kind>,
    /// Ticks left on the clock.
    pub ticks_left: u32,
    /// Ticks since everyone locked in.
    pub done_ticks: u32,
    /// Clock value at which each bot locks in.
    bot_lock_at: Vec<u32>,
    seed: u32,
}

impl CharLock {
    pub fn start(slots: &[LobbySlot], seed: u32) -> Self {
        let parts: Vec<usize> = (0..slots.len()).filter(|&i| !slots[i].is_spectator).collect();
        let mut s = Self { seed: seed | 1, ..Default::default() };
        let n = parts.len().max(1);
        s.exe_part = (s.rand() as usize) % n;
        s.picks = vec![None; parts.len()];
        s.ticks_left = LOCK_SECONDS * TICKS_PER_SEC;
        // Bots take their time like people do: the first after a second or
        // two, the rest spread out after it.
        let mut at = s.ticks_left;
        s.bot_lock_at = Vec::with_capacity(parts.len());
        for _ in 0..parts.len() {
            at = at.saturating_sub(70 + s.rand() % 80);
            s.bot_lock_at.push(at);
        }
        s.parts = parts;
        s
    }

    fn rand(&mut self) -> u32 {
        // xorshift32: small, deterministic, good enough for picks.
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        x
    }

    /// The characters participant `part` chooses from.
    pub fn team(&self, part: usize) -> &'static [Kind] {
        if part == self.exe_part {
            &EXES
        } else {
            &SURVIVORS
        }
    }

    /// The local player's participant index (the local player is slot 0),
    /// `None` while watching.
    pub fn local_part(&self) -> Option<usize> {
        self.parts.iter().position(|&s| s == 0)
    }

    /// Which participant locked `k`, if anyone did.
    pub fn taken_by(&self, k: Kind) -> Option<usize> {
        self.picks.iter().position(|p| *p == Some(k))
    }

    /// Every character of the team is locked already. In an eight-player
    /// room the seventh survivor then repeats one of the six.
    pub fn team_used_up(&self, part: usize) -> bool {
        self.team(part).iter().all(|k| self.taken_by(*k).is_some())
    }

    pub fn lock(&mut self, part: usize, k: Kind) -> bool {
        if part >= self.picks.len() || self.picks[part].is_some() || !self.team(part).contains(&k) {
            return false;
        }
        if self.taken_by(k).is_some() && !self.team_used_up(part) {
            return false;
        }
        self.picks[part] = Some(k);
        true
    }

    pub fn locked_count(&self) -> usize {
        self.picks.iter().filter(|p| p.is_some()).count()
    }

    pub fn all_locked(&self) -> bool {
        !self.picks.is_empty() && self.picks.iter().all(|p| p.is_some())
    }

    fn random_free(&mut self, part: usize) -> Option<Kind> {
        let mut free: Vec<Kind> = self.team(part).iter().copied().filter(|k| self.taken_by(*k).is_none()).collect();
        if free.is_empty() {
            free = self.team(part).to_vec();
        }
        let i = (self.rand() as usize) % free.len();
        Some(free[i])
    }

    /// Runs the clock one tick. Returns how many participants locked in on
    /// this tick (for a sound).
    pub fn tick(&mut self, slots: &[LobbySlot]) -> usize {
        if self.all_locked() {
            self.done_ticks += 1;
            return 0;
        }
        self.ticks_left = self.ticks_left.saturating_sub(1);
        let mut locked = 0;
        for p in 0..self.parts.len() {
            if self.picks[p].is_some() {
                continue;
            }
            let is_bot = slots.get(self.parts[p]).map(|s| s.is_bot).unwrap_or(true);
            let time_up = self.ticks_left == 0;
            if (is_bot && self.ticks_left <= self.bot_lock_at[p]) || time_up {
                // When the clock runs out the local player gets the one they
                // highlighted, if it is still free.
                let wanted = if !is_bot { self.hover.filter(|k| (self.taken_by(*k).is_none() || self.team_used_up(p)) && self.team(p).contains(k)) } else { None };
                if let Some(k) = wanted.or_else(|| self.random_free(p)) {
                    if self.lock(p, k) {
                        locked += 1;
                    }
                }
            }
        }
        locked
    }

    /// Fills `cfg` for the match and returns the local actor's character
    /// and every actor's player name, in the level's actor order.
    pub fn apply(&self, slots: &[LobbySlot], cfg: &mut MatchConfig) -> (Kind, Vec<String>) {
        let name = |p: usize| slots.get(self.parts[p]).map(|s| s.name.clone()).unwrap_or_default();
        let exe_kind = self.picks.get(self.exe_part).copied().flatten().unwrap_or(Kind::Exe);
        let survivors: Vec<usize> = (0..self.parts.len()).filter(|&p| p != self.exe_part).collect();
        cfg.fixed_survivors = [None; 8];
        cfg.survivor_count = survivors.len().clamp(1, 8);
        match self.local_part() {
            Some(lp) if lp == self.exe_part => {
                cfg.exe_kind = None;
                cfg.spectator = false;
                let mut names = vec![name(lp)];
                for (i, &p) in survivors.iter().enumerate().take(8) {
                    cfg.fixed_survivors[i] = self.picks[p];
                    names.push(name(p));
                }
                (exe_kind, names)
            }
            local => {
                // A survivor plays actor 0; a spectator watches the first
                // survivor, whom the AI then drives.
                let first = local.unwrap_or_else(|| survivors.first().copied().unwrap_or(0));
                cfg.spectator = local.is_none();
                cfg.exe_kind = Some(exe_kind);
                let kind = self.picks.get(first).copied().flatten().unwrap_or(Kind::Tails);
                let mut names = vec![name(first)];
                for (i, &p) in survivors.iter().filter(|&&p| p != first).enumerate().take(8) {
                    cfg.fixed_survivors[i] = self.picks[p];
                    names.push(name(p));
                }
                names.push(name(self.exe_part));
                (kind, names)
            }
        }
    }
}

pub struct OnlineState {
    pub region_idx: usize,
    pub rooms: Vec<OnlineRoomEntry>,
    /// Index into `filtered_rooms()`.
    pub selected_room: usize,
    pub search: String,
    /// The lock box in the room list: show only rooms without a password.
    pub hide_locked: bool,

    pub create_name_idx: usize,
    pub create_room_name: String,
    pub create_password: String,
    pub create_allow_spectator: bool,
    pub create_max_players: usize,
    pub create_map_idx: usize,
    pub create_private: bool,
    pub create_demonization: bool,
    pub create_red_rings: bool,

    pub active_code: String,
    pub active_name: String,
    pub active_max_players: usize,
    pub active_private: bool,
    pub active_password: String,
    pub active_allow_spectator: bool,
    pub active_round_secs: u32,
    pub active_demonization: bool,
    pub active_red_rings: bool,
    pub active_map_idx: usize,
    pub self_spectating: bool,
    pub slots: Vec<LobbySlot>,
    pub chat: Vec<String>,
    pub in_online_match: bool,
    pub refresh_tick: u32,
    /// Ticks left before the lock screen opens, while everyone is ready.
    pub countdown: Option<u32>,
    pub lock: CharLock,
    /// Player name of each actor in the current online match.
    pub match_names: Vec<String>,
}

impl Default for OnlineState {
    fn default() -> Self {
        Self {
            region_idx: 0,
            rooms: Vec::new(),
            selected_room: 0,
            search: String::new(),
            hide_locked: false,
            create_name_idx: 0,
            create_room_name: "Player Odası".to_string(),
            create_password: String::new(),
            create_allow_spectator: true,
            create_max_players: DEFAULT_ROOM_PLAYERS,
            create_map_idx: 12,
            create_private: false,
            create_demonization: true,
            create_red_rings: true,
            active_code: "#DE-1001".to_string(),
            active_name: "Eaquel Arena".to_string(),
            active_max_players: 5,
            active_private: false,
            active_password: String::new(),
            active_allow_spectator: true,
            active_round_secs: 180,
            active_demonization: true,
            active_red_rings: true,
            active_map_idx: 12,
            self_spectating: false,
            slots: Vec::new(),
            chat: Vec::new(),
            in_online_match: false,
            refresh_tick: 0,
            countdown: None,
            lock: CharLock::default(),
            match_names: Vec::new(),
        }
    }
}

/// What a room name becomes after the checks a server makes: spaces tidied,
/// length limits, no words from the block list, and a number added when
/// another room already has the name. `Err` holds the reason, in Turkish
/// and English.
pub fn check_room_name(name: &str, taken: &[&str]) -> Result<String, (&'static str, &'static str)> {
    let clean: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = clean.chars().count();
    if n < ROOM_NAME_MIN {
        return Err(("Oda adı en az 3 harf olmalı", "Room names need at least 3 letters"));
    }
    if n > ROOM_NAME_MAX {
        return Err(("Oda adı en fazla 24 harf olabilir", "Room names can have at most 24 letters"));
    }
    if !clean.chars().all(|c| c.is_alphanumeric() || " '._-!?#&+:".contains(c)) {
        return Err(("Oda adında bu işaret kullanılamaz", "That sign can't be used in a room name"));
    }
    const BLOCKED: &[&str] = &["amk", "aq", "orospu", "sik", "piç", "göt", "yarrak", "fuck", "shit", "bitch", "nigger", "admin", "moderator"];
    let folded = fold(&clean);
    if folded.split(|c: char| !c.is_alphanumeric()).any(|w| BLOCKED.iter().any(|b| fold(b) == w)) {
        return Err(("Bu oda adı kullanılamaz", "This room name can't be used"));
    }
    let free = |cand: &str| !taken.iter().any(|t| fold(t) == fold(cand));
    if free(&clean) {
        return Ok(clean);
    }
    for i in 2..100 {
        let cand = format!("{} {}", clean, i);
        if cand.chars().count() <= ROOM_NAME_MAX + 3 && free(&cand) {
            return Ok(cand);
        }
    }
    Err(("Bu adla çok fazla oda var", "Too many rooms have this name"))
}

/// Lower-case for search in Turkish and English alike.
fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'I' => 'ı',
            'İ' => 'i',
            _ => c,
        })
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'ı' => 'i',
            'ş' => 's',
            'ğ' => 'g',
            'ü' => 'u',
            'ö' => 'o',
            'ç' => 'c',
            _ => c,
        })
        .collect()
}

/// No place left in the room, to play or to watch.
pub fn room_is_full(r: &OnlineRoomEntry) -> bool {
    r.players >= r.max_players && r.spectators >= SPECTATOR_SLOTS
}

impl OnlineState {
    pub fn region(&self) -> &'static RegionInfo {
        &REGIONS[self.region_idx % REGIONS.len()]
    }

    /// Rooms that match the search box and the filters, in list order.
    pub fn filtered_rooms(&self) -> Vec<(usize, &OnlineRoomEntry)> {
        let rc = self.region().code;
        let q = fold(self.search.trim());
        self.rooms
            .iter()
            .enumerate()
            .filter(|(_, r)| r.region_code == rc)
            // A room with no place left, to play or to watch, is not listed.
            .filter(|(_, r)| !room_is_full(r))
            .filter(|(_, r)| !(self.hide_locked && r.private))
            .filter(|(_, r)| q.is_empty() || fold(&r.name).contains(&q) || fold(&r.host).contains(&q) || fold(&r.code).contains(&q))
            .collect()
    }

    pub fn selected_filtered_room(&self) -> Option<&OnlineRoomEntry> {
        self.filtered_rooms().get(self.selected_room).map(|(_, r)| *r)
    }

    pub fn refresh_rooms(&mut self, seed: u32) {
        self.refresh_tick = seed;
        self.clamp_selection();
    }

    pub fn clamp_selection(&mut self) {
        let vis_len = self.filtered_rooms().len();
        if self.selected_room >= vis_len {
            self.selected_room = 0;
        }
    }

    pub fn enter_created_room(&mut self, player_name: &str, icon: u8, pet: u8, skin: u8, frame_no: u32, is_tr: bool) {
        let rc = self.region().code.to_string();
        let num = 1000 + ((frame_no.wrapping_mul(37) + 4821) % 8999);
        self.active_code = format!("#{}-{}", rc, num);
        // The name goes through the same checks the server will make.
        let taken: Vec<String> = self.rooms.iter().filter(|r| r.code != self.active_code).map(|r| r.name.clone()).collect();
        let taken_ref: Vec<&str> = taken.iter().map(|s| s.as_str()).collect();
        let fallback = if is_tr { format!("{} Odası", player_name) } else { format!("{}'s Room", player_name) };
        self.active_name = check_room_name(&self.create_room_name, &taken_ref)
            .or_else(|_| check_room_name(&fallback, &taken_ref))
            .unwrap_or_else(|_| ROOM_PRESET_NAMES[self.create_name_idx % ROOM_PRESET_NAMES.len()].to_string());
        self.active_max_players = self.create_max_players.clamp(MIN_ROOM_PLAYERS, MAX_ROOM_PLAYERS);
        // A locked room with no password is just an open room.
        self.active_private = self.create_private && !self.create_password.is_empty();
        self.active_password = if self.active_private { self.create_password.clone() } else { String::new() };
        // Every room keeps its two places for watchers.
        self.active_allow_spectator = true;
        self.active_round_secs = ONLINE_ROUND_SECS;
        self.active_demonization = self.create_demonization;
        self.active_red_rings = self.create_red_rings;
        self.active_map_idx = self.create_map_idx;
        self.self_spectating = false;
        self.build_lobby_slots(player_name, icon, pet, skin, true, 0, is_tr);
        self.rooms.retain(|r| r.code != self.active_code);
        self.rooms.insert(
            0,
            OnlineRoomEntry {
                code: self.active_code.clone(),
                region_code: rc,
                name: self.active_name.clone(),
                host: player_name.to_string(),
                map_idx: self.active_map_idx,
                players: self.participants(),
                max_players: self.active_max_players,
                spectators: self.spectators(),
                private: self.active_private,
                password: self.active_password.clone(),
                allow_spectator: self.active_allow_spectator,
                round_secs: self.active_round_secs,
                demonization: self.active_demonization,
                red_rings: self.active_red_rings,
                in_match: false,
            },
        );
        self.selected_room = 0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn join_filtered_room_checked(
        &mut self,
        filtered_pos: usize,
        password_attempt: &str,
        player_name: &str,
        icon: u8,
        pet: u8,
        skin: u8,
        is_tr: bool,
    ) -> Result<(), &'static str> {
        let Some(r) = self.filtered_rooms().get(filtered_pos).map(|(_, r)| (*r).clone()) else {
            return Err(if is_tr { "Oda bulunamadı" } else { "Room not found" });
        };
        if room_is_full(&r) {
            return Err(if is_tr { "Oda dolu" } else { "The room is full" });
        }
        if r.private && !r.password.is_empty() && password_attempt != r.password {
            return Err(if is_tr { "Oda şifresi hatalı" } else { "Wrong room password" });
        }
        self.active_code = r.code;
        self.active_name = r.name;
        self.active_max_players = r.max_players.clamp(MIN_ROOM_PLAYERS, MAX_ROOM_PLAYERS);
        self.active_private = r.private;
        self.active_password = r.password;
        self.active_allow_spectator = r.allow_spectator;
        self.active_round_secs = r.round_secs;
        self.active_demonization = r.demonization;
        self.active_red_rings = r.red_rings;
        self.active_map_idx = r.map_idx;
        self.self_spectating = false;
        // Everyone already in the room stands in as a bot here. With every
        // player place taken, you come in as a watcher.
        let as_watcher = r.players >= self.active_max_players;
        let others = r.players.min(self.active_max_players - usize::from(!as_watcher));
        self.build_lobby_slots(player_name, icon, pet, skin, false, others, is_tr);
        if as_watcher {
            self.self_spectating = true;
            if let Some(s0) = self.slots.first_mut() {
                s0.is_spectator = true;
                s0.ready = true;
            }
            self.note(if is_tr { "Oyuncu yerleri dolu, izleyici olarak katıldın.".into() } else { "Player places are full; you joined as a watcher.".into() });
        }
        if let Some(e) = self.rooms.iter_mut().find(|e| e.code == self.active_code) {
            if as_watcher {
                e.spectators += 1;
            } else {
                e.players += 1;
            }
        }
        Ok(())
    }

    pub fn join_filtered_room(&mut self, filtered_pos: usize, player_name: &str, icon: u8, pet: u8, skin: u8, is_tr: bool) -> bool {
        self.join_filtered_room_checked(filtered_pos, "", player_name, icon, pet, skin, is_tr).is_ok()
    }

    pub fn toggle_spectate(&mut self) -> bool {
        if !self.active_allow_spectator {
            self.self_spectating = false;
            return false;
        }
        if !self.self_spectating && !self.can_watch() {
            return false;
        }
        if self.self_spectating && !self.can_play() {
            return false;
        }
        self.self_spectating = !self.self_spectating;
        if let Some(s0) = self.slots.first_mut() {
            s0.is_spectator = self.self_spectating;
            // A spectator has nothing to get ready for.
            s0.ready = self.self_spectating;
        }
        self.countdown = None;
        self.sync_room_meta();
        true
    }

    /// People only watching.
    pub fn spectators(&self) -> usize {
        self.slots.iter().filter(|s| s.is_spectator).count()
    }

    /// The local player could move to a watcher place.
    pub fn can_watch(&self) -> bool {
        self.active_allow_spectator && self.spectators() < SPECTATOR_SLOTS
    }

    /// The local player, now watching, could take a player place.
    pub fn can_play(&self) -> bool {
        self.participants() < self.active_max_players.min(MAX_ROOM_PLAYERS)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_lobby_slots(&mut self, player_name: &str, icon: u8, pet: u8, skin: u8, is_host: bool, bots: usize, is_tr: bool) {
        self.slots.clear();
        self.countdown = None;
        self.slots.push(LobbySlot { name: player_name.to_string(), icon, pet, skin, ready: false, is_bot: false, is_host, is_spectator: false, muted: false });
        for _ in 0..bots {
            self.push_bot();
        }
        self.chat.clear();
        self.chat.push(if is_tr {
            format!("Odaya hoş geldin: {}", self.active_name)
        } else {
            format!("Welcome to {}.", self.active_name)
        });
        self.chat.push(if is_tr {
            "Herkes hazır olunca seçim başlar.".into()
        } else {
            "Picks start once everyone is ready.".into()
        });
    }

    fn push_bot(&mut self) {
        let n = self.slots.iter().filter(|s| s.is_bot).count() + 1;
        let idx = self.slots.len();
        self.slots.push(LobbySlot {
            name: format!("Bot {}", n),
            icon: (idx as u8 * 7) % 20,
            pet: 0,
            skin: 0,
            ready: true,
            is_bot: true,
            is_host: false,
            is_spectator: false,
            muted: false,
        });
    }

    pub fn sync_room_meta(&mut self) {
        let (players, spectators, map_idx) = (self.participants(), self.spectators(), self.active_map_idx);
        if let Some(r) = self.rooms.iter_mut().find(|r| r.code == self.active_code) {
            r.players = players;
            r.spectators = spectators;
            r.map_idx = map_idx;
        }
    }

    /// Leaving the room frees the player's place in it.
    pub fn leave_room(&mut self) {
        self.countdown = None;
        let watching = self.self_spectating;
        if let Some(r) = self.rooms.iter_mut().find(|r| r.code == self.active_code) {
            if watching {
                r.spectators = r.spectators.saturating_sub(1);
            } else {
                r.players = r.players.saturating_sub(1);
            }
        }
    }

    /// Back in the room after a match: everyone who plays readies up again.
    pub fn back_to_room(&mut self) {
        self.countdown = None;
        if let Some(s0) = self.slots.first_mut() {
            s0.ready = s0.is_spectator;
        }
    }

    pub fn bot_count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_bot).count()
    }

    pub fn add_bot(&mut self) -> bool {
        if self.participants() >= self.active_max_players.min(MAX_ROOM_PLAYERS) {
            return false;
        }
        self.push_bot();
        self.sync_room_meta();
        true
    }

    pub fn remove_bot(&mut self) -> bool {
        if let Some(pos) = self.slots.iter().rposition(|s| s.is_bot) {
            self.slots.remove(pos);
            // Keep bot numbers in order after a removal.
            let mut n = 0;
            for s in self.slots.iter_mut().filter(|s| s.is_bot) {
                n += 1;
                s.name = format!("Bot {}", n);
            }
            self.sync_room_meta();
            return true;
        }
        false
    }

    /// The local player (slot 0) runs the room.
    pub fn is_host(&self) -> bool {
        self.slots.first().map(|s| s.is_host).unwrap_or(false)
    }

    fn note(&mut self, line: String) {
        self.chat.push(line);
        if self.chat.len() > 6 {
            self.chat.remove(0);
        }
    }

    /// The host hands the room to another player.
    pub fn transfer_host(&mut self, slot: usize, is_tr: bool) -> bool {
        if !self.is_host() || slot == 0 || slot >= self.slots.len() {
            return false;
        }
        for s in self.slots.iter_mut() {
            s.is_host = false;
        }
        self.slots[slot].is_host = true;
        let n = self.slots[slot].name.clone();
        self.note(if is_tr { format!("Oda lideri artık {}.", n) } else { format!("{} now leads the room.", n) });
        if let Some(r) = self.rooms.iter_mut().find(|r| r.code == self.active_code) {
            r.host = n;
        }
        true
    }

    /// The host removes a player from the room.
    pub fn kick(&mut self, slot: usize, is_tr: bool) -> bool {
        if !self.is_host() || slot == 0 || slot >= self.slots.len() {
            return false;
        }
        let gone = self.slots.remove(slot);
        if gone.is_bot {
            let mut n = 0;
            for s in self.slots.iter_mut().filter(|s| s.is_bot) {
                n += 1;
                s.name = format!("Bot {}", n);
            }
        }
        self.countdown = None;
        self.note(if is_tr { format!("{} odadan atıldı.", gone.name) } else { format!("{} was removed from the room.", gone.name) });
        self.sync_room_meta();
        true
    }

    /// Anyone can mute someone else's chat for themselves.
    pub fn toggle_mute(&mut self, slot: usize) -> bool {
        if slot == 0 || slot >= self.slots.len() {
            return false;
        }
        self.slots[slot].muted = !self.slots[slot].muted;
        true
    }

    /// The host changes the room's map, also after the room is made.
    pub fn set_map(&mut self, map_idx: usize, map_name: &str, is_tr: bool) -> bool {
        if !self.is_host() || map_idx == self.active_map_idx {
            return false;
        }
        self.active_map_idx = map_idx;
        self.countdown = None;
        self.note(if is_tr { format!("Harita değişti: {}", map_name) } else { format!("Map changed: {}", map_name) });
        self.sync_room_meta();
        true
    }

    /// Marks the room's match as running or over in the room list.
    pub fn set_in_match(&mut self, on: bool) {
        if let Some(r) = self.rooms.iter_mut().find(|r| r.code == self.active_code) {
            r.in_match = on;
        }
    }

    /// People who will play (spectators watch).
    pub fn participants(&self) -> usize {
        self.slots.iter().filter(|s| !s.is_spectator).count()
    }

    /// Everyone who plays is ready, and there are enough of them.
    pub fn everyone_ready(&self) -> bool {
        self.participants() >= MIN_ROOM_PLAYERS && self.slots.iter().filter(|s| !s.is_spectator).all(|s| s.ready)
    }

    pub fn push_chat(&mut self, sender: &str, msg: &str) {
        if self.slots.iter().any(|s| s.muted && s.name == sender) {
            return;
        }
        self.chat.push(format!("{}: {}", sender, msg));
        if self.chat.len() > 6 {
            self.chat.remove(0);
        }
    }

    /// The room's rules into the match settings. Map hazards, the escape
    /// ring and sudden death are always part of an online match.
    pub fn apply_to_match_cfg(&self, cfg: &mut MatchConfig) {
        cfg.round_seconds = self.active_round_secs as i32;
        cfg.difficulty = ONLINE_BOT_DIFFICULTY;
        cfg.sudden_death = true;
        cfg.escape_ring_enabled = true;
        cfg.hazards_enabled = true;
        cfg.rings_respawn = true;
        cfg.exe_speed_pct = 100;
        cfg.demonization_enabled = self.active_demonization;
        cfg.red_rings_enabled = self.active_red_rings;
        cfg.difficulty_timers = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room_with(bots: usize, spectate: bool) -> OnlineState {
        let mut o = OnlineState::default();
        o.create_max_players = MAX_ROOM_PLAYERS;
        o.enter_created_room("Ben", 0, 0, 0, 1, true);
        for _ in 0..bots {
            assert!(o.add_bot());
        }
        if spectate {
            assert!(o.toggle_spectate());
        }
        o
    }

    #[test]
    fn ready_needs_two_players_and_everyone_ready() {
        let mut o = room_with(0, false);
        o.slots[0].ready = true;
        assert!(!o.everyone_ready(), "alone is not enough");
        o.add_bot();
        assert!(o.everyone_ready());
        o.slots[0].ready = false;
        assert!(!o.everyone_ready());
    }

    #[test]
    fn room_caps_at_eight_players_plus_two_watchers() {
        let mut o = room_with(7, false);
        assert_eq!(o.slots.len(), 8);
        assert!(!o.add_bot());
        // Watching frees a player place, which a bot can take.
        assert!(o.toggle_spectate());
        assert_eq!(o.spectators(), 1);
        assert!(o.add_bot());
        // Now every player place is taken: no way back to playing.
        assert!(!o.toggle_spectate());
        assert!(o.self_spectating);
        assert!(o.remove_bot());
        assert!(o.toggle_spectate());
        assert_eq!(o.slots.iter().filter(|s| s.is_bot).last().unwrap().name, "Bot 7");
        // The room list shows the room while a watcher place is free.
        let r = &o.rooms[0];
        assert_eq!((r.players, r.spectators), (8, 0));
        assert!(!room_is_full(r));
    }

    #[test]
    fn eight_players_lock_with_one_repeat() {
        let o = room_with(7, false);
        let mut lock = CharLock::start(&o.slots, 9);
        while !lock.all_locked() {
            lock.tick(&o.slots);
        }
        let survivors: Vec<Kind> = (0..lock.parts.len()).filter(|&p| p != lock.exe_part).map(|p| lock.picks[p].unwrap()).collect();
        assert_eq!(survivors.len(), 7);
        let distinct: std::collections::HashSet<Kind> = survivors.iter().copied().collect();
        assert_eq!(distinct.len(), 6, "all six survivors used before any repeat");
    }

    #[test]
    fn room_names_are_checked() {
        assert_eq!(check_room_name("  Gece   Kaçışı ", &[]).unwrap(), "Gece Kaçışı");
        assert!(check_room_name("ab", &[]).is_err());
        assert!(check_room_name(&"x".repeat(30), &[]).is_err());
        assert!(check_room_name("Selam <b>", &[]).is_err());
        assert!(check_room_name("AMK odası", &[]).is_err());
        assert_eq!(check_room_name("Ali Odası", &["ali odası"]).unwrap(), "Ali Odası 2");
    }

    #[test]
    fn every_character_is_locked_once() {
        let o = room_with(5, false);
        let mut lock = CharLock::start(&o.slots, 77);
        let lp = lock.local_part().unwrap();
        let mine = lock.team(lp)[0];
        assert!(lock.lock(lp, mine));
        for p in 0..lock.parts.len() {
            if p != lp && lock.team(p) == lock.team(lp) {
                assert!(!lock.lock(p, mine), "a taken character can't be locked again");
            }
        }
        for _ in 0..(LOCK_SECONDS * TICKS_PER_SEC + 5) {
            lock.tick(&o.slots);
        }
        assert!(lock.all_locked());
        let mut seen = std::collections::HashSet::new();
        for k in lock.picks.iter().flatten() {
            assert!(seen.insert(*k), "{:?} picked twice", k);
        }
        assert!(EXES.contains(&lock.picks[lock.exe_part].unwrap()));
    }

    #[test]
    fn spectator_watches_bots_play() {
        let o = room_with(3, true);
        let mut lock = CharLock::start(&o.slots, 5);
        assert_eq!(lock.local_part(), None);
        assert_eq!(lock.parts.len(), 3);
        while !lock.all_locked() {
            lock.tick(&o.slots);
        }
        let mut cfg = MatchConfig::default();
        let (kind, names) = lock.apply(&o.slots, &mut cfg);
        assert!(cfg.spectator);
        assert!(!kind.is_exe());
        assert_eq!(names.len(), 3);
        assert_eq!(cfg.survivor_count, 2);
        assert!(cfg.exe_kind.map(|k| k.is_exe()).unwrap_or(false));
    }

    #[test]
    fn search_and_filters() {
        let mut o = OnlineState::default();
        o.create_room_name = "Gece Şöleni".into();
        o.enter_created_room("Ben", 0, 0, 0, 1, true);
        o.create_room_name = "Kilitli".into();
        o.create_private = true;
        o.create_password = "abc".into();
        o.enter_created_room("Ben", 0, 0, 0, 2, true);
        assert_eq!(o.filtered_rooms().len(), 2);
        o.search = "SÖLEN".into();
        assert_eq!(o.filtered_rooms().len(), 1);
        o.search.clear();
        o.hide_locked = true;
        assert_eq!(o.filtered_rooms().len(), 1);
        assert!(!o.filtered_rooms()[0].1.private);
        o.hide_locked = false;
        // Full rooms (players and watchers) are not listed.
        o.rooms[0].players = o.rooms[0].max_players;
        o.rooms[0].spectators = SPECTATOR_SLOTS;
        assert_eq!(o.filtered_rooms().len(), 1);
    }
}
