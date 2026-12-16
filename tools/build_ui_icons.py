from PIL import Image, ImageDraw
FG=(240,236,228,255); SH=(161,25,40,255)
def finish(mask):
    out=Image.new('RGBA',mask.size,(0,0,0,0))
    sh=Image.new('RGBA',mask.size,SH); fg=Image.new('RGBA',mask.size,FG)
    m2=Image.new('L',mask.size,0); m2.paste(mask,(1,1))
    out.paste(sh,(0,0),m2); out.paste(fg,(0,0),mask)
    return out
def canvas(): 
    m=Image.new('L',(36,36),0); return m, ImageDraw.Draw(m)
icons={}
# refresh
m,d=canvas()
d.arc((5,6,30,31),start=-20,end=262,fill=255,width=4)
d.polygon([(16,0),(25,8),(16,16)],fill=255)
icons['icon_refresh']=m
# search
m,d=canvas()
d.ellipse((4,4,24,24),outline=255,width=4)
d.line((21,21,31,31),fill=255,width=5)
icons['icon_search']=m
# eye
m,d=canvas()
d.chord((2,8,33,40),start=200,end=340,fill=255)
d.chord((2,-4,33,28),start=20,end=160,fill=255)
inner=Image.new('L',(36,36),0); di=ImageDraw.Draw(inner)
di.chord((6,11,29,37),start=200,end=340,fill=255); di.chord((6,-1,29,25),start=20,end=160,fill=255)
m.paste(0,(0,0),inner)
d.ellipse((12,12,23,23),fill=255)
icons['icon_eye']=m
# lock
m,d=canvas()
d.arc((10,3,25,22),start=180,end=360,fill=255,width=4)
d.line((11,12,11,17),fill=255,width=4); d.line((24,12,24,17),fill=255,width=4)
d.rectangle((6,16,29,32),fill=255)
d.rectangle((16,21,19,27),fill=0)
icons['icon_lock']=m
# bot head
m,d=canvas()
d.rectangle((6,10,29,30),fill=255)
d.rectangle((10,15,14,19),fill=0); d.rectangle((21,15,25,19),fill=0)
d.rectangle((12,24,23,26),fill=0)
d.line((17,3,17,10),fill=255,width=3); d.ellipse((14,1,20,6),fill=255)
d.rectangle((3,16,5,24),fill=255); d.rectangle((30,16,32,24),fill=255)
icons['icon_bot']=m
import sys
outdir=sys.argv[1]
sheet=Image.new('RGBA',(len(icons)*46,40),(30,20,25,255))
for i,(n,mk) in enumerate(icons.items()):
    im=finish(mk); im.save(f'{outdir}/{n}.png'); sheet.paste(im,(5+i*46,2),im)
sheet.resize((sheet.width*6,240),Image.NEAREST).save('/tmp/new_icons.png')
