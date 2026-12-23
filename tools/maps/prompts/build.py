import os, sys, shutil, glob, re
from PIL import Image
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from maps import MAPS
import argparse
ap=argparse.ArgumentParser(description='Build the Disaster_Görsel folders: refs from export_refs.py + prompts');ap.add_argument('refs');ap.add_argument('out');_a=ap.parse_args()
REF=_a.refs; OUT=_a.out
shutil.rmtree(OUT, ignore_errors=True); os.makedirs(OUT)
parts_txt={l.split(':')[0]:l for l in open(f'{REF}/parcalar.txt').read().splitlines()}
STYLE=("Style: high-detail hand-painted 2D side-view game art, the same style as a modern 2D horror platformer, "
       "crisp clean edges, readable shapes, dark eerie mood, soft light from above. "
       "No text, no letters, no logos, no characters, no people, no faces of real people, no UI, no watermark, no frame or border.")
def map_prompt(theme, k, n, inner=False):
    part = " " if n==1 else (f" This image is part {k} of {n} of one wide level, from left to right. "
                            + ("" if k==1 else f"Match the style, colours and lighting of part {k-1}, which is attached as a second image; the left edge of this part continues the right edge of part {k-1}. "))
    what = "the inside of the buildings of this level (rooms, floors and walls seen from inside)" if inner else "this 2D side-view platform game level"
    return (f"Repaint {what}. The attached picture is the exact layout: every coloured shape is solid ground, wall, ceiling or platform, "
            f"and every flat magenta (#FF00FF) area is empty air.{part}"
            "Keep the layout exactly: the same picture size and the same width-to-height ratio, every edge, step, slope, hole and thin platform in the same place, "
            "nothing added, nothing moved, nothing removed. "
            f"Repaint only the solid shapes as {theme}. "
            "Leave every magenta area flat pure #FF00FF with nothing in it: no sky, no background, no props, no shadow, no glow. "
            + STYLE)
def bg_prompt(theme, motion):
    return (f"Repaint the attached picture as a 16:9 background for a 2D side-view horror platform game: {theme}. "
            "Keep the same composition and colour mood as the attached picture. It sits far behind the playable level, so keep it a little darker, softer and less detailed than the level, "
            "with no solid floor or platforms that a player could think they can stand on. "
            f"Make it easy to animate later: {motion}. " + STYLE)
def video_prompt(motion):
    return ("Seamless looping ambient background. The camera is completely still: no pan, no zoom, no shake, no cut. "
            f"Only this moves, slowly and gently: {motion}. "
            "Nothing new appears, nothing leaves the picture, the lighting and colours stay the same, and the last frame matches the first frame exactly so the clip loops. "
            "No characters, no people, no text. Keep the art style of the picture.")
rows=[]
for i,(room,name,mt,bt,mo) in enumerate(MAPS,1):
    src=f'{REF}/{i:02d}_{room}'
    dname=f"{i:02d}_{re.sub(r'[^A-Za-z0-9]+','_',name).strip('_') or 'Dot_Dot_Dot'}"
    d=f'{OUT}/{dname}'; os.makedirs(d)
    hp=sorted(glob.glob(f'{src}/harita*.png'))
    outer=[p for p in hp if '_ic' not in p]; inner=[p for p in hp if '_ic' in p]
    n=len(outer); step=1
    lines=[]
    for k,p in enumerate(outer,1):
        tag=f"{step}_harita" + ("" if n==1 else f"_parca{k}")
        shutil.copy(p,f'{d}/{tag}.png'); open(f'{d}/{tag}_prompt.txt','w').write(map_prompt(mt,k,n)+"\n")
        w,h=Image.open(p).size; lines.append(f"{tag}.png  {w}x{h}  oran {w/h:.2f}")
    if inner:
        step=2
        for k,p in enumerate(inner,1):
            tag=f"{step}_harita_ic" + ("" if len(inner)==1 else f"_parca{k}")
            shutil.copy(p,f'{d}/{tag}.png'); open(f'{d}/{tag}_prompt.txt','w').write(map_prompt(mt,k,len(inner),inner=True)+"\n")
            w,h=Image.open(p).size; lines.append(f"{tag}.png  {w}x{h}  oran {w/h:.2f} (binaların içi)")
    step+=1
    shutil.copy(f'{src}/arkaplan_16x9.png',f'{d}/{step}_arkaplan.png')
    open(f'{d}/{step}_arkaplan_prompt.txt','w').write(bg_prompt(bt,mo)+"\n")
    lines.append(f"{step}_arkaplan.png  1920x1080  16:9")
    step+=1
    open(f'{d}/{step}_video_prompt.txt','w').write(video_prompt(mo)+"\n")
    lines.append(f"{step}_video_prompt.txt  (başlangıç ve bitiş karesi: ürettiğin arka plan)")
    open(f'{d}/BILGI.txt','w').write(f"{name}  (oyundaki adı: room_{room})\n\n"+"\n".join(lines)+"\n")
    rows.append((dname,n,bool(inner)))
print(rows)
