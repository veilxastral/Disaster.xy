#!/usr/bin/env python3
"""
Phase 2: Restore authentic Remake FPS & file_modules in sprite_manifest.json,
verify zero broken/ghost entries, and safely purge all confirmed NSFW, meme,
minigame, dead-legacy, and unused bloat assets from assets/.
"""
import json
import os
import re
import shutil
import struct

ROOT = "/home/antigravity/disaster2d-rs"
ASSETS = os.path.join(ROOT, "assets")
SPR_DIR = os.path.join(ASSETS, "sprites")
AUD_DIR = os.path.join(ASSETS, "audio")
UI_DIR = os.path.join(ASSETS, "sprites", "ui")
WORLD_DIR = os.path.join(ASSETS, "world")
DROID = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/scratch/v110/extracted/assets/game.droid"


def read_droid_sprite_fps():
    if not os.path.exists(DROID):
        print("WARN: game.droid not found, skipping FPS parse")
        return {}
    data = open(DROID, "rb").read()
    pos = 8
    form_len = struct.unpack_from("<I", data, 4)[0]
    chunks = {}
    while pos < 8 + form_len and pos + 8 <= len(data):
        cid = data[pos:pos + 4].decode("ascii", errors="replace")
        clen = struct.unpack_from("<I", data, pos + 4)[0]
        chunks[cid] = (pos + 8, clen)
        pos += 8 + clen

    def read_str(off):
        if off == 0 or off >= len(data):
            return ""
        end = data.find(b"\x00", off)
        return data[off:end].decode("utf-8", errors="replace") if end != -1 else ""

    off, _ = chunks["SPRT"]
    cnt = struct.unpack_from("<I", data, off)[0]
    ptrs = list(struct.unpack_from(f"<{cnt}I", data, off + 4))
    fps_map = {}
    for p in ptrs:
        name = read_str(struct.unpack_from("<I", data, p)[0])
        if not name:
            continue
        spd = struct.unpack_from("<f", data, p + 68)[0]
        if 0.0 <= spd <= 120.0:
            fps_map[name] = round(float(spd), 3)
    return fps_map


def collect_code_and_room_refs():
    refs = set()
    src_dir = os.path.join(ROOT, "crates")
    for dp, _, fns in os.walk(src_dir):
        for fn in fns:
            if fn.endswith(".rs"):
                txt = open(os.path.join(dp, fn), encoding="utf-8", errors="ignore").read()
                for m in re.findall(r'"([A-Za-z0-9_/\.\-]+)"', txt):
                    refs.add(m)
    rooms_dir = os.path.join(WORLD_DIR, "rooms")
    playable_20 = {
        "room_hideandseek2.json", "room_ravinemist.json", "room_dotdotdot.json",
        "room_deserttown.json", "room_youcantrun.json", "room_limpcity.json",
        "room_notperfect.json", "room_kindandfair.json", "room_act9.json",
        "room_nastyparadise.json", "room_pricelessfreedom.json", "room_volcanovalley.json",
        "room_greenhill.json", "room_majongforest.json", "room_angelisland.json",
        "room_torturecave.json", "room_dartower.json", "room_haundream.json",
        "room_weedzone.json", "room_marijuna.json",
    }
    if os.path.exists(rooms_dir):
        for fn in os.listdir(rooms_dir):
            if fn in playable_20:
                txt = open(os.path.join(rooms_dir, fn), encoding="utf-8", errors="ignore").read()
                for m in re.findall(r'"(spr_[A-Za-z0-9_]+|background_[A-Za-z0-9_]+|spd_[A-Za-z0-9_]+|mus_[A-Za-z0-9_]+|snd_[A-Za-z0-9_]+)"', txt):
                    refs.add(m)
    return refs


def main():
    fps_map = read_droid_sprite_fps()
    man_path = os.path.join(SPR_DIR, "sprite_manifest.json")
    sm = json.load(open(man_path))
    am_path = os.path.join(AUD_DIR, "audio_manifest.json")
    am = json.load(open(am_path))

    # Build explicit list of unused/junk sprites to remove cleanly
    rm_sprites = {
        # NSFW / meme junk
        "spr_cucumbers", "spr_topsecr",
        # Minigame
        "spr_mini_border", "spr_minisnoc", "spr_minisnoc_charg", "spr_minisnoc_extra",
        "spr_minisnoc_graveyard", "spr_minisnoc_hit", "spr_minisnoc_mcbigtasty",
        "spr_minisnoc_spin", "spr_minisnoc_text", "spr_blueshperes_sphere",
        # Broken / unused bloat & old GM menu chrome
        "spr_ravinemist_fog2", "spr_menu_servers", "spr_menu_text",
        "spr_achivements", "spr_menu_credits", "spr_menu_bars", "spr_menu_buttons",
        "spr_logo", "spr_logo_logos", "spr_badluck", "spr_badluck2", "spr_badluck3",
        "spr_pay_us_money", "spr_pay_us_money2", "spr_luigikid",
        "spr_sota", "spr_sota2", "spr_sota3", "spr_goodperson", "spr_selfinsert2",
        "spr_menu_textbox", "spr_menu_textpanel", "spr_menu_slider", "spr_menu_error",
        "spr_menu_waiting", "spr_menu_connection", "spr_menu_links", "spr_menu_links2",
        # Fart Zone ghost entries
        "background_test", "spr_boom", "spr_merfurmu",
    }
    for sname in list(sm["sprites"].keys()):
        if sname.startswith("spr_pr_"):
            rm_sprites.add(sname)

    # Safety check: verify NONE of our Remake Phase-6 keep items are in rm_sprites
    keep_check = {
        "spr_menu_rings", "spr_menu_redrings", "spr_menu_demon", "spr_menu_sudden",
        "spr_menu_escape", "spr_menu_diff", "spr_menu_spin", "spr_menu_hit",
        "spr_menu_par", "spr_menu_reb", "spr_menu_steal", "spr_menu_lobbyicon",
        "spr_lobby_exeicon5", "spr_lobby_exeicon_rewrite", "spr_menu_chicons",
        "spr_titlecard1", "spr_titlecard2", "spr_timeover", "spr_youkilledeveryone",
        "spr_results_icons", "spr_playerhealth_demon", "spr_playerhealth_redring",
        "spr_playerhealth_hit", "spr_ring_sparkle", "spr_shard_sparkle",
        "spr_shieldbreak", "spr_shieldbreak2", "spr_shockparticle", "spr_heal",
        "spr_heal_part", "spr_dust", "spr_blood1", "spr_exetior_stompland",
        "spr_lobby_dicon",
    }
    assert not (rm_sprites & keep_check), f"Conflict: {rm_sprites & keep_check}"

    # 1. Remove targeted sprites & restore real FPS from game.droid
    removed_spr_count = 0
    fps_updated = 0
    for sname in list(sm["sprites"].keys()):
        if sname in rm_sprites:
            del sm["sprites"][sname]
            removed_spr_count += 1
            continue
        if sname in fps_map:
            real_fps = fps_map[sname]
            cur_fps = sm["sprites"][sname].get("fps", 0.0)
            # Only overwrite if mismatched and avoid setting 0 fps on animated sprites
            if abs(cur_fps - real_fps) > 0.05 and (real_fps > 0.0 or len(sm["sprites"][sname]["frames"]) <= 1):
                sm["sprites"][sname]["fps"] = real_fps
                fps_updated += 1
        # Keep Remake guide demos and menu icons in "menus" module so evict_except(&["menus"]) keeps them!
        if sname.startswith("spr_menu_") or sname.startswith("spr_lobby_") or sname == "spr_results_icons":
            sm["sprites"][sname]["module"] = "menus"

    # 2. Rebuild compacted `files` & `file_modules` removing orphans & missing Fart Zone paths
    old_files = sm["files"]
    old_mods = sm.get("file_modules", [])
    used_file_indices = {}
    new_files = []
    new_mods = []
    files_to_keep_rel = set()

    for sname, sdef in sm["sprites"].items():
        mod = sdef.get("module", "core")
        new_frames = []
        for fr in sdef["frames"]:
            new_fr = []
            for p in fr:
                oi = p["file"]
                rel = old_files[oi]
                abs_p = os.path.join(SPR_DIR, rel)
                if not os.path.exists(abs_p):
                    raise RuntimeError(f"Missing sprite piece on disk for kept sprite {sname}: {rel}")
                if rel not in used_file_indices:
                    used_file_indices[rel] = len(new_files)
                    new_files.append(rel)
                    if sname.startswith("spr_menu_") or sname.startswith("spr_lobby_") or sname == "spr_results_icons":
                        new_mods.append("menus")
                    elif oi < len(old_mods):
                        new_mods.append(old_mods[oi])
                    else:
                        new_mods.append(mod)
                    files_to_keep_rel.add(rel)
                np = dict(p)
                np["file"] = used_file_indices[rel]
                new_fr.append(np)
            new_frames.append(new_fr)
        sdef["frames"] = new_frames

    sm["files"] = new_files
    sm["file_modules"] = new_mods
    assert len(sm["files"]) == len(sm["file_modules"])

    # Delete PNG files in assets/sprites/ no longer referenced by sprite_manifest.json
    deleted_spr_bytes = 0
    deleted_spr_files = 0
    for dp, _, fns in os.walk(SPR_DIR):
        for fn in fns:
            if not fn.endswith(".png"):
                continue
            abs_p = os.path.join(dp, fn)
            rel = os.path.relpath(abs_p, SPR_DIR).replace("\\", "/")
            if rel not in files_to_keep_rel:
                deleted_spr_bytes += os.path.getsize(abs_p)
                deleted_spr_files += 1
                os.remove(abs_p)

    # Remove unused masks & Map_21_Fart_Zone mask leftovers
    used_masks = {os.path.basename(sdef["mask"]) for sdef in sm["sprites"].values() if sdef.get("mask")}
    masks_dir = os.path.join(SPR_DIR, "masks")
    if os.path.exists(masks_dir):
        for fn in os.listdir(masks_dir):
            if fn not in used_masks:
                deleted_spr_bytes += os.path.getsize(os.path.join(masks_dir, fn))
                os.remove(os.path.join(masks_dir, fn))

    # Remove empty directories under assets/sprites
    for dp, dirs, files in os.walk(SPR_DIR, topdown=False):
        if dp != SPR_DIR and not os.listdir(dp):
            os.rmdir(dp)

    with open(man_path, "w") as f:
        json.dump(sm, f)

    # 3. Clean audio_manifest.json + remove NSFW, minigame & unused large tracks
    rm_audio_ids = {
        "snd_penis",
        "mus_bluespheres", "mus_minigame",
        "snd_ministart", "snd_minidie", "snd_minispin", "snd_miniextra", "snd_minibal", "snd_minidestroy",
        "mus_dotdotdot2", "mus_mindfuck", "snd_bos",
        "snd_chaos_vineboom", "snd_chaos_pizza", "snd_fnac", "snd_boohoo", "snd_nono",
        "snd_mermer", "snd_sisi_notice",
    }
    keep_audio_files = set()
    new_sounds = []
    deleted_aud_bytes = 0
    deleted_aud_files = 0
    for s in am["sounds"]:
        if s["id"] in rm_audio_ids:
            continue
        p = os.path.join(AUD_DIR, s["path"])
        if os.path.exists(p):
            keep_audio_files.add(os.path.normpath(p))
            new_sounds.append(s)
        elif s.get("bank") == "unused":
            # Drop stale unused manifest stubs without files
            continue
    am["sounds"] = new_sounds
    with open(am_path, "w") as f:
        json.dump(am, f, indent=2)

    for dp, _, fns in os.walk(AUD_DIR):
        for fn in fns:
            if fn.endswith(".opus"):
                abs_p = os.path.normpath(os.path.join(dp, fn))
                if abs_p not in keep_audio_files:
                    deleted_aud_bytes += os.path.getsize(abs_p)
                    deleted_aud_files += 1
                    os.remove(abs_p)

    # 4. Remove dead legacy UI files & non-playable world files
    dead_files = [
        os.path.join(UI_DIR, "bg_shop_crimson.png"),
        os.path.join(UI_DIR, "bg_lobby_hero.png"),
        os.path.join(UI_DIR, "bg_lobby_hero_exe.png"),
        os.path.join(UI_DIR, "game_icon.png"),
        os.path.join(UI_DIR, "bg_lobby_silhouettes.png"),
        os.path.join(UI_DIR, "ui_char_slot_unsel.png"),
        os.path.join(UI_DIR, "ui_btn_back.png"),
        os.path.join(UI_DIR, "ico_row_mode.png"),
        os.path.join(WORLD_DIR, "eaquel_logo.png"),
        os.path.join(WORLD_DIR, "rooms_index.json"),
    ]
    for nm in ["menu", "lobby", "waiting", "logo", "connecting", "results", "message", "you_are_failure", "shadertest"]:
        dead_files.append(os.path.join(WORLD_DIR, "rooms", f"room_{nm}.json"))
    deleted_misc_bytes = 0
    for p in dead_files:
        if os.path.exists(p):
            deleted_misc_bytes += os.path.getsize(p)
            os.remove(p)
    shaders_dir = os.path.join(WORLD_DIR, "shaders")
    if os.path.exists(shaders_dir):
        for fn in os.listdir(shaders_dir):
            deleted_misc_bytes += os.path.getsize(os.path.join(shaders_dir, fn))
        shutil.rmtree(shaders_dir)

    print(f"FPS updated on {fps_updated} sprites (total kept sprites: {len(sm['sprites'])})")
    for gnm in ["spr_menu_rings", "spr_menu_redrings", "spr_menu_demon", "spr_menu_diff", "spr_menu_hit"]:
        print(f"  {gnm}: fps={sm['sprites'][gnm]['fps']}, module={sm['sprites'][gnm]['module']}, frames={len(sm['sprites'][gnm]['frames'])}")
    print(f"Sprite manifest: files={len(sm['files'])}, file_modules={len(sm['file_modules'])}")
    print(f"Removed {removed_spr_count} sprite defs, {deleted_spr_files} PNGs ({deleted_spr_bytes / 1048576:.2f} MB)")
    print(f"Removed {deleted_aud_files} audio files ({deleted_aud_bytes / 1048576:.2f} MB), active sounds={len(am['sounds'])}")
    print(f"Removed misc dead UI/world files ({deleted_misc_bytes / 1048576:.2f} MB)")


if __name__ == "__main__":
    main()
