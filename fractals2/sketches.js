// Throwaway sketches: glowing fractal lines on black. Every scene is a pure function of song time.
const W=540,H=960,TAU=Math.PI*2,CX=W/2,CY=430,clamp=(v,a,b)=>v<a?a:v>b?b:v,mix=(a,b,k)=>a+(b-a)*k,ease=k=>(k=clamp(k,0,1),k*k*(3-2*k));
const RATE=200;// Melody height, 0 to 1, eased between notes.
function pitchAt(song){const m=song.mel;return t=>{let i=0,h=m.length-1;while(h-i>1){const k=i+h>>1;m[k][0]<=t?i=k:h=k}const g=k=>clamp((m[clamp(k,0,m.length-1)][1]-song.lo)/(song.hi-song.lo),0,1);return(g(i-1)+2*g(i)+2*g(i+1)+g(i+2))/6}}
let hits=[],main=[],wide=[],glow,sway,lift,tune;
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
  tune=pitchAt(song);line.prepare(song);fold.prepare(song);
  wide=[];for(const[t,f]of song.strum)if(f>.45){const l=wide.at(-1);if(!l||t-l[0]>.8)wide.push([t,.6+.4*f])}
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
const line={id:'line',k:'C',n:'One line',bg:'#000000',ink:'#fff0cf',l:'One light, one unbroken line, one new curve on every strum: wide for a hard strum, tight for a soft one. Follow it to the end.',
prepare(song){let s='A';for(let k=0;k<6;k++)s=s.replace(/[AB]/g,c=>c==='A'?'B-A-B':'A+B+A');
  const V=[[0,0]];let a=0;for(const c of s){if(c==='+')a+=Math.PI/3;else if(c==='-')a-=Math.PI/3;else{const p=V.at(-1);V.push([p[0]+Math.cos(a),p[1]+Math.sin(a)])}}
  const xs=V.map(p=>p[0]),ys=V.map(p=>p[1]);this.mid=[(Math.min(...xs)+Math.max(...xs))/2,(Math.min(...ys)+Math.max(...ys))/2];
  const pitch=pitchAt(song);
  this.V=V.map((v,j)=>{const q=song.strum[j-1],a=V[j-1],b=V[j+1];if(!q||!a||!b)return v;const o=[v[0]-(a[0]+b[0])/2,v[1]-(a[1]+b[1])/2],f=Math.pow(q[1],.7)*1.15-.38;return[v[0]+o[0]*f,v[1]+o[1]*f+(pitch(q[0])-.5)*.42]});
  this.O=V.map((v,j)=>{const a=V[j-1],b=V[j+1];return a&&b?[v[0]-(a[0]+b[0])/2,v[1]-(a[1]+b[1])/2]:[0,0]});this.live=null;
  // when each corner is reached; the last few steps close the figure
  const T=[0,...song.strum.map(q=>q[0])];for(let i=1;i<T.length;i++)T[i]=Math.max(T[i],T[i-1]+.03);const rest=V.length-T.length;for(let i=0;i<rest;i++)T.push(T.at(-1)+.35);this.T=T;
  // smooth speed through every corner (monotone cubic), so the light never stops dead or jumps
  const n=T.length,d=[],m=new Array(n);for(let i=0;i<n-1;i++)d.push(1/(T[i+1]-T[i]));m[0]=d[0];m[n-1]=0;for(let i=1;i<n-1;i++)m[i]=2*d[i-1]*d[i]/(d[i-1]+d[i]);this.m=m;
  this.cam=[];for(let k=0;k<=song.end*20;k++){let x=0,y=0,w=0;for(let j=-9;j<=9;j++){const p=this.pos(this.go(k/20+j*.3)),f=Math.exp(-j*j/30);x+=p[0]*f;y+=p[1]*f;w+=f}this.cam.push([x/w,y/w])}},
go(t){const T=this.T,n=T.length;if(t<=T[0])return 0;if(t>=T[n-1])return n-1;let lo=0,hi=n-1;while(hi-lo>1){const k=lo+hi>>1;T[k]<=t?lo=k:hi=k}const h=T[hi]-T[lo],s=(t-T[lo])/h;return lo+clamp((s*s*s-2*s*s+s)*h*this.m[lo]+(-2*s*s*s+3*s*s)+(s*s*s-s*s)*h*this.m[hi],0,1)},
at(j){const v=this.V[j],l=this.live;if(!l)return v;const d=l.u-j;if(d<-1||d>26)return v;const e=.9*at(sway,l.t-Math.max(0,d)*.045)*Math.exp(-Math.max(0,d)/9);return[v[0]+this.O[j][0]*e,v[1]+this.O[j][1]*e]},
half(j){const n=this.V.length-1,m=(a,b)=>[(a[0]+b[0])/2,(a[1]+b[1])/2],b=this.at(j);return[j?m(this.at(j-1),b):b,b,j<n?m(b,this.at(j+1)):b]},
pos(u){const j=clamp(Math.round(u),0,this.V.length-1),k=clamp(u-j+.5,0,1),i=1-k,[a,b,c]=this.half(j);return[i*i*a[0]+2*i*k*b[0]+k*k*c[0],i*i*a[1]+2*i*k*b[1]+k*k*c[1]]},
draw(g,t,song){black(g);
  const u=this.go(t);this.live={u,t};const end=song.end,out=ease((t-(end-22))/17),c0=this.cam[Math.min(this.cam.length-1,Math.round(t*20))],c1=this.cam[Math.min(this.cam.length-1,Math.floor(t*20)+1)],c2=this.cam[Math.min(this.cam.length-1,Math.floor(t*20))],f=t*20-Math.floor(t*20);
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

/* D. Every accent sets off an outline that travels outward and grows finer: Koch's snowflake, born as a plain hexagon. */
const echoes={id:'echoes',k:'D',n:'Echoes',bg:'#000000',ink:'#e6ecff',l:'Every strong strum lets go of a glowing outline. Follow one outward and watch it grow from a plain shape into a snowflake.',
ring(g,r,turn,depth,h,rim){let P=[];for(let i=0;i<=6;i++)P.push([Math.cos(i/6*TAU+turn)*r,Math.sin(i/6*TAU+turn)*r]);
  for(let d=0;d<4;d++){const k=ease(depth-d)*h*(d%2?.9:1);if(k<=.002)break;const Q=[P[0]];for(let i=1;i<P.length;i++){const[a,b]=P[i-1],[c,e]=P[i],x=c-a,y=e-b,s=(d?1:-1);Q.push([a+x/3,b+y/3],[a+x/2-y*k*s*-1,b+y/2+x*k*s*-1],[a+x*2/3,b+y*2/3],P[i])}P=Q}
  const p=new Path2D();P.forEach(([x,y],i)=>i?p.lineTo(CX+x,CY+y):p.moveTo(CX+x,CY+y));p.closePath();return p},
draw(g,t){black(g);const life=6.6;
  for(const[ht,s]of recent(t,life,wide)){const a=t-ht,r=16+a*84*(1+a*.02),k=a/life,hue=mix(178,318,tune(ht)),p=this.ring(g,r,ht*.21+a*.05,Math.min(3,a*.62),.1+.13*s,0),born=Math.exp(-a*2.2);
    neon(g,p,`hsl(${hue} 95% ${64+18*born}%)`,(1-Math.exp(-a*30))*(.3+.5*s)*Math.pow(1-k,.7)+born*.35,1.3+.9*s+k*.8)}
  const e=at(glow,t),b=at(sway,t);neon(g,this.ring(g,13+15*b,t*.21,1.4,.3,0),'#ffffff',.45+.5*e,1.6);halo(g,CX,CY,30+46*e,'#9fb8ff',.25+.6*e);g.globalAlpha=1}};

/* E. An endless spiral. The light circles at a fixed distance while everything it has drawn grows away from it. */
const fern={id:'fern',k:'E',n:'The fern',bg:'#000000',ink:'#eaffd9',l:'A light circles without end. Each strong strum leaves a curl behind it that unrolls and drifts out towards you.',
curl(p,x,y,h,len,turn,n,sub){for(let i=0;i<n;i++){const nx=x+Math.cos(h)*len,ny=y+Math.sin(h)*len;if(!i)p.moveTo(x,y);p.lineTo(nx,ny);x=nx;y=ny;if(sub&&i>1&&i<15){this.curl(p,x,y,h-1.25,len*.34*(1-i/20),.3,9,0);p.moveTo(x,y)}h+=turn*(1+i*.055);len*=.945}},
draw(g,t){black(g);const om=.78,b=.098,R=74,f=t*om,X=(r,a)=>[CX+Math.cos(a)*r,CY+Math.sin(a)*r],age=r=>Math.log(r/R)/b/om;
  const reach=Math.min(f+2.2,Math.log(760/R)/b),bands=9;
  for(let k=0;k<bands;k++){const a0=reach*k/bands,a1=reach*(k+1)/bands,p=new Path2D();for(let i=0;i<=26;i++){const q=mix(a0,a1,i/26),[x,y]=X(R*Math.exp(b*q),f-q);i?p.lineTo(x,y):p.moveTo(x,y)}neon(g,p,`hsl(${mix(62,168,k/bands)} 85% 62%)`,(k?.42:.8)+.4*at(glow,t-k*.09),1.7+k*.22)}
  for(const[ht,s]of recent(t,reach/om,main)){const a=t-ht,q=a*om,r=R*Math.exp(b*q),[x,y]=X(r,f-q),o=ease(a/1.5),p=new Path2D(),turn=mix(.95,.2,o)+.035*at(sway,t-q*.11),len=r*.062*(.55+.6*s)*mix(.35,1,o);
    this.curl(p,x,y,f-q-.35,len,turn,17,r>110);const born=Math.exp(-a*1.8);neon(g,p,`hsl(${mix(56,165,clamp(q/22,0,1))} 90% ${62+22*born}%)`,.42+.55*born+.42*at(glow,t-q*.12),1.2+r*.0022+born)}
  const[x,y]=X(R,f),e=at(glow,t);halo(g,x,y,28+42*e,'#f3ff8a',.6+.4*e);halo(g,x,y,10+7*e,'#ffffff',1);g.globalAlpha=1}};

/* F. An Apollonian gasket: every gap between touching circles holds another circle. A Moebius turn rolls them round each other without ever pulling them apart. */
const rings={id:'rings',k:'F',n:'The rings',bg:'#000000',ink:'#ffe3ea',l:'Rings that always touch and never stop rolling. Each strong strum lights the big ones first, then falls into the small ones.',
build(){const k=1+2/Math.sqrt(3),R=1-1/k,q=[[-1,0,0]],G=[[],[],[],[],[],[]];for(let i=0;i<3;i++){const a=-Math.PI/2+i*TAU/3;q.push([k,k*R*Math.cos(a),k*R*Math.sin(a)]);G[0].push([R*Math.cos(a),R*Math.sin(a),1/k])}
  const go=(q,last,d)=>{for(let i=0;i<4;i++){if(i===last)continue;const n=[0,1,2].map(c=>2*q.reduce((s,v,j)=>j===i?s:s+v[c],0)-q[i][c]);G[d].push([n[1]/n[0],n[2]/n[0],1/n[0]]);if(d<5){const w=q.slice();w[i]=n;go(w,i,d+1)}}};go(q,-1,1);this.G=G;
  // the light's road: the long way round each big ring, changing rings where they touch
  this.road=G[0].map((c,i)=>{const p=G[0][(i+2)%3],n=G[0][(i+1)%3],a=Math.atan2(p[1]-c[1],p[0]-c[0]);let b=Math.atan2(n[1]-c[1],n[0]-c[0]);while(b<=a)b+=TAU;return[c,a,b]})},
draw(g,t){black(g);if(!this.G)this.build();
  const Z=242,m=mix(.2,.42,lift(t))+.05*at(sway,t),a=t*.31,ax=m*Math.cos(a),ay=m*Math.sin(a),r=-t*.12,co=Math.cos(r),si=Math.sin(r);
  const M=(x,y)=>{const u=x*co-y*si+ax,v=x*si+y*co+ay,X=x*co-y*si,Y=x*si+y*co,p=1+ax*X+ay*Y,q=ax*Y-ay*X,d=p*p+q*q;return[(u*p+v*q)/d,(v*p-u*q)/d]};
  // a circle goes to a circle, so three points are enough to find it again
  const C=([x,y,r])=>{const[a,b]=M(x+r,y),[c,d]=M(x-r/2,y+r*.8660254),[e,f]=M(x-r/2,y-r*.8660254),D=2*(a*(d-f)+c*(f-b)+e*(b-d)),A=a*a+b*b,B=c*c+d*d,E=e*e+f*f,X=(A*(d-f)+B*(f-b)+E*(b-d))/D,Y=(A*(e-c)+B*(a-e)+E*(c-a))/D;return[CX+X*Z,CY+Y*Z,Math.hypot(a-X,b-Y)*Z]};
  const cols=['#ffb36b','#ff7d6e','#ff5f8f','#e05ac6','#a06bff','#6f7dff'],puls=recent(t,1.9,main),o=new Path2D();o.arc(CX,CY,Z,0,TAU);neon(g,o,'#ffb36b',.4,1.8);
  this.G.forEach((list,d)=>{const p=new Path2D();for(const c of list){const[x,y,r]=C(c);if(r<1.2)continue;p.moveTo(x+r,y);p.arc(x,y,r,0,TAU)}let e=0;for(const[ht,s]of puls){const q=t-ht-d*.17;if(q>0)e=Math.max(e,s*(1-Math.exp(-q*22))*Math.exp(-q*3.4))}neon(g,p,cols[d],.3+.62*e,Math.max(.9,2-d*.22))});
  const at0=u=>{const i=Math.floor(u),[c,a,b]=this.road[(i%3+3)%3],h=a+(b-a)*(u-i);const[x,y]=M(c[0]+c[2]*Math.cos(h),c[1]+c[2]*Math.sin(h));return[CX+x*Z,CY+y*Z]},u=t/3.1;
  for(let b=0;b<6;b++){const p=new Path2D();for(let i=0;i<=12;i++){const q=at0(u-(b*12+i)*.0085);i?p.lineTo(...q):p.moveTo(...q)}neon(g,p,'#fff0d8',.9*Math.pow(1-b/6,1.6),2.4)}
  const[x,y]=at0(u),e=at(glow,t);halo(g,x,y,26+38*e,'#ffd9a0',.65+.35*e);halo(g,x,y,10+6*e,'#ffffff',1);g.globalAlpha=1}};

/* G. Circles on circles. Each arm turns a whole number of times faster than the one before, so every figure closes on the bar. */
const wheels={id:'wheels',k:'G',n:'Circles',bg:'#000000',ink:'#fff2d6',l:'Wheels turning on wheels, with a light at the tip. The strums stretch the smallest wheels, so the song shapes each flower.',
sets:[[-4,.36],[-3,.42],[4,.36],[-5,.31],[5,.3],[-3,.36]],
arms(u,song){const P=song.bar*6,n=Math.max(0,Math.floor(u/P)),[k,q]=this.sets[n%6],f=(u-n*P)/P*TAU-Math.PI/2;let x=0,y=0,sum=0;for(let i=0;i<4;i++)sum+=q**i;const o=[[0,0]],e=at(sway,u);
  for(let i=0;i<4;i++){const a=(f+Math.PI/2)*k**i-Math.PI/2,r=236/sum*q**i*(i>1?1+(i-1)*.75*e:1);x+=Math.cos(a)*r;y+=Math.sin(a)*r;o.push([x,y])}return o},
draw(g,t,song){black(g);const P=song.bar*6,span=P*.98,M=1500,dt=span/M,B=20,S=p=>[CX+p[0],CY+p[1]];
  // sample at fixed song times, so the drawn curve holds perfectly still behind the light
  const n1=Math.floor(t/dt);for(let b=0;b<B;b++){const p=new Path2D(),hi=n1-b*M/B,lo=Math.max(0,hi-M/B);if(hi<=0)break;let on=0;if(!b){const q=S(this.arms(t,song)[4]);p.moveTo(...q);on=1}for(let i=hi;i>=lo;i--){const q=S(this.arms(i*dt,song)[4]);on++?p.lineTo(...q):p.moveTo(...q)}
    const k=b/B,n=Math.floor(hi*dt/P);neon(g,p,`hsl(${[38,345,190,280,150,18][((n%6)+6)%6]} 95% ${70-12*k}%)`,.95*Math.pow(1-k,1.15)+.06+.16*at(glow,t-k*.8)*(1-k),2)}
  for(const[ht,s]of recent(t,3.2,main)){const d=t-ht,[x,y]=S(this.arms(ht,song)[4]),p=new Path2D();p.arc(x,y,3+30*s*(1-Math.exp(-d*2.4)),0,TAU);neon(g,p,'#ffe9bd',s*Math.exp(-d*1.7)*.7,1.2)}
  const A=this.arms(t,song).map(S),e=at(glow,t),p=new Path2D();for(let i=0;i<4;i++){const r=Math.hypot(A[i+1][0]-A[i][0],A[i+1][1]-A[i][1]);p.moveTo(A[i][0]+r,A[i][1]);p.arc(A[i][0],A[i][1],r,0,TAU);p.moveTo(...A[i]);p.lineTo(...A[i+1])}
  g.strokeStyle='#9fb4d8';g.globalAlpha=.24+.14*e;g.lineWidth=1;g.stroke(p);halo(g,...A[4],26+38*e,'#ffd98a',.65+.35*e);halo(g,...A[4],9+7*e,'#ffffff',1);g.globalAlpha=1}};
const SKETCHES=[unfurl,fold,line,echoes,fern,rings,wheels];
