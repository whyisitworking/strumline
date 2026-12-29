// Three sketches. Each scene is {id, name, line, bg, ink, draw(g, t, song, dt)} on a 1280 x 720 canvas.
const W=1280,H=720,TAU=Math.PI*2;
const clamp=(x,a=0,b=1)=>Math.max(a,Math.min(b,x)),mix=(a,b,u)=>a+(b-a)*u,sm=(a,b,x)=>{x=clamp((x-a)/(b-a));return x*x*(3-2*x)};
const rnd=(i,k=0)=>{const s=Math.sin(i*127.1+k*311.7+1.3)*43758.5453;return s-Math.floor(s)};
// envelope: 1 at the latest event, fading over d seconds
function env(list,t,d){let a=0,b=list.length;while(a<b){const m=a+b>>1;list[m]<=t?a=m+1:b=m}return a?Math.exp(-(t-list[a-1])/d):0}

/* ---------- smooth timing ---------- */
// a pulse that swells just before the hit, peaks on it and fades: no jump for the eye to catch
const swell=(list,t,d,a=.1)=>{let m=0;for(const h of list){const x=t-h;if(x<-a)break;const v=x<0?sm(-a,0,x):Math.exp(-x/d);if(v>m)m=v}return m};
// The camera never reacts to the music: only things in the picture do. A track is any path, averaged over time until it glides.
function glideOf(path,a,b,sig){const F=30,n=Math.ceil((b-a)*F)+1,raw=[];for(let i=0;i<n;i++)raw.push(path(a+i/F));const R=Math.ceil(sig*F*3),K=[];let sum=0;for(let k=-R;k<=R;k++){const v=Math.exp(-((k/F/sig)**2)/2);K.push(v);sum+=v}
  const out=raw.map((_,i)=>{const o=raw[0].map(()=>0);for(let k=-R;k<=R;k++){const q=raw[clamp(i+k,0,n-1)],w=K[k+R]/sum;for(let c=0;c<o.length;c++)o[c]+=q[c]*w}return o});
  const at=i=>out[clamp(i,0,n-1)];return t=>{const x=clamp((t-a)*F,0,n-1),i=Math.floor(x),u=x-i;return out[0].map((_,c)=>{const p=at(i-1)[c],q=at(i)[c],r=at(i+1)[c],s=at(i+2)[c];return .5*(2*q+(r-p)*u+(2*p-5*q+4*r-s)*u*u+(3*q-p-3*r+s)*u**3)})}}

/* ---------- 2. Against the crowd ---------- */
// One rule: on every melody note the orange coat reaches a real person, who opens an umbrella at that moment. Until then they look like anyone else.
// Everyone walks at one even pace, in step with the beat. Nothing else changes until the ending.
const PN=1500,COAT=['#30343d','#4b5563','#6d6458','#253a52','#7b7f86','#54423d'],BROLLY=['#2f7fc2','#2aa198','#8bb84a','#f2c230','#f08a3c','#d8435a','#8a4fb5'];
let people,tops,dusk,plan;
function sprites(){
  people=[];tops={};
  // one soft-ended shadow, drawn once and reused, instead of thousands of strokes a frame
  dusk=document.createElement('canvas');dusk.width=100;dusk.height=72;{const q=dusk.getContext('2d');q.scale(4,4);q.strokeStyle='rgb(64,58,80)';q.lineCap='round';q.lineWidth=6.6;q.beginPath();q.moveTo(4,4);q.lineTo(20,14);q.stroke()}
  for(const c of[...COAT,'#e2541b'])for(let f=0;f<24;f++){const s=document.createElement('canvas');s.width=s.height=64;const q=s.getContext('2d');q.translate(32,32);q.scale(-3.6,3.6);const w=Math.sin(f/24*TAU);
    q.fillStyle='#1c1d21';for(const o of[-1,1]){q.beginPath();q.ellipse(w*o*3.8,o*1.7,2.5,1.2,0,0,7);q.fill()}
    q.save();q.rotate(w*.24);q.fillStyle=c;q.beginPath();q.ellipse(0,0,2.7,5.3,0,0,7);q.fill();q.restore();
    q.fillStyle=['#2b2019','#5b3d28','#15120f','#8a6a48'][Math.floor(people.length/24)%4];q.beginPath();q.arc(.4,0,2.3,0,7);q.fill();people.push(s)}
  for(const c of BROLLY){const s=document.createElement('canvas');s.width=s.height=72;const q=s.getContext('2d');q.translate(36,36);for(let i=0;i<8;i++){q.fillStyle=c;q.beginPath();q.moveTo(0,0);q.lineTo(Math.cos(i*TAU/8)*33,Math.sin(i*TAU/8)*33);q.lineTo(Math.cos((i+1)*TAU/8)*33,Math.sin((i+1)*TAU/8)*33);q.fill();if(i%2){q.fillStyle='rgba(30,20,40,.13)';q.fill()}}{const d=q.createRadialGradient(-12,-12,2,0,0,34);d.addColorStop(0,'rgba(255,255,255,.42)');d.addColorStop(.5,'rgba(255,255,255,0)');d.addColorStop(1,'rgba(30,10,40,.3)');q.globalCompositeOperation='source-atop';q.fillStyle=d;q.fillRect(-36,-36,72,72);q.globalCompositeOperation='source-over'}q.fillStyle='rgba(30,20,40,.5)';q.beginPath();q.arc(0,0,2.4,0,7);q.fill();tops[c]=s}
}

const PACE=70,tone=(m,S)=>{if(!S.rank)S.rank=S.mel.map(a=>a[1]).sort((a,b)=>a-b);const R=S.rank;let a=0,b=0;for(const v of R){if(v<m)a++;if(v<=m)b++}return clamp(Math.floor((a+b)/2/R.length*7),0,6)}; // colours share the singer's own range evenly

function rehearse(S){
  const way=S.mel.map(([t,m],i)=>({t,m,side:(rnd(i,70)<.5?-1:1)*(17+rnd(i,71)*6),c:tone(m,S),x:PACE*t,dy:clamp((S.lo+S.hi)/2-m,-12,12)*8.5}));
  const raw=t=>{let i=0;while(i<way.length-2&&way[i+1].t<=t)i++;const a=way[i],b=way[i+1];return[mix(a.dy,b.dy,clamp((t-a.t)/(b.t-a.t)))]},walk=glideOf(raw,0,S.end,.35);
  way.forEach(n=>n.wy=walk(n.t)[0]);plan={way,walk};
}
function crowd(g,t,S){
  if(!people)sprites();if(!plan)rehearse(S);const {way,walk}=plan,last=way[way.length-1],X=PACE*t,o=sm(S.fin+.7,S.fin+6.7,t),zE=1180/last.x,amp=1.55/zE;
  const hx=Math.min(X,last.x),hy=360+mix(walk(t)[0],last.dy*amp,o),yOf=n=>360+mix(n.wy,n.dy*amp,o),turn=Math.atan2(walk(t+.1)[0]-walk(t-.1)[0],PACE*.2)*.8*(1-o);
  const z=Math.exp(mix(Math.log(2.5),Math.log(zE),o)),cx=mix(X+70,last.x/2,(1/z-1/2.5)/(1/zE-1/2.5)),cy=360,vx=640/z+30,vy=360/z+30;
  {const d=g.createLinearGradient(0,0,W,H);d.addColorStop(0,'#e6dfcf');d.addColorStop(1,'#c9c3ba');g.fillStyle=d}g.fillRect(0,0,W,H);g.save();g.translate(640,360);g.scale(z,z);g.translate(-cx,-cy);
  if(o<.5)for(let i=Math.floor((cx-vx)/80);i<(cx+vx)/80;i++)for(let j=Math.floor((cy-vy)/80);j<(cy+vy)/80;j++){const q=rnd(i,j+50);if(q<.4){g.globalAlpha=(1-o)*.05;g.fillStyle=q<.2?'#5a4630':'#ffffff';g.fillRect(i*80,j*80,80,80)}}
  g.globalAlpha=1-sm(0,.5,o);g.strokeStyle='#c5c0b4';g.lineWidth=1.2;g.beginPath();for(let x=Math.ceil((cx-vx)/80)*80;x<cx+vx;x+=80){g.moveTo(x,cy-vy);g.lineTo(x,cy+vy)}for(let y=Math.ceil((cy-vy)/80)*80;y<cy+vy;y+=80){g.moveTo(cx-vx,y);g.lineTo(cx+vx,y)}g.stroke();g.globalAlpha=1;
  const wait=[],P=[];for(const n of way)if(Math.abs(n.x-cx)<vx+40)wait.push([n.x,yOf(n)+n.side*(1-o),n]);
  const gone=1-sm(S.fin,S.fin+3,t);
  if(gone>0)for(let i=0;i<PN;i++){
    const x=X-900+((((rnd(i,8)*1800-24*t-X)%1800)+1800)%1800);let y=-20+rnd(i,9)*760;if(Math.abs(x-cx)>vx||Math.abs(y-cy)>vy+30)continue;
    // people drift aside early and close up again behind
    const aside=(px,py,R,L,soft)=>{const ax=x-px;if(ax>L||ax<-L)return;const ay=y-py,k=R-Math.abs(ay);if(k>0)y+=Math.tanh(ay/soft)*k*(1-(ax/L)**2)**2};aside(hx,hy,32,110,7);for(const w of wait)aside(w[0],w[1],15,50,4);
    P.push([x,y,i])}
  const st=(t-S.off)/S.beat+50;
  g.globalAlpha=gone*.32;for(const p of P)g.drawImage(dusk,p[0]-1,p[1]-2,25,18);
  g.globalAlpha=gone;for(const p of P)g.drawImage(people[(p[2]%6)*24+(Math.floor(st*12)+(p[2]%2)*12)%24],p[0]-8.9,p[1]-8.9,17.8,17.8);
  if(o<1){g.globalAlpha=(1-o)*.32;for(const w of wait)g.drawImage(dusk,w[0]-1,w[1]-2,25,18);g.globalAlpha=1-o;for(const w of wait)g.drawImage(people[(w[2].m%6)*24],w[0]-8.9,w[1]-8.9,17.8,17.8)}
  g.globalAlpha=1;const big=mix(1,.75/zE,o);
  for(const w of wait){const age=t-w[2].t,c=BROLLY[w[2].c];
    if(age>=0){const a=clamp(age/.24),r=10*big*(1+2.4*(a-1)**3+1.4*(a-1)**2);g.fillStyle='rgba(64,58,80,.28)';g.beginPath();g.arc(w[0]+8*big,w[1]+6*big,r*.9,0,7);g.fill();g.drawImage(tops[c],w[0]-r,w[1]-r,r*2,r*2)}}
  const hs=mix(1,1.2/zE,o);g.globalAlpha=.4;g.drawImage(dusk,hx-hs,hy-2*hs,25*hs,18*hs);g.globalAlpha=1;
  g.save();g.translate(hx,hy);g.rotate(turn);g.scale(-1.2*hs,1.2*hs);g.drawImage(people[144+Math.floor((Math.min(t,last.t)/S.beat+50)*12)%24],-11,-11,22,22);g.restore();g.restore();
}

/* ---------- 3. Every bounce is a note ---------- */
const PROFILE=[[250,716],[262,640],[238,560],[196,470],[182,372],[204,262],[262,168],[356,102],[470,76],[584,92],[668,140],[716,206],[730,262],[722,300],[738,340],[782,404],[790,428],[762,444],[738,450],[742,472],[764,488],[758,506],[738,514],[756,530],[754,552],[728,566],[734,604],[706,640],[640,646],[572,634],[548,668],[560,716]];
let hops,camA,U=1;
function layout(S){
  const p=[];for(let i=0;i<PROFILE.length-1;i++){const q=j=>PROFILE[clamp(j,0,PROFILE.length-1)],[a,b,c,d]=[q(i-1),q(i),q(i+1),q(i+2)];for(let s=0;s<20;s++){const u=s/20;p.push([0,1].map(n=>.5*(2*b[n]+(c[n]-a[n])*u+(2*a[n]-5*b[n]+4*c[n]-d[n])*u*u+(3*b[n]-a[n]-3*c[n]+d[n])*u*u*u)))}}
  const L=[0];for(let i=1;i<p.length;i++)L.push(L[i-1]+Math.hypot(p[i][0]-p[i-1][0],p[i][1]-p[i-1][1]));
  const n=S.mel.length,pt=l=>{let i=1;while(i<L.length-1&&L[i]<l)i++;const u=(l-L[i-1])/(L[i]-L[i-1]);return[mix(p[i-1][0],p[i][0],u)+170,mix(p[i-1][1],p[i][1],u)-24]};
  U=Math.min(1,187/n);hops=S.mel.map(([t,m],i)=>({t,m,p:pt(L[L.length-1]*(.3*i/(n-1)+.7*(t-S.mel[0][0])/(S.mel[n-1][0]-S.mel[0][0])))}));
  hops.forEach((h,i)=>{const o=hops[i+1];if(!o)return;h.d=o.t-h.t;h.g=8*U*Math.min(24,9.5*h.d/.3)/h.d**2;h.v=[(o.p[0]-h.p[0])/h.d,(o.p[1]-h.p[1]-.5*h.g*h.d**2)/h.d]});
  hops.forEach((h,i)=>{const a=hops[i-1],vi=a?[a.v[0],a.v[1]+a.g*a.d]:[0,200],vo=h.v||[0,-60];let x=vo[0]-vi[0],y=vo[1]-vi[1];const l=Math.hypot(x,y)||1;h.n=[x/l,y/l]});
}
function ballAt(t){let i=0;while(i<hops.length-1&&hops[i+1].t<=t)i++;const h=hops[i];if(t<h.t)return[h.p[0],h.p[1]-500*(h.t-t)**1.5-90*(h.t-t)];if(!h.v)return[h.p[0],h.p[1]-3];const s=t-h.t;return[h.p[0]+h.v[0]*s,h.p[1]+h.v[1]*s+.5*h.g*s*s]}
function bounce(g,t,S){
  if(!hops){layout(S);const on=t=>{let i=0;while(i<hops.length-2&&hops[i+1].t<=t)i++;const a=hops[i],c=hops[i+1],u=clamp((t-a.t)/(c.t-a.t));return[mix(a.p[0],c.p[0],u),mix(a.p[1],c.p[1],u)-6*U]};camA=glideOf(on,0,S.end,.85)}
  let[cx,cy]=camA(t);const o=sm(S.fin-1,S.fin+7,t);
  const z=Math.exp(mix(Math.log(5.4/U),0,o)),pan=(1/z-U/5.4)/(1-U/5.4);cx=mix(cx,640,pan);cy=mix(cy,360,pan);
  {const d=g.createRadialGradient(560,280,80,640,360,820);d.addColorStop(0,'#f8d04a');d.addColorStop(1,'#e3a821');g.fillStyle=d}g.fillRect(0,0,W,H);g.save();g.translate(640,360);g.scale(z,z);g.translate(-cx,-cy);g.lineCap='round';
  const LW=mix(2.6*U,6,o),bar=(h,l)=>{g.beginPath();g.moveTo(h.p[0]-h.n[1]*l,h.p[1]+h.n[0]*l);g.lineTo(h.p[0]+h.n[1]*l,h.p[1]-h.n[0]*l);g.stroke()};
  // everything sits just above the page and drops a soft shadow on it
  {g.strokeStyle='rgba(120,70,10,.22)';g.lineWidth=LW;g.save();g.translate(1.6*U,2.4*U);for(const h of hops)if(h.t<=t&&Math.abs(h.p[0]-cx)<700/z+20&&Math.abs(h.p[1]-cy)<400/z+20)bar(h,mix(4.8*U,4.8,o));const q=ballAt(t);g.fillStyle='rgba(120,70,10,.25)';g.beginPath();g.arc(q[0]+1.5*U,q[1]-U,mix(3.1*U,7,o),0,7);g.fill();g.restore()}
  for(const h of hops){const age=t-h.t;if(Math.abs(h.p[0]-cx)>700/z+20||Math.abs(h.p[1]-cy)>400/z+20)continue;
    if(age<0){const near=1-clamp(-age/2.6);if(near<=0)continue;g.strokeStyle=`rgba(43,33,20,${near*.85})`;g.lineWidth=2.4*U*near;bar(h,4.6*U*near)}
    else{const f=Math.exp(-age/.18);g.strokeStyle=age<.06?'#fff':'#c8321f';g.lineWidth=LW+f*1.6*U;bar(h,mix(4.8*U,4.8,o)+f*2*U);
      if(age<.6){g.strokeStyle=`rgba(255,255,255,${.8*(1-age/.6)})`;g.lineWidth=.7*U;g.beginPath();g.arc(h.p[0],h.p[1],(4+age*34)*U,0,7);g.stroke()}}}
  // where it has just been
  g.strokeStyle='#2b2114';g.lineWidth=.8*U;g.beginPath();for(let i=0;i<=40;i++){const q=ballAt(t-i*.016);i?g.lineTo(q[0],q[1]-2.6*U):g.moveTo(q[0],q[1]-2.6*U)}g.globalAlpha=.45;g.stroke();g.globalAlpha=1;
  const q=ballAt(t);g.fillStyle='#2b2114';g.beginPath();g.arc(q[0],q[1]-2.8*U,mix(3.1*U,7,o),0,7);g.fill();{const R=mix(3.1*U,7,o);g.fillStyle='rgba(255,236,190,.55)';g.beginPath();g.ellipse(q[0]-R*.34,q[1]-2.8*U-R*.4,R*.28,R*.17,-.6,0,7);g.fill()}g.restore();
}

/* ---------- 4. The house ---------- */
// The rule: every guitar strum flares one lamp (strong strum, big lamp), each kick leaves a footprint ahead, the doors stay shut until you reach them.
// At the end you step outside and see the whole house: every room a bar, every lamp a strum.
const hex=(c,f)=>{const n=parseInt(c.slice(1),16),q=s=>Math.round(clamp((n>>s&255)*f,0,255));return`rgb(${q(16)},${q(8)},${q(0)})`};
const PAL=[['#7fa3a0','#594a3c','#a9bdb6'],['#d9b26a','#6b4a30','#e6cf9b'],['#8b93b8','#3e4258','#b0b6d0'],['#c98f86','#5c3b3a','#dcb3a8'],['#93a876','#4a4a31','#b9c79e'],['#b7a7c4','#4f4458','#d0c5d8']],RED=['#c4452f','#4a211c','#dd7355'];
const isRed=j=>j in story,redN=j=>story[j];let story={};
const FO=560,LEN=7.2,HW=1.75,FL=1,CE=-1.15;let lamps,prints;
// one steady glide: every doorway is crossed exactly on the downbeat
const zAt=(t,S)=>(t-S.t0)/S.bar,DW=.86,DT=-.84;
function wire(S){
  const B=S.bar;
  story=S.red;prints=S.kick.map((t,i)=>{const z=zAt(t,S)+.32;return{t,z,room:Math.floor(z),x:i%2?.13:-.13}});
  lamps=S.strum.map(([t,v],i)=>{const z=zAt(t,S),j=Math.floor(z+.002),f=z-j,late=f>.735,side=(i%2)*2-1,rm=late?j+1:j,p=sm(.3,.95,v),who=isRed(rm)&&redN(rm)>=5&&side>0;
    return{t,v:p,room:rm,bar:j,f,z:late?j+1.1+(f-.735)*.9:Math.max(j+.05,z+.24),x:late?side*.36:side*(who?-.95:.92),y:late?-.9:mix(-.3,-.62,p),i}});
}
let glowS,vig;
function lightKit(){
  glowS=document.createElement('canvas');glowS.width=glowS.height=128;let q=glowS.getContext('2d'),d=q.createRadialGradient(64,64,0,64,64,64);d.addColorStop(0,'rgba(255,206,128,1)');d.addColorStop(.25,'rgba(255,190,110,.5)');d.addColorStop(.6,'rgba(255,170,90,.12)');d.addColorStop(1,'rgba(255,160,80,0)');q.fillStyle=d;q.fillRect(0,0,128,128);
  vig=document.createElement('canvas');vig.width=320;vig.height=180;q=vig.getContext('2d');d=q.createRadialGradient(160,90,70,160,90,190);d.addColorStop(0,'rgba(8,4,12,0)');d.addColorStop(1,'rgba(8,4,12,.62)');q.fillStyle=d;q.fillRect(0,0,320,180);
}
// Doors stay shut until you are nearly there, then part ahead of you, always at the same place in the room.
const doorAt=(j,b)=>sm(.64,.8,b-j)*1.5;
function house(g,t,S){
  if(!glowS)lightKit();if(!lamps)wire(S);if(t>=S.fin-.002)return facade(g,t,S);
  const b=zAt(t,S),j0=Math.floor(b+1e-6),z=b,cx=640,cy=372;
  // in the break nothing holds the furniture down; the drop does
  const lift=t<S.lift[1]?sm(S.lift[0],S.lift[1]-.6,t)*1.05:1.05*Math.max(0,1-((t-S.lift[1])/.18)**2);
  const P=(x,y,d)=>[cx+x*FO/Math.max(.06,d),cy+y*FO/Math.max(.06,d)];
  const quad=(c,...q)=>{g.fillStyle=c;g.beginPath();q.forEach((a,i)=>{const p=P(...a);i?g.lineTo(p[0],p[1]):g.moveTo(p[0],p[1])});g.closePath();g.fill()};
  const ramp=(p,q,...cs)=>{const d=g.createLinearGradient(p[0],p[1],q[0],q[1]);cs.forEach((c,i)=>d.addColorStop(i/(cs.length-1),c));return d};
  const glow=(x,y,w,h,a)=>{if(a<=.004)return;g.globalAlpha=Math.min(1,a);g.drawImage(glowS,x-w,y-h,w*2,h*2)};
  g.fillStyle='#0b090d';g.fillRect(0,0,W,H);
  const open=doorAt(j0,b);
  for(let j=open>.01?j0+1:j0;j>=j0;j--){
    const red=isRed(j),n=red?redN(j):-1,wet=red&&n>=4,c=red?RED:PAL[Math.floor(rnd(j,20)*6)],a=Math.max(.06,(j-z)*LEN),e=(j+1-z)*LEN,D=u=>Math.max(.06,(j+u-z)*LEN);
    const mine=lamps.filter(l=>l.room===j),lit=mine.reduce((v,l)=>v+sm(l.t-.02,l.t+.22,t),0),li=.24+.5*(mine.length?lit/mine.length:0),claps=b-j>.4?1:0;
    const nr=Math.max(a,.75),wallC=(f)=>hex(c[0],li*f),side=s=>[P(s*HW,0,nr),P(s*HW,0,e)];
    // ceiling, floor, walls: darker near the edges of the lamplight, lighter where the room opens
    quad(ramp(P(0,CE,nr),P(0,CE,e),hex(c[2],li*.55),hex(c[2],li*.95)),[-HW,CE,a],[HW,CE,a],[HW,CE,e],[-HW,CE,e]);
    quad(ramp(P(0,FL,nr),P(0,FL,e),hex(c[1],li*.75),hex(c[1],li*1.25)),[-HW,FL,a],[HW,FL,a],[HW,FL,e],[-HW,FL,e]);
    g.strokeStyle='rgba(10,5,8,.3)';for(let i=-6;i<=6;i++){const p=P(i*.27,FL,a),q=P(i*.27,FL,e);g.lineWidth=1.4;g.beginPath();g.moveTo(p[0],p[1]);g.lineTo(q[0],q[1]);g.stroke()}
    // a runner leads you on, from room to room
    const rug=red?'#2f1a2c':'#7d2f2b',trim=red?'#c79a55':'#d9b36a';
    quad(ramp(P(0,FL,nr),P(0,FL,e),hex(rug,li*1),hex(rug,li*1.6)),[-.56,FL,a],[.56,FL,a],[.56,FL,e],[-.56,FL,e]);
    for(const s of[-1,1])quad(hex(trim,li*1.05),[s*.5,FL,a],[s*.47,FL,a],[s*.47,FL,e],[s*.5,FL,e]);
    for(const s of[-1,1]){const[p,q]=side(s),k=s<0?.82:.94;
      quad(ramp(p,q,wallC(k*.72),wallC(k*1.08)),[s*HW,CE,a],[s*HW,FL,a],[s*HW,FL,e],[s*HW,CE,e]);
      quad(ramp(p,q,wallC(k*.5),wallC(k*.8)),[s*HW,.3,a],[s*HW,FL,a],[s*HW,FL,e],[s*HW,.3,e]);
      for(let i=0;i<8;i++){const u=.02+i*.1215,d0=D(u),d1=D(u+.1);if(d1<.12)continue;quad(wallC(k*.68),[s*HW,.4,d0],[s*HW,.82,d0],[s*HW,.82,d1],[s*HW,.4,d1]);quad(wallC(k*.84),[s*HW,.425,d0+.03],[s*HW,.795,d0+.03],[s*HW,.795,d1],[s*HW,.425,d1])}
      for(const[y0,y1,f]of[[.27,.32,1.35],[.88,1,1.15],[CE,CE+.09,1.3]])quad(ramp(p,q,hex(c[2],li*f*.6),hex(c[2],li*f*.95)),[s*HW,y0,a],[s*HW,y1,a],[s*HW,y1,e],[s*HW,y0,e])}
    // window: one still view per room
    const seen=rnd(j,21);
    if((red||seen>.35)&&D(.72)>.14){const sk=red?[['#1d1b45','#7a3d5e','#ff9d63'],0]:[[['#131a3c','#2b3b74','#6f7fb4'],1],[['#2b2450','#a4506a','#ffb36b'],0],[['#5c84a8','#a9c7cf','#f3e6c8'],0]][Math.floor(rnd(j,25)*3)],u0=.38,u1=.62,x=-HW;
      quad(hex(c[2],li*1.15),[x,-.86,D(u0-.03)],[x,.2,D(u0-.03)],[x,.2,D(u1+.03)],[x,-.86,D(u1+.03)]);
      const m=D(.51);quad(ramp(P(x,-.8,m),P(x,.13,m),...sk[0]),[x,-.8,D(u0)],[x,.13,D(u0)],[x,.13,D(u1)],[x,-.8,D(u1)]);
      if(sk[1]){const q=P(x,-.55,D(.6)),r=.085*FO/D(.6);g.fillStyle='#f4ecd4';g.beginPath();g.ellipse(q[0],q[1],r*.5,r,0,0,7);g.fill()}
      g.fillStyle='rgba(16,14,34,.72)';g.beginPath();let p=P(x,.13,D(u0));g.moveTo(p[0],p[1]);for(let i=0;i<=12;i++){const u=u0+(u1-u0)*i/12;p=P(x,-.02-.13*Math.sin(i*.9+j)-.05*Math.sin(i*2.1+j*3),D(u));g.lineTo(p[0],p[1])}p=P(x,.13,D(u1));g.lineTo(p[0],p[1]);g.fill();
      const fr=hex(c[2],li*1.3);quad(fr,[x,-.8,D(.503)],[x,.13,D(.503)],[x,.13,D(.519)],[x,-.8,D(.519)]);quad(fr,[x,-.36,D(u0)],[x,-.33,D(u0)],[x,-.33,D(u1)],[x,-.36,D(u1)]);
      const cu=hex(red?'#7d2430':c[1],li*1.5);for(const[p0,p1]of[[u0-.06,u0+.035],[u1-.035,u1+.06]])for(let i=0;i<4;i++){const q0=mix(p0,p1,i/4),q1=mix(p0,p1,(i+1)/4);quad(i%2?cu:hex(red?'#7d2430':c[1],li*1.15),[x+.02,-.95,D(q0)],[x+.02,.5,D(q0)],[x+.02,.5,D(q1)],[x+.02,-.95,D(q1)])}
      g.globalCompositeOperation='lighter';g.globalAlpha=.13;quad(sk[0][2],[-1.3,FL,D(.42)],[-.05,FL,D(.52)],[-.05,FL,D(.86)],[-1.3,FL,D(.74)]);g.globalAlpha=1;g.globalCompositeOperation='source-over'}
    // a painting: always a closed door in a red room
    if(rnd(j,22)>.4&&!red&&D(.68)>.14){const x=HW,q=(cc,y0,y1,v0,v1,u0=.5+(v0-.51)*.66,u1=.5+(v1-.51)*.66)=>quad(cc,[x,y0,D(u0)],[x,y1,D(u0)],[x,y1,D(u1)],[x,y0,D(u1)]);q(hex('#b98a45',li*1.2),-.72,.08,.36,.66);q(hex('#5e3f1f',li*1.1),-.68,.04,.375,.645);q(hex('#a33a28',li*1.15),-.64,0,.39,.63);q(hex('#3a1815',li*1.1),-.12,0,.39,.63);q(hex('#1c0d10',li),-.46,-.08,.47,.55);q('#ffcf7a',-.095,-.08,.475,.545)}
    const at=(x,u,fn,fl=1)=>{const d=(j+u-z)*LEN;if(d<.35)return;const up=lift*fl*(.6+.5*rnd(j*7+x*3,26)),f=P(x,FL,d),p=P(x,FL-up,d),s=FO/d,al=clamp((d-.35)/.5);g.save();g.globalAlpha=al*.42*(1-.6*clamp(up));g.fillStyle='#0a0508';g.beginPath();g.ellipse(f[0],f[1],s*.36,s*.36*.42/Math.max(1,d*.7),0,0,7);g.fill();g.translate(p[0],p[1]);g.scale(s,s);g.globalAlpha=al;if(fl)g.rotate(lift*.5*Math.sin(j*2+x+t*.8));fn();g.restore()};
    const poly=(cc,...q)=>{g.fillStyle=cc;g.beginPath();q.forEach((a,i)=>i?g.lineTo(a[0],a[1]):g.moveTo(a[0],a[1]));g.closePath();g.fill()},ln=(w,...q)=>{g.lineWidth=w;g.beginPath();q.forEach((a,i)=>i?g.lineTo(a[0],a[1]):g.moveTo(a[0],a[1]));g.stroke()};g.lineCap=g.lineJoin='round';
    const w0=hex('#6b3f26',li*1.1),w1=hex('#a2683d',li*1.2),w2=hex('#3a2016',li*1.1);
    const chair=()=>{g.strokeStyle=w2;ln(.04,[-.13,-.4],[-.12,-.03]);ln(.04,[.27,-.4],[.27,-.03]);g.strokeStyle=w0;ln(.05,[-.23,0],[-.21,-.98]);ln(.05,[.17,-.42],[.18,0]);ln(.04,[-.12,-.46],[-.11,-1.0]);for(const y of[-.62,-.76,-.92])ln(.045,[-.21,y],[-.115,y-.02]);poly(w1,[-.23,-.44],[-.12,-.5],[.29,-.5],[.2,-.44]);poly(w0,[-.23,-.44],[.2,-.44],[.2,-.39],[-.23,-.39]);poly(w2,[.2,-.44],[.29,-.5],[.29,-.45],[.2,-.39])};
    const ink='#140d12',stand=()=>{const f=()=>{ln(.1,[-.05,0],[-.055,-.75]);ln(.1,[.05,0],[.055,-.75]);g.beginPath();g.moveTo(-.12,-.62);g.lineTo(-.1,-1);g.quadraticCurveTo(-.17,-1.2,-.13,-1.27);g.quadraticCurveTo(0,-1.34,.13,-1.27);g.quadraticCurveTo(.17,-1.2,.1,-1);g.lineTo(.12,-.62);g.fill();ln(.055,[-.14,-1.22],[-.17,-.95],[-.15,-.66]);ln(.055,[.14,-1.22],[.17,-.95],[.15,-.66]);ln(.07,[0,-1.28],[0,-1.4]);g.beginPath();g.ellipse(0,-1.45,.075,.1,0,0,7);g.fill()};
      g.save();g.translate(-.018,-.006);g.fillStyle=g.strokeStyle=hex('#e8a060',li*.95);f();g.restore();g.fillStyle=g.strokeStyle=ink;f()};
    const sit=()=>{chair();const f=()=>{ln(.2,[-.03,-.6],[-.05,-.92]);ln(.11,[0,-.55],[.3,-.56],[.31,-.03],[.4,-.02]);ln(.06,[-.02,-.96],[.1,-.72],[.28,-.62]);ln(.07,[-.04,-.99],[-.02,-1.12]);g.beginPath();g.ellipse(0,-1.18,.08,.1,.15,0,7);g.fill()};g.save();g.translate(-.018,-.008);g.fillStyle=g.strokeStyle=hex('#e8a060',li*.95);f();g.restore();g.fillStyle=g.strokeStyle=ink;f()};
    const plant=()=>{poly(hex('#a8583a',li*1.2),[-.15,-.3],[.15,-.3],[.11,0],[-.11,0]);poly(hex('#c97650',li*1.2),[-.17,-.34],[.17,-.34],[.16,-.27],[-.16,-.27]);for(let i=-4;i<=4;i++){const x=i*.085,h=.95-Math.abs(i)*.1;g.fillStyle=hex(i%2?'#4d7a4a':'#6d9a5c',li*1.15);g.beginPath();g.moveTo(0,-.32);g.quadraticCurveTo(x*.6-.05,-h*.75,x*2.1,-h+Math.abs(i)*.05);g.quadraticCurveTo(x*.8+.07,-h*.62,.02,-.32);g.fill()}};
    const table=()=>{g.strokeStyle=w2;ln(.045,[-.3,-.6],[-.29,-.05]);ln(.045,[.38,-.6],[.38,-.05]);g.strokeStyle=w0;ln(.055,[-.37,-.55],[-.36,0]);ln(.055,[.31,-.55],[.31,0]);poly(w1,[-.42,-.58],[-.32,-.65],[.44,-.65],[.36,-.58]);poly(w0,[-.42,-.58],[.36,-.58],[.36,-.52],[-.42,-.52]);g.fillStyle=hex('#5f8a97',li*1.3);g.beginPath();g.ellipse(-.02,-.75,.07,.11,0,0,7);g.fill();g.strokeStyle=hex('#6d9a5c',li*1.1);for(const k of[-1,0,1])ln(.018,[-.02,-.84],[-.02+k*.1,-1.08+Math.abs(k)*.05]);g.fillStyle=hex('#e58a6a',li*1.3);for(const k of[-1,0,1]){g.beginPath();g.arc(-.02+k*.1,-1.1+Math.abs(k)*.05,.036,0,7);g.fill()}};
    // far wall, doorway, and what stands beyond it
    if(red&&n===6&&open>.01)at(0,1.4,stand,0);
    const c0=P(-HW,CE,e),c1=P(HW,FL,e),o0=P(-DW,DT,e),o1=P(DW,FL,e),k=FO/Math.max(.06,e),hole=()=>{g.beginPath();g.rect(c0[0],c0[1],c1[0]-c0[0],c1[1]-c0[1]);g.rect(o0[0],o0[1],o1[0]-o0[0],o1[1]-o0[1])};
    const an=doorAt(j,b),leaf=(s,an,e,li,cc0=red?'#6e2a22':c[1])=>{const L=(u,y)=>[s*(DW-DW*u*Math.cos(an)),y,e+DW*u*Math.sin(an)],f=li*(1.05-.3*Math.sin(an)),R=(cc,u0,u1,y0,y1)=>quad(cc,L(u0,y0),L(u0,y1),L(u1,y1),L(u1,y0))   ;const dc=cc0;
      R(hex(dc,f*1.35),0,1,DT,FL);for(const[y0,y1]of[[-.72,-.1],[.06,.86]]){R(hex(dc,f*.85),.15,.85,y0,y1);R(hex(dc,f*1.6),.2,.85,y0+.05,y1);R(hex(dc,f*1.25),.2,.81,y0+.05,y1-.04)}R(hex('#0c070a',1),.985,1,DT,FL);
      const q=P(...L(.92,.02)),r=Math.min(26,.034*FO/Math.max(.2,e));g.fillStyle=hex('#e2b45c',.45+li*.8);g.beginPath();g.arc(q[0],q[1],r,0,7);g.fill();g.fillStyle='rgba(255,244,214,.8)';g.beginPath();g.arc(q[0]-r*.3,q[1]-r*.35,r*.28,0,7);g.fill()};
    leaf(-1,an,e,li);leaf(1,an,e,li);
    g.save();hole();g.clip('evenodd');g.fillStyle=wallC(1.05);g.fillRect(c0[0],c0[1],c1[0]-c0[0],c1[1]-c0[1]);quad(wallC(.78),[-HW,.3,e],[HW,.3,e],[HW,FL,e],[-HW,FL,e]);
    for(const[y0,y1,f]of[[.27,.32,1.05],[.88,1,.92],[CE,CE+.09,1.05]])quad(hex(c[2],li*f),[-HW,y0,e],[HW,y0,e],[HW,y1,e],[-HW,y1,e]);g.restore();
    const trimW=(w,cc)=>{g.strokeStyle=cc;g.lineWidth=w*k;g.lineCap='butt';g.lineJoin='miter';g.beginPath();g.moveTo(o0[0],o1[1]);g.lineTo(o0[0],o0[1]);g.lineTo(o1[0],o0[1]);g.lineTo(o1[0],o1[1]);g.stroke();g.lineCap=g.lineJoin='round'};if(e>.12){trimW(.13,hex(c[2],li*.82));trimW(.075,hex(c[2],li*1.12))}
    // light from the next room under the closed doors
    if(an<1.2){g.globalCompositeOperation='lighter';const q=P(0,FL,e);glow(q[0],q[1],k*DW*1.15,k*.12,.5*(1-an/1.2));g.globalAlpha=1;g.globalCompositeOperation='source-over'}
    // the pair you have just come through, folded back against the wall
    if(j===j0&&j>0&&(j-z)*LEN+DW>.25){const pr=isRed(j-1);for(const s of[-1,1])leaf(s,1.5,(j-z)*LEN,.74,pr?'#6e2a22':PAL[Math.floor(rnd(j-1,20)*6)][1])}
    if(red){if(n<=1)at(1.05,.74,chair);if(n===2)claps<1?at(1.05,.74,chair):at(1.05,.74,sit);if(n===3)claps<1?at(1.05,.74,sit):at(1.05,.74,chair);if(n===4)at(1.05,.74,()=>{g.rotate(-1.45);g.translate(.1,.2);chair()});if(n===5){if(claps<1)at(1.25,.86,stand,0);else at(1.1,.7,stand,0)}}
    else{const q=Math.floor(rnd(j,23)*3),x=rnd(j,24)>.5?1.25:-1.25;at(x,.76,[chair,plant,table][q])}
    // each kick leaves one footprint on the runner ahead: someone is walking in front of you
    for(const q of prints){if(q.room!==j||q.t>t||wet)continue;const d=(q.z-z)*LEN;if(d<.3)continue;const f=sm(q.t-.02,q.t+.12,t),p=P(q.x,FL,d),kk=FO/d,l=P(q.x,FL,Math.max(.25,d-.13))[1]-P(q.x,FL,d+.13)[1];g.globalAlpha=f*clamp((d-.3)/.4)*.85;g.fillStyle=hex('#f3dcae',.5+.45*Math.exp(-(t-q.t)/.5));g.beginPath();g.ellipse(p[0],p[1]-l*.12,kk*.05,l*.3,0,0,7);g.fill();g.beginPath();g.ellipse(p[0],p[1]+l*.38,kk*.036,l*.15,0,0,7);g.fill();g.globalAlpha=1}
    if(wet){const y=FL-.12*(n-3);g.globalAlpha=.8;quad(ramp(P(0,y,nr),P(0,y,e),hex('#1d5a68',li*.8),hex('#3f97a0',li*1.15)),[-HW,y,a],[HW,y,a],[HW,y,e],[-HW,y,e]);g.globalAlpha=1;
      for(const q of prints){if(q.room!==j||q.t>t)continue;const d=(q.z-z)*LEN,age=(t-q.t)/1.8;if(d<.3||age>1)continue;const p=P(q.x,y,d),kk=FO/d;g.strokeStyle='#d5f0ec';g.lineWidth=Math.max(1,kk*.01);for(const o of[0,.22]){const r=age-o;if(r<=0)continue;g.globalAlpha=.7*(1-age);g.beginPath();g.ellipse(p[0],p[1],kk*(.05+r*.5),kk*(.05+r*.5)*.55/Math.max(1,d),0,0,7);g.stroke()}}g.globalAlpha=1}
    // the lamplight itself, falling on ceiling, floor and walls
    g.save();g.beginPath();g.rect(0,0,W,H);if(j>j0){const q0=P(-DW,DT,(j-z)*LEN),q1=P(DW,FL,(j-z)*LEN);g.beginPath();g.rect(q0[0],q0[1],q1[0]-q0[0],q1[1]-q0[1])}g.clip();
    g.globalCompositeOperation='lighter';for(const l of mine){const d=(l.z-z)*LEN,on=sm(l.t-.02,l.t+.2,t);if(!on||d<.3)continue;const kk=FO/d,al=on*clamp((d-.3)/.6)*(.4+(.5+.7*l.v)*Math.exp(-Math.max(0,t-l.t)/.24)),s=l.x<0?-1:1,cp=P(l.x,CE,d),fp=P(l.x,wet?FL-.12*(n-3):FL,d),wp=P(s*HW,l.y,d),fl=1/Math.max(1,d*.8);
      glow(cp[0],cp[1],kk*.85,kk*.45*fl,al*.2);glow(fp[0],fp[1],kk*.8,kk*.42*fl,al*(wet?.34:.2));glow(wp[0],wp[1],kk*.32,kk*.75,al*.26*Math.abs(l.x));glow(...P(l.x,l.y,e),k*.8,k*.8,al*.24*Math.exp(-Math.max(0,e-d)*.9))}
    g.globalAlpha=1;g.restore();
    // the strums hang from the ceiling in two rows, so you can read the rhythm coming
    for(const l of mine.slice().sort((p,q)=>q.z-p.z)){const d=(l.z-z)*LEN;if(d<.25)continue;const age=t-l.t,on=age>=0,sway=on?Math.sin(age*5)*Math.exp(-age*1.4)*.035:0,p=P(l.x,CE,d),q=P(l.x+sway,l.y,d),r=mix(.05,.1,l.v)*FO/d,al=clamp((d-.25)/.4),near=on?0:(1-clamp(-age/.35))*.6,f=on?Math.exp(-age/.24)*sm(0,.05,age):0,up=on?.26:near*.2;
      g.globalAlpha=al;g.strokeStyle='#17100f';g.lineWidth=Math.max(1,.011*FO/d);g.beginPath();g.moveTo(p[0],p[1]);g.lineTo(q[0],q[1]-r);g.stroke();
      if(on||near){g.globalCompositeOperation='lighter';glow(q[0],q[1],r*(4+5*f),r*(4+5*f),al*(up+.74*f));g.globalCompositeOperation='source-over';g.globalAlpha=al}
      const gl=g.createRadialGradient(q[0]-r*.3,q[1]-r*.35,r*.1,q[0],q[1],r);if(on){const m=(a,b)=>Math.round(mix(a,b,f));gl.addColorStop(0,`rgb(255,${m(206,254)},${m(138,244)})`);gl.addColorStop(1,`rgb(${m(206,255)},${m(128,214)},${m(66,140)})`)}else{const m=near;gl.addColorStop(0,`rgb(${mix(150,255,m)|0},${mix(140,205,m)|0},${mix(146,140,m)|0})`);gl.addColorStop(1,`rgb(${mix(62,176,m)|0},${mix(52,96,m)|0},${mix(62,52,m)|0})`)}
      g.fillStyle=gl;g.beginPath();g.arc(q[0],q[1],r,0,7);g.fill();g.fillStyle=hex('#c99a4e',.5+li*.6);g.beginPath();g.ellipse(q[0],q[1]-r*.96,r*.42,r*.24,0,0,7);g.fill();g.globalAlpha=1}
  }
  g.drawImage(vig,0,0,W,H);
}

// the house from outside, cut open: eight rooms to a floor
function facade(g,t,S){
  const N=48,rows=N/8,cw=138,ch=450/rows,K=ch/112,x0=88,y0=172,at=j=>[x0+(j%8)*cw,y0+Math.floor(j/8)*ch],o=sm(S.fin,S.fin+5.6,t),k=Math.exp(mix(Math.log(1280/cw*.93),0,o)),c=at(S.face),k0=1280/cw*.93,pan=(1/k-1/k0)/(1-1/k0),cx=mix(c[0]+cw/2,640,pan),cy=mix(c[1]+ch/2,372,pan);
  g.fillStyle='#131a30';g.fillRect(0,0,W,H);g.save();g.translate(640,mix(360,372,o));g.scale(k,k);g.translate(-cx,-cy);
  g.fillStyle='#f1ead6';g.beginPath();g.arc(1090,58,26,0,7);g.fill();g.fillStyle='#131a30';g.beginPath();g.arc(1101,51,23,0,7);g.fill();
  g.fillStyle='#8d93b8';for(let i=0;i<70;i++){g.globalAlpha=.25+.5*rnd(i,62);g.fillRect(rnd(i,60)*W,rnd(i,61)*430,1.6,1.6)}g.globalAlpha=1;
  g.fillStyle='#0b0f1d';g.fillRect(-900,y0+rows*ch+8,3200,900);
  g.fillStyle='#241d2b';g.beginPath();g.moveTo(x0-26,y0-6);g.lineTo(x0+150,y0-84);g.lineTo(x0+8*cw-150,y0-84);g.lineTo(x0+8*cw+26,y0-6);g.fill();g.fillRect(x0+8*cw-250,y0-118,40,60);g.fillRect(x0-8,y0-8,8*cw+16,rows*ch+18);
  g.lineCap=g.lineJoin='round';
  for(let j=0;j<N;j++){const[x,y]=at(j),red=isRed(j),c=red?RED:PAL[Math.floor(rnd(j,20)*6)],mine=lamps.filter(l=>l.bar===j),on=mine.filter(l=>l.t<=t).length,li=mine.length?(on?.55+.4*on/mine.length:.2):.12,w=cw-6,h=ch-6,X=x+3,Y=y+3;
    g.fillStyle=hex(c[0],li);g.fillRect(X,Y,w,h);g.fillStyle=hex(c[2],li);g.fillRect(X,Y,w,6);g.fillStyle=hex(red&&redN(j)>=4?'#2a7480':c[1],li*1.1);g.fillRect(X,Y+h-(red&&redN(j)>=4?15:9),w,red&&redN(j)>=4?15:9);
    const f=Y+h-9;g.fillStyle='#15101a';if(j%8)g.fillRect(X-6,f-46*K,7,46*K);if(!mine.length)continue;g.save();g.translate(0,f);g.scale(1,K);g.translate(0,-f);
    g.strokeStyle=g.fillStyle='#1b1216';g.lineWidth=2.6;const q=Math.floor(rnd(j,23)*3),L=(...p)=>{g.beginPath();p.forEach((a,i)=>i?g.lineTo(a[0],a[1]):g.moveTo(a[0],a[1]));g.stroke()},mx=X+w*(rnd(j,24)>.5?.8:.24);
    const man=(px)=>{g.beginPath();g.arc(px,f-41,4.6,0,7);g.fill();g.lineWidth=9;L([px,f-31],[px,f-20]);g.lineWidth=4;L([px-2.4,f-18],[px-2.6,f]);L([px+2.4,f-18],[px+2.6,f]);g.lineWidth=2.6};
    const chair=px=>{L([px-7,f],[px-7,f-28]);L([px-7,f-13],[px+7,f-13],[px+7,f])};
    if(red){redN(j)<4?chair(X+w*.8):redN(j)===4?L([X+w*.7,f-2],[X+w*.86,f-3],[X+w*.86,f-15]):man(X+w*.8)}
    else if(j===45){if(on===mine.length)man(X+w*.5)}
    else if(q===0)chair(mx);else if(q===1){g.fillStyle='#6d3a24';g.fillRect(mx-6,f-11,12,11);g.strokeStyle='#33502c';for(let i=-2;i<=2;i++)L([mx,f-11],[mx+i*8,f-30+Math.abs(i)*4])}else{L([mx-14,f],[mx-14,f-18],[mx+14,f-18],[mx+14,f])}
    g.restore();for(const l of mine){const lx=X+7+(w-14)*l.f,ly=Y+mix(h*.5,h*.24,l.v),lit=l.t<=t;g.strokeStyle='#1b1416';g.lineWidth=1;L([lx,Y],[lx,ly]);if(lit){g.globalCompositeOperation='lighter';g.globalAlpha=.75;g.drawImage(glowS,lx-11,ly-11,22,22);g.globalAlpha=1;g.globalCompositeOperation='source-over'}g.fillStyle=lit?'#fff4d2':'#8d8086';g.beginPath();g.arc(lx,ly,2.6,0,7);g.fill()}}
  g.restore();
}

const SCENES=[
 {id:'bounce',k:'A',n:'Every bounce is a note',l:'You start guessing where the next note lands. The ending shows what the song was drawing.',bg:'#f2c230',ink:'#2b2114',draw:bounce},
 {id:'house',k:'B',n:'The house',l:'Every guitar strum lights a lamp. Each drum leaves a footprint ahead of you. The doors stay shut until you reach them.',bg:'#2b1517',ink:'#fbe6d6',draw:house},
 {id:'crowd',k:'C',n:'Against the crowd',l:'Each note, the orange coat reaches someone in the crowd, and only then does their color open.',bg:'#d6d2c8',ink:'#23242a',draw:crowd}];
