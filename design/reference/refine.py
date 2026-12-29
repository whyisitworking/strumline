import sys,json,os,pickle;sys.path.insert(0,'/private/tmp/claude-501/s/696056098552/scratchpad/song')
import detect as D
from detect import *
def lead(p,lo):
    # keep what sits in the centre of the stereo picture, where a lead voice normally is
    x=load(p);X4m,f4=spec(x.mean(1),4096);X4s,_=spec((x[:,0]-x[:,1])/2,4096);g=np.maximum(0,1-1.2*np.abs(X4s)/(np.abs(X4m)+1e-9));C=X4m*g
    hp=np.clip((f4-120)/130,0,1);pit,s=melody(None,C*hp,f4,lo,84);A2,f2=spec(x.mean(1),2048);S2,_=spec((x[:,0]-x[:,1])/2,2048);A2=np.abs(A2);A2=A2*np.maximum(0,1-1.2*np.abs(S2)/(A2+1e-9));E=strength(A2,f2,pit)
    return pit,s,E,A2,f2
def sure(q,E,near,att):
    L=np.array([E[int(a[0]*fr):int(a[0]*fr)+14].max() for a in q]);t=np.array([a[0] for a in q]);o=[]
    for i,a in enumerate(q):
        m=np.abs(t-a[0])<1.2;same=o and a[1]==o[-1][1]
        if L[i]<np.percentile(L[m],80)-near:continue
        if a[3]<(att if same else att*.5):continue
        if o and a[0]-o[-1][0]<.12:continue
        o.append(a)
    return o
def grid(kd,cd,guess,dur):
    # one steady tempo: try every tempo and offset near the guess against the drum hits
    n=len(kd);tt=np.arange(n)/fr;best=(0,)
    d=np.maximum(kd,cd);d=d-d.mean()
    for bpm in np.arange(guess*.985,guess*1.015,.01):
        P=60/bpm/2;z=np.abs((d*np.exp(-2j*np.pi*tt/P)).sum())
        if z>best[0]:best=(z,bpm,np.angle((d*np.exp(-2j*np.pi*tt/P)).sum()))
    _,bpm,ph=best;P=60/bpm;off=(-ph/(2*np.pi)*P/2)%(P/2)
    def at(o,a):i=((np.arange(o,dur,P))*fr).round().astype(int);i=i[(i>4)&(i<n-5)];return np.array([a[k-4:k+5].max() for k in i])
    if at(off,kd).mean()-at(off,cd).mean()<at(off+P/2,kd).mean()-at(off+P/2,cd).mean():off+=P/2
    return bpm,off%P,z/len(d)
def pic(path,A2,f2,q,t0,t1,extra=()):
    a,b=int(t0*fr),int(t1*fr);ms=np.arange(46,92,.25);fb=440*2**((ms-69)/12)/f2[1];i=fb.astype(int);u=fb-i;Z=A2[a:b];Z=20*np.log10(Z[:,i]*(1-u)+Z[:,i+1]*u+1e-6).T[::-1];Z=np.clip((Z-np.percentile(Z,40))/(np.percentile(Z,99.7)-np.percentile(Z,40)),0,1)
    im=np.repeat(np.repeat((Z*200).astype('u1'),4,0),2,1);im=np.stack([im]*3,-1)
    for n in q:
        if t0<=n[0]<t1:
            x=int((n[0]-t0)*fr*2);y=int((92-n[1])*16);w=max(6,int(n[2]*fr*2));im[max(0,y-5):y+5,x:x+w]=im[max(0,y-5):y+5,x:x+w]//2+np.array([120,40,0],'u1');im[max(0,y-14):y+14,x:x+3]=[255,220,0]
    for t in extra:
        if t0<=t<t1:im[-14:,int((t-t0)*fr*2):int((t-t0)*fr*2)+4]=[80,200,255]
    subprocess.run(['ffmpeg','-v','error','-y','-f','rawvideo','-pix_fmt','rgb24','-s',f'{im.shape[1]}x{im.shape[0]}','-i','-',path],input=im.tobytes(),check=True)
if __name__=='__main__':
    N=json.load(open('ideas/notes.json'));pit,s,E,A2,f2=lead('ideas/track.mp3',58);ref=[r[0] for r in N['mel']]
    for near in(5,8,12):
        for att in(2,3.5,5):
            q=sure(notes(pit,s,E,.4,2.5),E,near,att);ok=sum(any(abs(r[0]-a[0])<.06 and r[1]%12==a[1]%12 for r in N['mel']) for a in q);print('near',near,'att',att,'n',len(q),'P/R',score([a[0] for a in q],ref),'right pitch',round(ok/len(q),2))
    sp=os.path.expanduser('~/Downloads/song1-country.m4a');R=pickle.load(open('/private/tmp/claude-501/s/696056098552/scratchpad/song/R.pkl','rb'));bpm,off,z=grid(R['kd'],R['cd'],93.4,R['dur']);print('steady grid',round(bpm,3),'offset',round(off,3),'strength',round(z,3))
    for a in range(0,180,30):
        n=slice(int(a*fr),int((a+30)*fr));P=60/bpm/2;d=np.maximum(R['kd'],R['cd'])[n];tt=np.arange(n.start,n.start+len(d))/fr;c=((d-d.mean())*np.exp(-2j*np.pi*(tt-off)/P)).sum();print(a,'s: drums run',round(1000*-np.angle(c)/2/np.pi*P*-1),'ms from the grid, strength',round(abs(c)/len(d),3))
    pit,s,E,A2,f2=lead(sp,50);q=sure(notes(pit,s,E,.4,2.5),E,8,3);print('song notes',len(q),'per s',round(len(q)/R['dur'],2),'pitch',np.percentile([a[1] for a in q],[5,25,50,75,95]))
    pickle.dump((pit,s,E,A2,f2,q,bpm,off),open('/private/tmp/claude-501/s/696056098552/scratchpad/song/L.pkl','wb'));b=np.arange(off,R['dur'],60/bpm)
    for k,t in enumerate((2,40,88)):pic(f'/private/tmp/claude-501/s/696056098552/scratchpad/song/p{k}.png',A2,f2,q,t,t+7,b)
