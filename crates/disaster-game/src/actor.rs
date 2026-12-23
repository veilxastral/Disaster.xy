//! Actors (survivors / EXEs): ability state machines ported from the `scr_*_special` GML scripts,
//! plus the simple AI used for computer-controlled characters.

use crate::characters::Kind;
use disaster_core::input::InputState;
use disaster_core::physics::{step_collision_basic, step_collision_with_spring_filter, step_move_basic};
use disaster_core::player::Player;
use disaster_core::world::{ColliderFlags, CollisionWorld};

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 32) as u32
    }
    pub fn range(&mut self, n: u32) -> u32 {
        self.next() % n.max(1)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ev {
    Sfx(&'static str),
    Fx { sprite: &'static str, x: f32, y: f32 },
    Projectile { x: f32, y: f32, dir: f32, power: u32 },
    Rings { x: f32, y: f32 },
    EggTrack { x: f32, y: f32 },
    BlackRing { x: f32, y: f32 },
    ExellerClone { x: f32, y: f32, facing: f32 },
    ExellerTeleport { slot: usize },
    StompShockwave { x: f32, y: f32 },
    RoseHearts { x: f32, y: f32, facing: f32 },
    RewriteTransform { x: f32, y: f32 },
    RewriteScan { x: f32, y: f32 },
    Shake(f32),
}

/// Edge-triggered buttons for this tick.
#[derive(Default, Clone, Copy, Debug)]
pub struct Pressed {
    pub a: bool,
    pub b: bool,
    pub c: bool,
    pub down: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
    Madness,
}

impl Difficulty {
    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Easy => "EASY",
            Difficulty::Medium => "MEDIUM",
            Difficulty::Hard => "HARD",
            Difficulty::Madness => "MADNESS",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Difficulty::Easy => 0xFF40FF40,
            Difficulty::Medium => 0xFF40D0FF,
            Difficulty::Hard => 0xFF4040FF,
            Difficulty::Madness => 0xFFFF40D0,
        }
    }
}

pub const EXE_INVIS_RECHARGE: i32 = -(60 * 20);
pub const EXE_INVIS_DURATION: i32 = 60 * 15;
pub const REWRITE_BW_DURATION: i32 = 60 * 10;  // 10 seconds Monochrome form
pub const REWRITE_BW_COOLDOWN: i32 = 60 * 20;  // 20 seconds cooldown
pub const REWRITE_SCAN_DURATION: i32 = 60 * 7; // 7 seconds Vessel Sense tracking (extended)
pub const REWRITE_SCAN_COOLDOWN: i32 = 60 * 15;

pub struct Actor {
    pub kind: Kind,
    pub p: Player,
    pub hp: f32,
    pub rings: u32,
    pub tick: u32,
    pub dead_timer: u32,
    pub hurt_inv: u32,
    pub stun: u32,
    pub shield_t: i32,
    /// Frames remaining of an active attack (hammer, punch, dash, ...).
    pub attacking: i32,
    pub attack_timer: i32,
    // second / third ability cooldowns (meaning depends on the character)
    pub cd_a: i32,
    pub cd_c: i32,
    pub fly_timer: i32,
    pub flying: bool,
    pub fly_grv: f32,
    pub fly_timeout: i32,
    pub gliding: bool,
    pub glide_xspd: f32,
    pub glide_timeout: i32,
    pub charge: i32,
    pub after: i32,
    pub recoil: f32,
    pub sliding: bool,
    pub slide_speed: f32,
    pub dashing: i32,
    pub rings_spawn: i32,
    pub invis: i32,
    pub stomping: bool,
    pub dash_dir_x: f32,
    pub dash_dir_y: f32,
    pub attack_speed: f32,
    pub big_jump: bool,
    pub anim_lock: u32,
    pub escaped: bool,
    pub is_zipline: bool,
    pub zipline_target: Option<(f32, f32)>,
    pub stuns_dealt: u32,
    pub dmg_dealt: u32,
    pub dmg_taken: u32,
    pub rings_destroyed: u32,
    /// Frames remaining where this survivor is revealed to Exetior after dropping rings (#13).
    pub reveal_timer: u32,
    /// Ticks spent in the current animation state (resets on transition so fall/hurt never double-loop #15).
    pub anim_ticks: u32,
    /// Smoothly accumulated animation phase (advances by `speed` per tick -> zero phase jumps when velocity changes, #2).
    pub anim_phase: f32,
    pub last_anim: &'static str,
    /// Last safe grounded position well away from cliff edges for pit-fall respawn (item 7).
    pub last_safe_x: f32,
    pub last_safe_y: f32,
    /// Ravine Mist ring shards currently carried by this survivor.
    pub ring_shards: u8,
    /// Active manual character animation `(1..=3, remaining_ticks)` (item 6).
    pub active_emote: Option<(u8, u16)>,
    /// Safety timeout for `p.is_hurt` so hurt pose never freezes permanently (item 11).
    pub hurt_lock: i32,
    /// Uncontrolled forward run timer & direction from Kind and Fair TV monitors (item 17).
    pub forced_run_timer: i32,
    pub forced_run_dir: f32,
    /// 1-second hazard invulnerability timer for EXEs after hitting spikes/lava (Teknik #3).
    pub spike_inv: u16,
    /// Active zipline ride parameters (exact GML `obj_aiz_zipline` acceleration, Harita #9).
    pub zipline_idx: Option<usize>,
    pub zipline_progress: f32,
    pub zipline_speed: f32,
    pub zipline_reverse: bool,
    /// Tracks whether actor is standing in Green Hill water (`obj_ghz_water`, Harita #8).
    pub in_water: bool,
    /// Rewrite Monochrome (X+X) active timer (10s), cooldown (20s), double-tap window, transform anim, Vessel Sense scan timer & cast anim.
    pub rewrite_bw_timer: i32,
    pub rewrite_bw_cd: i32,
    pub rewrite_x_tap: i32,
    pub rewrite_transform_t: i32,
    pub rewrite_scan_timer: i32,
    pub rewrite_special_t: i32,
    /// Per-actor spring cooldowns `(collider_idx, remaining_ticks)` so one player bouncing never blocks others!
    pub spring_cds: Vec<(usize, i32)>,
    /// Official TD2DR Revival / Downed state before Sudden Death (teammates can revive while >0).
    pub downed: bool,
    pub revive_timer: i32,
    pub revive_progress: f32,
    /// Official TD2DR Demonization: killed survivor resurrected as an .EXE hunter minion!
    pub demonized: bool,
    /// Official TD2DR Red Ring temporary speed boost timer (+22% speed for 5s).
    pub red_ring_boost: i32,
}

impl Actor {
    pub fn new(kind: Kind, x: f32, y: f32) -> Actor {
        let mut p = Player::new(x, y, kind.stats());
        p.facing = 1.0;
        Actor {
            kind,
            p,
            hp: kind.max_hp(),
            rings: 0,
            tick: 0,
            dead_timer: 0,
            hurt_inv: 0,
            stun: 0,
            shield_t: 0,
            attacking: 0,
            attack_timer: 0,
            cd_a: 0,
            cd_c: 0,
            fly_timer: -420,
            flying: false,
            fly_grv: 0.0,
            fly_timeout: 0,
            gliding: false,
            glide_xspd: 0.0,
            glide_timeout: 0,
            charge: 0,
            after: 0,
            recoil: 0.0,
            sliding: false,
            slide_speed: 0.0,
            dashing: 0,
            rings_spawn: 0,
            invis: EXE_INVIS_RECHARGE,
            stomping: false,
            dash_dir_x: 0.0,
            dash_dir_y: 0.0,
            attack_speed: 0.0,
            big_jump: false,
            anim_lock: 0,
            escaped: false,
            is_zipline: false,
            zipline_target: None,
            stuns_dealt: 0,
            dmg_dealt: 0,
            dmg_taken: 0,
            rings_destroyed: 0,
            reveal_timer: 0,
            anim_ticks: 0,
            anim_phase: 0.0,
            last_anim: "idle",
            last_safe_x: x,
            last_safe_y: y,
            ring_shards: 0,
            active_emote: None,
            hurt_lock: 0,
            forced_run_timer: 0,
            forced_run_dir: 1.0,
            spike_inv: 0,
            zipline_idx: None,
            zipline_progress: 0.0,
            zipline_speed: 0.0,
            zipline_reverse: false,
            in_water: false,
            rewrite_bw_timer: 0,
            rewrite_bw_cd: 0,
            rewrite_x_tap: 0,
            rewrite_transform_t: 0,
            rewrite_scan_timer: 0,
            rewrite_special_t: 0,
            spring_cds: Vec::new(),
            downed: false,
            revive_timer: 0,
            revive_progress: 0.0,
            demonized: false,
            red_ring_boost: 0,
        }
    }

    pub fn spring_on_cd(&self, idx: usize) -> bool {
        self.spring_cds.iter().any(|&(i, t)| i == idx && t > 0)
    }

    pub fn set_spring_cd(&mut self, idx: usize, ticks: i32) {
        if let Some(e) = self.spring_cds.iter_mut().find(|(i, _)| *i == idx) {
            e.1 = ticks;
        } else {
            self.spring_cds.push((idx, ticks));
        }
    }

    pub fn alive(&self) -> bool {
        !self.p.is_dead && !self.escaped
    }

    pub fn is_hunter(&self) -> bool {
        self.kind.is_exe() || self.demonized
    }

    pub fn is_ball(&self) -> bool {
        self.p.is_jumping || self.p.is_spinning
    }

    pub fn is_shielded(&self) -> bool {
        match self.kind {
            Kind::Sally => self.shield_t > 0,
            Kind::Egg => self.cd_c < 0 && self.attacking > 0,
            _ => false,
        }
    }

    pub fn is_invisible(&self) -> bool {
        self.kind == Kind::Exe && self.invis > 0
    }

    pub fn is_slime(&self) -> bool {
        self.kind == Kind::Chaos && self.invis > 0
    }

    pub fn is_rewrite_bw(&self) -> bool {
        self.kind == Kind::Rewrite && self.rewrite_bw_timer > 0
    }

    /// Triggers Rewrite's Monochrome (X+X) form (10s active, 20s cooldown).
    pub fn trigger_rewrite_bw(&mut self, evs: &mut Vec<Ev>) -> bool {
        if self.kind != Kind::Rewrite || !self.alive() || self.rewrite_bw_timer > 0 || self.rewrite_bw_cd > 0 {
            return false;
        }
        self.rewrite_bw_timer = REWRITE_BW_DURATION;
        self.rewrite_transform_t = 24;
        self.rewrite_x_tap = 0;
        self.attacking = 0;
        self.p.stats.max_hspeed = 9.8;
        self.p.stats.acc = 0.056;
        evs.push(Ev::Sfx("snd_rewrite_transform"));
        evs.push(Ev::RewriteTransform { x: self.p.x, y: self.p.y });
        true
    }

    /// One 60 Hz simulation step: abilities -> basic movement -> collision.
    pub fn step(&mut self, mut inp: InputState, mut pr: Pressed, world: &CollisionWorld, near: &mut Vec<usize>, evs: &mut Vec<Ev>) {
        self.tick = self.tick.wrapping_add(1);
        for (_, t) in &mut self.spring_cds {
            if *t > 0 {
                *t -= 1;
            }
        }
        self.spring_cds.retain(|&(_, t)| t > 0);
        if self.hurt_inv > 0 {
            self.hurt_inv -= 1;
        }
        if self.spike_inv > 0 {
            self.spike_inv -= 1;
        }
        if self.reveal_timer > 0 {
            self.reveal_timer -= 1;
        }
        if self.red_ring_boost > 0 {
            self.red_ring_boost -= 1;
            let base = self.kind.stats().max_hspeed;
            self.p.stats.max_hspeed = if self.red_ring_boost > 0 { base * 1.22 } else { base };
        }
        // Real character emote animation (cancels immediately on movement, jump, attack, or hurt)
        if let Some((id, t)) = self.active_emote {
            if inp.left || inp.right || inp.jump || inp.action || pr.a || pr.b || pr.c || self.p.is_hurt || !self.p.is_grounded {
                self.active_emote = None;
            } else {
                self.active_emote = if t > 1 { Some((id, t - 1)) } else { None };
            }
        }
        // Safety timeout on hurt state so spring/knockback can never freeze controls (item 11)
        if self.p.is_hurt {
            if self.hurt_lock > 0 {
                self.hurt_lock -= 1;
            } else {
                self.p.is_hurt = false;
            }
        } else {
            self.hurt_lock = 0;
        }
        // Only record safe respawn ground when solid floor exists >=24px to BOTH sides (item 7)
        if self.p.is_grounded && !self.p.is_hurt && !self.p.is_dead && !self.downed {
            let floor_l = world.position_meeting_flag(self.p.x - 24.0, self.p.y + 24.0, ColliderFlags::FLOOR).is_some()
                || world.position_meeting_flag(self.p.x - 24.0, self.p.y + 24.0, ColliderFlags::JUMPTROUGH).is_some();
            let floor_r = world.position_meeting_flag(self.p.x + 24.0, self.p.y + 24.0, ColliderFlags::FLOOR).is_some()
                || world.position_meeting_flag(self.p.x + 24.0, self.p.y + 24.0, ColliderFlags::JUMPTROUGH).is_some();
            let safe_hazard = world.position_meeting_flag(self.p.x, self.p.y + 10.0, ColliderFlags::DAMAGE).is_none()
                && world.position_meeting_flag(self.p.x, self.p.y + 10.0, ColliderFlags::SPIKE).is_none();
            if floor_l && floor_r && safe_hazard {
                self.last_safe_x = self.p.x;
                self.last_safe_y = self.p.y;
            }
        }
        if self.p.is_dead || self.downed {
            if self.p.is_dead {
                self.dead_timer += 1;
            }
            step_move_basic(&mut self.p, &InputState::default());
            step_collision_basic(&mut self.p, world, near);
            self.sync_anim_ticks();
            return;
        }
        if self.stun > 0 {
            self.stun -= 1;
            inp = InputState::default();
            pr = Pressed::default();
            self.attacking = 0;
            self.flying = false;
            self.gliding = false;
            self.sliding = false;
            self.stomping = false;
            self.charge = 0;
            self.forced_run_timer = 0;
        }
        if self.p.is_hurt {
            inp = InputState::default();
            pr = Pressed::default();
            self.forced_run_timer = 0;
        }
        // Kind and Fair TV monitor uncontrolled forward run (3.5s, stops on wall or damage) (item 17)
        if self.forced_run_timer > 0 {
            self.forced_run_timer -= 1;
            if (self.forced_run_dir < 0.0 && self.p.sensor_l.2) || (self.forced_run_dir > 0.0 && self.p.sensor_r.2) {
                self.forced_run_timer = 0;
            } else {
                inp.left = self.forced_run_dir < 0.0;
                inp.right = self.forced_run_dir > 0.0;
                inp.up = false;
                inp.down = false;
                inp.jump = false;
                inp.jump_pressed = false;
                inp.action = false;
                inp.action_pressed = false;
                pr = Pressed::default();
                self.p.facing = self.forced_run_dir;
                if self.p.is_grounded && self.p.gspd.abs() < self.p.stats.max_hspeed * 0.9 {
                    self.p.gspd = self.forced_run_dir * self.p.stats.max_hspeed;
                }
            }
        }

        // Ladder climbing (`obj_dotdotdot_shitladder` etc.)
        let on_ladder = world.position_meeting_flag(self.p.x, self.p.y - 4.0, ColliderFlags::LADDER).is_some();
        if on_ladder && (inp.up || inp.down) && !self.p.is_hurt {
            self.p.yspd = if inp.up { -3.6 } else { 3.6 };
            self.p.is_grounded = false;
            self.p.is_jumping = false;
            self.flying = false;
            self.p.xspd = if inp.left { -2.2 } else if inp.right { 2.2 } else { 0.0 };
            self.p.x += self.p.xspd;
            self.p.y += self.p.yspd;
            self.sync_anim_ticks();
            return;
        }

        let was_grounded = self.p.is_grounded;
        let prev_yspd = self.p.yspd;
        let was_spinning = self.p.is_spinning;
        let locked = self.abilities(&inp, &pr, evs);
        if !locked {
            step_move_basic(&mut self.p, &inp);
        } else {
            self.p.just_jumped = false;
        }
        self.post_move(&inp);
        let cds = &self.spring_cds;
        step_collision_with_spring_filter(&mut self.p, world, near, |sidx| {
            cds.iter().any(|&(i, t)| i == sidx && t > 0)
        });

        if !was_spinning && self.p.is_spinning && self.p.is_grounded {
            evs.push(Ev::Sfx("snd_spin"));
        }
        if self.p.spring_triggered {
            evs.push(Ev::Sfx("snd_spring"));
        }
        if self.p.is_grounded {
            self.big_jump = false;
            if !was_grounded && prev_yspd > 5.0 && self.kind == Kind::Chaos {
                evs.push(Ev::Sfx("snd_chaos_land"));
            }
            if self.stomping {
                self.stomping = false;
                self.attacking = 0;
                evs.push(Ev::Sfx("snd_exetior_stompland"));
                evs.push(Ev::Sfx("snd_exetior_shockwave"));
                evs.push(Ev::Shake(1.0));
                evs.push(Ev::StompShockwave { x: self.p.x, y: self.p.y });
            }
        }
        if self.hp <= 0.0 && !self.p.is_dead {
            self.p.is_dead = true;
            self.p.is_hurt = false;
            self.p.yspd = -4.0;
            self.p.is_grounded = false;
            evs.push(Ev::Sfx("snd_dead"));
        }
        self.sync_anim_ticks();
    }

    fn sync_anim_ticks(&mut self) {
        let (cur, spd, _) = self.anim_info();
        if cur != self.last_anim {
            self.last_anim = cur;
            self.anim_ticks = 0;
            self.anim_phase = 0.0;
        } else {
            self.anim_ticks = self.anim_ticks.saturating_add(1);
            self.anim_phase += spd.max(0.0);
        }
    }

    fn tick_down(v: &mut i32) {
        if *v > 0 {
            *v -= 1;
        }
    }

    /// Returns true when normal movement must be skipped this tick.
    fn abilities(&mut self, inp: &InputState, pr: &Pressed, evs: &mut Vec<Ev>) -> bool {
        let p = &mut self.p;
        let mut lock = false;
        if self.attacking > 0 && !matches!(self.kind, Kind::Egg) {
            self.attacking -= 1;
        }
        match self.kind {
            Kind::Tails => {
                if pr.a && !p.is_grounded && self.charge <= 0 && self.after <= 0 {
                    if !self.flying && self.fly_timer <= -420 {
                        evs.push(Ev::Sfx("snd_tails_fly"));
                        self.fly_timer = 160;
                        self.flying = true;
                    }
                    if self.flying {
                        if self.fly_timer > 0 {
                            self.fly_grv = -1.0;
                        } else {
                            self.flying = false;
                        }
                        p.is_jumping = false;
                        if p.xspd.abs() > 0.0 {
                            p.facing = p.xspd.signum();
                        }
                    }
                }
                if self.flying {
                    p.is_spinning = false;
                    if self.fly_grv < 2.0 {
                        self.fly_grv += 0.035;
                    }
                    if self.fly_timer <= 0 {
                        self.flying = false;
                    }
                    p.yspd = self.fly_grv;
                }
                if self.fly_timer > 0 && self.fly_timer % 18 == 0 {
                    evs.push(Ev::Sfx("snd_tails_fly"));
                }
                if pr.b && self.attack_timer == 0 && self.charge == 0 {
                    evs.push(Ev::Sfx("snd_tails_charge"));
                    self.attack_timer = 23 * 60;
                    self.charge = 1;
                }
                if self.charge > 0 {
                    self.attack_timer = 23 * 60;
                    // Item #6: Hold laser charge indefinitely at full power until player releases X!
                    self.charge = (self.charge + 1).min(210);
                    self.flying = false;
                    p.is_jumping = false;
                    p.xspd = 0.0;
                    p.gspd = 0.0;
                    lock = true;
                    if inp.left {
                        p.facing = -1.0;
                    } else if inp.right {
                        p.facing = 1.0;
                    }
                    if !inp.action {
                        let power = 1 + (self.charge / 42) as u32;
                        evs.push(Ev::Projectile { x: p.x, y: p.y, dir: p.facing, power });
                        evs.push(Ev::Shake(1.2));
                        evs.push(Ev::Sfx("snd_tails_shoot"));
                        let (after, rc) = if self.charge < 84 {
                            (24, 2.0)
                        } else if self.charge < 126 {
                            (30, 4.0)
                        } else {
                            (36, 6.0)
                        };
                        self.after = after;
                        self.recoil = -p.facing * rc;
                        self.charge = 0;
                    }
                }
                if self.after > 0 {
                    self.after -= 1;
                    self.charge = 0;
                    p.is_jumping = false;
                    self.flying = false;
                    p.is_spinning = false;
                    p.xspd = self.recoil;
                    p.gspd = self.recoil;
                    let acc3 = p.stats.acc * 3.0;
                    self.recoil -= self.recoil.abs().min(acc3) * self.recoil.signum();
                }
                Self::tick_down(&mut self.attack_timer);
                if self.attack_timer < 0 {
                    self.attack_timer = 0;
                }
                if p.is_grounded {
                    if self.flying {
                        self.flying = false;
                        self.fly_timer = 0;
                    }
                    if self.fly_timer > -420 {
                        self.fly_timer -= 1;
                    }
                } else if self.fly_timer > 0 {
                    self.fly_timer -= 1;
                }
            }
            Kind::Knux => {
                if pr.a && !p.is_grounded && !self.gliding && self.cd_a <= 0 {
                    self.attacking = 0;
                    p.is_jumping = false;
                    p.is_spinning = false;
                    self.gliding = true;
                    self.cd_a = 60 * 15;
                    self.glide_xspd = p.facing * 5.0;
                    self.glide_timeout = 0;
                }
                if pr.b && self.attack_timer <= 0 {
                    if inp.left {
                        p.facing = -1.0;
                    } else if inp.right {
                        p.facing = 1.0;
                    }
                    self.attack_timer = 60 * 20;
                    self.attacking = 22;
                    evs.push(Ev::Sfx("snd_dash"));
                }
                if self.attacking > 0 {
                    self.gliding = false;
                    p.gspd = 0.0;
                    p.xspd = p.facing * if p.is_grounded { 0.5 } else { 2.0 };
                }
                if p.is_grounded || p.is_hurt {
                    self.gliding = false;
                }
                if self.gliding {
                    self.glide_timeout += 1;
                    if self.glide_timeout >= 300 {
                        self.glide_timeout = 0;
                        self.gliding = false;
                    }
                    if inp.jump {
                        if inp.left && self.glide_xspd > -5.0 {
                            self.glide_xspd -= p.stats.acc * 2.0;
                        } else if inp.right && self.glide_xspd < 5.0 {
                            self.glide_xspd += p.stats.acc * 2.0;
                        }
                        p.xspd = self.glide_xspd;
                        p.yspd = 1.0;
                        if self.glide_xspd.abs() > 0.3 {
                            p.facing = self.glide_xspd.signum();
                        }
                    } else {
                        self.gliding = false;
                    }
                }
                Self::tick_down(&mut self.attack_timer);
                if p.is_grounded {
                    Self::tick_down(&mut self.cd_a);
                }
            }
            Kind::Egg => {
                // cd_a: double-jump recharge, cd_c: shield recharge (negative = active), attack_timer: tracker
                if pr.a && p.is_jumping && self.cd_a == 0 {
                    p.is_jumping = false;
                    p.yspd = -8.0;
                    self.cd_a = -1;
                    evs.push(Ev::Sfx("snd_egg_djump"));
                }
                if pr.b && self.cd_c == 0 {
                    self.attacking = 1;
                    self.cd_c = -1;
                    evs.push(Ev::Sfx("snd_egg_shield"));
                }
                if pr.c && self.attack_timer <= 0 && p.is_grounded && inp.down {
                    self.attack_timer = 60 * 30;
                    evs.push(Ev::Sfx("snd_egg_tracker_activate"));
                    evs.push(Ev::EggTrack { x: p.x + p.facing * 12.0, y: p.y + 12.0 });
                }
                if self.cd_c < 0 {
                    self.cd_c -= 1;
                    if self.cd_c <= -(90) {
                        self.attacking = 0;
                        self.cd_c = 60 * 20;
                    }
                }
                if self.cd_a < 0 {
                    self.cd_a -= 1;
                    if self.cd_a <= -30 {
                        self.cd_a = 60 * 10;
                    }
                }
                Self::tick_down(&mut self.cd_a);
                Self::tick_down(&mut self.cd_c);
                Self::tick_down(&mut self.attack_timer);
            }
            Kind::Amy => {
                if p.is_looking_down && pr.a && self.cd_a <= 0 {
                    p.is_grounded = false;
                    p.is_spinning = false;
                    p.is_jumping = true;
                    p.just_jumped = true;
                    p.xspd -= 10.0 * p.angle.sin();
                    p.yspd = -10.0 * p.angle.cos();
                    self.big_jump = true;
                    self.cd_a = 60 * 9;
                    evs.push(Ev::Sfx("snd_jump"));
                }
                if pr.b && self.attack_timer <= 0 {
                    if inp.left {
                        p.facing = -1.0;
                    } else if inp.right {
                        p.facing = 1.0;
                    }
                    self.attack_timer = 60 * 20;
                    self.attacking = 34;
                    evs.push(Ev::Sfx("snd_dash"));
                    evs.push(Ev::RoseHearts { x: p.x, y: p.y, facing: p.facing });
                }
                if self.attacking > 0 {
                    p.gspd = 0.0;
                }
                if self.cd_a > 0 && p.is_grounded {
                    self.cd_a -= 1;
                }
                Self::tick_down(&mut self.attack_timer);
            }
            Kind::Cream => {
                // cd_a: dash recharge, cd_c: rings recharge, fly_timer: fly recharge
                if pr.a && p.is_jumping && !p.just_jumped && self.fly_timer <= 0 {
                    self.fly_timeout = 0;
                    self.flying = true;
                    p.is_jumping = false;
                    p.is_spinning = false;
                    self.fly_timer = 60 * 15;
                }
                if pr.b && self.cd_a <= 0 && p.xspd.abs() > 0.0 && self.rings_spawn <= 0 {
                    self.dashing = 30;
                    self.cd_a = 60 * 30;
                    evs.push(Ev::Sfx("snd_creamdash"));
                }
                if pr.c && self.cd_c <= 0 && p.is_grounded {
                    self.cd_c = 60 * 40;
                    self.rings_spawn = 60;
                }
                if self.rings_spawn > 1 {
                    if !p.is_grounded {
                        self.rings_spawn = 0;
                    } else {
                        p.gspd = 0.0;
                        p.xspd = 0.0;
                        p.yspd = 0.0;
                        self.rings_spawn -= 1;
                        lock = true;
                    }
                } else if self.rings_spawn == 1 {
                    evs.push(Ev::Rings { x: p.x - 12.0 + if p.facing < 0.0 { 7.0 } else { 0.0 }, y: p.y - 16.0 });
                    evs.push(Ev::Sfx("snd_creamring"));
                    self.rings_spawn = 0;
                }
                if self.flying {
                    p.yspd = 1.0;
                    self.fly_timeout += 1;
                    if self.fly_timeout > 120 || p.is_grounded {
                        self.flying = false;
                    }
                }
                if self.dashing > 0 {
                    p.is_jumping = false;
                    p.stats.acc = 0.65;
                    p.stats.max_hspeed = 11.2;
                    self.dashing -= 1;
                } else {
                    let base = Kind::Cream.stats();
                    p.stats.acc = base.acc;
                    p.stats.max_hspeed = base.max_hspeed;
                }
                if !self.flying && self.fly_timer > 0 {
                    self.fly_timer -= 1;
                }
                Self::tick_down(&mut self.cd_c);
                Self::tick_down(&mut self.cd_a);
            }
            Kind::Sally => {
                if pr.b && !p.is_grounded && self.attack_timer <= 0 {
                    if inp.left {
                        p.facing = -1.0;
                    } else if inp.right {
                        p.facing = 1.0;
                    }
                    p.is_jumping = false;
                    self.attacking = 20;
                    self.attack_timer = 60 * 15;
                    evs.push(Ev::Sfx("snd_dash"));
                }
                if pr.c && self.cd_c <= 0 {
                    self.shield_t = 5 * 60;
                    self.cd_c = 60 * 30;
                    evs.push(Ev::Sfx("snd_sally_shield"));
                }
                if p.xspd.abs() >= 2.5 && pr.down && p.is_grounded && !self.sliding {
                    self.attacking = 0;
                    self.sliding = true;
                    self.slide_speed = p.xspd + 2.0 * p.xspd.signum();
                    evs.push(Ev::Sfx("snd_sally_slide"));
                }
                if self.attacking > 0 {
                    p.xspd = p.facing * 5.0;
                    if p.yspd > 1.5 {
                        p.yspd = 1.5;
                    }
                }
                Self::tick_down(&mut self.cd_c);
                Self::tick_down(&mut self.attack_timer);
                if self.shield_t > 0 {
                    self.shield_t -= 1;
                }
                if self.sliding {
                    if !p.is_grounded || self.slide_speed.abs() <= 0.0 {
                        self.sliding = false;
                    } else {
                        let dec = self.slide_speed.abs().min(p.stats.acc * 2.5) * self.slide_speed.signum() * p.angle.cos();
                        self.slide_speed -= dec;
                        p.gspd = 0.0;
                        p.xspd = self.slide_speed * p.angle.cos();
                        p.yspd = self.slide_speed * -p.angle.sin();
                        lock = true;
                    }
                }
            }
            Kind::Exe => {
                if p.is_jumping && pr.a {
                    p.is_jumping = false;
                }
                if pr.c {
                    if self.invis <= EXE_INVIS_RECHARGE {
                        evs.push(Ev::Sfx(if (self.tick & 1) == 0 { "snd_exe_invisenter" } else { "snd_exe_invisenter2" }));
                        evs.push(Ev::Sfx("snd_exe_appear"));
                        self.invis = EXE_INVIS_DURATION;
                    } else if self.invis > 0 {
                        self.invis = 0;
                    }
                }
                if self.invis == 0 {
                    evs.push(Ev::Sfx(if (self.tick & 1) == 0 { "snd_exe_appear2" } else { "snd_exe_appear3" }));
                }
                if self.invis > EXE_INVIS_RECHARGE {
                    self.invis -= 1;
                }
                if pr.b && self.attack_timer <= 0 && self.invis <= 0 {
                    if inp.left {
                        p.facing = -1.0;
                    } else if inp.right {
                        p.facing = 1.0;
                    }
                    self.attack_speed = p.xspd;
                    self.attack_timer = if p.is_grounded { 60 } else { 120 };
                    self.attacking = 14;
                    p.is_jumping = false;
                    p.is_spinning = false;
                    evs.push(Ev::Sfx("snd_dash"));
                }
                if self.invis > 0 {
                    self.attacking = 0;
                } else if self.attacking > 0 && p.yspd > 0.0 {
                    p.yspd = if p.is_grounded { 0.0 } else { 2.5 };
                }
                Self::tick_down(&mut self.attack_timer);
            }
            Kind::Chaos => {
                // Exact `scr_chaos_special`: shorter 14-tick directional air dash (Karakter #8) + slime form
                if p.is_jumping && pr.a && self.invis <= 0 {
                    p.is_jumping = false;
                }
                let cbase = Kind::Chaos.stats();
                if pr.c {
                    if self.invis <= EXE_INVIS_RECHARGE {
                        evs.push(Ev::Sfx(if (self.tick & 1) == 0 { "snd_chaos_sturn" } else { "snd_slime" }));
                        self.invis = EXE_INVIS_DURATION;
                        p.stats.acc = cbase.acc * 1.4;
                        p.stats.max_hspeed = cbase.max_hspeed * 1.18;
                    } else if self.invis > 0 && self.invis <= EXE_INVIS_DURATION - 10 {
                        self.invis = 0;
                    }
                }
                if self.invis == 0 {
                    evs.push(Ev::Sfx("snd_chaos_sturn"));
                    p.stats.acc = cbase.acc;
                    p.stats.max_hspeed = cbase.max_hspeed;
                }
                if self.invis > EXE_INVIS_RECHARGE {
                    self.invis -= 1;
                }
                if pr.b && self.attack_timer <= 0 && self.invis <= 0 {
                    if inp.left {
                        p.facing = -1.0;
                    } else if inp.right {
                        p.facing = 1.0;
                    }
                    if !p.is_grounded {
                        self.dash_dir_x = if inp.left { -1.0 } else if inp.right { 1.0 } else { p.facing };
                        self.dash_dir_y = if inp.up { -1.0 } else if inp.down { 1.0 } else { 0.0 };
                        evs.push(Ev::Sfx("snd_chaos_dash"));
                    } else {
                        self.dash_dir_x = p.facing;
                        self.dash_dir_y = 0.0;
                        evs.push(Ev::Sfx("snd_chaos_attack"));
                    }
                    self.attack_timer = if p.is_grounded { 90 } else { 150 };
                    self.attacking = 14;
                    p.is_jumping = false;
                    p.is_spinning = false;
                }
                if self.invis > 0 {
                    self.attacking = 0;
                }
                Self::tick_down(&mut self.attack_timer);
            }
            Kind::Exetior => {
                // Exact `scr_exetior_special`: air stomp (B+Down) + black ring (C, 42s)
                if p.is_jumping && pr.a {
                    p.is_jumping = false;
                }
                if pr.b && self.attack_timer <= 0 && !self.stomping {
                    if inp.left {
                        p.facing = -1.0;
                    } else if inp.right {
                        p.facing = 1.0;
                    }
                    if !p.is_grounded && inp.down {
                        self.stomping = true;
                        self.attacking = 120;
                        self.attack_timer = 240;
                        p.is_jumping = false;
                        p.is_spinning = false;
                        evs.push(Ev::Sfx("snd_exetior_stomp"));
                    } else {
                        self.attack_timer = if p.is_grounded { 60 } else { 180 };
                        self.attacking = 14;
                        p.is_jumping = false;
                        p.is_spinning = false;
                        evs.push(Ev::Sfx("snd_dash"));
                    }
                }
                if pr.c && self.cd_c <= 0 {
                    self.cd_c = 42 * 60;
                    evs.push(Ev::Sfx(if (self.tick & 1) == 0 { "snd_blackring" } else { "snd_blackring_ball" }));
                    let ring_vo = match (self.tick / 7) % 4 {
                        0 => "snd_exetior_ring1",
                        1 => "snd_exetior_ring2",
                        2 => "snd_exetior_ring3",
                        _ => "snd_exetior_ring4",
                    };
                    evs.push(Ev::Sfx(ring_vo));
                    evs.push(Ev::BlackRing { x: p.x, y: p.y - 8.0 });
                }
                if self.stomping {
                    p.xspd = 0.0;
                    p.yspd = 10.5;
                    lock = true;
                }
                Self::tick_down(&mut self.cd_c);
                Self::tick_down(&mut self.attack_timer);
            }
            Kind::Exeller => {
                // Exact `scr_exeller_special`: clones (C) + teleport (Up+C / Down+C)
                if p.is_jumping && pr.a {
                    p.is_jumping = false;
                }
                if pr.c {
                    if inp.up {
                        evs.push(Ev::ExellerTeleport { slot: 0 });
                    } else if inp.down {
                        evs.push(Ev::ExellerTeleport { slot: 1 });
                    } else if self.cd_c <= 0 {
                        self.cd_c = 3 * 60;
                        evs.push(Ev::Sfx("snd_exeller_clone"));
                        evs.push(Ev::Sfx("snd_exeller_cloneline"));
                        evs.push(Ev::ExellerClone { x: p.x, y: p.y, facing: p.facing });
                    }
                }
                if pr.b && self.attack_timer <= 0 {
                    if inp.left {
                        p.facing = -1.0;
                    } else if inp.right {
                        p.facing = 1.0;
                    }
                    self.attack_timer = if p.is_grounded { 60 } else { 120 };
                    self.attacking = 14;
                    p.is_jumping = false;
                    p.is_spinning = false;
                    evs.push(Ev::Sfx("snd_dash"));
                }
                Self::tick_down(&mut self.cd_c);
                Self::tick_down(&mut self.attack_timer);
            }
            Kind::Rewrite => {
                // Rewrite: Z free jump cancel, X claw attack, X+X Monochrome (10s active / 20s CD), C Vessel Sense (4s tracking + hallucination)
                if p.is_jumping && pr.a {
                    p.is_jumping = false;
                }
                // Double-tap X -> Monochrome Form (10s active, 20s cooldown)
                if pr.b {
                    if self.rewrite_x_tap > 0 && self.rewrite_bw_timer <= 0 && self.rewrite_bw_cd <= 0 {
                        // Trigger Monochrome transformation
                        self.rewrite_bw_timer = REWRITE_BW_DURATION;
                        self.rewrite_transform_t = 24;
                        self.rewrite_x_tap = 0;
                        self.attacking = 0;
                        p.stats.max_hspeed = 9.8;
                        p.stats.acc = 0.056;
                        evs.push(Ev::Sfx("snd_rewrite_transform"));
                        evs.push(Ev::RewriteTransform { x: p.x, y: p.y });
                    } else {
                        // Arm double-tap window (0.40s) + perform claw lunge if attack ready
                        self.rewrite_x_tap = 24;
                        if self.attack_timer <= 0 && self.rewrite_transform_t <= 0 {
                            if inp.left {
                                p.facing = -1.0;
                            } else if inp.right {
                                p.facing = 1.0;
                            }
                            self.attack_timer = if p.is_grounded { 54 } else { 108 };
                            self.attacking = 16;
                            p.is_jumping = false;
                            p.is_spinning = false;
                            evs.push(Ev::Sfx("snd_rewrite_attack"));
                        }
                    }
                }
                // C -> Vessel Sense (Anomaly Scan: 4s survivor radar arrows + nearby survivor hallucination)
                if pr.c && self.cd_c <= 0 && self.rewrite_transform_t <= 0 {
                    self.cd_c = REWRITE_SCAN_COOLDOWN;
                    self.rewrite_scan_timer = REWRITE_SCAN_DURATION;
                    self.rewrite_special_t = 32;
                    evs.push(Ev::Sfx("snd_rewrite_scan"));
                    evs.push(Ev::RewriteScan { x: p.x, y: p.y });
                }
                // Tick Monochrome duration -> enters 20s cooldown on expiry
                if self.rewrite_bw_timer > 0 {
                    self.rewrite_bw_timer -= 1;
                    p.stats.max_hspeed = 9.8;
                    p.stats.acc = 0.056;
                    if self.rewrite_bw_timer == 0 {
                        self.rewrite_bw_cd = REWRITE_BW_COOLDOWN;
                        p.stats.max_hspeed = 9.0;
                        p.stats.acc = 0.050;
                    }
                } else {
                    Self::tick_down(&mut self.rewrite_bw_cd);
                    p.stats.max_hspeed = 9.0;
                    p.stats.acc = 0.050;
                }
                Self::tick_down(&mut self.rewrite_x_tap);
                Self::tick_down(&mut self.rewrite_transform_t);
                Self::tick_down(&mut self.rewrite_scan_timer);
                Self::tick_down(&mut self.rewrite_special_t);
                Self::tick_down(&mut self.cd_c);
                Self::tick_down(&mut self.attack_timer);
            }
        }
        lock
    }

    fn post_move(&mut self, _inp: &InputState) {
        let p = &mut self.p;
        match self.kind {
            Kind::Knux if self.attacking > 0 => {
                p.gspd = 0.0;
                p.xspd = p.facing * if p.is_grounded { 0.5 } else { 2.0 };
            }
            Kind::Sally if self.attacking > 0 => {
                p.xspd = p.facing * 5.0;
            }
            Kind::Chaos if self.attacking > 0 && self.invis <= 0 => {
                if !p.is_grounded {
                    // Shorter air dash (Karakter #8), braking cleanly at the end
                    if self.attacking > 2 {
                        p.xspd = self.dash_dir_x * 8.5;
                        if self.dash_dir_y != 0.0 {
                            p.yspd = self.dash_dir_y * 6.0;
                        }
                    } else {
                        p.xspd = self.dash_dir_x * 2.0;
                        p.yspd = self.dash_dir_y * 2.0;
                    }
                } else {
                    // Ground swipe slightly slows Chaos (Karakter #9)
                    p.xspd = (p.xspd * 0.90).clamp(-5.2, 5.2);
                    p.gspd = (p.gspd * 0.90).clamp(-5.2, 5.2);
                }
            }
            Kind::Exe | Kind::Exeller | Kind::Rewrite if self.attacking > 0 && self.invis <= 0 => {
                // Slight slowdown during EXE punch (Karakter #9)
                let cap = if self.kind == Kind::Rewrite && self.rewrite_bw_timer > 0 { 6.4 } else { 5.5 };
                p.xspd = (p.xspd * 0.90).clamp(-cap, cap);
                p.gspd = (p.gspd * 0.90).clamp(-cap, cap);
            }
            Kind::Exetior if self.attacking > 0 && !self.stomping => {
                p.xspd = (p.xspd * 0.90).clamp(-5.2, 5.2);
                p.gspd = (p.gspd * 0.90).clamp(-5.2, 5.2);
            }
            Kind::Amy if self.attacking > 0 => {
                p.gspd = 0.0;
                if p.is_grounded {
                    p.xspd = 0.0;
                }
            }
            Kind::Tails if self.flying => {
                p.yspd = self.fly_grv;
            }
            Kind::Cream if self.flying => {
                p.yspd = 1.0;
            }
            Kind::Knux if self.gliding => {
                p.xspd = self.glide_xspd;
                p.yspd = 1.0;
            }
            _ => {}
        }
    }

    /// Apply damage; returns true if it landed (not absorbed / invulnerable).
    pub fn damage(&mut self, amount: f32, from_dir: f32, evs: &mut Vec<Ev>) -> bool {
        if self.p.is_dead || self.hurt_inv > 0 {
            return false;
        }
        if self.is_shielded() {
            self.hurt_inv = 30;
            if self.kind == Kind::Sally {
                self.shield_t = 0;
                evs.push(Ev::Sfx("snd_sally_shieldbreak"));
                evs.push(Ev::Fx { sprite: "spr_shieldbreak", x: self.p.x, y: self.p.y - 8.0 });
            }
            return false;
        }
        self.hp -= amount;
        self.dmg_taken += amount as u32;
        self.hurt_inv = 120;
        self.flying = false;
        self.gliding = false;
        self.sliding = false;
        self.stomping = false;
        self.is_zipline = false;
        self.zipline_target = None;
        self.charge = 0;
        self.attacking = 0;
        self.active_emote = None;
        self.forced_run_timer = 0;
        evs.push(Ev::Fx { sprite: "spr_blood1", x: self.p.x, y: self.p.y - 6.0 });
        // Always zero rings on any damage without dropping scattered rings on the floor (item 12)
        if self.rings > 0 {
            self.rings = 0;
            self.reveal_timer = 360;
            evs.push(Ev::Sfx("snd_ringlose"));
        } else {
            self.reveal_timer = 240;
        }
        if self.hp > 0.0 {
            self.p.is_hurt = true;
            self.hurt_lock = 42;
            self.p.is_grounded = false;
            self.p.is_spinning = false;
            self.p.xspd = from_dir * 3.8;
            self.p.yspd = -3.4;
            evs.push(Ev::Sfx("snd_hurt"));
        }
        true
    }

    /// Exact original animation name + `image_speed` + clamp-last-frame flag (from `Draw_76.gml`).
    pub fn anim_info(&self) -> (&'static str, f32, bool) {
        let p = &self.p;
        if p.is_dead {
            return ("dead", if p.is_grounded { 0.5 } else { 0.0 }, true);
        }
        if self.stun > 0 {
            return if self.kind.is_exe() { ("shocked", 0.5, false) } else { ("hurt", 0.0, true) };
        }
        if p.is_hurt {
            return ("hurt", 0.0, true);
        }
        if self.kind == Kind::Rewrite && self.rewrite_transform_t > 0 {
            return ("transform", 1.25, true);
        }
        if self.kind == Kind::Rewrite && self.rewrite_special_t > 0 {
            return ("special", 1.15, true);
        }
        if self.is_zipline {
            return ("zipline", 0.5, false);
        }
        if self.kind == Kind::Tails && self.charge > 0 {
            return ("attack1", 0.35, false);
        }
        if self.kind == Kind::Egg && self.cd_a < 0 {
            return ("djump", 1.0, false);
        }
        if self.stomping {
            return ("stomp", 1.0, false);
        }
        if self.flying {
            return ("fly", 1.0, false);
        }
        if self.gliding {
            return ("glide", 0.0, false);
        }
        if self.attacking > 0 && !matches!(self.kind, Kind::Egg) {
            return match self.kind {
                Kind::Knux => (if p.is_grounded { "attack1" } else { "attack2" }, if p.is_grounded { 0.45 } else { 0.9 }, true),
                Kind::Sally => ("attack", 0.85, true),
                Kind::Amy => ("attack1", 0.45, true),
                Kind::Rewrite => (if p.is_grounded { "attack1" } else { "attack2" }, 1.35, true),
                _ => (if p.is_grounded { "attack1" } else { "attack2" }, 1.2, true),
            };
        }
        if self.rings_spawn > 1 {
            return ("srings", 1.0, false);
        }
        if self.sliding {
            return ("slide", 0.0, false);
        }
        if self.is_slime() {
            if !p.is_grounded {
                return if p.yspd < 0.0 { ("sjump", 1.3, true) } else { ("sfall", 0.0, true) };
            }
            return if p.gspd.abs() < 0.2 { ("sidle", 0.5, false) } else { ("swalk", 0.22 + (p.xspd.abs() / p.stats.max_hspeed) * 0.45, false) };
        }
        let invis = self.is_invisible();
        if !p.is_grounded {
            if p.is_jumping {
                // Item #12: Non-spin jumpers (Amy, Sally, Eggman) play jump ONCE (never loop!); spin-ball jumpers spin smoothly!
                return match self.kind {
                    Kind::Amy => ("jump", 1.1, true),
                    Kind::Sally => ("jump", if p.yspd > 0.0 { 1.0 } else { 0.0 }, true),
                    Kind::Egg => ("jump", 0.0, true),
                    Kind::Rewrite => ("jump", 0.65, false),
                    _ => {
                        let spd = (0.32 + p.xspd.abs() / 24.0).clamp(0.32, 0.72);
                        (if invis { "invis_jump" } else { "jump" }, spd, false)
                    }
                };
            }
            // Spring launches / non-curled arcs & falling use non-looping FALL (frame 0 rising, frame 1 falling, #12)
            let fall_spd = match self.kind {
                Kind::Rewrite => 0.55,
                Kind::Exe => 0.15,
                _ => 0.0,
            };
            return (if invis { "invis_fall" } else { "fall" }, fall_spd, true);
        }
        if p.is_spinning {
            return (if invis { "invis_jump" } else { "jump" }, (p.xspd.abs() / 12.0).clamp(0.35, 0.85), false);
        }
        if p.is_looking_down {
            return (if invis { "invis_lookdown" } else { "lookdown" }, 0.2, true);
        }
        if p.is_looking_up {
            return (if invis { "invis_lookup" } else { "lookup" }, 0.2, true);
        }
        let s = p.gspd.abs();
        if s < 0.15 {
            // Item #3: Exact original GameMaker emote playback speed (`1.0` for Survivors/Chaos, `0.8` for EXE/Exetior/Exeller)
            if let Some((eid, _)) = self.active_emote {
                let name = match eid {
                    1 => "emotion1",
                    2 => "emotion2",
                    _ => "emotion3",
                };
                let spd = match self.kind {
                    Kind::Rewrite => 1.15,
                    Kind::Exe | Kind::Exetior | Kind::Exeller => 0.8,
                    _ => 1.0,
                };
                return (name, spd, true);
            }
            // Rewrite uses his 6-frame eerie breathing/twitching idle; others keep calm standing pose
            let idle_spd = if self.kind == Kind::Rewrite { 1.0 } else { 0.0 };
            (if invis { "invis_idle" } else { "idle" }, idle_spd, false)
        } else if s < 4.8 {
            // Item #2: Calibrated walk animation speed matching actual horizontal movement
            let ratio = (p.xspd.abs() / p.stats.max_hspeed.max(1.0)).clamp(0.0, 1.0);
            // Same walk cadence for every character: all walk sprites play at
            // 30 fps in the manifest, scaled by how fast the actor moves.
            (if invis { "invis_walk" } else { "walk" }, (0.12 + ratio * 0.42).clamp(0.12, 0.65), false)
        } else {
            let ratio = (p.xspd.abs() / p.stats.max_hspeed.max(1.0)).clamp(0.0, 1.2);
            (if invis { "invis_run" } else { "run" }, (0.24 + ratio * 0.28).clamp(0.24, 0.65), false)
        }
    }

    pub fn anim(&self) -> &'static str {
        self.anim_info().0
    }
}

// ------------------------------------------------------------ Map Navigation Graph (#5)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavEdgeKind {
    Walk,
    Jump,
    Drop,
    Spring,
    Lift,
    Zipline,
    Ladder,
}

#[derive(Clone, Copy, Debug)]
pub struct NavEdge {
    pub to: u16,
    pub kind: NavEdgeKind,
}

#[derive(Clone, Debug)]
pub struct NavNode {
    pub x: f32,
    pub y: f32,
    pub edges: Vec<NavEdge>,
}

/// Per-map memorized navigation graph built directly from `CollisionWorld` floors,
/// platforms, springs, ladders, lifts, and ziplines so bots traverse every map intelligently (#5).
#[derive(Default, Clone, Debug)]
pub struct NavGraph {
    pub nodes: Vec<NavNode>,
}

impl NavGraph {
    pub fn build(
        world: &CollisionWorld,
        ziplines: &[((f32, f32), (f32, f32))],
        lifts: &[(f32, f32, f32)],
    ) -> Self {
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity(256);

        let is_hazard = |x: f32, y: f32| -> bool {
            for c in &world.colliders {
                if !c.flags.has(ColliderFlags::DAMAGE)
                    && !c.flags.has(ColliderFlags::SPIKE)
                    && !c.flags.has(ColliderFlags::ABYSS)
                {
                    continue;
                }
                if x + 10.0 >= c.world_min_x && x - 10.0 <= c.world_max_x && y + 18.0 >= c.world_min_y && y - 14.0 <= c.world_max_y {
                    return true;
                }
            }
            false
        };

        let try_push = |pts: &mut Vec<(f32, f32)>, x: f32, y: f32, min_sep: f32| {
            if x < 24.0 || x > world.room_width - 24.0 || y < 24.0 || y > world.room_height - 16.0 {
                return;
            }
            if is_hazard(x, y) {
                return;
            }
            let sep2 = min_sep * min_sep;
            if pts.iter().any(|&(px, py)| (px - x) * (px - x) + (py - y) * (py - y) < sep2) {
                return;
            }
            pts.push((x, y));
        };

        // 1. Guaranteed nodes at spawns, springs, lifts, and zipline endpoints
        for (sx, sy, _) in &world.spawns {
            try_push(&mut pts, *sx, *sy, 32.0);
        }
        for c in &world.colliders {
            if c.flags.has(ColliderFlags::SPRING) || c.flags.has(ColliderFlags::HD_SPRING) {
                try_push(&mut pts, c.x, c.y - 14.0, 28.0);
            } else if c.flags.has(ColliderFlags::LADDER) {
                let lx = (c.world_min_x + c.world_max_x) * 0.5;
                try_push(&mut pts, lx, c.world_max_y - 16.0, 28.0);
                try_push(&mut pts, lx, c.world_min_y - 16.0, 28.0);
            }
        }
        for &(st, en) in ziplines {
            try_push(&mut pts, st.0, st.1, 28.0);
            try_push(&mut pts, en.0, en.1, 28.0);
        }
        for &(lx, sy, ey) in lifts {
            try_push(&mut pts, lx, sy - 14.0, 28.0);
            try_push(&mut pts, lx, ey - 18.0, 28.0);
        }

        // Keep all landmark nodes (spawns, springs, ladders, ziplines, lifts) first, then sample floor nodes evenly up to 380
        let landmark_count = pts.len();
        // 2. Sample walkable surfaces across every FLOOR and JUMPTROUGH collider in the room
        let step_x = ((world.room_width / 46.0).clamp(64.0, 110.0)).round();
        let mut x = 48.0f32;
        while x < world.room_width - 32.0 {
            for c in &world.colliders {
                if !c.flags.has(ColliderFlags::FLOOR) && !c.flags.has(ColliderFlags::JUMPTROUGH) {
                    continue;
                }
                if x < c.world_min_x + 12.0 || x > c.world_max_x - 12.0 {
                    continue;
                }
                let surface_y = c.world_min_y;
                let ny = surface_y - 18.0;
                // Require clear headroom above the surface
                if world.position_meeting_flag(x, ny - 10.0, ColliderFlags::FLOOR).is_some() {
                    continue;
                }
                try_push(&mut pts, x, ny, 56.0);
            }
            x += step_x;
        }

        // Cap total nodes at 380 while ALWAYS preserving all landmark nodes
        if pts.len() > 380 {
            let mut trimmed = Vec::with_capacity(380);
            let keep_lm = landmark_count.min(180);
            trimmed.extend_from_slice(&pts[..keep_lm]);
            let rem_slots = 380usize.saturating_sub(trimmed.len()).max(1);
            let rest = &pts[keep_lm..];
            let step = (rest.len() as f32 / rem_slots as f32).max(1.0);
            let mut fidx = 0.0f32;
            while (fidx as usize) < rest.len() && trimmed.len() < 380 {
                trimmed.push(rest[fidx as usize]);
                fidx += step;
            }
            pts = trimmed;
        }

        let mut nodes: Vec<NavNode> = pts.into_iter().map(|(x, y)| NavNode { x, y, edges: Vec::new() }).collect();
        let n = nodes.len();

        // 3. Connect directed edges (Walk, Jump, Drop) with generous reach so multi-floor chains stay connected
        for i in 0..n {
            let (ax, ay) = (nodes[i].x, nodes[i].y);
            for j in 0..n {
                if i == j {
                    continue;
                }
                let (bx, by) = (nodes[j].x, nodes[j].y);
                let dx = bx - ax;
                let dy = by - ay;
                let adx = dx.abs();
                if adx <= 165.0 && dy.abs() <= 44.0 {
                    let mx = (ax + bx) * 0.5;
                    let my = (ay + by) * 0.5;
                    if world.position_meeting_flag(mx, my - 6.0, ColliderFlags::FLOOR).is_none() {
                        nodes[i].edges.push(NavEdge { to: j as u16, kind: NavEdgeKind::Walk });
                    }
                } else if adx <= 170.0 && (-145.0..-20.0).contains(&dy) {
                    let mx = (ax + bx) * 0.5;
                    let my = by - 8.0;
                    if world.position_meeting_flag(mx, my, ColliderFlags::FLOOR).is_none() {
                        nodes[i].edges.push(NavEdge { to: j as u16, kind: NavEdgeKind::Jump });
                    }
                } else if adx <= 210.0 && (28.0..=380.0).contains(&dy) {
                    let mx = (ax + bx) * 0.5;
                    if world.position_meeting_flag(mx, ay, ColliderFlags::FLOOR).is_none() {
                        nodes[i].edges.push(NavEdge { to: j as u16, kind: NavEdgeKind::Drop });
                    }
                }
            }
        }

        let nearest_idx = |nodes: &[NavNode], x: f32, y: f32, max_d: f32| -> Option<usize> {
            let mut best: Option<(usize, f32)> = None;
            let max_d2 = max_d * max_d;
            for (i, nd) in nodes.iter().enumerate() {
                let d2 = (nd.x - x) * (nd.x - x) + (nd.y - y) * (nd.y - y);
                if d2 <= max_d2 && best.map(|b| d2 < b.1).unwrap_or(true) {
                    best = Some((i, d2));
                }
            }
            best.map(|b| b.0)
        };

        // 4. Add Spring, Lift, Zipline, and Ladder shortcuts
        for c in &world.colliders {
            if c.flags.has(ColliderFlags::SPRING) || c.flags.has(ColliderFlags::HD_SPRING) {
                if let Some(src) = nearest_idx(&nodes, c.x, c.y - 14.0, 72.0) {
                    let apex_x = c.x + c.spring_xdir * 26.0;
                    let apex_y = c.y + c.spring_ydir * 26.0;
                    let targets: Vec<u16> = (0..nodes.len())
                        .filter(|&j| {
                            j != src
                                && nodes[j].y < c.y - 60.0
                                && nodes[j].y >= apex_y - 120.0
                                && (nodes[j].x - apex_x).abs() < 260.0
                        })
                        .map(|j| j as u16)
                        .collect();
                    for to in targets {
                        nodes[src].edges.push(NavEdge { to, kind: NavEdgeKind::Spring });
                    }
                }
            } else if c.flags.has(ColliderFlags::LADDER) {
                let lx = (c.world_min_x + c.world_max_x) * 0.5;
                if let (Some(bot), Some(top)) = (
                    nearest_idx(&nodes, lx, c.world_max_y - 16.0, 64.0),
                    nearest_idx(&nodes, lx, c.world_min_y - 16.0, 64.0),
                ) {
                    if bot != top {
                        nodes[bot].edges.push(NavEdge { to: top as u16, kind: NavEdgeKind::Ladder });
                        nodes[top].edges.push(NavEdge { to: bot as u16, kind: NavEdgeKind::Drop });
                    }
                }
            }
        }
        for &(st, en) in ziplines {
            if let (Some(a), Some(b)) = (nearest_idx(&nodes, st.0, st.1, 72.0), nearest_idx(&nodes, en.0, en.1, 72.0)) {
                if a != b {
                    nodes[a].edges.push(NavEdge { to: b as u16, kind: NavEdgeKind::Zipline });
                    nodes[b].edges.push(NavEdge { to: a as u16, kind: NavEdgeKind::Zipline });
                }
            }
        }
        for &(lx, sy, ey) in lifts {
            if let (Some(a), Some(b)) = (nearest_idx(&nodes, lx, sy - 14.0, 72.0), nearest_idx(&nodes, lx, ey - 18.0, 96.0)) {
                if a != b {
                    nodes[a].edges.push(NavEdge { to: b as u16, kind: NavEdgeKind::Lift });
                }
            }
        }

        Self { nodes }
    }

    pub fn nearest_node(&self, x: f32, y: f32) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, nd) in self.nodes.iter().enumerate() {
            let dx = nd.x - x;
            let dy = (nd.y - y) * 1.45;
            let d2 = dx * dx + dy * dy;
            if best.map(|b| d2 < b.1).unwrap_or(true) {
                best = Some((i, d2));
            }
        }
        best.map(|b| b.0)
    }

    /// BFS shortest path returning immediate next waypoint `(x, y, edge_kind)` toward `(gx, gy)`.
    pub fn next_step(&self, fx: f32, fy: f32, gx: f32, gy: f32) -> Option<(f32, f32, NavEdgeKind)> {
        self.next_step_avoiding(fx, fy, gx, gy, &[])
    }

    /// Like `next_step`, but never routes through the node nearest `avoid`
    /// (a waypoint the bot kept failing to reach).
    pub fn next_step_avoiding(&self, fx: f32, fy: f32, gx: f32, gy: f32, avoid: &[(f32, f32)]) -> Option<(f32, f32, NavEdgeKind)> {
        let n = self.nodes.len();
        if n == 0 {
            return None;
        }
        let start = self.nearest_node(fx, fy)?;
        let goal = self.nearest_node(gx, gy)?;
        if start == goal {
            return Some((gx, gy, NavEdgeKind::Walk));
        }
        let mut prev = vec![u16::MAX; n];
        let mut edge_used = vec![NavEdgeKind::Walk; n];
        let mut queue = std::collections::VecDeque::with_capacity(64);
        prev[start] = start as u16;
        queue.push_back(start);
        for &(ax, ay) in avoid {
            if let Some(bad) = self.nearest_node(ax, ay) {
                if bad != start && bad != goal {
                    // Mark as visited so the search goes round it.
                    prev[bad] = start as u16;
                }
            }
        }

        let mut best_closest = start;
        let mut best_dist2 = {
            let nd = &self.nodes[start];
            (nd.x - gx).powi(2) + (nd.y - gy).powi(2)
        };
        let mut found = false;

        while let Some(u) = queue.pop_front() {
            if u == goal {
                found = true;
                break;
            }
            for e in &self.nodes[u].edges {
                let v = e.to as usize;
                if prev[v] == u16::MAX {
                    prev[v] = u as u16;
                    edge_used[v] = e.kind;
                    let nd = &self.nodes[v];
                    let d2 = (nd.x - gx).powi(2) + (nd.y - gy).powi(2);
                    if d2 < best_dist2 {
                        best_dist2 = d2;
                        best_closest = v;
                    }
                    queue.push_back(v);
                }
            }
        }
        let mut cur = if found { goal } else { best_closest };
        if cur == start {
            return None;
        }
        while prev[cur] as usize != start && prev[cur] != u16::MAX {
            cur = prev[cur] as usize;
        }
        let nd = &self.nodes[cur];
        Some((nd.x, nd.y, edge_used[cur]))
    }

    /// Pick a well-spaced map node far away from `(threat_x, threat_y)` for Survivor fleeing (#5).
    pub fn flee_goal(&self, fx: f32, fy: f32, threat_x: f32, threat_y: f32, rng: &mut Rng) -> Option<Target> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best: Option<(Target, f32)> = None;
        let count = self.nodes.len().min(18);
        for _ in 0..count {
            let idx = rng.range(self.nodes.len() as u32) as usize;
            let nd = &self.nodes[idx];
            let d_threat = (nd.x - threat_x).hypot(nd.y - threat_y);
            let d_self = (nd.x - fx).hypot(nd.y - fy);
            let score = d_threat - d_self * 0.20 + (nd.y - threat_y).abs() * 0.40;
            if best.map(|b| score > b.1).unwrap_or(true) {
                best = Some((Target { x: nd.x, y: nd.y }, score));
            }
        }
        best.map(|b| b.0)
    }

    /// Pick a distant exploration/patrol node across the map so bots roam everywhere (#5).
    pub fn patrol_goal(&self, fx: f32, fy: f32, rng: &mut Rng) -> Option<Target> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best: Option<(Target, f32)> = None;
        for _ in 0..10 {
            let idx = rng.range(self.nodes.len() as u32) as usize;
            let nd = &self.nodes[idx];
            let d = (nd.x - fx).hypot(nd.y - fy);
            if d > 280.0 && best.map(|b| d > b.1).unwrap_or(true) {
                best = Some((Target { x: nd.x, y: nd.y }, d));
            }
        }
        best.map(|b| b.0).or_else(|| {
            let nd = &self.nodes[rng.range(self.nodes.len() as u32) as usize];
            Some(Target { x: nd.x, y: nd.y })
        })
    }
}

// -------------------------------------------------------------------- AI

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub x: f32,
    pub y: f32,
}

#[derive(Default)]
pub struct Ai {
    pub stuck: u32,
    pub stuck_jumps: u8,
    pub last_x: f32,
    pub prog_x: f32,
    pub prog_y: f32,
    pub prog_ticks: u16,
    pub think: u32,
    pub dir: f32,
    pub jump_cd: u16,
    pub turn_cd: u16,
    /// Memorized map navigation waypoint `(x, y, edge_kind)` refreshed via BFS (#5)
    pub nav_wp: Option<(f32, f32, NavEdgeKind)>,
    pub nav_cd: u16,
    /// Persistent roam/flee goal so bots traverse the whole map instead of oscillating (#5)
    pub roam_goal: Option<Target>,
    pub roam_timer: u16,
    /// Hiding spot `(x, y)` that an EXE witnessed a survivor enter
    pub witnessed_hide: Option<(f32, f32)>,
    /// Countdown while EXE stands at witnessed hiding spot and taunts with emote
    pub taunt_timer: u16,
    /// Cooldown after taunting so EXE moves on to hunt other survivors
    pub ignore_hide_cd: u16,
    /// Closest the bot has come to its goal (and where that goal was), and ticks since that last improved.
    pub goal_best: f32,
    pub goal_ref: (f32, f32),
    pub goal_stall: u16,
    /// Waypoints the bot couldn't get past; routes avoid them until each timer runs out.
    pub avoid_wps: [(f32, f32, u16); 3],
    /// Times the bot rerouted without reaching the same goal; after two it picks
    /// another target for a while (`give_up` and its timer).
    pub goal_fails: u8,
    pub give_up: Option<(f32, f32)>,
    pub give_up_timer: u16,
}

impl Ai {
    fn tick_cds(&mut self) {
        if self.jump_cd > 0 { self.jump_cd -= 1; }
        if self.turn_cd > 0 { self.turn_cd -= 1; }
        if self.ignore_hide_cd > 0 { self.ignore_hide_cd -= 1; }
        if self.nav_cd > 0 { self.nav_cd -= 1; }
        if self.roam_timer > 0 { self.roam_timer -= 1; }
        for a in self.avoid_wps.iter_mut() {
            if a.2 > 0 { a.2 -= 1; }
        }
        if self.give_up_timer > 0 {
            self.give_up_timer -= 1;
            if self.give_up_timer == 0 { self.give_up = None; }
        }
    }

    /// Returns true if moving in `dir` (-1/+1) leads into a pit/cliff with no floor below within 160px.
    fn pit_ahead(world: &CollisionWorld, x: f32, y: f32, dir: f32) -> bool {
        let tx = x + dir * 28.0;
        if tx < 16.0 || tx > world.room_width - 16.0 {
            return true;
        }
        let mut sy = y;
        while sy <= y + 160.0 {
            if world.position_meeting_flag(tx, sy, ColliderFlags::FLOOR).is_some()
                || world.position_meeting_flag(tx, sy, ColliderFlags::JUMPTROUGH).is_some()
            {
                return false;
            }
            sy += 16.0;
        }
        true
    }

    /// Returns true if a solid vertical wall blocks movement immediately ahead in `dir`.
    fn wall_ahead(world: &CollisionWorld, x: f32, y: f32, dir: f32) -> bool {
        let tx = x + dir * 18.0;
        let low = world.position_meeting_flag(tx, y - 4.0, ColliderFlags::FLOOR).is_some();
        let high = world.position_meeting_flag(tx, y - 20.0, ColliderFlags::FLOOR).is_some();
        low && high
    }

    /// Returns true if lava (`DAMAGE`), spikes (`SPIKE`), or acid (`ABYSS`) lie immediately ahead in `dir`.
    fn hazard_ahead(world: &CollisionWorld, x: f32, y: f32, dir: f32) -> bool {
        let (x0, x1) = if dir > 0.0 { (x + 6.0, x + 44.0) } else { (x - 44.0, x - 6.0) };
        let (y0, y1) = (y - 14.0, y + 32.0);
        for c in &world.colliders {
            if !c.flags.has(ColliderFlags::DAMAGE)
                && !c.flags.has(ColliderFlags::SPIKE)
                && !c.flags.has(ColliderFlags::ABYSS)
            {
                continue;
            }
            if x1 >= c.world_min_x && x0 <= c.world_max_x && y1 >= c.world_min_y && y0 <= c.world_max_y {
                return true;
            }
        }
        false
    }

    /// Returns true if there is safe landing floor ~76px ahead to jump across a gap/hazard.
    fn can_jump_across(world: &CollisionWorld, x: f32, y: f32, dir: f32) -> bool {
        let tx = x + dir * 76.0;
        if tx < 20.0 || tx > world.room_width - 20.0 {
            return false;
        }
        if Self::hazard_ahead(world, tx - dir * 12.0, y, dir) {
            return false;
        }
        let mut sy = y - 24.0;
        while sy <= y + 90.0 {
            if world.position_meeting_flag(tx, sy, ColliderFlags::FLOOR).is_some()
                || world.position_meeting_flag(tx, sy, ColliderFlags::JUMPTROUGH).is_some()
            {
                return true;
            }
            sy += 14.0;
        }
        false
    }

    /// Finds a nearby spring (off-cooldown for THIS actor) within 480px horizontally to reach higher platforms.
    fn nearest_spring_dir(world: &CollisionWorld, me: &Actor) -> Option<f32> {
        let mut best: Option<(f32, f32)> = None;
        for (idx, c) in world.colliders.iter().enumerate() {
            if (!c.flags.has(ColliderFlags::SPRING) && !c.flags.has(ColliderFlags::HD_SPRING))
                || me.spring_on_cd(idx)
            {
                continue;
            }
            let dx = c.x - me.p.x;
            let dy = (c.y - me.p.y).abs();
            if dx.abs() < 480.0 && dy < 120.0 {
                let d = dx.abs();
                if best.map(|b| d < b.0).unwrap_or(true) {
                    best = Some((d, if dx.abs() > 4.0 { dx.signum() } else { 0.0 }));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Resolve immediate movement `(dir, want_jump, climb_up, allow_drop)` toward a distant goal using `NavGraph`.
    fn steer_toward(&mut self, me: &Actor, goal: Target, nav: &NavGraph, world: &CollisionWorld) -> (f32, bool, bool, bool) {
        let dx_direct = goal.x - me.p.x;
        let dy_direct = goal.y - me.p.y;
        // Close & same elevation -> direct sprint!
        if dx_direct.abs() < 160.0 && dy_direct.abs() < 56.0 {
            let dir = if dx_direct.abs() > 8.0 { dx_direct.signum() } else { 0.0 };
            let jump = dy_direct < -28.0 || (dir != 0.0 && Self::wall_ahead(world, me.p.x, me.p.y, dir));
            return (dir, jump, false, dy_direct > 36.0);
        }
        // Recompute BFS path every 14 ticks or when reached current waypoint
        let reached_wp = self
            .nav_wp
            .map(|(wx, wy, _)| (wx - me.p.x).hypot(wy - me.p.y) < 42.0)
            .unwrap_or(true);
        // A bot can move all the time without getting any closer (a drop that isn't
        // really open, a ledge it can't make, two waypoints it bounces between):
        // after 4 s with no progress toward the goal, route round the waypoint it
        // is on for 10 s. Up to three such waypoints at once.
        let goal_d = dx_direct.hypot(dy_direct);
        if (goal.x - self.goal_ref.0).hypot(goal.y - self.goal_ref.1) > 120.0 || goal_d + 24.0 < self.goal_best {
            if (goal.x - self.goal_ref.0).hypot(goal.y - self.goal_ref.1) > 120.0 {
                self.goal_fails = 0;
            }
            self.goal_ref = (goal.x, goal.y);
            self.goal_best = goal_d;
            self.goal_stall = 0;
        } else {
            self.goal_stall = self.goal_stall.saturating_add(1);
            if self.goal_stall >= 240 {
                if let Some((wx, wy, _)) = self.nav_wp {
                    let slot = self.avoid_wps.iter().position(|a| a.2 == 0).unwrap_or(0);
                    self.avoid_wps[slot] = (wx, wy, 600);
                }
                self.goal_stall = 0;
                self.goal_best = goal_d;
                self.nav_cd = 0;
                self.goal_fails = self.goal_fails.saturating_add(1);
                if self.goal_fails >= 2 {
                    self.give_up = Some((goal.x, goal.y));
                    self.give_up_timer = 900;
                    self.goal_fails = 0;
                }
            }
        }
        if self.nav_cd == 0 || reached_wp {
            let mut avoid = [(0.0f32, 0.0f32); 3];
            let mut na = 0;
            for a in self.avoid_wps.iter() {
                if a.2 > 0 {
                    avoid[na] = (a.0, a.1);
                    na += 1;
                }
            }
            self.nav_wp = nav.next_step_avoiding(me.p.x, me.p.y, goal.x, goal.y, &avoid[..na]);
            self.nav_cd = 14;
        }
        if let Some((wx, wy, kind)) = self.nav_wp {
            let dx = wx - me.p.x;
            let dy = wy - me.p.y;
            let dir = if dx.abs() > 6.0 { dx.signum() } else if dx_direct.abs() > 10.0 { dx_direct.signum() } else { self.dir };
            let want_jump = matches!(kind, NavEdgeKind::Jump)
                || (dy < -32.0 && dx.abs() < 130.0)
                || (dir != 0.0 && Self::wall_ahead(world, me.p.x, me.p.y, dir));
            let climb_up = matches!(kind, NavEdgeKind::Ladder) && dy < -12.0;
            let allow_drop = matches!(kind, NavEdgeKind::Drop) || dy_direct > 56.0;
            return (dir, want_jump, climb_up, allow_drop);
        }
        // Fallback if nav graph is empty
        let dir = if dy_direct < -70.0 {
            Self::nearest_spring_dir(world, me).unwrap_or_else(|| if dx_direct.abs() > 10.0 { dx_direct.signum() } else { self.dir })
        } else if dx_direct.abs() > 10.0 {
            dx_direct.signum()
        } else {
            self.dir
        };
        let want_jump = (dy_direct < -40.0 && dx_direct.abs() < 130.0) || (dir != 0.0 && Self::wall_ahead(world, me.p.x, me.p.y, dir));
        (dir, want_jump, false, dy_direct > 56.0)
    }

    pub fn exe(&mut self, me: &Actor, target: Option<Target>, diff: Difficulty, world: &CollisionWorld, rng: &mut Rng) -> (InputState, Pressed) {
        self.exe_nav(me, target, diff, world, &NavGraph::default(), rng)
    }

    /// Smart Map-Aware Hunter AI (EXE): memorizes every map's floors/platforms/springs/lifts/ziplines via `NavGraph`,
    /// actively patrols the whole map to search for survivors, relentlessly chases & cuts off targets (#5).
    pub fn exe_nav(
        &mut self,
        me: &Actor,
        target: Option<Target>,
        diff: Difficulty,
        world: &CollisionWorld,
        nav: &NavGraph,
        rng: &mut Rng,
    ) -> (InputState, Pressed) {
        self.tick_cds();
        let mut inp = InputState::default();
        let mut pr = Pressed::default();

        // Hiding Witness Taunt phase: pause at hiding spot ~1.5s, then move on to other survivors
        if self.taunt_timer > 0 {
            self.taunt_timer -= 1;
            if self.taunt_timer == 0 {
                self.witnessed_hide = None;
                self.ignore_hide_cd = 240;
            }
            return (inp, pr);
        }
        if let Some((hx, hy)) = self.witnessed_hide {
            let dx = hx - me.p.x;
            let dy = hy - me.p.y;
            if dx.abs() < 34.0 && dy.abs() < 42.0 {
                self.taunt_timer = 90;
                return (inp, pr);
            }
            let (want_dir, want_jump, climb_up, _allow_drop) = self.steer_toward(me, Target { x: hx, y: hy }, nav, world);
            inp.up = climb_up;
            inp.right = want_dir > 0.0;
            inp.left = want_dir < 0.0;
            self.smart_move_and_jump(me, &mut inp, &mut pr, want_jump, world, nav, rng);
            return (inp, pr);
        }

        // Choose pursuit target or a distant map patrol node so EXE NEVER camps in one spot (#5)
        let goal = match target {
            Some(t) => t,
            None => {
                let reached_roam = self
                    .roam_goal
                    .map(|g| (g.x - me.p.x).hypot(g.y - me.p.y) < 64.0)
                    .unwrap_or(true);
                if reached_roam || self.roam_timer == 0 {
                    self.roam_goal = nav.patrol_goal(me.p.x, me.p.y, rng);
                    self.roam_timer = 220;
                }
                match self.roam_goal {
                    Some(g) => g,
                    None => {
                        self.think += 1;
                        if self.dir == 0.0 || self.think % 200 == 0 {
                            self.dir = if rng.range(2) == 0 { -1.0 } else { 1.0 };
                        }
                        Target { x: (me.p.x + self.dir * 300.0).clamp(32.0, world.room_width - 32.0), y: me.p.y }
                    }
                }
            }
        };

        let (mut want_dir, mut want_jump, climb_up, allow_drop) = if self.turn_cd > 0 && self.dir != 0.0 {
            (self.dir, false, false, false)
        } else {
            self.steer_toward(me, goal, nav, world)
        };
        if want_dir != 0.0 && me.p.is_grounded {
            let pit = Self::pit_ahead(world, me.p.x, me.p.y, want_dir);
            let haz = Self::hazard_ahead(world, me.p.x, me.p.y, want_dir);
            if haz {
                if Self::can_jump_across(world, me.p.x, me.p.y, want_dir) {
                    want_jump = true;
                } else {
                    want_dir = -want_dir;
                    self.dir = want_dir;
                    self.turn_cd = 32;
                    self.nav_wp = None;
                }
            } else if pit && !allow_drop {
                if Self::can_jump_across(world, me.p.x, me.p.y, want_dir) {
                    want_jump = true;
                } else {
                    want_dir = -want_dir;
                    self.dir = want_dir;
                    self.turn_cd = 32;
                    self.nav_wp = None;
                }
            }
        }
        if want_dir != 0.0 {
            self.dir = want_dir;
        }
        inp.up = climb_up;
        inp.right = want_dir > 0.0;
        inp.left = want_dir < 0.0;
        self.smart_move_and_jump(me, &mut inp, &mut pr, want_jump, world, nav, rng);

        if let Some(t) = target {
            let dx = t.x - me.p.x;
            let dy = t.y - me.p.y;
            let (atk_range, atk_chance, sp_chance) = match diff {
                Difficulty::Easy => (52.0, 10, 200),
                Difficulty::Medium => (64.0, 4, 100),
                Difficulty::Hard => (74.0, 2, 60),
                Difficulty::Madness => (84.0, 1, 32),
            };
            let near = dx.abs() < atk_range && dy.abs() < 40.0;
            if near && me.attack_timer <= 0 && me.invis <= 0 && rng.range(atk_chance) == 0 {
                pr.b = true;
                inp.action = true;
                inp.action_pressed = true;
                if me.kind == Kind::Exetior && !me.p.is_grounded && dy > 20.0 {
                    inp.down = true;
                }
            }
            match me.kind {
                Kind::Exe | Kind::Chaos => {
                    if me.invis <= EXE_INVIS_RECHARGE && dx.abs() > 175.0 && rng.range(sp_chance) == 0 {
                        pr.c = true;
                    }
                    if me.invis > 0 && near {
                        pr.c = true;
                    }
                }
                Kind::Exetior | Kind::Exeller => {
                    if dx.abs() < 180.0 && rng.range(sp_chance) == 0 {
                        pr.c = true;
                    }
                }
                Kind::Rewrite => {
                    if me.cd_c <= 0 && dx.abs() > 100.0 && dx.abs() < 480.0 && rng.range(sp_chance) == 0 {
                        pr.c = true;
                    }
                    if me.rewrite_bw_timer <= 0 && me.rewrite_bw_cd <= 0 && dx.abs() < 280.0 {
                        if me.rewrite_x_tap > 0 || rng.range(sp_chance * 2) == 0 {
                            pr.b = true;
                        }
                    }
                }
                _ => {}
            }
        }
        (inp, pr)
    }

    pub fn survivor(&mut self, me: &Actor, threat: Option<Target>, ring: Option<Target>, diff: Difficulty, world: &CollisionWorld, rng: &mut Rng) -> (InputState, Pressed) {
        self.survivor_nav(me, threat, ring, diff, world, &NavGraph::default(), rng)
    }

    /// Smart Map-Aware Survivor AI: uses memorized `NavGraph` to flee across platforms/springs/ziplines
    /// away from the EXE, sprints straight to Escape Ring when open, collects shards/rings, and explores the whole map!
    pub fn survivor_nav(
        &mut self,
        me: &Actor,
        threat: Option<Target>,
        ring: Option<Target>,
        diff: Difficulty,
        world: &CollisionWorld,
        nav: &NavGraph,
        rng: &mut Rng,
    ) -> (InputState, Pressed) {
        self.tick_cds();
        let mut inp = InputState::default();
        let mut pr = Pressed::default();
        let (flee_dist, ab_chance) = match diff {
            Difficulty::Easy => (250.0, 44),
            Difficulty::Medium => (320.0, 20),
            Difficulty::Hard => (390.0, 10),
            Difficulty::Madness => (460.0, 6),
        };

        // AI Tails: hold laser up to ~115 ticks then release so bot Tails fires cleanly (#6)
        if me.kind == Kind::Tails && me.charge > 0 {
            if me.charge < 115 {
                inp.action = true;
            }
            if let Some(t) = threat {
                if t.x < me.p.x { inp.left = true; } else { inp.right = true; }
            }
            return (inp, pr);
        }

        let mut active_goal: Option<Target> = None;
        if let Some(t) = threat {
            let dx = t.x - me.p.x;
            let dy = t.y - me.p.y;
            let dist = dx.hypot(dy);
            // If Escape Ring / objective is closer than the EXE or EXE isn't breathing down our neck, rush objective!
            let rush_ring = ring
                .map(|r| {
                    let dr = (r.x - me.p.x).hypot(r.y - me.p.y);
                    dr < 420.0 && dist > 135.0
                })
                .unwrap_or(false);
            if dist < flee_dist && !rush_ring {
                let bad_roam = self
                    .roam_goal
                    .map(|g| (g.x - t.x).hypot(g.y - t.y) < 220.0 || (g.x - me.p.x).hypot(g.y - me.p.y) < 52.0)
                    .unwrap_or(true);
                if bad_roam || self.roam_timer == 0 {
                    self.roam_goal = nav.flee_goal(me.p.x, me.p.y, t.x, t.y, rng);
                    self.roam_timer = 100;
                }
                active_goal = self.roam_goal.or_else(|| {
                    let away = if dx.abs() > 2.0 { -dx.signum() } else if self.dir != 0.0 { self.dir } else { 1.0 };
                    Some(Target { x: (me.p.x + away * 320.0).clamp(40.0, world.room_width - 40.0), y: me.p.y })
                });
            }
            // Defensive / stun abilities whenever EXE is close (even while rushing Escape Ring!)
            if dist < flee_dist {
                match me.kind {
                    Kind::Tails => {
                        if dx.abs() > 55.0 && dx.abs() < 210.0 && dy.abs() < 38.0 && rng.range(ab_chance) == 0 {
                            pr.b = true;
                            inp.action = true;
                            inp.action_pressed = true;
                        }
                        if dx.abs() < 95.0 && !me.p.is_grounded && rng.range(ab_chance) == 0 {
                            pr.a = true;
                        }
                    }
                    Kind::Knux => {
                        if dx.abs() < 68.0 && dy.abs() < 36.0 && rng.range(ab_chance) == 0 {
                            pr.b = true;
                        }
                    }
                    Kind::Egg => {
                        if dx.abs() < 74.0 && dy.abs() < 42.0 && rng.range(ab_chance) == 0 {
                            pr.b = true;
                        } else if dx.abs() < 140.0 && me.p.is_grounded && rng.range(ab_chance * 2) == 0 {
                            inp.down = true;
                            pr.c = true;
                        }
                    }
                    Kind::Amy => {
                        if dx.abs() < 68.0 && dy.abs() < 36.0 && rng.range(ab_chance) == 0 {
                            pr.b = true;
                        } else if dx.abs() < 95.0 && me.p.is_grounded && rng.range(ab_chance * 2) == 0 {
                            inp.down = true;
                            pr.a = true;
                        }
                    }
                    Kind::Cream => {
                        if dx.abs() < 175.0 && rng.range(ab_chance) == 0 {
                            pr.b = true;
                        }
                    }
                    Kind::Sally => {
                        if dx.abs() < 96.0 && rng.range(ab_chance) == 0 {
                            pr.c = true;
                        } else if dx.abs() < 68.0 && !me.p.is_grounded && rng.range(ab_chance) == 0 {
                            pr.b = true;
                        }
                    }
                    _ => {}
                }
            } else if me.kind == Kind::Cream && me.hp < 80.0 && me.p.is_grounded && rng.range(ab_chance * 3) == 0 {
                pr.c = true;
            }
        }

        // If safe from EXE (or rushing ring): pursue Escape Ring / Shards / Rings, else actively roam across the entire map (#5)
        if active_goal.is_none() {
            if let Some(r) = ring {
                active_goal = Some(r);
            } else {
                let reached_roam = self
                    .roam_goal
                    .map(|g| (g.x - me.p.x).hypot(g.y - me.p.y) < 64.0)
                    .unwrap_or(true);
                if reached_roam || self.roam_timer == 0 {
                    self.roam_goal = nav.patrol_goal(me.p.x, me.p.y, rng);
                    self.roam_timer = 210;
                }
                active_goal = self.roam_goal;
            }
        }

        let (mut want_dir, mut want_jump, climb_up, allow_drop) = if self.turn_cd > 0 && self.dir != 0.0 {
            (self.dir, false, false, false)
        } else if let Some(g) = active_goal {
            self.steer_toward(me, g, nav, world)
        } else {
            self.think += 1;
            if self.dir == 0.0 || self.think % 220 == 0 {
                self.dir = if rng.range(2) == 0 { -1.0 } else { 1.0 };
            }
            (self.dir, false, false, false)
        };

        // Pit / hazard safety: allow intentional Drop edges while avoiding hazards & abyss pits!
        if want_dir != 0.0 && me.p.is_grounded {
            if Self::wall_ahead(world, me.p.x, me.p.y, want_dir) {
                want_jump = true;
            }
            let pit = Self::pit_ahead(world, me.p.x, me.p.y, want_dir);
            let haz = Self::hazard_ahead(world, me.p.x, me.p.y, want_dir);
            if haz {
                if self.jump_cd == 0 && Self::can_jump_across(world, me.p.x, me.p.y, want_dir) {
                    want_jump = true;
                } else {
                    want_dir = -want_dir;
                    self.dir = want_dir;
                    self.turn_cd = 34;
                    self.nav_wp = None;
                }
            } else if pit && !allow_drop {
                if self.jump_cd == 0 && Self::can_jump_across(world, me.p.x, me.p.y, want_dir) {
                    want_jump = true;
                } else {
                    want_dir = -want_dir;
                    self.dir = want_dir;
                    self.turn_cd = 34;
                    self.nav_wp = None;
                }
            }
        }

        if want_dir != 0.0 {
            self.dir = want_dir;
        }
        inp.up = climb_up;
        inp.right = want_dir > 0.0;
        inp.left = want_dir < 0.0;
        self.smart_move_and_jump(me, &mut inp, &mut pr, want_jump, world, nav, rng);
        if !me.p.is_grounded && me.p.yspd > 2.2 && rng.range(ab_chance * 2) == 0 {
            pr.a = true;
        }
        (inp, pr)
    }

    /// Map-Master dynamic trap avoidance: makes bots jump over or steer around active electric cables,
    /// erupting lava geysers, turtle fireballs, Exetior Black Rings, and Eggman traps!
    pub fn dodge_dynamic_hazards(
        &mut self,
        me: &Actor,
        inp: &mut InputState,
        pr: &mut Pressed,
        dyn_hazards: &[(f32, f32, f32)],
    ) {
        let travel = if inp.right { 1.0 } else if inp.left { -1.0 } else { me.p.facing };
        for &(hx, hy, hr) in dyn_hazards {
            let dx = hx - me.p.x;
            let dy = (hy - me.p.y).abs();
            if dy > hr + 24.0 {
                continue;
            }
            // Hazard directly ahead in travel path -> jump cleanly over it if grounded, else veer away!
            if dx * travel > 0.0 && dx.abs() < hr + 48.0 {
                if me.p.is_grounded && self.jump_cd == 0 {
                    inp.jump = true;
                    inp.jump_pressed = true;
                    pr.a = true;
                    self.jump_cd = 16;
                } else if dx.abs() < hr + 16.0 {
                    inp.left = travel > 0.0;
                    inp.right = travel < 0.0;
                    self.dir = -travel;
                    self.turn_cd = 24;
                }
                break;
            }
        }
    }

    fn smart_move_and_jump(
        &mut self,
        me: &Actor,
        inp: &mut InputState,
        pr: &mut Pressed,
        want_jump: bool,
        world: &CollisionWorld,
        nav: &NavGraph,
        rng: &mut Rng,
    ) {
        // Macro-progress watchdog: if bot hasn't displaced >22px in 36 ticks, immediately break out & re-route!
        self.prog_ticks += 1;
        if self.prog_ticks >= 36 {
            let moved = (me.p.x - self.prog_x).hypot(me.p.y - self.prog_y);
            self.prog_x = me.p.x;
            self.prog_y = me.p.y;
            self.prog_ticks = 0;
            if moved < 22.0 {
                self.roam_goal = nav.patrol_goal(me.p.x, me.p.y, rng);
                self.roam_timer = 180;
                self.nav_wp = None;
                self.nav_cd = 0;
                self.dir = Self::nearest_spring_dir(world, me)
                    .filter(|&d| d != 0.0)
                    .unwrap_or(if self.dir >= 0.0 { -1.0 } else { 1.0 });
                self.turn_cd = 42;
                inp.right = self.dir > 0.0;
                inp.left = self.dir < 0.0;
                if me.p.is_grounded && self.jump_cd == 0 {
                    inp.jump = true;
                    inp.jump_pressed = true;
                    pr.a = true;
                    self.jump_cd = 30;
                }
                return;
            }
        }

        let moving = inp.left || inp.right;
        if moving && (me.p.x - self.last_x).abs() < 0.35 && me.p.is_grounded {
            self.stuck += 1;
        } else {
            self.stuck = 0;
            if (me.p.x - self.last_x).abs() > 1.2 {
                self.stuck_jumps = 0;
            }
        }
        self.last_x = me.p.x;

        if self.stuck > 10 {
            self.stuck = 0;
            if self.stuck_jumps < 2 && self.jump_cd == 0 {
                inp.jump = true;
                inp.jump_pressed = true;
                pr.a = true;
                self.jump_cd = 30;
                self.stuck_jumps += 1;
            } else {
                // Tall wall -> immediately turn around and pick a fresh NavGraph route!
                self.stuck_jumps = 0;
                self.nav_wp = None;
                self.roam_goal = nav.patrol_goal(me.p.x, me.p.y, rng);
                self.dir = if self.dir >= 0.0 { -1.0 } else { 1.0 };
                self.turn_cd = 40;
                inp.right = self.dir > 0.0;
                inp.left = self.dir < 0.0;
            }
            return;
        }

        if me.p.is_grounded && want_jump && self.jump_cd == 0 {
            inp.jump = true;
            inp.jump_pressed = true;
            pr.a = true;
            self.jump_cd = 30;
        } else if !me.p.is_grounded && me.p.is_jumping && me.p.yspd < 0.0 {
            inp.jump = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_world() -> CollisionWorld {
        CollisionWorld { room_name: "t".into(), room_width: 1000.0, room_height: 1000.0, colliders: vec![], masks: vec![], spawns: vec![] }
    }

    #[test]
    fn gravity_pulls_actor_down_and_clamps() {
        let w = empty_world();
        let mut a = Actor::new(Kind::Amy, 100.0, 100.0);
        let mut near = Vec::new();
        let mut evs = Vec::new();
        for _ in 0..120 {
            a.step(InputState::default(), Pressed::default(), &w, &mut near, &mut evs);
        }
        assert!(a.p.y > 400.0);
        assert!(a.p.yspd <= a.p.stats.max_yspeed + a.p.stats.y_accel + 1e-3);
    }

    #[test]
    fn tails_flight_has_cooldown_and_limits() {
        let w = empty_world();
        let mut a = Actor::new(Kind::Tails, 100.0, 500.0);
        let (mut near, mut evs) = (Vec::new(), Vec::new());
        a.step(InputState::default(), Pressed { a: true, ..Default::default() }, &w, &mut near, &mut evs);
        assert!(a.flying);
        assert!(evs.contains(&Ev::Sfx("snd_tails_fly")));
        let y0 = a.p.y;
        for _ in 0..30 {
            a.step(InputState::default(), Pressed::default(), &w, &mut near, &mut evs);
        }
        // flight slows the fall dramatically compared to freefall
        assert!(a.p.y - y0 < 80.0, "fell {}", a.p.y - y0);
        for _ in 0..200 {
            a.step(InputState::default(), Pressed::default(), &w, &mut near, &mut evs);
        }
        assert!(!a.flying, "flight must end after 160 ticks");
        // cannot re-fly immediately (cooldown) until grounded for 420 ticks
        a.step(InputState::default(), Pressed { a: true, ..Default::default() }, &w, &mut near, &mut evs);
        assert!(!a.flying);
    }

    #[test]
    fn cream_dash_modifies_and_restores_speed() {
        let w = empty_world();
        let mut a = Actor::new(Kind::Cream, 100.0, 100.0);
        a.p.xspd = 3.0;
        let (mut near, mut evs) = (Vec::new(), Vec::new());
        a.step(InputState::default(), Pressed { b: true, ..Default::default() }, &w, &mut near, &mut evs);
        assert_eq!(a.p.stats.max_hspeed, 11.2);
        assert!(evs.contains(&Ev::Sfx("snd_creamdash")));
        for _ in 0..40 {
            a.step(InputState::default(), Pressed::default(), &w, &mut near, &mut evs);
        }
        assert_eq!(a.p.stats.max_hspeed, 8.4);
        assert!(a.cd_a > 0);
    }

    #[test]
    fn exe_attack_invisibility_cycle() {
        let w = empty_world();
        let mut a = Actor::new(Kind::Exe, 100.0, 100.0);
        let (mut near, mut evs) = (Vec::new(), Vec::new());
        a.step(InputState::default(), Pressed { c: true, ..Default::default() }, &w, &mut near, &mut evs);
        assert!(a.is_invisible());
        // cannot attack while invisible
        a.step(InputState::default(), Pressed { b: true, ..Default::default() }, &w, &mut near, &mut evs);
        assert_eq!(a.attacking, 0);
        a.step(InputState::default(), Pressed { c: true, ..Default::default() }, &w, &mut near, &mut evs);
        assert!(!a.is_invisible());
        a.step(InputState::default(), Pressed { b: true, ..Default::default() }, &w, &mut near, &mut evs);
        assert!(a.attacking > 0);
        assert!(a.attack_timer > 0);
    }

    #[test]
    fn shield_absorbs_damage_and_sally_shield_breaks() {
        let mut a = Actor::new(Kind::Sally, 0.0, 0.0);
        let mut evs = Vec::new();
        a.shield_t = 300;
        assert!(!a.damage(30.0, 1.0, &mut evs));
        assert_eq!(a.hp, 100.0);
        assert_eq!(a.shield_t, 0);
        a.hurt_inv = 0;
        assert!(a.damage(30.0, 1.0, &mut evs));
        assert_eq!(a.hp, 70.0);
        // invulnerability frames
        assert!(!a.damage(30.0, 1.0, &mut evs));
    }

    #[test]
    fn death_when_hp_depleted() {
        let w = empty_world();
        let mut a = Actor::new(Kind::Knux, 100.0, 100.0);
        let (mut near, mut evs) = (Vec::new(), Vec::new());
        a.damage(100.0, 1.0, &mut evs);
        a.step(InputState::default(), Pressed::default(), &w, &mut near, &mut evs);
        assert!(a.p.is_dead);
        assert_eq!(a.anim(), "dead");
    }

    #[test]
    fn rng_is_deterministic_and_bounded() {
        let mut r = Rng(0x1234_5678_9ABC_DEF1);
        let mut r2 = Rng(0x1234_5678_9ABC_DEF1);
        for _ in 0..100 {
            assert_eq!(r.next(), r2.next());
            assert!(r.range(7) < 7);
            let _ = r2.range(7);
        }
    }
}
