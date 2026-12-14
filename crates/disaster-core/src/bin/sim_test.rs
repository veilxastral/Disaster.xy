use disaster_core::input::InputState;
use disaster_core::physics::{step_collision_basic, step_move_basic};
use disaster_core::player::{CharacterStats, Player};
use disaster_core::world::CollisionWorld;
use std::path::Path;
use std::time::Instant;

fn main() {
    let base = Path::new("/storage/emulated/0/Download/Disaster_Test");
    let assets_root = if base.join("Disaster_Clean_Assets").exists() {
        base.join("Disaster_Clean_Assets")
    } else {
        base.to_path_buf()
    };

    let t0 = Instant::now();
    let world = CollisionWorld::load(&assets_root, "room_greenhill").expect("room_greenhill yuklenemedi");
    println!(
        "Yuklendi: {} ({:.0}x{:.0}) | {} collider | {} 1-bit maske | {:.2} ms",
        world.room_name,
        world.room_width,
        world.room_height,
        world.colliders.len(),
        world.masks.len(),
        t0.elapsed().as_secs_f64() * 1000.0
    );

    let (sx, sy, sname) = world
        .spawns
        .first()
        .cloned()
        .unwrap_or((300.0, 300.0, "default".into()));
    println!("Spawn noktasi: {} @ ({:.1}, {:.1})", sname, sx, sy);

    let mut player = Player::new(sx, sy, CharacterStats::default());
    let mut near = Vec::with_capacity(32);

    let sim_start = Instant::now();
    for tick in 0..300 {
        let mut inp = InputState::default();
        if (30..150).contains(&tick) {
            inp.right = true;
        }
        if tick == 90 {
            inp.jump = true;
            inp.jump_pressed = true;
        }
        if (150..240).contains(&tick) {
            inp.right = true;
            inp.down = true; // roll / spin
        }

        step_move_basic(&mut player, &inp);
        step_collision_basic(&mut player, &world, &mut near);

        if tick % 30 == 0 || tick == 89 || tick == 91 || tick == 299 {
            println!(
                "tick {:3} | pos=({:7.1}, {:6.1}) | vel=({:5.2}, {:5.2}) | gspd={:5.2} | ang={:5.1}deg | gnd={} jmp={} spin={}",
                tick,
                player.x,
                player.y,
                player.xspd,
                player.yspd,
                player.gspd,
                player.angle.to_degrees(),
                player.is_grounded as u8,
                player.is_jumping as u8,
                player.is_spinning as u8,
            );
        }
    }

    let elapsed_us = sim_start.elapsed().as_micros();
    println!(
        "300 tick (5.0 sn oyun) suresi: {:.2} ms ({:.1} us/tick -> 60 Hz butcesinin %{:.2}'i)",
        elapsed_us as f64 / 1000.0,
        elapsed_us as f64 / 300.0,
        (elapsed_us as f64 / 300.0) / 16666.7 * 100.0
    );
}
