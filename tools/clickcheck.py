import subprocess,json,numpy as np,sys
R=48000
def dec(p):return np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i',p,'-ac','1','-ar',str(R),'-f','f32le','-'],capture_output=True,check=True).stdout,'<f4').astype(float)
a=dec(sys.argv[1]);b=dec(sys.argv[2]);T=json.load(open(sys.argv[3]))
print('lengths',len(a)/R,len(b)/R)
n=min(len(a),len(b));d=b[:n]-.6*a[:n]
t=np.arange(int(.012*R))/R;c=np.cos(2*np.pi*1800*t)*np.exp(-350*t);o=[]
for s,v in T['strums']:
    k=int(s*R)
    if v<.5 or k<2000 or k+3000>n:continue
    w=np.correlate(d[k-1500:k+1500+len(c)],c,'valid');o.append((w.argmax()-1500)/R*1000)
o=np.array(o);print('clicks',len(o),'offset ms: median %.2f, worst %.2f'%(np.median(o),abs(o).max()),'first',o[:3].round(2),'last',o[-3:].round(2))
