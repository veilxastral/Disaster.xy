import sys,subprocess,json,re,numpy as np
f=sys.argv[1]
o=subprocess.run(['ffmpeg','-nostats','-i',f,'-af','ebur128=peak=true','-f','null','-'],capture_output=True,text=True).stderr
I=float(re.findall(r'I:\s+(-?[\d.]+) LUFS',o)[-1]); TP=float(re.findall(r'Peak:\s+(-?[\d.]+) dBFS',o)[-1]); LRA=float(re.findall(r'LRA:\s+(-?[\d.]+) LU',o)[-1])
raw=subprocess.run(['ffmpeg','-v','error','-i',f,'-ac','2','-ar','48000','-f','f32le','-'],capture_output=True).stdout
a=np.frombuffer(raw,np.float32).reshape(-1,2); m=np.abs(a).max(1)
th=10**(-50/20); nz=np.nonzero(m>th)[0]
lead=nz[0]/48000 if len(nz) else 0; trail=(len(m)-1-nz[-1])/48000 if len(nz) else 0
w=2400; r=lambda x:20*np.log10(np.sqrt((x**2).mean())+1e-9)
end=r(a[-w:]); start=r(a[:w]); jump=float(np.abs(a[-1]-a[0]).max())
clip=int((np.abs(a)>=0.999).sum())
print(json.dumps(dict(f=f.split('/')[-1][:-5],dur=round(len(a)/48000,2),lufs=I,tp=TP,lra=LRA,lead=round(float(lead),2),trail=round(float(trail),2),end_db=round(float(end),1),start_db=round(float(start),1),jump=round(float(jump),3),clip=clip)))
