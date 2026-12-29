// Throwaway sketches: glowing fractal lines on black. Every scene is a pure function of song time.
const W=540,H=960,TAU=Math.PI*2,CX=W/2,CY=430,clamp=(v,a,b)=>v<a?a:v>b?b:v,mix=(a,b,k)=>a+(b-a)*k,ease=k=>(k=clamp(k,0,1),k*k*(3-2*k));
const RATE=200;let hits=[],main=[],glow,sway,lift;
function envelope(list,n,rise,fall){const o=new Float32Array(n);for(const[t,s]of list)for(let i=Math.max(0,Math.floor((t-.02)*RATE)),e=Math.min(n,i+RATE*fall*5|0);i<e;i++){const d=i/RATE-t+.02;if(d>0)o[i]=Math.max(o[i],s*(1-Math.exp(-d/rise))*Math.exp(-d/fall))}return o}
function prepare(song){
  const n=Math.ceil(song.end*RATE)+1;
  // Even the quietest strum has to be seen, so strength runs from .35 to 1.
  hits=song.strum.map(([t,s])=>[t,.35+.65*Math.pow(clamp(s,0,1),.7)]);
  glow=envelope(hits,n,.012,.2);
  // A soft, slow version of the same strums, for movement that never jerks: two passes of a running average.
  let a=envelope(song.strum,n,.03,.25);for(let p=0;p<2;p++){const b=new Float32Array(n),R=16;let s=0;for(let i=-R;i<n;i++){s+=(a[i+R]||0)-(a[i-R-1]||0);if(i>=0)b[i]=s/(2*R+1)}a=b}sway=a;
  const level={intro:.05,verse:.4,chorus:1,break:.2,outro:.05};
  lift=t=>{let v=0,w=0;for(let k=-6;k<=6;k++){const u=clamp(t+k*.6,0,song.end-.01),q=song.sec.find(q=>u<q[2])||song.sec.at(-1),g=Math.exp(-k*k/14);v+=level[q[0]]*g;w+=g}return v/w};
  line.prepare(song);fold.prepare(song);
  // the accents: strong strums at least a third of a second apart, so each travelling light can be followed
  main=[];for(const[t,f]of song.strum)if(f>.45){const l=main.at(-1);if(!l||t-l[0]>.33)main.push([t,.6+.4*f])}
}
const at=(a,t)=>{if(t<0)return 0;const i=t*RATE,k=i|0;return k+1<a.length?mix(a[k],a[k+1],i-k):0};
function recent(t,span,L=hits){let lo=0,hi=L.length;while(lo<hi){const m=lo+hi>>1;L[m][0]<=t+.015?lo=m+1:hi=m}const r=[];for(let i=lo-1;i>=0&&L[i][0]>t-span;i--)r.push(L[i]);return r}
function black(g){g.setTransform(1,0,0,1,0,0);g.globalAlpha=1;g.globalCompositeOperation='source-over';g.fillStyle='#000';g.fillRect(0,0,W,H);g.globalCompositeOperation='lighter';g.lineCap=g.lineJoin='round'}
function halo(g,x,y,r,c,a){const q=g.createRadialGradient(x,y,0,x,y,r);q.addColorStop(0,c);q.addColorStop(.25,c+'66');q.addColorStop(1,c+'00');g.globalAlpha=a;g.fillStyle=q;g.fillRect(x-r,y-r,r*2,r*2)}
// A neon stroke: wide and faint, then narrow and bright.
function neon(g,p,c,a,w){g.strokeStyle=c;g.globalAlpha=a*.13;g.lineWidth=w*7;g.stroke(p);g.globalAlpha=a*.28;g.lineWidth=w*3;g.stroke(p);g.globalAlpha=Math.min(1,a);g.lineWidth=w;g.stroke(p)}

/* A. Each strum leaves the centre as light and splits at every fork. */
const unfurl={id:'unfurl',k:'A',n:'Unfurl',bg:'#000000',ink:'#ffe6da',l:'Every strum leaves the centre as beads of light and splits at each fork. Pick one bead and follow it.',
draw(g,t){black(g);
  const D=6,ARMS=6,LAG=.3,STEP=.2,size=mix(98,134,lift(t));
  const bend=(u,d)=>1.02+.2*Math.sin(u*.115)+.13*Math.sin(u*.271+1.3)+.16*at(sway,t-d*STEP),curl=u=>.5*Math.sin(u*.163+.6);
  const cols=['#ffe2b8','#ffc08a','#ff946c','#ff6a6a','#f04b7e','#c93c94','#9a37a6'],puls=recent(t,D*STEP+.35,main);
  let X=[],Y=[],A=[],len=size;for(let k=0;k<ARMS;k++){X.push(CX);Y.push(CY);A.push(-Math.PI/2+k*TAU/ARMS+t*.035)}
  halo(g,CX,CY,44+58*at(glow,t),'#ffb070',.3+.5*at(glow,t));
  for(let d=0;d<D;d++){const u=t-d*LAG,b=bend(u,d),c=curl(u),nx=[],ny=[],na=[],Q=[],p=new Path2D();
    for(let i=0;i<X.length;i++){const s=i%2?-1:1,h=A[i]+c*.5*(d?s:1),mx=X[i]+Math.cos(A[i])*len*.55,my=Y[i]+Math.sin(A[i])*len*.55,ex=mx+Math.cos(h)*len*.5,ey=my+Math.sin(h)*len*.5;
      p.moveTo(X[i],Y[i]);p.quadraticCurveTo(mx,my,ex,ey);Q.push([X[i],Y[i],mx,my,ex,ey]);nx.push(ex,ex);ny.push(ey,ey);na.push(h+b,h-b)}
    const w=Math.max(.9,2.5*Math.pow(.86,d));neon(g,p,cols[d],.42,w);
    // the travelling light: a short comet on this stretch of every branch
    for(const[ht,s]of puls){const head=(t-ht)/STEP-d,a=clamp(head-.75,0,1),z=clamp(head,0,1);if(head<=0||a>=1)continue;const c=new Path2D(),dot=head<1?new Path2D():null;
      for(const q of Q){const pt=k=>{const i=1-k;return[i*i*q[0]+2*i*k*q[2]+k*k*q[4],i*i*q[1]+2*i*k*q[3]+k*k*q[5]]};const n=d<3?5:3;for(let j=0;j<=n;j++){const[x,y]=pt(mix(a,z,j/n));j?c.lineTo(x,y):c.moveTo(x,y);if(dot&&j===n){dot.moveTo(x,y);dot.lineTo(x+.01,y)}}}
      const f=s*Math.pow(.84,d);neon(g,c,cols[d],f*.95,w*1.5);if(dot){g.strokeStyle='#fff4e2';g.globalAlpha=f;g.lineWidth=w*2.6;g.stroke(dot)}}
    X=nx;Y=ny;A=na;len*=.775}
  g.globalAlpha=1}};

/* B. The dragon curve as one line whose every crease tightens and loosens with the song. */
const ORD=9,NS=1<<ORD,sign=new Int8Array(NS),lev=new Int8Array(NS);for(let i=1;i<NS;i++){let m=i,k=0;while(!(m&1)){m>>=1;k++}sign[i]=m%4===1?1:-1;lev[i]=ORD-1-k}
const fold={id:'fold',k:'B',n:'The curl',bg:'#000000',ink:'#d9fbff',l:'One line that curls into a dragon and lets go again. Each strong strum sends two lights from its middle to its ends.',
angle(t,s){const e=s.sec.map(q=>q[1]),K=[[0,3],[e[1],24],[e[2]-3,52],[e[2]+7,88],[e[3]-2,97],[e[3]+8,64],[e[4]-2,58],[e[4]+8,91],[e[5]-2,99],[e[5]+12,36],[e[6]-14,12],[e[6]-1,50],[e[6]+9,90],[e[7]+2,97],[s.end-.5,4]];for(let i=1;i<K.length;i++)if(t<K[i][0]){const[a,p]=K[i-1],[b,q]=K[i];return mix(p,q,ease((t-a)/(b-a)))}return 4},
shape(t,song){const x=new Float32Array(NS+1),y=new Float32Array(NS+1);let a=0,mx=0,my=0,R=0,ux=0,uy=0;
  // the larger creases lead and the finer ones follow, so a change of shape ripples down through the line
  const T=Array.from({length:ORD},(_,j)=>this.angle(Math.max(0,t-j*.28),song)*Math.PI/180+(sway?.05*at(sway,t-j*.09):0));
  for(let i=0;i<NS;i++){if(i)a+=sign[i]*T[lev[i]];x[i+1]=x[i]+Math.cos(a);y[i+1]=y[i]+Math.sin(a);mx+=x[i+1];my+=y[i+1]}mx/=NS+1;my/=NS+1;
  for(let i=0;i<=NS;i++){const X=x[i]-=mx,Y=y[i]-=my;R+=X*X+Y*Y;ux+=X*X-Y*Y;uy+=2*X*Y}return{x,y,R:Math.sqrt(R/(NS+1)),ax:.5*Math.atan2(uy,ux)}},
prepare(song){ // a camera worked out ahead: keeps the long side upright and the size steady, smoothed over seconds
  const n=Math.ceil(song.end*10)+2,r=[],k=[];let p=0;for(let i=0;i<n;i++){const s=this.shape(i/10,song);let a=s.ax;while(a-p>Math.PI/2)a-=Math.PI;while(a-p<-Math.PI/2)a+=Math.PI;r.push(p=a);k.push(Math.log(s.R))}
  const sm=v=>v.map((_,i)=>{let o=0,w=0;for(let j=-25;j<=25;j++){const f=Math.exp(-j*j/200);o+=v[clamp(i+j,0,n-1)]*f;w+=f}return o/w});this.r=sm(r);this.k=sm(k)},
draw(g,t,song){black(g);
  const{x,y}=this.shape(t,song),i0=t*10|0,f0=t*10-i0,k=165/Math.exp(mix(this.k[i0],this.k[i0+1],f0)),r=Math.PI/2-mix(this.r[i0],this.r[i0+1],f0)+.16*Math.sin(t*.13),c=Math.cos(r)*k,s=Math.sin(r)*k,px=new Float32Array(NS+1),py=new Float32Array(NS+1);
  for(let i=0;i<=NS;i++){px[i]=CX+x[i]*c-y[i]*s;py[i]=CY+x[i]*s+y[i]*c}
  // rounded corners: run from the middle of one step to the middle of the next
  const step=(p,i,first)=>{const ax=i?(px[i]+px[i-1])/2:px[0],ay=i?(py[i]+py[i-1])/2:py[0],bx=i<NS?(px[i]+px[i+1])/2:px[NS],by=i<NS?(py[i]+py[i+1])/2:py[NS];if(first)p.moveTo(ax,ay);p.quadraticCurveTo(px[i],py[i],bx,by)};
  const w=clamp(k*.13,1.5,2.6),mid=NS/2,all=new Path2D();for(let i=0;i<=NS;i++)step(all,i,!i);
  const G=g.createRadialGradient(CX,CY,10,CX,CY,360);G.addColorStop(0,'#7df3ff');G.addColorStop(.45,'#2f9dff');G.addColorStop(1,'#5a4bff');neon(g,all,G,.55,w);
  const reach=2.4;for(const[ht,f]of recent(t,reach+.4,main)){const h=(t-ht)/reach*mid,tail=26;if(h<=0)continue;const fade=f*(1-.55*clamp(h/mid,0,1)),p=new Path2D(),lo=Math.max(0,Math.floor(h-tail)),hi=Math.min(mid,Math.floor(h));if(lo>hi)continue;
    for(const d of[1,-1])for(let j=lo;j<=hi;j++)d>0?step(p,mid+j,j===lo):step(p,mid-hi+(j-lo),j===lo);
    neon(g,p,'#bff6ff',fade*.8,w*1.35);
    if(h<=mid)for(const d of[1,-1]){const i=mid+d*h,j=clamp(Math.floor(i),0,NS-1),X=mix(px[j],px[j+1],i-j),Y=mix(py[j],py[j+1],i-j);halo(g,X,Y,20,'#e9fdff',fade)}}
  halo(g,px[mid],py[mid],20+34*at(glow,t),'#8ff4ff',.2+.75*at(glow,t));g.globalAlpha=1}};

/* C. One light draws one unbroken line. It reaches a new corner exactly on each strum. The song has 726, the figure 729. */
const line={id:'line',k:'C',n:'One line',bg:'#000000',ink:'#fff0cf',l:'One light, one unbroken line, one new corner on every strum. Follow it to the end to see what it was drawing.',
prepare(song){let s='A';for(let k=0;k<6;k++)s=s.replace(/[AB]/g,c=>c==='A'?'B-A-B':'A+B+A');
  const V=[[0,0]];let a=0;for(const c of s){if(c==='+')a+=Math.PI/3;else if(c==='-')a-=Math.PI/3;else{const p=V.at(-1);V.push([p[0]+Math.cos(a),p[1]+Math.sin(a)])}}
  const xs=V.map(p=>p[0]),ys=V.map(p=>p[1]);this.mid=[(Math.min(...xs)+Math.max(...xs))/2,(Math.min(...ys)+Math.max(...ys))/2];this.V=V;
  // when each corner is reached; the last few steps close the figure
  const T=[0,...song.strum.map(q=>q[0])];for(let i=1;i<T.length;i++)T[i]=Math.max(T[i],T[i-1]+.03);const rest=V.length-T.length;for(let i=0;i<rest;i++)T.push(T.at(-1)+.35);this.T=T;
  // smooth speed through every corner (monotone cubic), so the light never stops dead or jumps
  const n=T.length,d=[],m=new Array(n);for(let i=0;i<n-1;i++)d.push(1/(T[i+1]-T[i]));m[0]=d[0];m[n-1]=0;for(let i=1;i<n-1;i++)m[i]=2*d[i-1]*d[i]/(d[i-1]+d[i]);this.m=m;
  this.cam=[];for(let k=0;k<=song.end*20;k++){let x=0,y=0,w=0;for(let j=-9;j<=9;j++){const p=this.pos(this.go(k/20+j*.3)),f=Math.exp(-j*j/30);x+=p[0]*f;y+=p[1]*f;w+=f}this.cam.push([x/w,y/w])}},
go(t){const T=this.T,n=T.length;if(t<=T[0])return 0;if(t>=T[n-1])return n-1;let lo=0,hi=n-1;while(hi-lo>1){const k=lo+hi>>1;T[k]<=t?lo=k:hi=k}const h=T[hi]-T[lo],s=(t-T[lo])/h;return lo+clamp((s*s*s-2*s*s+s)*h*this.m[lo]+(-2*s*s*s+3*s*s)+(s*s*s-s*s)*h*this.m[hi],0,1)},
half(j){const V=this.V,n=V.length-1,m=(a,b)=>[(a[0]+b[0])/2,(a[1]+b[1])/2];return[j?m(V[j-1],V[j]):V[0],V[j],j<n?m(V[j],V[j+1]):V[n]]},
pos(u){const j=clamp(Math.round(u),0,this.V.length-1),k=clamp(u-j+.5,0,1),i=1-k,[a,b,c]=this.half(j);return[i*i*a[0]+2*i*k*b[0]+k*k*c[0],i*i*a[1]+2*i*k*b[1]+k*k*c[1]]},
draw(g,t,song){black(g);
  const u=this.go(t),end=song.end,out=ease((t-(end-22))/17),c0=this.cam[Math.min(this.cam.length-1,Math.round(t*20))],c1=this.cam[Math.min(this.cam.length-1,Math.floor(t*20)+1)],c2=this.cam[Math.min(this.cam.length-1,Math.floor(t*20))],f=t*20-Math.floor(t*20);
  const z=Math.exp(mix(mix(Math.log(66),Math.log(24),ease(t/135)),Math.log(7.7),out)),cx=mix(mix(c2[0],c1[0],f),this.mid[0],out),cy=mix(mix(c2[1],c1[1],f),this.mid[1],out),S=p=>[CX+(p[0]-cx)*z,CY-(p[1]-cy)*z];
  const n=Math.floor(u+.5),cols=['#ff9a4d','#ff6b6b','#e858b8','#8f7bff','#48b6ff','#4fe3c1','#c8f06a','#ffd35c'],w=clamp(z*.055,1.2,3.4),span=this.V.length/cols.length;
  const add=(p,j,first,to=1)=>{let[a,b,c]=this.half(j).map(S);if(to<1){const q=[mix(a[0],b[0],to),mix(a[1],b[1],to)],r=[mix(b[0],c[0],to),mix(b[1],c[1],to)];c=[mix(q[0],r[0],to),mix(q[1],r[1],to)];b=q}if(first)p.moveTo(a[0],a[1]);p.quadraticCurveTo(b[0],b[1],c[0],c[1])},tip=clamp(u-n+.5,0,1);
  // what is already drawn rests dimly and answers each strum with a soft swell
  const rest=.3+.2*at(sway,t)+.35*out;for(let k=0;k<cols.length;k++){const lo=Math.floor(k*span),hi=Math.min(n,Math.floor((k+1)*span));if(lo>=n)break;const p=new Path2D();let pen=false;for(let j=lo;j<=hi;j++){const q=S(this.V[j]),on=q[0]>-z&&q[0]<W+z&&q[1]>-z&&q[1]<H+z;if(on)add(p,j,!pen,j===n?tip:1);pen=on}neon(g,p,cols[k],rest,w)}
  // the hot trail behind the light
  const col=cols[Math.min(7,n/span|0)];for(let b=0;b<6;b++){const p=new Path2D(),hi=n-b*4,lo=Math.max(0,hi-4);if(hi<0)break;for(let j=lo;j<=hi;j++)add(p,j,j===lo,j===n?tip:1);neon(g,p,col,.8*Math.pow(1-b/6,1.6),w*1.3)}
  // each corner opens a small ring at the instant of its strum
  for(const[ht,s]of recent(t,.8)){let j=this.T.findIndex(q=>q>=ht-.001);const d=t-ht;if(j<0||d<0)continue;const[x,y]=S(this.half(j).reduce((a,p,i)=>[a[0]+p[0]*[.25,.5,.25][i],a[1]+p[1]*[.25,.5,.25][i]],[0,0])),r=(6+46*(1-Math.exp(-d*4)))*s*clamp(z/34,.45,1.3),p=new Path2D();p.arc(x,y,r,0,TAU);neon(g,p,col,s*Math.exp(-d*4.5)*.8,1.3)}
  const[hx,hy]=S(this.pos(u)),e=at(glow,t);halo(g,hx,hy,mix(26,14,out)+44*e*mix(1,.5,out),col,.7+.3*e);halo(g,hx,hy,9+7*e,'#ffffff',1);g.globalAlpha=1}};
const SKETCHES=[unfurl,fold,line];
