{
const $=i=>document.getElementById(i),c=$('c'),g=c.getContext('2d'),sk=$('seek'),buffer=document.createElement('canvas');
// Draw at 1.5x of 540x960, then show it: sharp enough to judge and light on the graphics chip.
const K=1.5;c.width=W*K;c.height=H*K;const raw=g.setTransform.bind(g);g.setTransform=(a,b,d,e,x,y)=>raw(a*K,b*K,d*K,e*K,x*K,y*K);
let song,buf,ac,src,playing=false,pos=0,t0=0,last=0,cur=0,vis=null,dirty=true;
let preview=!matchMedia('(prefers-reduced-motion: reduce)').matches;
const heard=()=>ac.currentTime-t0-(ac.outputLatency||ac.baseLatency||0),now=()=>playing?Math.max(0,vis??heard()):pos;
// The audio clock moves in lumps; the picture keeps its own even clock and leans gently towards the audio.
function follow(ms){const h=heard();if(vis===null||Math.abs(h-vis)>.12)vis=h;else{const d=Math.min(.1,(ms-last)/1000);vis+=d;vis+=(h-vis)*Math.min(1,d*.7)}}
const label=()=>$('play').textContent=playing?'Pause':'Play with sound';
function stop(){if(src){src.onended=null;src.stop();src=null}}
async function start(p){ac=ac||new AudioContext();ac.resume();
  if(!buf){$('play').textContent='Loading…';try{buf=await ac.decodeAudioData(await(await fetch('track.mp3')).arrayBuffer())}catch(e){$('play').textContent='The song did not load. Try again';return}}
  stop();src=ac.createBufferSource();src.buffer=buf;src.connect(ac.destination);src.start(0,p);t0=ac.currentTime-p;playing=true;vis=null;preview=false;src.onended=()=>{playing=false;pos=0;src=null;dirty=true;label()};label()}
function pause(){pos=now();stop();playing=false;preview=false;dirty=true;label()}
let fresh=true;function toggle(){if(playing)return pause();start(fresh&&preview?0:pos);fresh=false}
$('play').onclick=toggle;c.onclick=toggle;
sk.oninput=()=>{pos=clamp(+sk.value,0,song.end-.05);fresh=false;preview=false;dirty=true;if(playing)start(pos)};
window.redraw=()=>dirty=true;
function pick(i,h){SKETCHES[cur].rest?.();cur=i;const s=SKETCHES[i];document.documentElement.style.cssText=`--bg:${s.bg};--ink:${s.ink}`;c.setAttribute('aria-label',s.n+'. '+s.l);[...$('nav').children].forEach((b,j)=>b.setAttribute('aria-pressed',j===i));dirty=true;if(h)history.replaceState(null,'','#'+s.id)}
SKETCHES.forEach((s,i)=>{const b=document.createElement('button'),n=document.createElement('b'),l=document.createElement('span');n.textContent=s.k+'. '+s.n;l.textContent=s.l;b.append(n,l);b.onclick=()=>pick(i,true);$('nav').append(b)});
function tick(ms){requestAnimationFrame(tick);const dt=Math.min(.05,(ms-last)/1000);if(playing)follow(ms);last=ms;
  if(preview&&!playing){pos+=dt;if(pos>song.end-.1)pos=0}
  if(!playing&&!preview&&!dirty)return;dirty=false;const t=clamp(now(),0,song.end);SKETCHES[cur].draw(g,t,song,playing||preview);if(document.activeElement!==sk||playing)sk.value=t}
fetch('notes.json').then(r=>r.json()).then(n=>{song=n;prepare(n);const h=()=>pick(Math.max(0,SKETCHES.findIndex(s=>'#'+s.id===location.hash)));addEventListener('hashchange',h);h();pos=preview?30:0;requestAnimationFrame(tick)}).catch(()=>$('play').textContent='The song did not load');
addEventListener('load',()=>{const m=location.search.match(/sheet=(\d)&t=([\d.,]+)/);if(m)setTimeout(()=>lab.sheet(+m[1],m[2].split(',').map(Number)),1200)});
window.lab={sheet(i,times,cols=4){preview=false;const o=document.createElement('canvas'),w=300,h=533;o.width=w*cols;o.height=h*Math.ceil(times.length/cols);const x=o.getContext('2d');times.forEach((t,n)=>{SKETCHES[i].draw(g,t,song);x.drawImage(c,n%cols*w,(n/cols|0)*h,w,h);x.fillStyle='#fff';x.font='18px sans-serif';x.fillText(t+'s',n%cols*w+8,(n/cols|0)*h+24)});document.getElementById('sh')?.remove();o.id='sh';o.style.cssText='position:fixed;inset:0;width:100vw;height:100vh;object-fit:contain;background:#555;z-index:9';document.body.append(o)},
cost(i,t){const a=performance.now();for(let s=0;s<40;s++)SKETCHES[i].draw(g,t+s/60,song);g.getImageData(0,0,1,1);return+((performance.now()-a)/40).toFixed(1)}};
}
