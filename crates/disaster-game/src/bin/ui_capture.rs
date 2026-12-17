//! Full UI capture: renders every menu screen, every tab/sub-tab, every
//! character selection, the in-game HUD and pause overlays, the results screen,
//! every map and the main menu in all languages. Used by CI to review the UI.
//! Usage: ui_capture <assets_dir> <out_dir>
use disaster_game::assets::{AssetIo, FsIo};
use std::cell::Cell;
use disaster_game::characters::Kind;
use disaster_game::game::{Controls, Game, LobbyAnimState, Scene, LOBBY_CHARS, LOBBY_PLAY_TICKS, LOBBY_SHOP_TICKS};
use disaster_game::gfx::Frame;
use disaster_game::progress::{ShopCategory, ACHIEVEMENTS, SHOP_ITEMS};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// One proposed map removal from tools/maps/cleanup.json.
struct Cut {
    room: String,
    object: String,
    x: f64,
    y: f64,
    drop: usize,
}

/// Reads assets from disk. While `filter` is on, room files come back with the
/// proposed removals taken out, so the same map can be rendered before and after.
struct ReviewIo {
    fs: FsIo,
    cuts: Vec<Cut>,
    filter: Cell<bool>,
}

impl AssetIo for ReviewIo {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let bytes = self.fs.read(path)?;
        if !self.filter.get() || !path.starts_with("world/rooms/") {
            return Ok(bytes);
        }
        let mut v: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let room = v["name"].as_str().unwrap_or("").to_string();
        let cuts: Vec<&Cut> = self.cuts.iter().filter(|c| c.room == room).collect();
        if cuts.is_empty() {
            return Ok(bytes);
        }
        let mut left: Vec<usize> = cuts.iter().map(|c| c.drop).collect();
        if let Some(layers) = v["layers"].as_array_mut() {
            for l in layers.iter_mut() {
                if let Some(inst) = l["instances"].as_array_mut() {
                    inst.retain(|i| {
                        let o = i["object"].as_str().unwrap_or("");
                        let (x, y) = (i["x"].as_f64().unwrap_or(0.0), i["y"].as_f64().unwrap_or(0.0));
                        for (k, c) in cuts.iter().enumerate() {
                            if left[k] > 0 && c.object == o && (c.x - x).abs() < 0.5 && (c.y - y).abs() < 0.5 {
                                left[k] -= 1;
                                return false;
                            }
                        }
                        true
                    });
                }
            }
        }
        serde_json::to_vec(&v).map_err(|e| e.to_string())
    }
}

fn load_cuts(path: &Path) -> Vec<Cut> {
    let Ok(b) = std::fs::read(path) else { return vec![] };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&b) else { return vec![] };
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|c| Cut {
                    room: c["room"].as_str().unwrap_or("").to_string(),
                    object: c["object"].as_str().unwrap_or("").to_string(),
                    x: c["x"].as_f64().unwrap_or(0.0),
                    y: c["y"].as_f64().unwrap_or(0.0),
                    drop: c["drop"].as_u64().unwrap_or(1000) as usize,
                })
                .collect()
        })
        .unwrap_or_default()
}

struct Cap {
    out: PathBuf,
    ok: usize,
    failed: Vec<String>,
}

impl Cap {
    fn shot(&mut self, g: &mut Game, f: &mut Frame, name: &str) {
        g.scene_fade = 0;
        g.btn_flash = None;
        let r = catch_unwind(AssertUnwindSafe(|| {
            g.render(f);
            f.to_png()
        }));
        match r {
            Ok(png) => {
                let p = self.out.join(format!("{}.png", name));
                if let Some(d) = p.parent() {
                    std::fs::create_dir_all(d).unwrap();
                }
                std::fs::write(&p, png).unwrap();
                self.ok += 1;
                println!("ok {}", name);
            }
            Err(e) => {
                let msg = e
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                println!("FAILED {} : {}", name, msg);
                self.failed.push(format!("{} : {}", name, msg));
            }
        }
    }
}

fn save(out: &Path, name: &str, png: &[u8]) {
    let p = out.join(format!("{}.png", name));
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(p, png).unwrap();
}

/// Records a sequence of real ticks (animations, fades, lobby GIFs) without
/// forcing scene_fade, so transitions show as they really play.
fn seq(g: &mut Game, f: &mut Frame, out: &Path, name: &str, n: usize, every: usize, ctl: &dyn Fn(usize) -> Controls) {
    for t in 0..n {
        if t % every == 0 {
            if let Ok(png) = catch_unwind(AssertUnwindSafe(|| { g.render(f); f.to_png() })) {
                save(out, &format!("seq/{}/f_{:03}", name, t), &png);
            }
        }
        let c = ctl(t);
        let _ = catch_unwind(AssertUnwindSafe(|| g.tick(&c)));
    }
}

/// Renders a whole map by tiling 480x270 camera views into one image.
fn full_map(g: &mut Game, out: &Path, name: &str) -> Option<(usize, usize, usize)> {
    let lvl = g.level.as_mut()?;
    lvl.show_hud = false;
    // the map alone: players and bots are moved out of the picture
    for a in lvl.actors.iter_mut() {
        a.p.x = -100000.0;
        a.p.y = -100000.0;
    }
    let (w, h) = (lvl.width.ceil().max(480.0) as usize, lvl.height.ceil().max(270.0) as usize);
    let mut big = Frame::new_sized(w, h);
    let mut tile = Frame::new();
    let mut n = 0;
    let mut best: Option<(f64, Vec<u32>)> = None;
    let mut ty = 0usize;
    loop {
        let cy = ty.min(h - 270);
        let mut tx = 0usize;
        loop {
            let cx = tx.min(w - 480);
            {
                let lvl = g.level.as_mut()?;
                lvl.cam_x = cx as f32;
                lvl.cam_y = cy as f32;
            }
            let lvl = g.level.as_ref()?;
            let ok = catch_unwind(AssertUnwindSafe(|| lvl.render(&g.bank, &g.font, &mut tile))).is_ok();
            if ok {
                // Keep the busiest view (most contrast) as the map's preview picture.
                let n_px = tile.px.len().max(1) as f64;
                let lum = |p: u32| (((p >> 16) & 255) * 3 + ((p >> 8) & 255) * 6 + (p & 255)) as f64 / 10.0;
                let mean = tile.px.iter().map(|p| lum(*p)).sum::<f64>() / n_px;
                let var = tile.px.iter().map(|p| (lum(*p) - mean).powi(2)).sum::<f64>() / n_px;
                if best.as_ref().map_or(true, |(bv, _)| var > *bv) {
                    best = Some((var, tile.px.clone()));
                }
                for y in 0..270 {
                    let src = &tile.px[y * 480..y * 480 + 480];
                    let d0 = (cy + y) * w + cx;
                    big.px[d0..d0 + 480].copy_from_slice(src);
                }
                n += 1;
            }
            if cx + 480 >= w { break; }
            tx += 480;
        }
        if cy + 270 >= h { break; }
        ty += 270;
    }
    save(out, name, &big.to_png());
    if let (Some(room), Some((_, px))) = (name.strip_prefix("maps_full/"), best) {
        let mut pv = Frame::new();
        pv.px.copy_from_slice(&px);
        save(out, &format!("map_preview/{}", room), &pv.to_png());
    }
    Some((w, h, n))
}

fn ticks(g: &mut Game, n: usize) {
    for _ in 0..n {
        let _ = catch_unwind(AssertUnwindSafe(|| g.tick(&Controls::default())));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let assets = PathBuf::from(args.get(1).expect("assets dir"));
    let out = PathBuf::from(args.get(2).expect("out dir"));
    std::fs::create_dir_all(&out).unwrap();
    let io = Rc::new(ReviewIo {
        cuts: load_cuts(Path::new("tools/maps/cleanup.json")),
        fs: FsIo(assets),
        filter: Cell::new(false),
    });
    let mut g = Game::new(io.clone()).expect("game");
    let mut f = Frame::new();
    let mut c = Cap { out: out.clone(), ok: 0, failed: vec![] };
    // boot: logo animation and the transition into the main menu, every 2nd tick
    for t in 0..240 {
        if t % 2 == 0 {
            let fade = g.scene_fade;
            let r = catch_unwind(AssertUnwindSafe(|| { g.render(&mut f); f.to_png() }));
            g.scene_fade = fade;
            if let Ok(png) = r { save(&out, &format!("seq/01_boot/f_{:03}", t), &png); }
        }
        let _ = catch_unwind(AssertUnwindSafe(|| g.tick(&Controls::default())));
    }

    let ach_pages = (ACHIEVEMENTS.len() + 19) / 20;
    let shop_pages = |cat: ShopCategory| ((SHOP_ITEMS.iter().filter(|s| s.cat == cat).count() + 5) / 6).max(1);
    let n_langs = disaster_game::i18n::LANGUAGES.len();

    for (lang, tag) in [(1usize, "tr"), (0usize, "en")] {
        g.lang_idx = lang;
        let d = format!("menus_{}", tag);
        let simple = [
            ("01_logo", Scene::Logo),
            ("02_main_menu", Scene::Menu),
            ("03_mode_select", Scene::ModeSelect),
            ("04_offline_setup", Scene::OfflineSetup),
            ("13_maps", Scene::Maps),
        ];
        for (n, sc) in simple {
            g.scene = sc;
            c.shot(&mut g, &mut f, &format!("{}/{}", d, n));
        }
        // offline setup: the match settings box open
        g.scene = Scene::OfflineSetup;
        g.cfg_open = true;
        c.shot(&mut g, &mut f, &format!("{}/04_offline_setup_settings", d));
        g.cfg_open = false;
        // online flow
        g.online.refresh_rooms(12345);
        g.scene = Scene::ServerBrowser;
        c.shot(&mut g, &mut f, &format!("{}/05_server_browser", d));
        {
            // The list with rooms in it: waiting, playing, locked, full.
            let saved = g.online.rooms.clone();
            let names = ["Gece Avı", "Kanlı Ova", "Kilitli Kapı", "Son Durak"];
            for (i, nm) in names.iter().enumerate() {
                g.online.create_room_name = nm.to_string();
                g.online.create_map_idx = i * 3;
                g.online.create_private = i == 2;
                g.online.create_password = if i == 2 { "1234".into() } else { String::new() };
                g.online.enter_created_room(&format!("Oyuncu{}", i + 1), 0, 0, 0, 100 + i as u32, lang == 1);
            }
            // Newest first: Son Durak, Kilitli Kapı, Kanlı Ova, Gece Avı.
            g.online.rooms[0].players = g.online.rooms[0].max_players;
            g.online.rooms[2].in_match = true;
            g.online.rooms[2].players = 3;
            g.online.rooms[3].players = 2;
            g.online.selected_room = 2;
            g.online.create_private = false;
            g.online.create_password.clear();
            g.scene = Scene::ServerBrowser;
            c.shot(&mut g, &mut f, &format!("{}/05b_server_browser_rooms", d));
            g.online.hide_in_match = true;
            g.online.selected_room = 0;
            c.shot(&mut g, &mut f, &format!("{}/05c_server_browser_filter", d));
            g.online.hide_in_match = false;
            g.online.rooms = saved;
            g.online.selected_room = 0;
            g.online.create_room_name.clear();
            g.online.create_map_idx = 0;
        }
        g.scene = Scene::CreateRoom;
        c.shot(&mut g, &mut f, &format!("{}/06_create_room", d));
        g.cr_cfg_open = true;
        c.shot(&mut g, &mut f, &format!("{}/06b_create_room_settings", d));
        g.cr_cfg_open = false;
        let name = g.player_name.clone();
        // Join the first open room with a free place (the first listed one may be full or locked).
        let open_pos = g
            .online
            .filtered_rooms()
            .iter()
            .position(|(_, r)| !r.private && r.players < r.max_players)
            .unwrap_or(0);
        let joined = catch_unwind(AssertUnwindSafe(|| g.online.join_filtered_room(open_pos, &name, 0, 0, 0, lang == 1))).unwrap_or(false);
        g.scene = Scene::OnlineLobby;
        c.shot(&mut g, &mut f, &format!("{}/07_online_lobby{}", d, if joined { "" } else { "_empty" }));
        // a locked room, the room counting down, then character select
        g.online.create_private = true;
        g.online.create_password = "1234".into();
        g.scene = Scene::CreateRoom;
        c.shot(&mut g, &mut f, &format!("{}/06c_create_room_locked", d));
        g.online.create_private = false;
        g.online.create_password.clear();
        {
            // A room of our own with a few bots for the room and the picks.
            g.online.create_max_players = 6;
            g.online.enter_created_room(&name, 3, 0, 0, 77, lang == 1);
            for _ in 0..4 {
                g.online.add_bot();
            }
            g.scene = Scene::OnlineLobby;
            c.shot(&mut g, &mut f, &format!("{}/07a_online_lobby_host", d));
            g.lob_menu = Some(2);
            c.shot(&mut g, &mut f, &format!("{}/07c_online_player_menu", d));
            g.lob_menu = None;
            for s in g.online.slots.iter_mut() {
                s.ready = true;
            }
            g.online.countdown = Some(120);
            g.scene = Scene::OnlineLobby;
            c.shot(&mut g, &mut f, &format!("{}/07b_online_lobby_countdown", d));
            g.online.countdown = None;
            g.online.lock = disaster_game::online::CharLock::start(&g.online.slots, 7);
            for _ in 0..400 {
                g.online.lock.tick(&g.online.slots);
            }
            if let Some(lp) = g.online.lock.local_part() {
                let team = g.online.lock.team(lp);
                g.online.lock.hover = team.iter().copied().find(|k| g.online.lock.taken_by(*k).is_none());
            }
            g.scene = Scene::CharLock;
            c.shot(&mut g, &mut f, &format!("{}/07c_char_lock", d));
            g.scene = Scene::OnlineLobby;
        }
        // options: 4 tabs, control sub-tabs
        g.scene = Scene::Options;
        for tab in 0..4u8 {
            g.opt_tab = tab;
            g.opt_ctrl_subtab = 0;
            c.shot(&mut g, &mut f, &format!("{}/08_options_tab{}", d, tab));
            if tab == 2 {
                g.opt_ctrl_subtab = 1;
                c.shot(&mut g, &mut f, &format!("{}/08_options_tab2_pc", d));
            }
        }
        g.opt_tab = 0;
        g.opt_ctrl_subtab = 0;
        g.scene = Scene::ControlsEditor;
        c.shot(&mut g, &mut f, &format!("{}/09_controls_editor", d));
        // languages
        g.scene = Scene::LanguageSelect;
        for p in 0..((n_langs + 9) / 10) {
            g.lang_page = p;
            c.shot(&mut g, &mut f, &format!("{}/11_languages_p{}", d, p + 1));
        }
        g.lang_page = 0;
        g.lang_idx = lang;
        // about: 4 tabs, how-to sub-tabs, character info for every char
        g.scene = Scene::About;
        for tab in 0..4u8 {
            g.about_tab = tab;
            g.about_subtab = 0;
            c.shot(&mut g, &mut f, &format!("{}/14_about_tab{}", d, tab));
            if tab == 1 {
                g.about_subtab = 1;
                for i in 0..LOBBY_CHARS.len() {
                    g.extra_idx = i;
                    c.shot(&mut g, &mut f, &format!("{}/14_about_tab1_char_{:02}", d, i));
                }
                g.extra_idx = 0;
            }
        }
        g.about_tab = 0;
        g.about_subtab = 0;
        // achievements, shop
        g.scene = Scene::Achievements;
        for p in 0..ach_pages {
            g.ach_page = p;
            g.ach_selected = p * 20;
            c.shot(&mut g, &mut f, &format!("{}/15_achievements_p{}", d, p + 1));
        }
        g.ach_page = 0;
        g.ach_selected = 0;
        g.scene = Scene::Shop;
        for (tab, cat) in [(0u8, ShopCategory::Pet), (1, ShopCategory::Aura), (2, ShopCategory::Icon)] {
            g.shop_tab = tab;
            for p in 0..shop_pages(cat) {
                g.shop_page = p;
                c.shot(&mut g, &mut f, &format!("{}/16_shop_tab{}_p{}", d, tab, p + 1));
            }
        }
        g.shop_tab = 0;
        g.shop_page = 0;
        // character select: every character
        g.scene = Scene::Chars;
        for (i, k) in LOBBY_CHARS.iter().enumerate() {
            g.chosen_idx = i;
            g.chosen = *k;
            g.char_scroll = i.saturating_sub(5);
            c.shot(&mut g, &mut f, &format!("{}/17_chars_{:02}", d, i));
            g.char_info_open = true;
            g.char_info_t = 14;
            c.shot(&mut g, &mut f, &format!("{}/17_chars_{:02}_info", d, i));
            g.char_info_open = false;
            g.char_info_t = 0;
        }
        g.chosen_idx = 0;
        g.chosen = LOBBY_CHARS[0];
        g.char_scroll = 0;
    }

    // in-game: HUD for every character, pause overlays, emoji menu, results
    g.lang_idx = 1;
    let rooms = g.rooms.clone();
    let room0 = rooms.first().cloned().unwrap_or_default();
    for (i, k) in LOBBY_CHARS.iter().enumerate() {
        g.start_level(&room0, *k);
        for t in 0..120 {
            let _ = catch_unwind(AssertUnwindSafe(|| g.tick(&Controls { right: true, a: t % 70 < 12, ..Default::default() })));
        }
        c.shot(&mut g, &mut f, &format!("ingame/hud_{:02}", i));
        if i == 0 || i == 6 {
            g.pause_menu = 1;
            c.shot(&mut g, &mut f, &format!("ingame/pause_{:02}", i));
            g.pause_menu = 2;
            c.shot(&mut g, &mut f, &format!("ingame/quick_settings_{:02}", i));
            g.pause_menu = 0;
            g.emoji_menu_open = true;
            c.shot(&mut g, &mut f, &format!("ingame/emoji_menu_{:02}", i));
            g.emoji_menu_open = false;
        }
    }
    // match intro card, Sudden Death and Escape Ring banners
    g.start_level(&room0, Kind::Tails);
    for t in 0..30 {
        let _ = catch_unwind(AssertUnwindSafe(|| g.tick(&Controls { right: t % 2 == 0, ..Default::default() })));
    }
    c.shot(&mut g, &mut f, "ingame/intro_card");
    if let Some(l) = g.level.as_mut() {
        l.tick = 400;
        l.time_left = 119 * 60;
        l.sudden_death_banner_timer = 140;
    }
    c.shot(&mut g, &mut f, "ingame/sudden_death_banner");
    if let Some(l) = g.level.as_mut() {
        l.sudden_death_banner_timer = 0;
    }
    c.shot(&mut g, &mut f, "ingame/sudden_death_badge");
    if let Some(l) = g.level.as_mut() {
        l.escape_banner_timer = 140;
    }
    c.shot(&mut g, &mut f, "ingame/escape_banner");
    // watching a match: the bottom bar names who is on screen
    g.match_cfg.spectator = true;
    g.start_level(&room0, Kind::Tails);
    for _ in 0..120 {
        let _ = catch_unwind(AssertUnwindSafe(|| g.tick(&Controls::default())));
    }
    c.shot(&mut g, &mut f, "ingame/spectate");
    g.match_cfg.spectator = false;
    g.match_cfg.survivor_count = 8;
    g.start_level(&room0, Kind::Tails);
    g.match_cfg.survivor_count = 4;
    g.scene = Scene::Results;
    c.shot(&mut g, &mut f, "ingame/results");

    // every map
    for (i, r) in rooms.iter().enumerate() {
        let kind = if i % 2 == 0 { Kind::Tails } else { Kind::Exe };
        g.start_level(r, kind);
        for t in 0..180 {
            let _ = catch_unwind(AssertUnwindSafe(|| g.tick(&Controls { right: true, a: t % 70 < 12, ..Default::default() })));
        }
        c.shot(&mut g, &mut f, &format!("maps/map_{:02}_{}", i, r));
    }

    // full maps (whole level, tiled), one per room
    let mut map_log = String::new();
    for r in rooms.iter() {
        g.start_level(r, Kind::Tails);
        ticks(&mut g, 30);
        match full_map(&mut g, &out, &format!("maps_full/{}", r)) {
            Some((w, h, n)) => { c.ok += 1; map_log.push_str(&format!("{} {}x{} tiles {}\n", r, w, h, n)); println!("ok full map {}", r); }
            None => { c.failed.push(format!("full map {}", r)); }
        }
    }
    std::fs::write(out.join("maps_full/SIZES.txt"), map_log).ok();

    // the same maps with the proposed removals taken out (tools/maps/cleanup.json)
    let mut cut_rooms: Vec<String> = io.cuts.iter().map(|c| c.room.clone()).collect();
    cut_rooms.sort();
    cut_rooms.dedup();
    io.filter.set(true);
    for r in cut_rooms.iter().filter(|r| rooms.contains(r)) {
        g.start_level(r, Kind::Tails);
        ticks(&mut g, 30);
        if full_map(&mut g, &out, &format!("maps_full_after/{}", r)).is_some() {
            println!("ok cleaned map {}", r);
        }
    }
    io.filter.set(false);

    // animation sequences: menus, lobby GIFs, transitions, gameplay
    g.lang_idx = 1;
    g.level = None;
    g.scene = Scene::Menu;
    g.scene_fade = 3;
    seq(&mut g, &mut f, &out, "02_main_menu_idle", 120, 3, &|_| Controls::default());
    // the press animations, through the darkening into the next screen
    g.lobby_anim = LobbyAnimState::ToPlay { tick: 0 };
    seq(&mut g, &mut f, &out, "02b_lobby_to_play", LOBBY_PLAY_TICKS as usize + 34, 2, &|_| Controls::default());
    g.scene = Scene::Menu;
    g.lobby_anim = LobbyAnimState::ToShop { tick: 0 };
    seq(&mut g, &mut f, &out, "02c_lobby_to_shop", LOBBY_SHOP_TICKS as usize + 34, 2, &|_| Controls::default());
    g.lobby_anim = LobbyAnimState::Idle;
    g.scene = Scene::ModeSelect;
    // same fade length goto() uses on a real screen change
    g.scene_fade = 18;
    g.scene_fade_len = 18;
    seq(&mut g, &mut f, &out, "03_menu_to_mode_select_fade", 30, 1, &|_| Controls::default());
    for (i, k) in LOBBY_CHARS.iter().enumerate() {
        g.scene = Scene::Chars;
        g.chosen_idx = i;
        g.chosen = *k;
        g.char_scroll = i.saturating_sub(5);
        g.scene_fade = 3;
        seq(&mut g, &mut f, &out, &format!("04_lobby_char_{:02}", i), 96, 3, &|_| Controls::default());
    }
    g.scene = Scene::About;
    g.about_tab = 1;
    g.about_subtab = 0;
    seq(&mut g, &mut f, &out, "05_howto_demo", 120, 3, &|_| Controls::default());
    g.about_tab = 0;
    for (i, k) in [(0usize, Kind::Tails), (6, Kind::Exe), (10, Kind::Rewrite)] {
        g.start_level(&room0, k);
        seq(&mut g, &mut f, &out, &format!("06_gameplay_{:02}", i), 240, 2, &|t| Controls {
            right: (t / 60) % 2 == 0,
            left: (t / 60) % 2 == 1,
            a: t % 50 < 10,
            ..Default::default()
        });
    }
    g.level = None;

    // main menu in every language (text overflow / missing glyph check)
    for i in 0..n_langs {
        g.lang_idx = i;
        g.scene = Scene::Menu;
        c.shot(&mut g, &mut f, &format!("languages/menu_{:02}", i));
        g.scene = Scene::Options;
        g.opt_tab = 0;
        c.shot(&mut g, &mut f, &format!("languages/options_{:02}", i));
    }

    let summary = format!("captured {}\nfailed {}\n{}\n", c.ok, c.failed.len(), c.failed.join("\n"));
    std::fs::write(Path::new(&out).join("SUMMARY.txt"), &summary).unwrap();
    print!("{}", summary);
}
