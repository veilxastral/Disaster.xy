use crate::input::InputState;
use crate::player::Player;
use crate::world::{ColliderFlags, CollisionWorld};

/// Exact GameMaker point_direction(x1, y1, x2, y2) in degrees [0, 360)
#[inline]
fn gm_point_direction_rad(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let dx = x2 - x1;
    let dy = y1 - y2; // GML Y-down -> math Y-up
    let mut deg = dy.atan2(dx).to_degrees();
    if deg < 0.0 {
        deg += 360.0;
    }
    deg.to_radians()
}

#[inline]
fn gm_sign(v: f32) -> f32 {
    if v > 0.0 { 1.0 } else if v < 0.0 { -1.0 } else { 0.0 }
}

/// 1:1 port of scr_move_basic.gml
pub fn step_move_basic(p: &mut Player, inp: &InputState) {
    p.just_jumped = false;
    p.is_looking_down = false;
    p.is_looking_up = false;

    if p.is_dead {
        p.gspd -= p.gspd.abs().min(p.stats.acc) * gm_sign(p.gspd);
        p.xspd -= p.xspd.abs().min(p.stats.acc) * gm_sign(p.xspd);
        p.xspd -= 0.225 * p.angle.sin();
        return;
    }

    if p.is_hurt {
        p.gspd = 0.0;
        if p.xspd > -1.0 && p.xspd < 1.0 && p.is_grounded {
            p.is_hurt = false;
        }
        if p.xspd > 0.0 { p.xspd -= 0.06; } else { p.xspd += 0.06; }
        p.yspd += 0.08;
        p.is_boosting = false;
        return;
    }

    if p.is_boosting {
        if p.is_grounded {
            p.gspd = 12.0 * p.facing;
            p.gspd -= 0.125 * p.angle.sin();
            p.xspd = p.gspd * p.angle.cos();
            p.yspd = p.gspd * -p.angle.sin();
        }
        return;
    }

    // Ground movement
    if p.is_grounded {
        p.is_jumping = false;

        if p.stats.can_look_down && inp.down {
            if p.gspd == 0.0 {
                p.is_looking_down = true;
            } else if p.gspd.abs() >= 2.0 && !p.is_spinning && p.stats.can_spin {
                p.is_spinning = true;
            }
        }

        if p.stats.can_look_up && inp.up && p.gspd == 0.0 {
            p.is_looking_up = true;
        }

        if !p.is_spinning {
            if !p.is_looking_down && !p.is_looking_up {
                if inp.left {
                    if p.gspd < 0.0 { p.facing = -1.0; }
                    if p.gspd > 0.0 {
                        p.gspd -= 0.5;
                        if p.gspd <= 0.0 { p.gspd = -0.5; }
                    } else if p.gspd > -p.stats.max_hspeed {
                        p.gspd -= p.stats.acc;
                        if p.gspd <= -p.stats.max_hspeed { p.gspd = -p.stats.max_hspeed; }
                    }
                } else if inp.right {
                    if p.gspd > 0.0 { p.facing = 1.0; }
                    if p.gspd < 0.0 {
                        p.gspd += 0.5;
                        if p.gspd >= 0.0 { p.gspd = 0.5; }
                    } else if p.gspd < p.stats.max_hspeed {
                        p.gspd += p.stats.acc;
                        if p.gspd >= p.stats.max_hspeed { p.gspd = p.stats.max_hspeed; }
                    }
                } else {
                    p.gspd -= p.gspd.abs().min(p.stats.acc) * gm_sign(p.gspd);
                }
            }
        } else {
            if inp.left && p.gspd > 0.0 {
                p.gspd -= 0.125;
                if p.gspd <= 0.0 { p.is_spinning = false; }
            } else if inp.right && p.gspd < 0.0 {
                p.gspd += 0.125;
                if p.gspd >= 0.0 { p.is_spinning = false; }
            }
            p.gspd -= p.gspd.abs().min(0.0234375) * gm_sign(p.gspd);
        }

        if p.is_spinning {
            p.gspd -= 0.225 * p.angle.sin();
        } else if !inp.left && !inp.right {
            // Hold position cleanly when stopped on a ramp instead of sliding backward (item 10)
            if p.gspd.abs() < 0.8 {
                p.gspd = 0.0;
            }
        } else {
            // Allow climbing ramps smoothly even from low speed; only add gentle downhill boost
            let slope_pull = -0.09 * p.angle.sin();
            if (inp.right && slope_pull > 0.0) || (inp.left && slope_pull < 0.0) {
                p.gspd += slope_pull;
            }
        }
        p.xspd = p.gspd * p.angle.cos();
        p.yspd = p.gspd * -p.angle.sin();

        if p.gspd == 0.0 {
            p.is_spinning = false;
        }
    }

    // Air vs Jump
    if !p.is_grounded {
        p.angle = 0.0;
        if inp.left {
            p.facing = -1.0;
            p.xspd -= p.stats.acc * 2.0;
        } else if inp.right {
            p.facing = 1.0;
            p.xspd += p.stats.acc * 2.0;
        }

        if p.yspd < 0.0 && p.yspd > -4.0 && p.xspd.abs() > 0.0 {
            let d = (p.xspd / 0.125).ceil();
            p.xspd -= d / 256.0;
        }
    } else if inp.jump_pressed && !p.is_jumping {
        p.is_grounded = false;
        p.is_spinning = false;
        p.is_jumping = true;
        p.just_jumped = true;
        p.xspd -= p.stats.jump_force * p.angle.sin();
        p.yspd = -p.stats.jump_force * p.angle.cos();
    }
}

/// 1:1 port of scr_collision_basic.gml
pub fn step_collision_basic(p: &mut Player, world: &CollisionWorld, near_buf: &mut Vec<usize>) {
    step_collision_with_spring_filter(p, world, near_buf, |sidx| world.colliders[sidx].cooldown > 0);
}

/// Collision step with a custom per-actor spring cooldown predicate.
pub fn step_collision_with_spring_filter(
    p: &mut Player,
    world: &CollisionWorld,
    near_buf: &mut Vec<usize>,
    spring_on_cd: impl Fn(usize) -> bool,
) {
    p.xspd = p.xspd.clamp(-p.stats.max_hspeed, p.stats.max_hspeed);
    // Allow high-launch springs (Priceless Freedom lift pads / Haunting Dream springs) up to -18.0 upward (items 6, 15)
    p.yspd = p.yspd.clamp(-18.0, p.stats.max_yspeed);

    if !p.is_grounded {
        p.yspd += p.stats.y_accel;
    }

    world.query_floor_near(p.x, p.y, 80.0, near_buf);

    check_lr(p, world, near_buf);
    p.x += p.xspd;

    check_top(p, world, near_buf);
    p.y += p.yspd;

    check_bottom(p, world, near_buf);

    // Post-collision: springs & angle anullers
    p.spring_triggered = false;
    p.last_spring_idx = None;
    if p.bounce_timer > 0 {
        p.bounce_timer -= 1;
    }
    if p.bounce_timer == 0 {
        let hit_spring = world
            .position_meeting_spring(p.sensor_bl.0, p.sensor_bl.1)
            .filter(|&i| !spring_on_cd(i))
            .or_else(|| world.position_meeting_spring(p.sensor_br.0, p.sensor_br.1).filter(|&i| !spring_on_cd(i)))
            .or_else(|| world.position_meeting_spring(p.x, p.y + 14.0).filter(|&i| !spring_on_cd(i)))
            .or_else(|| world.position_meeting_spring(p.x, p.y).filter(|&i| !spring_on_cd(i)));
        if let Some(sidx) = hit_spring {
            let sp = &world.colliders[sidx];
            let is_side_spring = sp.spring_xdir != 0.0;
            if is_side_spring || p.yspd >= -1.0 {
                if sp.spring_xdir != 0.0 {
                    p.xspd = sp.spring_xdir;
                    p.facing = sp.spring_xdir.signum();
                }
                p.yspd = sp.spring_ydir;
                p.is_hurt = false; // Never freeze in hurt animation on spring bounce (item 11)
                p.is_boosting = false;
                p.is_spinning = false;
                p.is_grounded = false;
                p.is_jumping = false;
                p.bounce_timer = 15;
                p.spring_triggered = true;
                p.last_spring_idx = Some(sidx);
            }
        }
    }

    if world.position_meeting_flag(p.sensor_l.0, p.sensor_l.1, ColliderFlags::ANGLE_ANULLER).is_some()
        || world.position_meeting_flag(p.sensor_r.0, p.sensor_r.1, ColliderFlags::ANGLE_ANULLER).is_some()
    {
        p.angle = 0.0;
    }
}

fn check_lr(p: &mut Player, world: &CollisionWorld, near: &[usize]) {
    p.sensor_l.2 = false;
    p.sensor_r.2 = false;
    let max_h = p.stats.max_hspeed as i32 + 1;
    // Scan from head (-16) to upper waist (-2 when grounded, +14 in air) so slope bases never snag
    let y_end = if p.is_grounded { -2 } else { (14.0 - p.xspd.abs()).max(0.0) as i32 };

    // A point is a real vertical wall (not a ramp start/end) only if it is above head/shoulder height (yy <= -11)
    // OR if 14px directly above it is also solid (vertical wall face).
    let is_wall_hit = |sx: f32, sy: f32, yy: i32| -> bool {
        if world.position_meeting_list(sx, sy, near).is_none() {
            return false;
        }
        if world.position_meeting_flag(sx, sy, ColliderFlags::JUMPTROUGH).is_some() {
            return false;
        }
        if !p.is_grounded || yy <= -11 {
            return true;
        }
        world.position_meeting_list(sx, sy - 14.0, near).is_some()
    };

    for yy in -16..y_end {
        let mut s1x = p.x.floor() - 8.0;
        let s1y = (p.y + yy as f32).floor();
        let mut s2x = p.x.ceil() + 8.0;
        let s2y = s1y;

        let mut dist1 = 0;
        let mut hit1 = is_wall_hit(s1x, s1y, yy);
        while !hit1 && dist1 < max_h {
            s1x -= 1.0;
            dist1 += 1;
            hit1 = is_wall_hit(s1x, s1y, yy);
        }

        let mut dist2 = 0;
        let mut hit2 = is_wall_hit(s2x, s2y, yy);
        while !hit2 && dist2 < max_h {
            s2x += 1.0;
            dist2 += 1;
            hit2 = is_wall_hit(s2x, s2y, yy);
        }

        p.sensor_l.0 = s1x;
        p.sensor_l.1 = s1y;
        p.sensor_r.0 = s2x;
        p.sensor_r.1 = s2y;

        if hit1 && -(dist1 as f32) >= p.xspd.min(-1.0) {
            p.sensor_l.2 = true;
            if p.xspd < 0.0 {
                p.x = s1x + 9.0;
                p.xspd = 0.0;
                p.gspd = 0.0;
                p.is_boosting = false;
                break;
            }
        }

        if hit2 && (dist2 as f32) <= p.xspd.max(1.0) {
            p.sensor_r.2 = true;
            if p.xspd > 0.0 {
                p.x = s2x - 9.0;
                p.xspd = 0.0;
                p.gspd = 0.0;
                p.is_boosting = false;
                break;
            }
        }
    }
}

fn check_top(p: &mut Player, world: &CollisionWorld, near: &[usize]) {
    let max_y = p.stats.max_yspeed as i32 + 1;
    let s1x = p.x.ceil() - 7.0;
    let mut s1y = p.y.ceil() - 18.0;
    let s2x = p.x.ceil() + 7.0;
    let mut s2y = p.y.ceil() - 18.0;

    let mut dist1 = 0;
    while world.position_meeting_list(s1x, s1y, near).is_none() && dist1 < max_y {
        s1y -= 1.0;
        dist1 += 1;
    }

    let mut dist2 = 0;
    while world.position_meeting_list(s2x, s2y, near).is_none() && dist2 < max_y {
        s2y -= 1.0;
        dist2 += 1;
    }

    let try_hit = |p: &mut Player, sx: f32, sy: f32, dist: i32| {
        if -(dist as f32) >= p.yspd && p.yspd < 0.0 {
            if world.position_meeting_flag(sx, sy, ColliderFlags::JUMPTROUGH).is_none() {
                p.y = sy.ceil() + 18.0;
                p.yspd = 0.0;
            }
        }
    };

    if dist1 != max_y && dist2 != max_y {
        if s1y >= s2y {
            try_hit(p, s1x, s1y, dist1);
        } else {
            try_hit(p, s2x, s2y, dist2);
        }
    } else if dist1 != max_y {
        try_hit(p, s1x, s1y, dist1);
    } else if dist2 != max_y {
        try_hit(p, s2x, s2y, dist2);
    }
}

fn check_angle(p: &mut Player, world: &CollisionWorld, near: &[usize]) {
    let s1x = p.x - 7.0;
    let s2x = p.x + 7.0;
    let mut s1y = p.y - 16.0;
    let mut s2y = p.y - 16.0;
    let max_dist = 66;

    let mut d1 = 0;
    while world.position_meeting_list(s1x, s1y, near).is_none() && d1 < max_dist {
        s1y += 1.0;
        d1 += 1;
    }
    let mut d2 = 0;
    while world.position_meeting_list(s2x, s2y, near).is_none() && d2 < max_dist {
        s2y += 1.0;
        d2 += 1;
    }

    if d1 != max_dist && d2 != max_dist {
        p.angle = gm_point_direction_rad(-8.0, d1 as f32, 8.0, d2 as f32);
    } else {
        p.angle = 0.0;
    }
}

fn check_bottom(p: &mut Player, world: &CollisionWorld, near: &[usize]) {
    let s1x = p.x.ceil() - 7.0;
    let s2x = p.x.ceil() + 7.0;
    p.sensor_bl = (s1x, p.y, false);
    p.sensor_br = (s2x, p.y, false);

    if !p.is_grounded {
        p.angle = 0.0;
        let mut s1y = p.y.ceil() - 16.0;
        let mut s2y = p.y.ceil() - 16.0;

        let mut d1 = 0;
        while world.position_meeting_list(s1x, s1y, near).is_none() && d1 < 35 {
            s1y += 1.0;
            d1 += 1;
        }
        let mut d2 = 0;
        while world.position_meeting_list(s2x, s2y, near).is_none() && d2 < 35 {
            s2y += 1.0;
            d2 += 1;
        }

        let try_land = |p: &mut Player, sx: f32, sy: f32, d: i32| {
            let is_jt = world.position_meeting_flag(sx, sy, ColliderFlags::JUMPTROUGH).is_some();
            if p.yspd > 0.0 && (!is_jt || d >= 15) {
                p.y = sy - 18.0;
                p.is_grounded = true;
                p.yspd = 0.0;
                p.gspd = p.xspd;
            }
        };

        if d1 != 35 && d2 != 35 {
            if s1y < s2y {
                try_land(p, s2x, s2y, d2);
            } else {
                try_land(p, s1x, s1y, d1);
            }
        } else if d1 != 35 {
            try_land(p, s1x, s1y, d1);
        } else if d2 != 35 {
            try_land(p, s2x, s2y, d2);
        }
    }

    if p.is_grounded {
        let sx1 = p.x - 6.0;
        let sx2 = p.x + 6.0;
        let sxm = p.x;
        let start_y = p.y - 16.0;
        let mut max_dist = 52;
        if world.position_meeting_flag(p.sensor_l.0, p.sensor_l.1, ColliderFlags::ANGLE_ALLOWER).is_some()
            || world.position_meeting_flag(p.sensor_r.0, p.sensor_r.1, ColliderFlags::ANGLE_ALLOWER).is_some()
        {
            max_dist = 42;
        }

        let scan_down = |sx: f32| -> Option<f32> {
            let mut sy = start_y;
            for _ in 0..max_dist {
                if world.position_meeting_list(sx, sy, near).is_some() {
                    return Some(sy);
                }
                sy += 1.0;
            }
            None
        };

        let h1 = scan_down(sx1);
        let h2 = scan_down(sx2);
        let hm = scan_down(sxm);

        p.sensor_bl.1 = h1.unwrap_or(start_y + max_dist as f32);
        p.sensor_br.1 = h2.unwrap_or(start_y + max_dist as f32);

        let surface_y = match (h1, hm, h2) {
            // Smooth slope: prefer exact center sensor if on continuous slope, avoiding stair-stepping/sinking
            (Some(y1), Some(ym), Some(y2)) => {
                if (y1 - y2).abs() <= 16.0 {
                    ym.min((y1 + y2) * 0.5)
                } else {
                    y1.min(y2).min(ym)
                }
            }
            (_, Some(ym), _) => ym,
            (Some(y1), None, Some(y2)) => y1.min(y2),
            (Some(y1), None, None) => y1,
            (None, None, Some(y2)) => y2,
            (None, None, None) => {
                p.angle = 0.0;
                p.is_grounded = false;
                return;
            }
        };

        let target_y = surface_y - 18.0;
        let step_up = p.y - target_y;
        // Allow steep ramp starts/ends up to 18px while still blocking vertical walls
        if step_up > 18.0 {
            p.x -= p.xspd;
            p.xspd = 0.0;
            p.gspd = 0.0;
            p.is_boosting = false;
            return;
        }

        if let (Some(y1), Some(y2)) = (h1, h2) {
            if (y1 - y2).abs() < 0.5 {
                p.sensor_bl.2 = true;
                p.sensor_br.2 = true;
            } else if y1 > y2 {
                p.sensor_br.2 = true;
            } else {
                p.sensor_bl.2 = true;
            }
        }
        p.y = target_y;
        check_angle(p, world, near);
    }
}
