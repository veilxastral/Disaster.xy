//! The Disaster room server. Foundation only: rooms and the room list, one
//! JSON message per line over TCP. Matches still run on the host's phone.
//!
//! Address: DISASTER_BIND (default 0.0.0.0:7777).
//!
//! Requests -> replies:
//!   {"op":"hello","name":"Player1234"}                  -> {"ok":true,"id":7}
//!   {"op":"list","only_open":false}                     -> {"ok":true,"rooms":[...]}
//!   {"op":"create","name":"","max_players":4,"password":""} -> {"ok":true,"code":"R00001"}
//!   {"op":"join","code":"R00001","password":"","watch":false} -> {"ok":true,"seat":"player"}
//!   {"op":"map","map_idx":3}                            -> {"ok":true}
//!   {"op":"leave"}                                      -> {"ok":true}
//! Errors: {"ok":false,"err_tr":"...","err_en":"..."}

mod rooms;

use rooms::{ClientId, Registry, Seat};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MAX_LINE: u64 = 4096;
const MAX_CLIENTS: u64 = 512;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static CONNECTED: AtomicU64 = AtomicU64::new(0);

fn err(e: (&str, &str)) -> Value {
    json!({"ok": false, "err_tr": e.0, "err_en": e.1})
}

fn handle(reg: &Mutex<Registry>, id: ClientId, name: &mut String, msg: &Value) -> Value {
    let s = |k: &str| msg.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let mut g = reg.lock().unwrap_or_else(|p| p.into_inner());
    match msg.get("op").and_then(Value::as_str).unwrap_or("") {
        "hello" => {
            let n: String = s("name").chars().filter(|c| !c.is_control()).take(20).collect();
            *name = if n.trim().is_empty() { format!("Player{id}") } else { n };
            json!({"ok": true, "id": id})
        }
        "list" => json!({"ok": true, "rooms": g.list(msg.get("only_open").and_then(Value::as_bool).unwrap_or(false))}),
        "create" => {
            let maxp = msg.get("max_players").and_then(Value::as_u64).unwrap_or(4) as usize;
            let pw = Some(s("password"));
            match g.create(id, name, &s("name"), maxp, pw) {
                Ok(code) => json!({"ok": true, "code": code, "name": g.room(&code).map(|r| r.name.clone())}),
                Err(e) => err(e),
            }
        }
        "join" => match g.join(id, &s("code"), &s("password"), msg.get("watch").and_then(Value::as_bool).unwrap_or(false)) {
            Ok(Seat::Player) => json!({"ok": true, "seat": "player"}),
            Ok(Seat::Watcher) => json!({"ok": true, "seat": "watcher"}),
            Err(e) => err(e),
        },
        "map" => {
            let ok = g.set_map(id, msg.get("map_idx").and_then(Value::as_u64).unwrap_or(0) as usize);
            if ok { json!({"ok": true}) } else { err(("Haritayı oda sahibi seçer", "Only the host picks the map")) }
        }
        "leave" => {
            g.leave(id);
            json!({"ok": true})
        }
        _ => err(("Bilinmeyen istek", "Unknown request")),
    }
}

fn serve(reg: Arc<Mutex<Registry>>, stream: TcpStream) {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
    let Ok(mut out) = stream.try_clone() else { return };
    let mut name = format!("Player{id}");
    let mut reader = BufReader::new(stream);
    loop {
        let mut line = String::new();
        match (&mut reader).take(MAX_LINE).read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) if !line.ends_with('\n') => break, // too long
            Ok(_) => {}
        }
        let reply = match serde_json::from_str::<Value>(line.trim()) {
            Ok(msg) => handle(&reg, id, &mut name, &msg),
            Err(_) => err(("Bozuk mesaj", "Bad message")),
        };
        if writeln!(out, "{reply}").is_err() {
            break;
        }
    }
    reg.lock().unwrap_or_else(|p| p.into_inner()).leave(id);
}

fn main() {
    let bind = std::env::var("DISASTER_BIND").unwrap_or_else(|_| "0.0.0.0:7777".into());
    let listener = TcpListener::bind(&bind).unwrap_or_else(|e| panic!("cannot listen on {bind}: {e}"));
    eprintln!("The Disaster room server on {bind}");
    let reg = Arc::new(Mutex::new(Registry::default()));
    for stream in listener.incoming().flatten() {
        if CONNECTED.load(Ordering::Relaxed) >= MAX_CLIENTS {
            continue; // dropped: full
        }
        CONNECTED.fetch_add(1, Ordering::Relaxed);
        let reg = reg.clone();
        std::thread::spawn(move || {
            serve(reg, stream);
            CONNECTED.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_flow() {
        let reg = Mutex::new(Registry::default());
        let mut n1 = String::new();
        let mut n2 = String::new();
        handle(&reg, 1, &mut n1, &json!({"op":"hello","name":"Astral"}));
        let r = handle(&reg, 1, &mut n1, &json!({"op":"create","name":"","max_players":2}));
        assert_eq!(r["name"], "Astral Odası");
        let code = r["code"].as_str().unwrap().to_string();
        handle(&reg, 2, &mut n2, &json!({"op":"hello","name":"B"}));
        assert_eq!(handle(&reg, 2, &mut n2, &json!({"op":"join","code":code}))["seat"], "player");
        assert_eq!(handle(&reg, 3, &mut n2, &json!({"op":"join","code":code}))["seat"], "watcher");
        assert_eq!(handle(&reg, 2, &mut n2, &json!({"op":"map","map_idx":2}))["ok"], false);
        assert_eq!(handle(&reg, 1, &mut n1, &json!({"op":"list"}))["rooms"][0]["spectators"], 1);
    }
}
