//! Playable characters: constants ported from the original GameMaker `Create_0` events.

use disaster_core::player::CharacterStats;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Tails,
    Knux,
    Egg,
    Amy,
    Cream,
    Sally,
    Exe,
    Chaos,
    Exeller,
    Exetior,
    Rewrite,
}

pub const SURVIVORS: [Kind; 6] = [Kind::Tails, Kind::Knux, Kind::Egg, Kind::Amy, Kind::Cream, Kind::Sally];
pub const EXES: [Kind; 5] = [Kind::Exe, Kind::Chaos, Kind::Exeller, Kind::Exetior, Kind::Rewrite];

impl Kind {
    pub fn is_exe(self) -> bool {
        matches!(self, Kind::Exe | Kind::Chaos | Kind::Exeller | Kind::Exetior | Kind::Rewrite)
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Tails => "TAILS",
            Kind::Knux => "KNUCKLES",
            Kind::Egg => "EGGMAN",
            Kind::Amy => "AMY",
            Kind::Cream => "CREAM",
            Kind::Sally => "SALLY",
            Kind::Exe => "EXE",
            Kind::Chaos => "CHAOS",
            Kind::Exeller => "EXELLER",
            Kind::Exetior => "EXETIOR",
            Kind::Rewrite => "REWRITE",
        }
    }

    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Tails => "spr_tails_",
            Kind::Knux => "spr_knux_",
            Kind::Egg => "spr_egg_",
            Kind::Amy => "spr_amy_",
            Kind::Cream => "spr_cream_",
            Kind::Sally => "spr_sally_",
            Kind::Exe => "spr_exe_",
            Kind::Chaos => "spr_chaos_",
            Kind::Exeller => "spr_exeller_",
            Kind::Exetior => "spr_exetior_",
            Kind::Rewrite => "spr_rewrite_",
        }
    }

    pub fn max_hp(self) -> f32 {
        if self.is_exe() {
            10000.0
        } else {
            100.0
        }
    }

    /// Balanced authentic Remake speeds (Karakter #1: smoother, controlled walk/run pace).
    pub fn stats(self) -> CharacterStats {
        let (max_hspeed, acc, jump_force, can_spin) = match self {
            Kind::Tails => (8.2, 0.042, 7.0, true),
            Kind::Knux => (8.2, 0.042, 6.5, true),
            Kind::Egg => (7.0, 0.040, 6.2, false),
            Kind::Amy => (8.2, 0.042, 7.0, false),
            Kind::Cream => (8.4, 0.043, 7.0, true),
            Kind::Sally => (8.2, 0.042, 6.5, false),
            Kind::Exe => (9.0, 0.050, 7.0, true),
            Kind::Chaos => (9.0, 0.050, 7.0, true),
            Kind::Exeller => (9.0, 0.050, 7.0, true),
            Kind::Exetior => (8.5, 0.046, 7.0, true),
            Kind::Rewrite => (9.0, 0.050, 7.0, true),
        };
        CharacterStats {
            max_hspeed,
            max_yspeed: 12.0,
            acc,
            y_accel: 0.21875,
            jump_force,
            can_spin,
            can_look_down: true,
            can_look_up: true,
        }
    }

    /// Sprite name for an animation, with sensible fallbacks to sprites that exist in the manifest.
    pub fn sprite(self, anim: &str, has: &dyn Fn(&str) -> bool) -> String {
        let direct = format!("{}{}", self.prefix(), anim);
        if has(&direct) {
            return direct;
        }
        let fallback: &[&str] = match anim {
            "dead" => &["hurt", "lost", "jump"],
            "attack" | "attack1" | "attack2" => &["attack", "attack1", "jump"],
            "fly" => &["jump"],
            "glide" => &["jump"],
            "balancing" => &["idle"],
            "emotion1" => &["emotion", "idle"],
            "emotion2" => &["emotion", "idle"],
            "emotion3" => &["emotion", "idle"],
            "run" => &["walk"],
            "walk" => &["run", "idle"],
            _ => &["idle"],
        };
        for f in fallback {
            let n = format!("{}{}", self.prefix(), f);
            if has(&n) {
                return n;
            }
        }
        format!("{}idle", self.prefix())
    }

    pub fn demon_prefix(self) -> Option<&'static str> {
        match self {
            Kind::Tails => Some("spr_etails_"),
            Kind::Knux => Some("spr_eknux_"),
            Kind::Egg => Some("spr_eegg_"),
            Kind::Amy => Some("spr_eamy_"),
            Kind::Cream => Some("spr_ecream_"),
            Kind::Sally => Some("spr_esally_"),
            _ => None,
        }
    }

    /// Resolves Remake demonized survivor sprite (`spr_e{char}_*`) if present in the manifest.
    pub fn demon_sprite(self, anim: &str, has: &dyn Fn(&str) -> bool) -> Option<String> {
        let pre = self.demon_prefix()?;
        let direct = format!("{}{}", pre, anim);
        if has(&direct) {
            return Some(direct);
        }
        let fallback: &[&str] = match anim {
            "dead" => &["hurt", "jump"],
            "attack" | "attack1" | "attack2" => &["attack", "attack1", "attack2", "jump"],
            "fly" => &["jump"],
            "glide" => &["jump"],
            "balancing" => &["idle"],
            "emotion1" | "emotion2" | "emotion3" => &[anim, "idle"],
            "run" => &["walk", "run", "idle"],
            "walk" => &["run", "walk", "idle"],
            _ => &["idle"],
        };
        for f in fallback {
            let n = format!("{}{}", pre, f);
            if has(&n) {
                return Some(n);
            }
        }
        let idle = format!("{}idle", pre);
        has(&idle).then_some(idle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_match_gml_constants() {
        assert!((Kind::Tails.stats().max_hspeed - 8.2).abs() < 1e-3);
        assert!((Kind::Egg.stats().max_hspeed - 7.0).abs() < 1e-3);
        assert!(Kind::Exe.stats().max_hspeed > Kind::Tails.stats().max_hspeed);
        assert_eq!(Kind::Egg.stats().jump_force, 6.2);
        assert!(!Kind::Amy.stats().can_spin);
        assert!(Kind::Exetior.is_exe() && !Kind::Cream.is_exe());
        assert_eq!(Kind::Exe.max_hp(), 10000.0);
    }

    #[test]
    fn sprite_fallback_chain() {
        let has = |n: &str| n == "spr_exe_idle" || n == "spr_exe_jump";
        assert_eq!(Kind::Exe.sprite("idle", &has), "spr_exe_idle");
        assert_eq!(Kind::Exe.sprite("dead", &has), "spr_exe_jump");
        assert_eq!(Kind::Exe.sprite("nonexistent", &has), "spr_exe_idle");
    }
}
