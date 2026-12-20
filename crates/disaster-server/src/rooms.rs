//! Room registry: the rules the game shows, enforced on the server.
//! Player places 2..=8 (set by the host) and always 2 watcher places on top.

use disaster::online::{check_room_name, MAX_ROOM_PLAYERS, MIN_ROOM_PLAYERS, SPECTATOR_SLOTS};
use serde::Serialize;
use std::collections::BTreeMap;

pub type ClientId = u64;

#[derive(Debug, Clone)]
pub struct Room {
    pub code: String,
    pub name: String,
    pub host: ClientId,
    pub max_players: usize,
    pub password: Option<String>,
    pub map_idx: usize,
    pub in_match: bool,
    pub players: Vec<ClientId>,
    pub watchers: Vec<ClientId>,
}

impl Room {
    pub fn is_full(&self) -> bool {
        self.players.len() >= self.max_players && self.watchers.len() >= SPECTATOR_SLOTS
    }
}

/// What the room list shows. No passwords, no client ids.
#[derive(Debug, Serialize, PartialEq)]
pub struct RoomInfo {
    pub code: String,
    pub name: String,
    pub players: usize,
    pub max_players: usize,
    pub spectators: usize,
    pub locked: bool,
    pub in_match: bool,
    pub map_idx: usize,
}

#[derive(Debug, PartialEq)]
pub enum Seat {
    Player,
    Watcher,
}

#[derive(Default)]
pub struct Registry {
    rooms: BTreeMap<String, Room>,
    next_code: u32,
}

impl Registry {
    /// Full rooms are left out; locked ones only when the player asks.
    pub fn list(&self, only_open: bool) -> Vec<RoomInfo> {
        self.rooms
            .values()
            .filter(|r| !r.is_full() && !(only_open && r.password.is_some()))
            .map(|r| RoomInfo {
                code: r.code.clone(),
                name: r.name.clone(),
                players: r.players.len(),
                max_players: r.max_players,
                spectators: r.watchers.len(),
                locked: r.password.is_some(),
                in_match: r.in_match,
                map_idx: r.map_idx,
            })
            .collect()
    }

    /// The server checks the name. Empty means "<player> Odası".
    pub fn create(
        &mut self,
        host: ClientId,
        host_name: &str,
        name: &str,
        max_players: usize,
        password: Option<String>,
    ) -> Result<String, (&'static str, &'static str)> {
        self.leave(host);
        let wanted = if name.trim().is_empty() { format!("{} Odası", host_name.trim()) } else { name.to_string() };
        let taken: Vec<&str> = self.rooms.values().map(|r| r.name.as_str()).collect();
        let name = check_room_name(&wanted, &taken)?;
        self.next_code = self.next_code.wrapping_add(1);
        let code = format!("R{:05}", self.next_code % 100_000);
        let password = password.filter(|p| !p.is_empty());
        self.rooms.insert(
            code.clone(),
            Room {
                code: code.clone(),
                name,
                host,
                max_players: max_players.clamp(MIN_ROOM_PLAYERS, MAX_ROOM_PLAYERS),
                password,
                map_idx: 0,
                in_match: false,
                players: vec![host],
                watchers: Vec::new(),
            },
        );
        Ok(code)
    }

    /// Joins as a player while there is a place, else as a watcher.
    pub fn join(&mut self, who: ClientId, code: &str, password: &str, watch: bool) -> Result<Seat, (&'static str, &'static str)> {
        self.leave(who);
        let r = self.rooms.get_mut(code).ok_or(("Oda bulunamadı", "Room not found"))?;
        if let Some(p) = &r.password {
            if p != password {
                return Err(("Şifre yanlış", "Wrong password"));
            }
        }
        if !watch && r.players.len() < r.max_players {
            r.players.push(who);
            Ok(Seat::Player)
        } else if r.watchers.len() < SPECTATOR_SLOTS {
            r.watchers.push(who);
            Ok(Seat::Watcher)
        } else {
            Err(("Oda dolu", "Room is full"))
        }
    }

    /// Leaving hands the room to the next player, or closes it when empty.
    pub fn leave(&mut self, who: ClientId) {
        let mut empty = Vec::new();
        for r in self.rooms.values_mut() {
            r.players.retain(|c| *c != who);
            r.watchers.retain(|c| *c != who);
            if r.host == who {
                if let Some(next) = r.players.first().or(r.watchers.first()) {
                    r.host = *next;
                }
            }
            if r.players.is_empty() && r.watchers.is_empty() {
                empty.push(r.code.clone());
            }
        }
        for c in empty {
            self.rooms.remove(&c);
        }
    }

    /// Only the host picks the map, inside the room.
    pub fn set_map(&mut self, who: ClientId, map_idx: usize) -> bool {
        self.room_of_mut(who).filter(|r| r.host == who).map(|r| r.map_idx = map_idx).is_some()
    }

    fn room_of_mut(&mut self, who: ClientId) -> Option<&mut Room> {
        self.rooms.values_mut().find(|r| r.players.contains(&who) || r.watchers.contains(&who))
    }

    pub fn room(&self, code: &str) -> Option<&Room> {
        self.rooms.get(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_name_and_check() {
        let mut g = Registry::default();
        let c = g.create(1, "Player1234", "", 4, None).unwrap();
        assert_eq!(g.room(&c).unwrap().name, "Player1234 Odası");
        assert!(g.create(2, "B", "x", 4, None).is_err());
    }

    #[test]
    fn eight_players_two_watchers_then_hidden() {
        let mut g = Registry::default();
        let c = g.create(1, "Host", "Gece Avı", 99, None).unwrap();
        assert_eq!(g.room(&c).unwrap().max_players, MAX_ROOM_PLAYERS);
        for id in 2..=8 {
            assert_eq!(g.join(id, &c, "", false).unwrap(), Seat::Player);
        }
        assert_eq!(g.join(9, &c, "", false).unwrap(), Seat::Watcher);
        assert_eq!(g.list(false).len(), 1);
        assert_eq!(g.join(10, &c, "", true).unwrap(), Seat::Watcher);
        assert!(g.list(false).is_empty(), "full rooms are hidden");
        assert!(g.join(11, &c, "", false).is_err());
    }

    #[test]
    fn password_lock_filter_and_host_handover() {
        let mut g = Registry::default();
        let c = g.create(1, "Host", "Kilitli Kapı", 4, Some("1234".into())).unwrap();
        assert!(g.join(2, &c, "0000", false).is_err());
        assert!(g.join(2, &c, "1234", false).is_ok());
        assert!(g.list(true).is_empty());
        assert!(g.list(false)[0].locked);
        assert!(!g.set_map(2, 3));
        assert!(g.set_map(1, 3));
        g.leave(1);
        assert_eq!(g.room(&c).unwrap().host, 2);
        g.leave(2);
        assert!(g.room(&c).is_none());
    }
}
