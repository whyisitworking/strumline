import numpy as np,subprocess,sys,json
from numpy.lib.stride_tricks import sliding_window_view as sw
SR=22050;H=220;fr=SR/H
def load(p):
    b=subprocess.run(['ffmpeg','-v','error','-i',p,'-ac','2','-ar',str(SR),'-f','f32le','-'],capture_output=True,check=True).stdout
    return np.frombuffer(b,'<f4').reshape(-1,2).astype('f4')
def spec(y,N):
    y=np.pad(y,(N//2,N//2));w=np.hanning(N).astype('f4');n=1+(len(y)-N)//H;out=np.empty((n,N//2+1),'c8')
    for i in range(0,n,2000):out[i:i+2000]=np.fft.rfft(np.stack([y[k*H:k*H+N]*w for k in range(i,min(n,i+2000))]))
    return out,np.fft.rfftfreq(N,1/SR)
def med(X,k,ax):
    p=[(0,0),(0,0)];p[ax]=(k//2,k//2);Y=np.pad(X,p,'edge');out=np.empty_like(X)
    if ax==0:
        for c in range(0,X.shape[1],64):out[:,c:c+64]=np.median(sw(Y[:,c:c+64],k,0),-1)
    else:
        for c in range(0,X.shape[0],1000):out[c:c+1000]=np.median(sw(Y[c:c+1000],k,1),-1)
    return out
def peaks(d,win,thr,gap):
    k=int(win*fr);loc=np.convolve(d,np.ones(2*k+1)/(2*k+1),'same');mx=np.max(sw(np.pad(d,(3,3)),7),-1);i=np.where((d>=mx)&(d>loc+thr))[0];o=[]
    for j in i:
        if o and (j-o[-1])/fr<gap:
            if d[j]>d[o[-1]]:o[-1]=j
        else:o.append(j)
    return np.array(o,int)
def flux(L,m):d=np.maximum(0,L[2:][:,m]-L[:-2][:,m]).mean(1);return np.r_[0,d,0]
def beats(on,lo=70,hi=150):
    o=on-np.convolve(on,np.ones(80)/80,'same');o=np.maximum(0,o);o/=o.std()+1e-9;z=o-o.mean();ac=np.fft.irfft(np.abs(np.fft.rfft(z,2*len(z)))**2)[:400]
    best=max((sum(np.interp(60/b*fr*k,np.arange(400),ac)/k**.5 for k in(1,2,4))*np.exp(-.5*(np.log2(b/100)/.6)**2),b) for b in np.arange(lo,hi,.1))[1];P=60/best*fr
    D=o.copy();bk=np.zeros(len(o),int)-1;r=np.arange(int(P*.7),int(P*1.4));pen=-60*np.log(r/P)**2
    for i in range(r[-1],len(o)):
        q=D[i-r]+pen;j=q.argmax();
        if q[j]>0:D[i]+=q[j];bk[i]=i-r[j]
    i=len(o)-int(P)+D[-int(P):].argmax();B=[]
    while i>=0:B.append(i);i=bk[i]
    return best,np.array(B[::-1])/fr
def melody(x,X4,f,lo=48,hi=84):
    A=np.abs(X4);h=med(A[:,:950],17,0);p=med(A[:,:950],17,1);M=A[:,:950]*(h**2/(h**2+p**2+1e-12));f=f[:950]
    env=np.stack([np.convolve(r,np.ones(41)/41,'same') for r in M]);W=np.sqrt(M/(env+.02*M.max()+1e-9))*M**.25
    g=np.arange(lo,hi+.01,.2);sal=np.zeros((len(W),len(g)),'f4')
    for h_ in range(1,9):
        fb=440*2**((g-69)/12)*h_/f[1];ok=fb<940;i=fb[ok].astype(int);u=(fb[ok]-i).astype('f4');sal[:,ok]+=.8**(h_-1)*(W[:,i]*(1-u)+W[:,i+1]*u)
    sal-=np.median(sal,1,keepdims=True);sal/=np.percentile(sal.max(1),90)
    # steadiest path through the strongest pitches, free to jump but not to flutter
    J=np.minimum(np.abs(np.arange(len(g))[:,None]-np.arange(len(g))[None])*.035,.75).astype('f4');D=sal[0].copy();bk=np.zeros(sal.shape,'i2')
    for i in range(1,len(sal)):q=D[None]-J;j=q.argmax(1);bk[i]=j;D=q[np.arange(len(g)),j]+sal[i]
    path=np.zeros(len(sal),int);path[-1]=D.argmax()
    for i in range(len(sal)-1,0,-1):path[i-1]=bk[i,path[i]]
    return g[path],sal[np.arange(len(sal)),path]
def strength(A2,f2,pit):
    # loudness of the followed voice itself: the first six harmonics of its pitch
    o=np.zeros(len(pit),'f4');r=np.arange(len(pit))
    for h in range(1,7):
        b=np.minimum((440*2**((pit-69)/12)*h/f2[1]).round().astype(int),A2.shape[1]-2);o+=np.maximum(np.maximum(A2[r,b-1],A2[r,b]),A2[r,b+1])**2
    return 10*np.log10(o+1e-9)
def notes(pit,s,E,thr,rise=3.0,drop=26):
    P=np.median(sw(np.pad(pit,(4,4),'edge'),9),-1);n=len(P);sv=np.convolve(s,np.ones(7)/7,'same');top=np.percentile(E,95)
    v=(sv>thr)&(E>top-drop);R=np.zeros(n)
    for i in range(6,n-6):R[i]=E[i:i+5].max()-np.median(E[i-6:i-1])
    ev=[]
    i=0
    while i<n:                       # stretches of steady pitch
        if not v[i]:i+=1;continue
        j=i+1
        while j<n and v[j] and abs(P[j]-np.median(P[max(i,j-15):j]))<.7:j+=1
        if j-i>=7:ev.append([i,j,float(np.median(P[i:j]))])
        i=max(j,i+1)
    out=[]
    for i,j,p in ev:                 # split where the voice is struck again
        k=i;c=[q for q in range(i+10,j-6) if R[q]>=rise+1 and R[q]==R[max(0,q-6):q+7].max()]
        for q in c+[j]:
            if q-k>=7:out.append([k,q,p])
            k=q
    res=[]
    for i,j,p in out:
        att=R[max(0,i-5):i+6].max();i2=max(0,i-5)+int(R[max(0,i-5):i+6].argmax()) if att>=rise else i
        if res and (i-res[-1][1])<=6 and abs(p-res[-1][2])<.6 and att<rise+1:res[-1][1]=j;continue
        if res and att<rise and abs(p-res[-1][2])>=.6 and (j-i)<12:continue   # brief slide or flicker, not a note
        res.append([i2,j,p,att])
    return [[a[0]/fr,int(round(a[2])),(a[1]-a[0])/fr,float(a[3])] for a in res]
def run(p,thr=.45):
    x=load(p);m=x.mean(1);X,f=spec(m,1024);A=np.abs(X);L=np.log1p(100*A/np.percentile(A,99.9))
    on=flux(L,(f>30)&(f<9000));bpm,B=beats(on);A2,f2=spec(m,2048);A2=np.abs(A2);L2=np.log1p(60*A2/np.percentile(A2,99.9))
    low=flux(L2,(f2>35)&(f2<110));hi=flux(L,(f>2000)&(f<8000));kd=low/(np.percentile(low,99)+1e-9);cd=hi/(np.percentile(hi,99)+1e-9)
    X4,f4=spec(m,4096);pit,s=melody(x,X4,f4);onH=peaks(flux(L,(f>250)&(f<5000))/np.percentile(flux(L,(f>250)&(f<5000)),99),.3,.18,.09)
    return dict(x=m,A2=A2,f2=f2,bpm=bpm,beats=B,kd=kd,cd=cd,pit=pit,sal=s,onH=onH,E=(EE:=strength(A2,f2,pit)),mel=notes(pit,s,EE,thr),A=A,f=f,on=on,dur=len(m)/SR)
def score(est,ref,tol=.06):
    e=list(est);hit=0
    for r in ref:
        j=min(range(len(e)),key=lambda k:abs(e[k]-r),default=None)
        if j is not None and abs(e[j]-r)<=tol:hit+=1;e.pop(j)
    return round(hit/max(1,len(est)),2),round(hit/max(1,len(ref)),2)
if __name__=='__main__':
    N=json.load(open('ideas/notes.json'));R=run('ideas/track.mp3');print('bpm',R['bpm'],'beats',len(R['beats']),R['beats'][:4])
    for th in(.2,.3,.4,.5,.6):k=peaks(R['kd'],.4,th,.14)/fr;c=peaks(R['cd'],.4,th,.14)/fr;print('thr',th,'kick precision/recall',score(k,N['kick']),'clap',score(c,N['clap']))
    for th in(.3,.6):
      for rise in(2,3,4.5,6):
        q=notes(R['pit'],R['sal'],R['E'],th,rise);t=[a[0] for a in q];ok=0;off=[]
        for a in q:
            z=min(N['mel'],key=lambda r:abs(r[0]-a[0]));off.append(a[0]-z[0])
            if abs(z[0]-a[0])<.07 and (z[1]-a[1])%12==0:ok+=1
        print('melody thr',th,'rise',rise,'n',len(q),'of',len(N['mel']),'precision/recall',score(t,[r[0] for r in N['mel']],.06),'right note',round(ok/max(1,len(q)),2),'median lateness ms',round(1000*float(np.median([o for o in off if abs(o)<.07]))))
