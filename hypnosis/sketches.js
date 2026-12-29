// Throwaway sketches. Every scene is a pure function of song time, so scrubbing always gives the same picture.
const W=540,H=960,TAU=Math.PI*2,clamp=(v,a,b)=>v<a?a:v>b?b:v,mix=(a,b,k)=>a+(b-a)*k,ease=k=>(k=clamp(k,0,1),k*k*(3-2*k));
let hits=[],pulse,lift;
const RATE=200;
function prepare(song){
  hits=song.strum.filter(s=>s[1]>.12).map(([t,s],i)=>({t,s:Math.pow(s,.8),i}));
  const n=Math.ceil(song.end*RATE)+1;pulse=new Float32Array(n);
  for(const h of hits)for(let i=Math.max(0,Math.floor((h.t-.03)*RATE)),e=Math.min(n,i+RATE*1.6);i<e;i++){const d=i/RATE-h.t+.03;if(d>0)pulse[i]=Math.max(pulse[i],h.s*(1-Math.exp(-d/.022))*Math.exp(-d/.3))}
  // How open the song is, 0 to 1, eased over several seconds so nothing lurches at a section change.
  const level={intro:.05,verse:.35,chorus:1,break:.2,outro:.1};
  lift=t=>{let v=0,w=0;for(let k=-6;k<=6;k++){const u=clamp(t+k*.6,0,song.end-.01),s=song.sec.find(q=>u<q[2])||song.sec.at(-1),g=Math.exp(-k*k/14);v+=level[s[0]]*g;w+=g}return v/w};
}
const P=t=>t<0||!pulse?0:pulse[Math.min(pulse.length-1,t*RATE|0)]||0;
function recent(t,span){let lo=0,hi=hits.length;while(lo<hi){const m=lo+hi>>1;hits[m].t<=t+.03?lo=m+1:hi=m}const r=[];for(let i=lo-1;i>=0&&hits[i].t>t-span;i--)r.push(hits[i]);return r}
const ground=(g,c)=>{g.setTransform(1,0,0,1,0,0);g.globalAlpha=1;g.globalCompositeOperation='source-over';g.fillStyle=c;g.fillRect(0,0,W,H)};

/* A. One stem that keeps dividing. Each division hears the song slightly later, so a strum climbs and every movement ripples outward. */
const unfurl={id:'unfurl',k:'A',n:'Unfurl',bg:'#3a0b1d',ink:'#ffe6da',l:'One living thing that keeps dividing. Each strum starts at its heart and climbs to every tip.',
draw(g,t){
  ground(g,'#1b0510');
  const D=8,ARMS=6,cx=W/2,cy=430,LAG=.33,STEP=.075,x=[],y=[],a=[];
  const bend=u=>1.05+.17*Math.sin(u*.115)+.11*Math.sin(u*.271+1.3),curl=u=>.42*Math.sin(u*.163+.6),size=mix(98,140,lift(t));
  const cols=['#fff0d8','#ffd2a0','#ffab7d','#ff8071','#f85d74','#dd467c','#b93a82','#91357f','#6d2f76','#54296b'];
  let X=[],Y=[],A=[];for(let k=0;k<ARMS;k++){X.push(cx);Y.push(cy);A.push(-Math.PI/2+k*TAU/ARMS+t*.035)}
  g.globalCompositeOperation='lighter';g.lineCap='round';let len=size;
  for(let d=0;d<D;d++){
    const u=t-d*LAG,b=bend(u),c=curl(u),e=P(t-d*STEP),nx=[],ny=[],na=[];g.beginPath();
    for(let i=0;i<X.length;i++){const s=i%2?-1:1,h=A[i]+c*.5*(d?s:1),mx=X[i]+Math.cos(A[i])*len*.55,my=Y[i]+Math.sin(A[i])*len*.55,ex=mx+Math.cos(h)*len*.5,ey=my+Math.sin(h)*len*.5;
      g.moveTo(X[i],Y[i]);g.quadraticCurveTo(mx,my,ex,ey);nx.push(ex,ex);ny.push(ey,ey);na.push(h+b,h-b)}
    g.strokeStyle=cols[d];const w=Math.max(.7,4.6*Math.pow(.8,d));
    if(e>.02){g.globalAlpha=Math.min(.3,e*.34);g.lineWidth=w*3.4+3;g.stroke()}
    g.globalAlpha=Math.min(1,.26+e*.95);g.lineWidth=w*(1+e*.35);g.stroke();
    X=nx;Y=ny;A=na;len*=.775;
  }
  g.globalAlpha=1;
}};

/* B. Something enormous in the dark. Only the drifting light and the sparks it sheds on each strum let you see it. */
const RINGS=40,STEPS=112,skin=[];
{const n=(a,b)=>Math.sin(a*3+b*.31)*.5+Math.sin(a*5-b*.47+2)*.3+Math.sin(a*9+b*.8)*.2;for(let j=0;j<RINGS;j++){const r=[];for(let i=0;i<=STEPS;i++){const f=i/STEPS*TAU;r.push([Math.cos(f),Math.sin(f),n(f,j)])}skin.push(r)}}
const sleeper={id:'sleeper',k:'B',n:'The sleeper',bg:'#071222',ink:'#dfe9e6',l:'A small light drifts over something huge. Each strum shows you a little more of it.',
path:t=>[W/2+168*Math.sin(t*.31+.5)+38*Math.sin(t*.73),330+190*Math.sin(t*.23-1.1)+34*Math.cos(t*.61)],
open(t,song){const c=song.sec.filter(s=>s[0]==='chorus');let v=0;c.forEach((s,i)=>{v=Math.max(v,[.5,.78,1][i]*ease((t-s[1]+.5)/7)*(1-ease((t-s[2]+1)/6)))});return v},
draw(g,t,song){
  ground(g,'#02060d');
  const cx=W/2,cy=430,breath=Math.sin(t*TAU/(song.bar*2)),op=this.open(t,song),hw=205,lid=2+op*104,[lx,ly]=this.path(t),me=P(t);
  const L=[[lx,ly,.7+me*.3,205]];
  for(const h of recent(t,2.6)){const d=t-h.t+.03,[x,y]=this.path(h.t),s=(h.i*2.399)%TAU;L.push([x+Math.cos(s)*d*46,y+Math.sin(s)*d*20+d*d*26,h.s*(1-Math.exp(-d/.03))*Math.exp(-d/.9),125,h])}
  const lit=(x,y)=>{let v=0;for(const l of L){const q=((x-l[0])**2+(y-l[1])**2)/(l[3]*l[3]);if(q<3.6)v+=l[2]*Math.exp(-q*1.1)}return v};
  const edge=(c,s,k)=>{const m=lid*Math.pow(Math.abs(s),1.25);return[cx+c*(hw+k*.9),cy+(s<0?-1:1)*(m*(s<0?1:.72)+Math.abs(s)*k)]};
  g.globalCompositeOperation='lighter';g.lineCap='round';
  if(op>.01){ // the eye itself
    g.save();g.beginPath();for(let i=0;i<=80;i++){const f=i/80*TAU,[x,y]=edge(Math.cos(f),Math.sin(f),0);i?g.lineTo(x,y):g.moveTo(x,y)}g.clip();
    const u=t-.5,[gx,gy]=this.path(u),ix=cx+clamp((gx-cx)*.2,-46,46),iy=cy+6+clamp((gy-cy)*.09,-18,18),R=112,pr=mix(50,34,lift(t))+4*breath;
    const s=g.createRadialGradient(ix,iy,20,ix,iy,250);s.addColorStop(0,'#0d2730');s.addColorStop(1,'#030a12');g.fillStyle=s;g.fillRect(cx-hw-3,cy-lid-3,hw*2+6,lid*2+6);const wl=g.createRadialGradient(lx,ly,0,lx,ly,250);wl.addColorStop(0,'#c98a4a66');wl.addColorStop(.4,'#4a7f7a33');wl.addColorStop(1,'#0000');g.fillStyle=wl;g.fillRect(cx-hw-3,cy-lid-3,hw*2+6,lid*2+6);
    const col=g.createRadialGradient(ix,iy,pr,ix,iy,R);col.addColorStop(0,'#ffe2a0');col.addColorStop(.35,'#e49a3c');col.addColorStop(.75,'#3f8f86');col.addColorStop(1,'#0d2c3c');g.strokeStyle=col;
    for(let b=0;b<8;b++){g.beginPath();for(let i=b;i<176;i+=8){const f=i/176*TAU,w=.05*Math.sin(i*2.4+t*.5),r=R*(.93+.07*Math.sin(i*5.1)),p=pr*(1+.05*Math.sin(i*3.3));g.moveTo(ix+Math.cos(f)*p,iy+Math.sin(f)*p);g.quadraticCurveTo(ix+Math.cos(f+w)*(p+r)/2,iy+Math.sin(f+w)*(p+r)/2,ix+Math.cos(f)*r,iy+Math.sin(f)*r)}
      g.globalAlpha=.3+.6*P(t-b*.05);g.lineWidth=1.7;g.stroke()}
    // the far side of the iris falls into shadow, and the upper lid shades the top
    g.globalAlpha=1;g.globalCompositeOperation='multiply';let m=g.createRadialGradient(lx,ly,30,lx,ly,330);m.addColorStop(0,'#fff');m.addColorStop(1,'#2a3a44');g.fillStyle=m;g.fillRect(cx-hw-3,cy-lid-3,hw*2+6,lid*2+6);m=g.createLinearGradient(0,cy-lid,0,cy-lid+62);m.addColorStop(0,'#0a1218');m.addColorStop(1,'#fff');g.fillStyle=m;g.fillRect(cx-hw-3,cy-lid-3,hw*2+6,lid*2+6);m=g.createRadialGradient(cx,cy,130,cx,cy,hw);m.addColorStop(0,'#fff');m.addColorStop(1,'#182028');g.fillStyle=m;g.fillRect(cx-hw-3,cy-lid-3,hw*2+6,lid*2+6);
    g.globalAlpha=1;g.globalCompositeOperation='source-over';g.fillStyle='#01040a';g.beginPath();g.arc(ix,iy,pr,0,TAU);g.fill();
    g.globalCompositeOperation='lighter';const hx=ix+(lx-ix)*.24,hy=iy+(ly-iy)*.2,q=g.createRadialGradient(hx,hy,0,hx,hy,16);q.addColorStop(0,'#fff6dd');q.addColorStop(.35,'#ffd58a88');q.addColorStop(1,'#ffb84000');g.fillStyle=q;g.fillRect(hx-16,hy-16,32,32);
    g.restore();g.globalCompositeOperation='lighter'}
  const B=Array.from({length:9},()=>new Path2D());
  for(let j=0;j<RINGS;j++){const k0=j*7.5+j*j*.21,k=k0*(1+.018*breath),amp=Math.min(26,j*1.25),r=skin[j];let px,py,on=-1;
    for(let i=0;i<=STEPS;i++){const[c,s,n]=r[i];let[x,y]=edge(c,s,k);x+=c*n*amp;y+=s*n*amp;
      if(i){if(x<-30||x>W+30||y<-30||y>H+30){on=-1}else{const b=Math.min(8,lit(x,y)*8.5+(j===0?1:0)|0);if(b>0){if(b!==on)B[b].moveTo(px,py);B[b].lineTo(x,y)}on=b}}
      px=x;py=y}}
  g.lineCap='butt';g.strokeStyle='#8fd0c8';for(let b=1;b<9;b++){g.globalAlpha=Math.pow(b/8,1.25);g.lineWidth=.8+b*.13;g.stroke(B[b])}
  for(const l of L){const h=l[4],r=h?5+l[2]*12:20+me*12,q=g.createRadialGradient(l[0],l[1],0,l[0],l[1],r);q.addColorStop(0,'#fff3d2');q.addColorStop(.25,'#ffc266');q.addColorStop(1,'#ff8a2200');g.globalAlpha=h?Math.min(1,l[2]*1.4):1;g.fillStyle=q;g.fillRect(l[0]-r,l[1]-r,r*2,r*2)}
  g.globalAlpha=1;
}};
const SKETCHES=[unfurl,sleeper];
