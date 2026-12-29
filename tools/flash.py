# share of the picture that flashes faster than 3 times a second (rise and fall of .1 relative brightness, 27x48)
import numpy as np,subprocess,sys
for f in sys.argv[1:]:
    x=np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i',f,'-vf','scale=27:48:flags=area','-pix_fmt','rgb24','-f','rawvideo','-'],capture_output=True,check=True).stdout,np.uint8).reshape(-1,48,27,3)/255
    x=np.where(x<=.04045,x/12.92,((x+.055)/1.055)**2.4)@[.2126,.7152,.0722]
    n,ref,up=len(x),x[0].copy(),np.zeros(x[0].shape,bool);F=np.zeros((n,)+x[0].shape,bool)
    for i in range(1,n):
        v=x[i];rise=~up&(v-ref>=.1);fall=up&(ref-v>=.1);F[i]=fall;up=(up|rise)&~fall
        ref=np.where(rise|fall,v,np.where(up,np.maximum(ref,v),np.minimum(ref,v)))
    c=np.cumsum(F,0);w=c[60:]-c[:-60];a=(w>3).mean((1,2));print(f,n,'frames; flashing area worst %.2f%%'%(100*a.max()),'mean brightness %.3f'%x.mean())
