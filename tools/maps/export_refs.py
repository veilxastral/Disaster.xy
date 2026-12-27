#!/usr/bin/env python3
"""Map references for the image model: harita (all map tiles, magenta = empty, split
like parcalar.txt says) and arkaplan (background behind the tiles), plus a 16:9
background picture for the video start frame. Usage: export_refs.py <out_dir>"""
import json,os,sys,math,shutil
from PIL import Image, ImageChops
import os as _o
A=_o.path.join(_o.path.dirname(_o.path.abspath(__file__)),'..','..','assets')
# Light/shadow overlays stay as they are: not part of the map art.
LIGHT={'spr_am_tiles2','spr_deserttown_tiles3'}
FACADE_DEPTH=-400
def regen_layers(r):
    return [t for t in r.get('tile_layers',[]) if t.get('visible',True) and t.get('alpha',1.0)>0 and t['sprite'] not in LIGHT]
OUT=sys.argv[1]
M=json.load(open(f'{A}/sprites/sprite_manifest.json'))
files=M['files']; S=M['sprites']
cache={}
def atlas(i):
    if i not in cache: cache[i]=Image.open(f'{A}/sprites/'+files[i]).convert('RGBA')
    return cache[i]
def frame(name,i=0):
    s=S[name].get('orig') or S[name]; im=Image.new('RGBA',(s['width'],s['height']))
    for p in s['frames'][i]:
        a=atlas(p['file']); im.alpha_composite(a.crop((p['sx'],p['sy'],p['sx']+p['w'],p['sy']+p['h'])),(p['dx'],p['dy']))
    sc=s.get('scale',1.0) or 1.0
    if sc!=1.0: im=im.resize((round(s['width']*sc),round(s['height']*sc)),Image.LANCZOS)
    return im
def mag(im):
    b=Image.new('RGBA',im.size,(255,0,255,255)); b.alpha_composite(im); return b.convert('RGB')
def argb(c): return ((c>>16)&255,(c>>8)&255,c&255,(c>>24)&255)
LEVELS=["hideandseek2","ravinemist","dotdotdot","deserttown","youcantrun","limpcity","notperfect","kindandfair","act9","nastyparadise","pricelessfreedom","volcanovalley","greenhill","majongforest","angelisland","torturecave","dartower","haundream","weedzone","marijuna"]
OV=64
lines=[]
for n,name in enumerate(LEVELS,1):
    r=json.load(open(f'{A}/world/rooms/room_{name}.json'))
    W,H=r['width'],r['height']
    d=f'{OUT}/{n:02d}_{name}'; os.makedirs(d,exist_ok=True)
    def compose(lays):
        c=Image.new('RGBA',(W,H))
        for tl in sorted(lays,key=lambda t:-t['depth']):
            s=S[tl['sprite']]
            for i in range(len(s['frames'])):
                c.alpha_composite(frame(tl['sprite'],i),(i*(s.get('orig') or s)['width'],max(0,int(tl['y_offset']))))
        return c
    lays=regen_layers(r)
    comp=compose(lays)
    inner=None
    if any(t['depth']==FACADE_DEPTH for t in lays):
        inner=compose([t for t in lays if t['depth']!=FACADE_DEPTH])
    # split decision: aspect <=2.85 and long side <=4700
    parts=1
    while (W/parts)/H>2.85 or W/parts>4700: parts+=1
    if W>4700 and H>2400 and parts==1: parts=2
    rng=[]
    if parts==1:
        mag(comp).save(f'{d}/harita.png',optimize=True); rng=[(0,W)]
        if inner is not None: mag(inner).save(f'{d}/harita_ic.png',optimize=True)
        lines.append(f'{n:02d}_{name}: harita.png tek parça, {W}x{H} px')
    else:
        step=W/parts
        for p in range(parts):
            x0=max(0,int(round(p*step))-OV); x1=min(W,int(round((p+1)*step))+OV)
            mag(comp.crop((x0,0,x1,H))).save(f'{d}/harita_parca{p+1}.png',optimize=True); rng.append((x0,x1))
            if inner is not None: mag(inner.crop((x0,0,x1,H))).save(f'{d}/harita_ic_parca{p+1}.png',optimize=True)
        desc=', '.join(f'parca{i+1} x={a}-{b}' for i,(a,b) in enumerate(rng))
        lines.append(f'{n:02d}_{name}: {parts} parça (soldan sağa), harita {W}x{H} px; {desc}. Parçalar {OV} px üst üste biniyor.')
    # background composite (screen-space parallax), skip layers drawn in front of tiles
    tmin=min(t['depth'] for t in r['tile_layers'])
    bls=[l for l in r['layers'] if l['kind']=='Background' and l.get('visible',True) and l['depth']>tmin]
    bls.sort(key=lambda l:-l['depth'])
    spr=[l for l in bls if l.get('sprite') in S]
    if not spr: continue
    BW=max(480,max(S[l["sprite"]]["width"] for l in spr))
    BH=max(270,max(int(l['y'])+S[l['sprite']]['height'] for l in spr if not l['vtiled']) if any(not l['vtiled'] for l in spr) else 270)
    bg=Image.new('RGBA',(BW,BH),(0,0,0,255))
    for l in bls:
        if not l.get('sprite'):
            bg.alpha_composite(Image.new('RGBA',(BW,BH),argb(l['colour']))); continue
        if l['sprite'] not in S: continue
        f=frame(l['sprite'],0)
        c=argb(l['colour'])
        if c[:3]!=(255,255,255):
            t=Image.new('RGBA',f.size,(c[0],c[1],c[2],255)); a=f.getchannel('A'); f=ImageChops.multiply(f,t); f.putalpha(a)
        x0=int(l['x'])%f.width if l['htiled'] else int(l['x']); y0=int(l['y'])
        xs=range(x0-f.width,BW,f.width) if l['htiled'] else [x0]
        ys=range(y0%f.height-f.height,BH,f.height) if l['vtiled'] else [y0]
        for x in xs:
            for y in ys: bg.alpha_composite(f,(x,y)) if 0<=x and 0<=y and x+f.width<=BW and y+f.height<=BH else bg.paste(f,(x,y),f)
    # 16:9 picture for the video start frame: tile sideways, or crop the middle.
    tw=round(BH*16/9)
    if BW>=tw:
        b169=bg.crop(((BW-tw)//2,0,(BW-tw)//2+tw,BH))
    else:
        b169=Image.new('RGBA',(tw,BH))
        for x in range(0,tw,BW): b169.paste(bg,(x,0))
    b169.convert('RGB').resize((tw*4,BH*4),Image.NEAREST).resize((1920,1080),Image.LANCZOS).save(f'{d}/arkaplan_16x9.png',optimize=True)
    bg=bg.convert('RGB').resize((BW*3,BH*3),Image.NEAREST)
    bp=1
    while bg.width/bp/bg.height>2.85: bp+=1
    if bp==1:
        bg.save(f'{d}/arkaplan.png',optimize=True)
        lines[-1]+=f' arkaplan.png {bg.width}x{bg.height} (oyunda {BW}x{BH}, yatayda tekrar ediyor).'
    else:
        st=bg.width/bp
        for p in range(bp): bg.crop((int(p*st),0,int((p+1)*st),bg.height)).save(f'{d}/arkaplan_parca{p+1}.png',optimize=True)
        lines[-1]+=f' Arka plan {bp} parça (arkaplan_parca1..{bp}, soldan sağa, toplam {bg.width}x{bg.height}, yatayda tekrar ediyor).'
open(f'{OUT}/parcalar.txt','w').write('\n'.join(lines)+'\n')
print('\n'.join(lines))
