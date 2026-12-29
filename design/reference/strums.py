import pickle,json,numpy as np
Sx='/private/tmp/claude-501/s/696056098552/scratchpad/song/';fr=22050/220
F,fl=pickle.load(open(Sx+'F.pkl','rb'));N=json.load(open('ideas/notes.json'));off,P=N['off'],N['beat'];dur=N['end']
loc=lambda i:np.percentile(fl[max(0,i-250):i+250],97)
o=[]
for j in range(int(np.floor(-off/P*4)),int((dur-off)/P*4)):
    c=off+j*P/4+.015;a,b=int(np.ceil((c-.05)*fr)),int((c+.05)*fr)
    if a<3 or b>len(fl)-4:continue
    i=a+int(fl[a:b+1].argmax());v=fl[i]/loc(i)
    if fl[i]<fl[i-1] or fl[i]<fl[i+1]:continue           # must be a real attack, not the edge of another one
    if fl[i]<.12:continue
    if v>=(.22 if j%2==0 else .55):o.append([round(i/fr,3),float(v),j])
V=np.array([x[1] for x in o])
for i,x in enumerate(o):
    w=V[max(0,i-24):i+25];x[1]=round(float((w<V[i]).mean()),2)   # how strong among its neighbours
t=np.array([x[0] for x in o]);e=np.array([x[2]%2==0 for x in o])
print('strums',len(o),'half-beat',int(e.sum()),'quick',int((~e).sum()),'shortest gap',round(float(np.diff(t).min()),3),'longest gaps',sorted([(round(float(g),2),round(float(t[i]),1)) for i,g in enumerate(np.diff(t))])[-5:])
for n,a,b in N['sec']:
    slots=int((b-a)/(P/2));m=(t>=a)&(t<b);print(n,round(a),'half beats covered %d%%'%(100*(m&e).sum()/slots),'per second',round(m.sum()/(b-a),2))
bars=np.floor((t-N['t0'])/N['bar']).astype(int);print('per bar',np.bincount(bars[bars>=0],minlength=48).tolist())
N['strum']=[x[:2] for x in o];json.dump(N,open('ideas/notes.json','w'),separators=(',',':'))
