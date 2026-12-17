//! What the character select screen says about each character: its
//! abilities (with the same icons the in-game HUD shows), their cooldowns
//! and the basic numbers. Turkish and English; other languages use English.
//!
//! The numbers here mirror `actor.rs` / `level.rs`. When a cooldown or a
//! damage value changes there, change it here too.

use crate::characters::Kind;

pub struct Ability {
    /// HUD icon sprite.
    pub icon: &'static str,
    pub name: (&'static str, &'static str),
    pub desc: (&'static str, &'static str),
    /// Recharge time in seconds, 0 when there is none.
    pub cooldown_s: f32,
    /// How long the effect lasts in seconds, 0 when it is instant.
    pub duration_s: f32,
}

const fn ab(
    icon: &'static str,
    name: (&'static str, &'static str),
    desc: (&'static str, &'static str),
    cooldown_s: f32,
    duration_s: f32,
) -> Ability {
    Ability { icon, name, desc, cooldown_s, duration_s }
}

const TAILS: &[Ability] = &[
    ab("spr_gui_tailsfly", ("Uçuş", "Flight"), ("Havada kısa bir süre uçar, yüksek yerlere çıkar.", "Flies for a moment to reach high places."), 10.0, 2.7),
    ab("spr_gui_tailsattack", ("Lazer topu", "Laser shot"), ("Basılı tutunca dolar, bırakınca ateşler. EXE'yi sersemletir.", "Hold to charge, release to fire. Stuns the EXE."), 23.0, 0.0),
];
const KNUX: &[Ability] = &[
    ab("spr_gui_knuxglide", ("Süzülme", "Glide"), ("Havada süzülür, uzak boşlukları geçer.", "Glides through the air across wide gaps."), 15.0, 0.0),
    ab("spr_gui_knuxattack", ("Yumruk", "Punch"), ("İleri atılıp vurur. EXE'yi sersemletir.", "Dashes forward and punches. Stuns the EXE."), 20.0, 0.0),
];
const EGG: &[Ability] = &[
    ab("spr_gui_eggdjump", ("Roket zıplama", "Rocket jump"), ("Havadayken ikinci kez zıplar.", "Jumps a second time in the air."), 10.0, 0.0),
    ab("spr_gui_eggshield", ("Şok kalkanı", "Shock shield"), ("Bir vuruşu engeller.", "Blocks one hit."), 20.0, 0.0),
    ab("spr_gui_eggtrack", ("Tuzak", "Trap"), ("Yere tuzak kurar, EXE'yi yakalar.", "Places a trap on the ground that catches the EXE."), 30.0, 0.0),
];
const AMY: &[Ability] = &[
    ab("spr_gui_amyhjump", ("Yüksek zıplama", "High jump"), ("Çekiçle sekip çok yükseğe zıplar.", "Bounces on her hammer for a very high jump."), 9.0, 0.0),
    ab("spr_gui_amyattack", ("Çekiç", "Hammer"), ("Çekiçle vurur. EXE'yi sersemletir.", "Swings her hammer. Stuns the EXE."), 20.0, 0.0),
];
const CREAM: &[Ability] = &[
    ab("spr_gui_creamfly", ("Uçuş", "Flight"), ("Havada uçar, yüksek yerlere çıkar.", "Flies to reach high places."), 15.0, 0.0),
    ab("spr_gui_creamdash", ("Hız atılımı", "Dash"), ("Kısa ve çok hızlı ileri atılır.", "A short, very fast dash forward."), 30.0, 0.0),
    ab("spr_gui_creamrings", ("İyileştirme", "Heal"), ("Kendini ve yakındakileri iyileştirir.", "Heals herself and allies nearby."), 40.0, 0.0),
];
const SALLY: &[Ability] = &[
    ab("spr_gui_sallyattack", ("Atılım saldırısı", "Dash attack"), ("Havadan atılıp vurur. EXE'yi sersemletir.", "Dives from the air and strikes. Stuns the EXE."), 15.0, 0.0),
    ab("spr_gui_sallyshield", ("Kalkan", "Shield"), ("Bir vuruşu engeller.", "Blocks one hit."), 30.0, 0.0),
];
const EXE: &[Ability] = &[
    ab("spr_gui_exeattack", ("Saldırı", "Attack"), ("Hızlı bir hamleyle vurur. Havada daha yavaş dolar.", "A quick lunge. Recharges slower in the air."), 1.0, 0.0),
    ab("spr_gui_exeinvisability", ("Görünmezlik", "Invisibility"), ("Bir süre görünmez olur, gizlice yaklaşır.", "Turns invisible for a while to sneak up."), 20.0, 15.0),
];
const CHAOS: &[Ability] = &[
    ab("spr_gui_chaosattack", ("Saldırı", "Attack"), ("Daha zayıf ama sık vurur.", "Weaker hits that come often."), 1.5, 0.0),
    ab("spr_gui_chaosslime", ("Sıvı form", "Liquid form"), ("Sıvıya dönüşür, hızlanır ve gizlenir.", "Turns into liquid, faster and harder to see."), 20.0, 15.0),
    ab("spr_gui_chaoswalldash", ("Duvar atılımı", "Wall dash"), ("Havadayken duvardan atılır.", "Dashes off a wall while in the air."), 0.0, 0.0),
];
const EXETIOR: &[Ability] = &[
    ab("spr_gui_exetiorattack", ("Yere çakılma", "Ground slam"), ("Havadan aşağı çakılıp vurur.", "Slams down from the air."), 1.0, 0.0),
    ab("spr_gui_exetiorring", ("Kara yüzük", "Black ring"), ("Yere tuzak yüzük bırakır.", "Leaves a trap ring on the ground."), 42.0, 0.0),
];
const EXELLER: &[Ability] = &[
    ab("spr_gui_exeattack", ("Saldırı", "Attack"), ("Hızlı bir hamleyle vurur.", "A quick lunge."), 1.0, 0.0),
    ab("spr_gui_exellerclone", ("Klon", "Clone"), ("En fazla 2 klon kurar, klonlara ışınlanır.", "Places up to 2 clones and teleports to them."), 3.0, 0.0),
];
const REWRITE: &[Ability] = &[
    ab("spr_gui_rewriteattack", ("Saldırı", "Attack"), ("Güçlü bir vuruş.", "A heavy hit."), 0.9, 0.0),
    ab("spr_gui_rewritebw", ("Siyah-beyaz", "Black and white"), ("Ekranı siyah-beyaza çevirir, vuruşu güçlenir.", "Drains the colour; his hits get stronger."), 20.0, 10.0),
    ab("spr_gui_rewritescan", ("Anomali taraması", "Anomaly scan"), ("Kurtulanların yerini gösterir.", "Reveals where the survivors are."), 15.0, 7.0),
];

pub fn abilities(k: Kind) -> &'static [Ability] {
    match k {
        Kind::Tails => TAILS,
        Kind::Knux => KNUX,
        Kind::Egg => EGG,
        Kind::Amy => AMY,
        Kind::Cream => CREAM,
        Kind::Sally => SALLY,
        Kind::Exe => EXE,
        Kind::Chaos => CHAOS,
        Kind::Exetior => EXETIOR,
        Kind::Exeller => EXELLER,
        Kind::Rewrite => REWRITE,
    }
}

/// Damage of one EXE hit on a survivor (survivors don't deal damage; they stun).
pub fn exe_hit_damage(k: Kind) -> (u32, Option<u32>) {
    match k {
        Kind::Rewrite => (40, Some(50)),
        Kind::Chaos => (20, None),
        _ => (35, None),
    }
}

/// How long a survivor's attack stuns the EXE, in seconds.
pub const SURVIVOR_STUN_S: f32 = 2.5;

fn secs(v: f32, is_tr: bool) -> String {
    let s = if (v - v.round()).abs() < 0.05 { format!("{}", v.round() as i32) } else { format!("{:.1}", v) };
    let s = if is_tr { s.replace('.', ",") } else { s };
    if is_tr {
        format!("{s} sn")
    } else {
        format!("{s} s")
    }
}

/// One short line under an ability name: cooldown and duration.
pub fn timing_line(a: &Ability, is_tr: bool) -> String {
    let mut parts = Vec::new();
    if a.duration_s > 0.0 {
        parts.push(if is_tr { format!("Süre {}", secs(a.duration_s, true)) } else { format!("Lasts {}", secs(a.duration_s, false)) });
    }
    if a.cooldown_s > 0.0 {
        parts.push(if is_tr { format!("Bekleme {}", secs(a.cooldown_s, true)) } else { format!("Cooldown {}", secs(a.cooldown_s, false)) });
    }
    if parts.is_empty() {
        return if is_tr { "Bekleme yok".into() } else { "No cooldown".into() };
    }
    parts.join(" · ")
}

/// Rows of (label, value) for the stats block of the info panel.
pub fn stat_rows(k: Kind, is_tr: bool) -> Vec<(&'static str, String)> {
    let st = k.stats();
    let mut rows = vec![
        (if is_tr { "Can" } else { "Health" }, format!("{}", k.max_hp() as i32)),
        (if is_tr { "Hız" } else { "Speed" }, format!("{:.1}", st.max_hspeed)),
        (if is_tr { "Zıplama" } else { "Jump" }, format!("{:.1}", st.jump_force)),
    ];
    if k.is_exe() {
        let (d, bw) = exe_hit_damage(k);
        let v = match bw {
            Some(b) if is_tr => format!("{d} (siyah-beyazda {b})"),
            Some(b) => format!("{d} ({b} in black and white)"),
            None => format!("{d}"),
        };
        rows.push((if is_tr { "Vuruş hasarı" } else { "Hit damage" }, v));
    } else {
        rows.push((if is_tr { "Sersemletme" } else { "Stun" }, secs(SURVIVOR_STUN_S, is_tr)));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_has_abilities_with_text() {
        for k in crate::game::LOBBY_CHARS {
            let a = abilities(k);
            assert!(!a.is_empty(), "{k:?}");
            for x in a {
                assert!(x.icon.starts_with("spr_gui_"));
                assert!(!x.name.0.is_empty() && !x.name.1.is_empty());
                assert!(!x.desc.0.is_empty() && !x.desc.1.is_empty());
            }
            assert!(stat_rows(k, true).len() >= 4);
        }
        assert_eq!(timing_line(&EXE[1], true), "Süre 15 sn · Bekleme 20 sn");
        assert_eq!(timing_line(&REWRITE[0], false), "Cooldown 0.9 s");
    }
}
