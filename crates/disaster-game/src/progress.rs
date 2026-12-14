//! Persistent Player Progress, 55 Official Disaster 2D + Rewrite Achievements,
//! Mercoin Economy, Profile Icons, Moonwater Companion Pet, and Character Aura Shop.

use crate::characters::Kind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub struct AchievementDef {
    pub id: &'static str,
    pub title_en: &'static str,
    pub title_tr: &'static str,
    pub desc_en: &'static str,
    pub desc_tr: &'static str,
    pub reward: u32,
}

/// All 50 official Disaster 2D Remake achievements + 5 Rewrite-specific achievements (55 total).
pub const ACHIEVEMENTS: &[AchievementDef] = &[
    // General & Milestones
    AchievementDef { id: "win_1", title_en: "First Victory", title_tr: "İlk Zafer", desc_en: "Win your first round", desc_tr: "İlk turunu kazan", reward: 50 },
    AchievementDef { id: "win_10", title_en: "Veteran", title_tr: "Deneyimli", desc_en: "Win 10 rounds", desc_tr: "10 tur kazan", reward: 100 },
    AchievementDef { id: "win_50", title_en: "Champion", title_tr: "Şampiyon", desc_en: "Win 50 rounds", desc_tr: "50 tur kazan", reward: 250 },
    AchievementDef { id: "win_100", title_en: "Disaster Legend", title_tr: "Disaster Efsanesi", desc_en: "Win 100 rounds", desc_tr: "100 tur kazan", reward: 500 },
    AchievementDef { id: "untouched", title_en: "Untouchable", title_tr: "Dokunulmaz", desc_en: "Win a Survivor round without taking damage", desc_tr: "Hiç hasar almadan Survivor turu kazan", reward: 75 },
    AchievementDef { id: "rings_25", title_en: "Ring Hoarder", title_tr: "Halka Avcısı", desc_en: "Collect 25 rings in a single round", desc_tr: "Tek turda 25 halka topla", reward: 50 },
    AchievementDef { id: "stun_5", title_en: "Stun Master", title_tr: "Sersemletme Ustası", desc_en: "Stun the EXE 5 times in a round", desc_tr: "Tek turda EXE'yi 5 kez sersemlet", reward: 100 },
    AchievementDef { id: "clutch_escape", title_en: "Clutch Escape", title_tr: "Son Saniye Kaçışı", desc_en: "Escape in the final 10 seconds or at low HP", desc_tr: "Son 10 saniyede veya düşük canla kaç", reward: 100 },
    AchievementDef { id: "team_escape", title_en: "No One Left Behind", title_tr: "Kimse Geride Kalmaz", desc_en: "Escape with at least 3 Survivors alive", desc_tr: "En az 3 Survivor hayattayken kaç", reward: 75 },
    AchievementDef { id: "heal_2", title_en: "Field Medic", title_tr: "Saha Doktoru", desc_en: "Heal teammates in a round", desc_tr: "Tek turda takım arkadaşlarını iyileştir", reward: 100 },
    AchievementDef { id: "restore_hp", title_en: "Second Wind", title_tr: "İkinci Nefes", desc_en: "Restore HP with rings 3 times in a round", desc_tr: "Tek turda 3 kez can yenile", reward: 75 },
    AchievementDef { id: "all_surv", title_en: "All Survivors", title_tr: "Tüm Survivor'lar", desc_en: "Survive as every Survivor character", desc_tr: "Her Survivor karakteriyle hayatta kal", reward: 150 },
    AchievementDef { id: "all_exe", title_en: "All Executioners", title_tr: "Tüm EXE'ler", desc_en: "Win a round as every EXE character", desc_tr: "Her EXE karakteriyle tur kazan", reward: 150 },
    AchievementDef { id: "all_maps", title_en: "World Explorer", title_tr: "Harita Kaşifi", desc_en: "Win on 10 different maps", desc_tr: "10 farklı haritada kazan", reward: 150 },
    AchievementDef { id: "all_21_maps", title_en: "Master of Disaster", title_tr: "Disaster Ustası", desc_en: "Win on all 20 maps", desc_tr: "Tüm 20 haritada kazan", reward: 300 },
    // EXE Kill Milestones
    AchievementDef { id: "kill_3", title_en: "Bloodlust", title_tr: "İlk Avlar", desc_en: "Finish 3 Survivors as EXE", desc_tr: "EXE olarak 3 Survivor öldür", reward: 50 },
    AchievementDef { id: "kill_10", title_en: "Hunter", title_tr: "Avcı", desc_en: "Finish 10 Survivors as EXE", desc_tr: "EXE olarak 10 Survivor öldür", reward: 100 },
    AchievementDef { id: "kill_50", title_en: "Nightmare", title_tr: "Kabus", desc_en: "Finish 50 Survivors as EXE", desc_tr: "EXE olarak 50 Survivor öldür", reward: 250 },
    AchievementDef { id: "kill_100", title_en: "I Am God", title_tr: "Ben Tanrıyım", desc_en: "Finish 100 Survivors as EXE", desc_tr: "EXE olarak 100 Survivor öldür", reward: 500 },
    AchievementDef { id: "wipe_4", title_en: "Total Wipeout", title_tr: "Tam Temizlik", desc_en: "Kill 4+ Survivors in a single round", desc_tr: "Tek turda 4+ Survivor öldür", reward: 100 },
    // Character-specific Survivor Achievements
    AchievementDef { id: "tails_laser", title_en: "Full Charge", title_tr: "Tam Güç Lazer", desc_en: "Stun EXE with Tails' charged laser", desc_tr: "Tails tam şarjlı lazeriyle EXE'yi sersemlet", reward: 75 },
    AchievementDef { id: "knux_punch", title_en: "Heavy Hitter", title_tr: "Ağır Yumruk", desc_en: "Stun EXE with Knuckles' punch", desc_tr: "Knuckles yumruğuyla EXE'yi sersemlet", reward: 75 },
    AchievementDef { id: "egg_track", title_en: "Master Plan", title_tr: "Büyük Plan", desc_en: "Shock EXE with Eggman's Electroshield", desc_tr: "Eggman kalkanıyla EXE'yi çarp", reward: 100 },
    AchievementDef { id: "amy_pacifist", title_en: "Sweet Escape", title_tr: "Temiz Kaçış", desc_en: "Win as Amy without stunning EXE", desc_tr: "Amy ile hiç stun atmadan kazan", reward: 75 },
    AchievementDef { id: "amy_hammer", title_en: "Piko Smash", title_tr: "Çekiç Darbesi", desc_en: "Stun EXE 2 times in a round as Amy", desc_tr: "Amy ile tek turda 2 kez stun at", reward: 75 },
    AchievementDef { id: "cream_healer", title_en: "Guardian Angel", title_tr: "Koruyucu Melek", desc_en: "Spawn healing rings as Cream & win", desc_tr: "Cream ile iyileştirme halkası açıp kazan", reward: 100 },
    AchievementDef { id: "sally_shield", title_en: "Iron Defense", title_tr: "Demir Savunma", desc_en: "Block an EXE attack with Sally's shield", desc_tr: "Sally kalkanıyla EXE saldırısı engelle", reward: 75 },
    AchievementDef { id: "sally_clutch", title_en: "Last Stand", title_tr: "Son Direniş", desc_en: "Win a round as Sally with <40 HP", desc_tr: "Sally ile <40 canla tur kazan", reward: 100 },
    // Character-specific EXE Achievements
    AchievementDef { id: "exe_ambush", title_en: "Out of Thin Air", title_tr: "Görünmez Pusu", desc_en: "Kill a Survivor as Sonic.EXE", desc_tr: "Sonic.EXE olarak bir Survivor öldür", reward: 100 },
    AchievementDef { id: "chaos_dash", title_en: "Liquid Fury", title_tr: "Sıvı Öfke", desc_en: "Win a round as Chaos", desc_tr: "Chaos olarak tur kazan", reward: 100 },
    AchievementDef { id: "exetior_stomp", title_en: "Earthshaker", title_tr: "Yersarsan", desc_en: "Win a round as Exetior", desc_tr: "Exetior olarak tur kazan", reward: 100 },
    AchievementDef { id: "exeller_tp", title_en: "Mind Games", title_tr: "Akıl Oyunları", desc_en: "Win a round as Exeller", desc_tr: "Exeller olarak tur kazan", reward: 100 },
    // Map Challenge Achievements
    AchievementDef { id: "map_hs2_tails", title_en: "Hide & Seek", title_tr: "Saklambaç", desc_en: "Survive as Tails on Hide and Seek", desc_tr: "Hide and Seek'te Tails ile hayatta kal", reward: 50 },
    AchievementDef { id: "map_ycr_knux", title_en: "You Can't Run", title_tr: "Kaçamazsın", desc_en: "Survive as Knuckles on You Can't Run", desc_tr: "You Can't Run'da Knuckles ile hayatta kal", reward: 50 },
    AchievementDef { id: "map_dot_egg", title_en: "Into the Void", title_tr: "Boşluğa Doğru", desc_en: "Survive as Eggman on ...", desc_tr: "... haritasında Eggman ile hayatta kal", reward: 50 },
    AchievementDef { id: "map_np_amy", title_en: "Not Perfect", title_tr: "Kusurlu Dünya", desc_en: "Survive as Amy on Not Perfect", desc_tr: "Not Perfect'te Amy ile hayatta kal", reward: 50 },
    AchievementDef { id: "map_kaf_cream", title_en: "Kind and Fair", title_tr: "Nazik ve Adil", desc_en: "Survive as Cream on Kind and Fair", desc_tr: "Kind and Fair'de Cream ile hayatta kal", reward: 50 },
    AchievementDef { id: "map_act9_sally", title_en: "Shadow Act", title_tr: "Gölge Perdesi", desc_en: "Survive as Sally on Act 9", desc_tr: "Act 9'da Sally ile hayatta kal", reward: 50 },
    AchievementDef { id: "map_tc_chaos", title_en: "Cave Survivor", title_tr: "Mağara Kurtulanı", desc_en: "Survive Torture Cave against Chaos", desc_tr: "Torture Cave'de Chaos'a karşı hayatta kal", reward: 75 },
    AchievementDef { id: "map_np_exetior", title_en: "Frozen Hell", title_tr: "Donmuş Cehennem", desc_en: "Survive Nasty Paradise vs Exetior", desc_tr: "Nasty Paradise'ta Exetior'a karşı kazan", reward: 75 },
    AchievementDef { id: "map_lc_exeller", title_en: "City Watch", title_tr: "Şehir Gözcüsü", desc_en: "Survive Limp City vs Exeller", desc_tr: "Limp City'de Exeller'a karşı hayatta kal", reward: 75 },
    AchievementDef { id: "map_pf_clean", title_en: "Pure Freedom", title_tr: "Saf Özgürlük", desc_en: "Survive Priceless Freedom", desc_tr: "Priceless Freedom'da hayatta kal", reward: 50 },
    AchievementDef { id: "map_rm_shards", title_en: "Shard Collector", title_tr: "Parça Toplayıcı", desc_en: "Collect all 8 Escape Ring shards", desc_tr: "8 Kaçış Halkası parçasının tamamını topla", reward: 75 },
    AchievementDef { id: "map_hill_bolt", title_en: "Storm Runner", title_tr: "Fırtına Koşucusu", desc_en: "Win on Green Hill", desc_tr: "Green Hill haritasında kazan", reward: 50 },
    AchievementDef { id: "map_dt_house", title_en: "Desert Ghost", title_tr: "Çöl Hayaleti", desc_en: "Win on Desert Town", desc_tr: "Desert Town haritasında kazan", reward: 50 },
    AchievementDef { id: "map_vv_fire", title_en: "Firewalker", title_tr: "Ateş Yürüyüşçüsü", desc_en: "Win on Volcano Valley", desc_tr: "Volcano Valley haritasında kazan", reward: 50 },
    AchievementDef { id: "map_mf_loop", title_en: "Endless Fun", title_tr: "Sonsuz Eğlence", desc_en: "Win on Majin Forest", desc_tr: "Majin Forest haritasında kazan", reward: 50 },
    AchievementDef { id: "map_aiz_zip", title_en: "Sky Rider", title_tr: "Gökyüzü Sürücüsü", desc_en: "Win on Angel Island", desc_tr: "Angel Island haritasında kazan", reward: 50 },
    AchievementDef { id: "map_hd_door", title_en: "Dreamwalker", title_tr: "Rüya Gezgini", desc_en: "Win on Haunting Dream", desc_tr: "Haunting Dream haritasında kazan", reward: 50 },
    AchievementDef { id: "map_mw_belt", title_en: "Mystic Escaper", title_tr: "Gizemli Orman", desc_en: "Win on Mystic Wood", desc_tr: "Mystic Wood haritasında kazan", reward: 50 },
    // 5 Rewrite Exclusive Achievements!
    AchievementDef { id: "rw_win", title_en: "Digital Paradise", title_tr: "Dijital Cennet", desc_en: "Win a round as Rewrite", desc_tr: "Rewrite olarak bir tur kazan", reward: 100 },
    AchievementDef { id: "rw_bw_form", title_en: "Monochrome Shift", title_tr: "Siyah-Beyaz Dönüşüm", desc_en: "Activate Rewrite's X+X Monochrome form", desc_tr: "Rewrite X+X Siyah-Beyaz formunu aç", reward: 50 },
    AchievementDef { id: "rw_bw_kill", title_en: "True Vessel", title_tr: "Gerçek Beden", desc_en: "Kill a Survivor during Monochrome form", desc_tr: "Siyah-Beyaz formdayken bir Survivor öldür", reward: 125 },
    AchievementDef { id: "rw_scan", title_en: "God's Trickery", title_tr: "Tanrının Hilesi", desc_en: "Use Rewrite's C Vessel Sense scan", desc_tr: "Rewrite C Anomali Taraması yeteneğini kullan", reward: 50 },
    AchievementDef { id: "rw_survive", title_en: "Unwritten Fate", title_tr: "Bozulan Yazılım", desc_en: "Survive a round against Rewrite", desc_tr: "Rewrite'a karşı hayatta kal", reward: 100 },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopCategory {
    Pet,
    Aura,
    Icon,
}

/// Maps `equipped_aura` id (`1..=5`) to its 16-frame 56x56 luminous particle strip path.
pub fn aura_asset(aura_id: u8) -> Option<&'static str> {
    match aura_id {
        1 => Some("ui/aura_crimson.png"),
        2 => Some("ui/aura_gold.png"),
        3 => Some("ui/aura_glitch.png"),
        4 => Some("ui/aura_frost.png"),
        5 => Some("ui/aura_shadow.png"),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ShopItem {
    pub id: &'static str,
    pub cat: ShopCategory,
    pub name_en: &'static str,
    pub name_tr: &'static str,
    pub price: u32,
    pub value: u8,
}

/// Maps `equipped_pet` id (`1..=30`) to its exact sprite name from v1.1.0 assets.
pub fn pet_sprite(pet_id: u8) -> Option<&'static str> {
    match pet_id {
        1 => Some("spr_pet_moonwater"),
        2 => Some("spr_pet_flicky"),
        3 => Some("spr_pet_chao"),
        4 => Some("spr_pet_metal"),
        5 => Some("spr_pet_daldol"),
        6 => Some("spr_pet_majin"),
        7 => Some("spr_pet_mknux"),
        8 => Some("spr_pet_egg"),
        9 => Some("spr_pet_mrpixel"),
        10 => Some("spr_pet_whisper"),
        11 => Some("spr_pet_hamter"),
        12 => Some("spr_pet_skull"),
        13 => Some("spr_pet_snic"),
        14 => Some("spr_pet_sewers"),
        15 => Some("spr_pet_merjong"),
        16 => Some("spr_pet_patos"),
        17 => Some("spr_pet_stor"),
        18 => Some("spr_pet_uncle"),
        19 => Some("spr_pet_philnux"),
        20 => Some("spr_pet_annette"),
        21 => Some("spr_pet_catwe"),
        22 => Some("spr_pet_dana"),
        23 => Some("spr_pet_perdis"),
        24 => Some("spr_pet_selfinj"),
        25 => Some("spr_pet_bals"),
        26 => Some("spr_pet_tits"),
        27 => Some("spr_pet_triz1"),
        28 => Some("spr_pet_triz2"),
        29 => Some("spr_pet_triz3"),
        30 => Some("spr_pet_daldol_b"),
        _ => None,
    }
}

/// Clean Shop catalog: 30 Companion Pets + 5 Animated Particle Auras + 20 Profile Icons.
/// (Global palette Skins and Taunts removed — per-character Skins are architected separately in Character Select.)
pub const SHOP_ITEMS: &[ShopItem] = &[
    // --- 20 Profile Icons (custom `shop_icons/icon_01..20.png` + curated sprite emblems) ---
    ShopItem { id: "icon_0", cat: ShopCategory::Icon, name_en: "Classic Ring", name_tr: "Klasik Yüzük", price: 0, value: 0 },
    ShopItem { id: "icon_1", cat: ShopCategory::Icon, name_en: "Tails Emblem", name_tr: "Tails Amblemi", price: 50, value: 1 },
    ShopItem { id: "icon_2", cat: ShopCategory::Icon, name_en: "Knux Emblem", name_tr: "Knux Amblemi", price: 50, value: 2 },
    ShopItem { id: "icon_3", cat: ShopCategory::Icon, name_en: "Egg Emblem", name_tr: "Eggman Amblemi", price: 65, value: 3 },
    ShopItem { id: "icon_4", cat: ShopCategory::Icon, name_en: "Amy Crest", name_tr: "Amy Arması", price: 70, value: 4 },
    ShopItem { id: "icon_5", cat: ShopCategory::Icon, name_en: "Cream Crest", name_tr: "Cream Arması", price: 70, value: 5 },
    ShopItem { id: "icon_6", cat: ShopCategory::Icon, name_en: "Sally Crest", name_tr: "Sally Arması", price: 80, value: 6 },
    ShopItem { id: "icon_7", cat: ShopCategory::Icon, name_en: "EXE Crest", name_tr: "Sonic.EXE Arması", price: 100, value: 7 },
    ShopItem { id: "icon_8", cat: ShopCategory::Icon, name_en: "Chaos Crest", name_tr: "Chaos Arması", price: 110, value: 8 },
    ShopItem { id: "icon_9", cat: ShopCategory::Icon, name_en: "Exetior Crest", name_tr: "Exetior Arması", price: 120, value: 9 },
    ShopItem { id: "icon_10", cat: ShopCategory::Icon, name_en: "Exeller Crest", name_tr: "Exeller Arması", price: 120, value: 10 },
    ShopItem { id: "icon_11", cat: ShopCategory::Icon, name_en: "Rewrite Sigil", name_tr: "Rewrite Mührü", price: 135, value: 11 },
    ShopItem { id: "icon_12", cat: ShopCategory::Icon, name_en: "Crimson Crown", name_tr: "Kızıl Taç", price: 150, value: 12 },
    ShopItem { id: "icon_13", cat: ShopCategory::Icon, name_en: "Bloody Skull", name_tr: "Kanlı Kurukafa", price: 140, value: 13 },
    ShopItem { id: "icon_14", cat: ShopCategory::Icon, name_en: "Golden Star", name_tr: "Altın Yıldız", price: 110, value: 14 },
    ShopItem { id: "icon_15", cat: ShopCategory::Icon, name_en: "Demon Heart", name_tr: "Şeytan Kalbi", price: 160, value: 15 },
    ShopItem { id: "icon_16", cat: ShopCategory::Icon, name_en: "Black Ring", name_tr: "Kara Yüzük", price: 175, value: 16 },
    ShopItem { id: "icon_17", cat: ShopCategory::Icon, name_en: "Chaos Emerald", name_tr: "Kaos Elması", price: 190, value: 17 },
    ShopItem { id: "icon_18", cat: ShopCategory::Icon, name_en: "Lightning Crest", name_tr: "Şimşek Arması", price: 155, value: 18 },
    ShopItem { id: "icon_19", cat: ShopCategory::Icon, name_en: "Void Eye", name_tr: "Boşluk Gözü", price: 220, value: 19 },
    // --- 5 Real Animated Particle Auras (16-frame luminous GIF strips!) ---
    ShopItem { id: "aura_none", cat: ShopCategory::Aura, name_en: "No Aura", name_tr: "Aura Yok", price: 0, value: 0 },
    ShopItem { id: "aura_crimson", cat: ShopCategory::Aura, name_en: "Crimson Flame", name_tr: "Kızıl Alev", price: 100, value: 1 },
    ShopItem { id: "aura_gold", cat: ShopCategory::Aura, name_en: "Gold Lightning", name_tr: "Altın Şimşek", price: 120, value: 2 },
    ShopItem { id: "aura_glitch", cat: ShopCategory::Aura, name_en: "Glitch Storm", name_tr: "Glitch Fırtınası", price: 140, value: 3 },
    ShopItem { id: "aura_frost", cat: ShopCategory::Aura, name_en: "Frost Crystal", name_tr: "Buzul Kristal", price: 120, value: 4 },
    ShopItem { id: "aura_shadow", cat: ShopCategory::Aura, name_en: "Shadow Mist", name_tr: "Gölge Dumanı", price: 150, value: 5 },
    // --- ALL 30 Companion Pets ---
    ShopItem { id: "pet_none", cat: ShopCategory::Pet, name_en: "No Pet", name_tr: "Pet Yok", price: 0, value: 0 },
    ShopItem { id: "pet_flicky", cat: ShopCategory::Pet, name_en: "Flicky (Free)", name_tr: "Flicky (Ücretsiz)", price: 0, value: 2 },
    ShopItem { id: "pet_chao", cat: ShopCategory::Pet, name_en: "Chao", name_tr: "Chao", price: 60, value: 3 },
    ShopItem { id: "pet_metal", cat: ShopCategory::Pet, name_en: "Metal Sonic", name_tr: "Metal Sonic", price: 100, value: 4 },
    ShopItem { id: "pet_daldol", cat: ShopCategory::Pet, name_en: "Tails Doll", name_tr: "Tails Doll", price: 120, value: 5 },
    ShopItem { id: "pet_majin", cat: ShopCategory::Pet, name_en: "Majin", name_tr: "Majin", price: 120, value: 6 },
    ShopItem { id: "pet_mknux", cat: ShopCategory::Pet, name_en: "Mecha Knux", name_tr: "Mecha Knux", price: 110, value: 7 },
    ShopItem { id: "pet_egg", cat: ShopCategory::Pet, name_en: "Eggor", name_tr: "Eggor", price: 90, value: 8 },
    ShopItem { id: "pet_moonwater", cat: ShopCategory::Pet, name_en: "Moonwater", name_tr: "Moonwater", price: 120, value: 1 },
    ShopItem { id: "pet_mrpixel", cat: ShopCategory::Pet, name_en: "Mr.Pixel", name_tr: "Mr.Pixel", price: 130, value: 9 },
    ShopItem { id: "pet_whisper", cat: ShopCategory::Pet, name_en: "Whisper", name_tr: "Whisper", price: 130, value: 10 },
    ShopItem { id: "pet_hamter", cat: ShopCategory::Pet, name_en: "Hamter", name_tr: "Hamter", price: 85, value: 11 },
    ShopItem { id: "pet_skull", cat: ShopCategory::Pet, name_en: "Skull", name_tr: "Kafatası", price: 110, value: 12 },
    ShopItem { id: "pet_snic", cat: ShopCategory::Pet, name_en: "Snic", name_tr: "Snic", price: 95, value: 13 },
    ShopItem { id: "pet_sewers", cat: ShopCategory::Pet, name_en: "Sewers", name_tr: "Sewers", price: 115, value: 14 },
    ShopItem { id: "pet_merjong", cat: ShopCategory::Pet, name_en: "Merjong", name_tr: "Merjong", price: 140, value: 15 },
    ShopItem { id: "pet_patos", cat: ShopCategory::Pet, name_en: "Patos", name_tr: "Patos", price: 90, value: 16 },
    ShopItem { id: "pet_stor", cat: ShopCategory::Pet, name_en: "Stor", name_tr: "Stor", price: 100, value: 17 },
    ShopItem { id: "pet_uncle", cat: ShopCategory::Pet, name_en: "Uncle", name_tr: "Uncle", price: 100, value: 18 },
    ShopItem { id: "pet_philnux", cat: ShopCategory::Pet, name_en: "Philnux", name_tr: "Philnux", price: 110, value: 19 },
    ShopItem { id: "pet_annette", cat: ShopCategory::Pet, name_en: "Annette", name_tr: "Annette", price: 125, value: 20 },
    ShopItem { id: "pet_catwe", cat: ShopCategory::Pet, name_en: "Catwe", name_tr: "Catwe", price: 105, value: 21 },
    ShopItem { id: "pet_dana", cat: ShopCategory::Pet, name_en: "Dana", name_tr: "Dana", price: 110, value: 22 },
    ShopItem { id: "pet_perdis", cat: ShopCategory::Pet, name_en: "Perdis", name_tr: "Perdis", price: 125, value: 23 },
    ShopItem { id: "pet_selfinj", cat: ShopCategory::Pet, name_en: "Self-Dark", name_tr: "Self-Dark", price: 140, value: 24 },
    ShopItem { id: "pet_bals", cat: ShopCategory::Pet, name_en: "Bals", name_tr: "Bals", price: 80, value: 25 },
    ShopItem { id: "pet_tits", cat: ShopCategory::Pet, name_en: "Blue Bird", name_tr: "Mavi Kuş", price: 85, value: 26 },
    ShopItem { id: "pet_triz1", cat: ShopCategory::Pet, name_en: "Triz I", name_tr: "Triz I", price: 120, value: 27 },
    ShopItem { id: "pet_triz2", cat: ShopCategory::Pet, name_en: "Triz II", name_tr: "Triz II", price: 130, value: 28 },
    ShopItem { id: "pet_triz3", cat: ShopCategory::Pet, name_en: "Triz III", name_tr: "Triz III", price: 145, value: 29 },
    ShopItem { id: "pet_daldol_b", cat: ShopCategory::Pet, name_en: "Dark Doll", name_tr: "Karanlık Doll", price: 160, value: 30 },
];

/// Summary of events recorded during a single match for Achievement evaluation.
#[derive(Clone, Debug)]
pub struct MatchSummary {
    pub room_name: String,
    pub player_kind: Kind,
    pub exe_kind: Option<Kind>,
    pub player_won: bool,
    pub player_escaped: bool,
    pub player_hp: f32,
    pub time_left_secs: i32,
    pub alive_survivors: usize,
    pub rings_collected: u32,
    pub stuns_dealt: u32,
    pub dmg_taken: u32,
    pub kills: u32,
    pub shards_collected: usize,
    pub total_shards: usize,
    pub used_rewrite_bw: bool,
    pub killed_in_rewrite_bw: bool,
    pub used_rewrite_scan: bool,
    pub blocked_with_sally_shield: bool,
    pub shocked_with_egg_shield: bool,
    pub healed_with_cream: bool,
    pub healed_count: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerProgress {
    /// Red Ring currency balance (kept as `mercoins` key in JSON for save compatibility).
    pub mercoins: u32,
    pub total_wins: u32,
    pub total_kills: u32,
    pub total_escapes: u32,
    pub total_stuns: u32,
    pub total_matches: u32,
    pub survived_chars: BTreeSet<String>,
    pub won_exes: BTreeSet<String>,
    pub won_maps: BTreeSet<String>,
    pub unlocked_achievements: BTreeSet<String>,
    pub owned_items: BTreeSet<String>,
    pub equipped_icon: u8,
    pub equipped_pet: u8,
    /// Equipped animated 16-frame Particle Aura (`0=None, 1=Crimson, 2=Gold, 3=Glitch, 4=Frost, 5=Shadow`).
    #[serde(default)]
    pub equipped_aura: u8,
    /// Per-character Skin slot registry (`Kind` -> skin id), ready for custom per-character skins!
    #[serde(default)]
    pub equipped_char_skins: BTreeMap<String, String>,
    #[serde(skip)]
    pub toast_queue: VecDeque<(String, u32)>,
}

impl Default for PlayerProgress {
    fn default() -> Self {
        let mut owned = BTreeSet::new();
        owned.insert("icon_0".into());
        owned.insert("pet_none".into());
        owned.insert("pet_flicky".into());
        owned.insert("aura_none".into());
        Self {
            mercoins: 150, // Starter Red Rings welcome bonus!
            total_wins: 0,
            total_kills: 0,
            total_escapes: 0,
            total_stuns: 0,
            total_matches: 0,
            survived_chars: BTreeSet::new(),
            won_exes: BTreeSet::new(),
            won_maps: BTreeSet::new(),
            unlocked_achievements: BTreeSet::new(),
            owned_items: owned,
            equipped_icon: 0,
            equipped_pet: 0,
            equipped_aura: 0,
            equipped_char_skins: BTreeMap::new(),
            toast_queue: VecDeque::new(),
        }
    }
}

impl PlayerProgress {
    pub fn load(path: &Path) -> Self {
        let mut p = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .unwrap_or_default();
        for free_id in ["icon_0", "pet_none", "pet_flicky", "aura_none"] {
            p.owned_items.insert(free_id.into());
        }
        p
    }

    pub fn save(&self, path: &Path) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn unlock(&mut self, id: &str, is_tr: bool) -> bool {
        if self.unlocked_achievements.contains(id) {
            return false;
        }
        let Some(def) = ACHIEVEMENTS.iter().find(|a| a.id == id) else {
            return false;
        };
        self.unlocked_achievements.insert(id.to_string());
        self.mercoins = self.mercoins.saturating_add(def.reward);
        let title = if is_tr { def.title_tr } else { def.title_en };
        self.toast_queue.push_back((title.to_string(), def.reward));
        true
    }

    pub fn buy_or_equip(&mut self, item_id: &str) -> bool {
        let Some(it) = SHOP_ITEMS.iter().find(|s| s.id == item_id) else {
            return false;
        };
        if !self.owned_items.contains(it.id) {
            if self.mercoins < it.price {
                return false;
            }
            self.mercoins -= it.price;
            self.owned_items.insert(it.id.to_string());
        }
        match it.cat {
            ShopCategory::Icon => self.equipped_icon = it.value,
            ShopCategory::Pet => self.equipped_pet = it.value,
            ShopCategory::Aura => self.equipped_aura = it.value,
        }
        true
    }

    /// Evaluate all match-end stats & unlock any earned achievements + Red Ring rewards.
    pub fn record_match(&mut self, m: &MatchSummary, is_tr: bool) {
        self.total_matches += 1;
        self.total_stuns += m.stuns_dealt;
        if m.player_escaped {
            self.total_escapes += 1;
        }
        if m.player_kind.is_exe() {
            self.total_kills += m.kills;
            self.mercoins = self.mercoins.saturating_add(m.kills * 10);
        }
        if m.player_won {
            self.total_wins += 1;
            self.mercoins = self.mercoins.saturating_add(25);
            self.won_maps.insert(m.room_name.clone());
            if m.player_kind.is_exe() {
                self.won_exes.insert(format!("{:?}", m.player_kind));
            } else {
                self.survived_chars.insert(format!("{:?}", m.player_kind));
            }
        } else {
            self.mercoins = self.mercoins.saturating_add(10);
        }

        // Evaluate achievements
        if self.total_wins >= 1 { self.unlock("win_1", is_tr); }
        if self.total_wins >= 10 { self.unlock("win_10", is_tr); }
        if self.total_wins >= 50 { self.unlock("win_50", is_tr); }
        if self.total_wins >= 100 { self.unlock("win_100", is_tr); }
        if self.total_kills >= 3 { self.unlock("kill_3", is_tr); }
        if self.total_kills >= 10 { self.unlock("kill_10", is_tr); }
        if self.total_kills >= 50 { self.unlock("kill_50", is_tr); }
        if self.total_kills >= 100 { self.unlock("kill_100", is_tr); }
        if m.player_kind.is_exe() && m.kills >= 4 { self.unlock("wipe_4", is_tr); }
        if m.rings_collected >= 25 { self.unlock("rings_25", is_tr); }
        if m.stuns_dealt >= 5 { self.unlock("stun_5", is_tr); }
        if m.healed_count >= 3 { self.unlock("restore_hp", is_tr); }
        if m.total_shards > 0 && m.shards_collected >= m.total_shards { self.unlock("map_rm_shards", is_tr); }
        if self.survived_chars.len() >= 6 { self.unlock("all_surv", is_tr); }
        if self.won_exes.len() >= 5 { self.unlock("all_exe", is_tr); }
        if self.won_maps.len() >= 10 { self.unlock("all_maps", is_tr); }
        if self.won_maps.len() >= 20 { self.unlock("all_21_maps", is_tr); }

        if !m.player_kind.is_exe() && m.player_won {
            if m.dmg_taken == 0 { self.unlock("untouched", is_tr); }
            if m.player_escaped && (m.time_left_secs <= 10 || m.player_hp <= 25.0) { self.unlock("clutch_escape", is_tr); }
            if m.player_escaped && m.alive_survivors >= 3 { self.unlock("team_escape", is_tr); }
            if m.player_kind == Kind::Amy && m.stuns_dealt == 0 { self.unlock("amy_pacifist", is_tr); }
            if m.player_kind == Kind::Cream && m.healed_with_cream { self.unlock("cream_healer", is_tr); }
            if m.player_kind == Kind::Sally && m.player_hp < 40.0 { self.unlock("sally_clutch", is_tr); }
            if m.exe_kind == Some(Kind::Rewrite) { self.unlock("rw_survive", is_tr); }

            // Specific character/map/matchup challenges
            match (m.room_name.as_str(), m.player_kind, m.exe_kind) {
                ("room_hideandseek2", Kind::Tails, _) => { self.unlock("map_hs2_tails", is_tr); }
                ("room_youcantrun", Kind::Knux, _) => { self.unlock("map_ycr_knux", is_tr); }
                ("room_dotdotdot", Kind::Egg, _) => { self.unlock("map_dot_egg", is_tr); }
                ("room_notperfect", Kind::Amy, _) => { self.unlock("map_np_amy", is_tr); }
                ("room_kindandfair", Kind::Cream, _) => { self.unlock("map_kaf_cream", is_tr); }
                ("room_act9", Kind::Sally, _) => { self.unlock("map_act9_sally", is_tr); }
                ("room_torturecave", _, Some(Kind::Chaos)) => { self.unlock("map_tc_chaos", is_tr); }
                ("room_nastyparadise", _, Some(Kind::Exetior)) => { self.unlock("map_np_exetior", is_tr); }
                ("room_limpcity", _, Some(Kind::Exeller)) => { self.unlock("map_lc_exeller", is_tr); }
                ("room_pricelessfreedom", _, _) => { self.unlock("map_pf_clean", is_tr); }
                _ => {}
            }
        }
        if m.player_won {
            match m.room_name.as_str() {
                "room_greenhill" => { self.unlock("map_hill_bolt", is_tr); }
                "room_deserttown" => { self.unlock("map_dt_house", is_tr); }
                "room_volcanovalley" => { self.unlock("map_vv_fire", is_tr); }
                "room_majongforest" => { self.unlock("map_mf_loop", is_tr); }
                "room_angelisland" => { self.unlock("map_aiz_zip", is_tr); }
                "room_haundream" => { self.unlock("map_hd_door", is_tr); }
                "room_weedzone" => { self.unlock("map_mw_belt", is_tr); }
                _ => {}
            }
        }
        if m.player_kind == Kind::Tails && m.stuns_dealt >= 1 { self.unlock("tails_laser", is_tr); }
        if m.player_kind == Kind::Knux && m.stuns_dealt >= 1 { self.unlock("knux_punch", is_tr); }
        if m.player_kind == Kind::Amy && m.stuns_dealt >= 2 { self.unlock("amy_hammer", is_tr); }
        if m.shocked_with_egg_shield { self.unlock("egg_track", is_tr); }
        if m.blocked_with_sally_shield { self.unlock("sally_shield", is_tr); }
        if m.healed_with_cream { self.unlock("heal_2", is_tr); }

        if m.player_kind == Kind::Exe && m.kills >= 1 { self.unlock("exe_ambush", is_tr); }
        if m.player_kind == Kind::Chaos && m.player_won { self.unlock("chaos_dash", is_tr); }
        if m.player_kind == Kind::Exetior && m.player_won { self.unlock("exetior_stomp", is_tr); }
        if m.player_kind == Kind::Exeller && m.player_won { self.unlock("exeller_tp", is_tr); }
        if m.player_kind == Kind::Rewrite {
            if m.player_won { self.unlock("rw_win", is_tr); }
            if m.used_rewrite_bw { self.unlock("rw_bw_form", is_tr); }
            if m.killed_in_rewrite_bw { self.unlock("rw_bw_kill", is_tr); }
            if m.used_rewrite_scan { self.unlock("rw_scan", is_tr); }
        }
    }
}
