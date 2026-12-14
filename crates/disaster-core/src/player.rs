#[derive(Debug, Clone, Copy)]
pub struct CharacterStats {
    pub max_hspeed: f32,
    pub max_yspeed: f32,
    pub acc: f32,
    pub y_accel: f32,
    pub jump_force: f32,
    pub can_spin: bool,
    pub can_look_down: bool,
    pub can_look_up: bool,
}

impl Default for CharacterStats {
    fn default() -> Self {
        // Standard Sonic.exe: The Disaster 2D survivor baseline
        Self {
            max_hspeed: 7.5,
            max_yspeed: 12.0,
            acc: 0.085,
            y_accel: 0.21875,
            jump_force: 6.5,
            can_spin: true,
            can_look_down: true,
            can_look_up: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub xspd: f32,
    pub yspd: f32,
    pub gspd: f32,
    pub angle: f32, // radians, matches GML scr_collision_check_angle
    pub facing: f32, // 1.0 or -1.0 (image_xscale)

    pub is_grounded: bool,
    pub is_jumping: bool,
    pub just_jumped: bool,
    pub is_spinning: bool,
    pub is_looking_down: bool,
    pub is_looking_up: bool,
    pub is_hurt: bool,
    pub is_dead: bool,
    pub is_boosting: bool,
    pub is_hiding: bool,
    pub is_on_edge: bool,
    pub edge_dir: i8,
    pub bounce_timer: u8,
    pub spring_triggered: bool,
    pub last_spring_idx: Option<usize>,

    pub sensor_bl: (f32, f32, bool),
    pub sensor_br: (f32, f32, bool),
    pub sensor_l: (f32, f32, bool),
    pub sensor_r: (f32, f32, bool),

    pub stats: CharacterStats,
}

impl Player {
    pub fn new(x: f32, y: f32, stats: CharacterStats) -> Self {
        Self {
            x,
            y,
            xspd: 0.0,
            yspd: 0.0,
            gspd: 0.0,
            angle: 0.0,
            facing: 1.0,
            is_grounded: false,
            is_jumping: false,
            just_jumped: false,
            is_spinning: false,
            is_looking_down: false,
            is_looking_up: false,
            is_hurt: false,
            is_dead: false,
            is_boosting: false,
            is_hiding: false,
            is_on_edge: false,
            edge_dir: 1,
            bounce_timer: 0,
            spring_triggered: false,
            last_spring_idx: None,
            sensor_bl: (x - 7.0, y, false),
            sensor_br: (x + 7.0, y, false),
            sensor_l: (x - 8.0, y, false),
            sensor_r: (x + 8.0, y, false),
            stats,
        }
    }
}
