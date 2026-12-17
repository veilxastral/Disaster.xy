import sys,subprocess,json,numpy as np
src=sys.argv[1]; name=src.split('/')[-1][:-5]
st={json.loads(l)['f']:json.loads(l) for l in open('/home/user/mus/stats.jsonl')}[name]
JINGLE=name in('mus_logo','mus_exewin','mus_survwin')
def dec(af=None):
  cmd=['ffmpeg','-v','error','-i',src]+(['-af',af] if af else [])+['-ac','2','-ar','48000','-f','f32le','-']
  return np.frombuffer(subprocess.run(cmd,capture_output=True).stdout,np.float32).reshape(-1,2).copy()
old=dec()
notes=[]
declip=st['clip']>100
a=dec('adeclip') if declip else old.copy()
if declip: notes.append('declip')
m=np.abs(a).max(1); th=10**(-50/20); nz=np.nonzero(m>th)[0]
s0=max(0,nz[0]-480); s1=min(len(a),nz[-1]+480)
if s0>2400 or len(a)-s1>2400: notes.append(f'trim {s0/48000:.2f}+{(len(a)-s1)/48000:.2f}s')
else: s0,s1=0,len(a)
a=a[s0:s1]
N=2880 # 60 ms
if JINGLE:
  f=np.linspace(1,0,N)[:,None]; a[-N:]*=f
  notes.append('fade-out')
else:
  jump=np.abs(a[-1]-a[0]).max(); endloud=20*np.log10(np.sqrt((a[-2400:]**2).mean())+1e-9)
  if jump>0.03 or endloud>-45:
    fi=np.sin(np.linspace(0,np.pi/2,N))[:,None]**2; fo=1-fi
    head=a[:N].copy(); a=a[N:]; a[-N:]=a[-N:]*fo+head*fi
    notes.append('seam xfade')
pk=np.abs(a).max(); target=10**(-1.0/20); g=1.0
if pk>target: g=target/pk; a*=g; notes.append(f'headroom {20*np.log10(g):.1f} dB')
raw=a.astype(np.float32).tobytes()
out=f'/home/user/mus/new/{name}.opus'
br=int(subprocess.run(['ffprobe','-v','error','-show_entries','format=bit_rate','-of','csv=p=0',src],capture_output=True,text=True).stdout.strip() or 96000)
BR=str(max(64,min(112,round(br/1000/8)*8)))+'k'
subprocess.run(['ffmpeg','-v','error','-y','-f','f32le','-ac','2','-ar','48000','-i','-','-c:a','libopus','-b:a',BR,'-vbr','on','-application','audio',out],input=raw,check=True)
def mp3(x,path):
  subprocess.run(['ffmpeg','-v','error','-y','-f','f32le','-ac','2','-ar','48000','-i','-','-b:a','96k',path],input=np.ascontiguousarray(x,np.float32).tobytes(),check=True)
L=48000*3
# seam clips as the game loops them, scaled to in-game relative level (same for both)
mp3(np.concatenate([old[-L:],old[:L]]),f'/home/user/listen/m/{name}_seam_old.mp3')
mp3(np.concatenate([a[-L:],a[:L]])/g,f'/home/user/listen/m/{name}_seam_new.mp3')
ex=None
if declip:
  c=(np.abs(old)>=0.999).any(1).astype(np.float32); w=48000*6
  cc=np.concatenate([[0],np.cumsum(c)]); cs=cc[48000:]-cc[:-48000]; i=int(np.argmax(cs)); i=max(0,min(len(old)-w,i-24000))
  mp3(old[i:i+w],f'/home/user/listen/m/{name}_ex_old.mp3')
  j=max(0,i-s0-(0 if JINGLE else N)); mp3(a[j:j+w]/g,f'/home/user/listen/m/{name}_ex_new.mp3'); ex=True
newclip=int((np.abs(a/g)>=0.999).sum())
import os
print(json.dumps(dict(f=name,notes=notes,gain=float(g),ex=bool(ex),old_kb=os.path.getsize(src)//1024,new_kb=os.path.getsize(out)//1024,old_clip=st['clip'],new_clip=newclip,old_dur=st['dur'],new_dur=round(len(a)/48000,2))))
