import sys;sys.path.insert(0,'/private/tmp/claude-501/s/696056098552/scratchpad/song')
import pickle,json;from detect import *
Sx='/private/tmp/claude-501/s/696056098552/scratchpad/song/'
R=pickle.load(open(Sx+'R.pkl','rb'));N=json.load(open('ideas/notes.json'));off,P=N['off'],N['beat']
print('fr',fr,'beat',P,'off',off,'t0',N['t0'])
X,f=spec(R['x'],1024);A=np.log1p(300*np.abs(X)/np.abs(X).max())
bands={'low 60-200':(60,200),'body 200-800':(200,800),'pick 1.5-5k':(1500,5000),'air 6-12k':(6000,12000)}
F={}
for k,(a,b) in bands.items():
    s=(f>=a)&(f<b);d=np.maximum(0,A[2:,s]-A[:-2,s]).mean(1);F[k]=np.r_[0,0,d]
fl=F['body 200-800']/np.percentile(F['body 200-800'],99)+F['pick 1.5-5k']/np.percentile(F['pick 1.5-5k'],99)
pickle.dump((F,fl),open(Sx+'F.pkl','wb'))
def pk(d,lo,gap=.07):
    w=int(gap*fr);o=[]
    for i in range(w,len(d)-w):
        if d[i]>=lo and d[i]==d[i-w:i+w+1].max():o.append(i)
    return np.array(o)
k=pk(fl,.35)
print('onsets first 16 s: time, position in beats, strength by band')
for i in k:
    t=i/fr
    if t<16:print('%.3f  %6.2f  '%(t,(t-off)/P),' '.join('%.2f'%(F[b][i-2:i+3].max()/np.percentile(F[b],99)) for b in bands))
# average onset strength at each 1/12 of a beat by section
for n,a,b in N['sec']:
    g=np.arange(a,b,P/12);j=np.round((g-off)/(P/12)).astype(int);base=off+j*P/12;v=np.array([fl[max(0,int(t*fr)-2):int(t*fr)+3].max() if t*fr<len(fl)-4 else 0 for t in base]);print(n,round(a),' '.join('%.2f'%v[(j%24)==q].mean() for q in range(24)))
