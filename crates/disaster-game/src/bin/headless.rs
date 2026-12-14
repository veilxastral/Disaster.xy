//! Desktop verification tool: renders screenshots of EVERY original screen and ALL 21 maps.
//! Usage: headless <assets_dir> <out_dir>
use disaster_game::assets::FsIo;
use disaster_game::characters::Kind;
use disaster_game::game::{Controls, Game, Scene};
use disaster_game::gfx::Frame;
use std::path::PathBuf;
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let assets = PathBuf::from(args.get(1).expect("assets dir"));
    let out = PathBuf::from(args.get(2).expect("out dir"));
    std::fs::create_dir_all(&out).unwrap();
    let mut g = Game::new(Rc::new(FsIo(assets))).expect("game");
    let mut f = Frame::new();

    g.tick(&Controls::default()); // advance once
    for _ in 0..60 {
        g.tick(&Controls::default());
    }
    for (name, sc, idx, tab, lang) in [
        ("01_logo", Scene::Logo, 0, 0u8, 0usize),
        ("02_menu", Scene::Menu, 0, 0, 1),
        ("02b_mode_select", Scene::ModeSelect, 0, 0, 1),
        ("02c_offline_setup", Scene::OfflineSetup, 0, 0, 1),
        ("02d_options_tr", Scene::Options, 0, 0, 1),
        ("02e_languages", Scene::LanguageSelect, 0, 0, 1),
        ("02f_controls_editor", Scene::ControlsEditor, 0, 0, 1),
        ("02g_about", Scene::About, 0, 0, 1),
        ("02h_release_notes", Scene::About, 0, 1, 1),
        ("03_maps", Scene::Maps, 0, 0, 1),
        ("04_chars_survivor", Scene::Chars, 0, 0, 1),
        ("05_chars_exe", Scene::Chars, 6, 0, 1),
        ("06_results", Scene::Results, 0, 0, 1),
    ] {
        if sc == Scene::Results {
            g.match_cfg.survivor_count = 8;
            g.start_level("room_hideandseek2", Kind::Tails);
            g.match_cfg.survivor_count = 4;
        }
        g.scene = sc;
        g.lang_idx = lang;
        g.about_tab = tab;
        g.chosen_idx = idx;
        g.chosen = disaster_game::game::LOBBY_CHARS[idx];
        g.render(&mut f);
        std::fs::write(out.join(format!("{}.png", name)), f.to_png()).unwrap();
        println!("rendered {}", name);
    }

    let rooms = g.rooms.clone();
    for (i, r) in rooms.iter().enumerate() {
        let kind = if i % 2 == 0 { Kind::Tails } else { Kind::Exe };
        g.start_level(r, kind);
        for t in 0..180 {
            g.tick(&Controls { right: true, a: t % 70 < 12, ..Default::default() });
        }
        g.render(&mut f);
        std::fs::write(out.join(format!("map_{:02}_{}.png", i, r)), f.to_png()).unwrap();
        println!("rendered {}", r);
    }
}
