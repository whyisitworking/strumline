{
const $=i=>document.getElementById(i),c=$('c'),g=c.getContext('2d'),sk=$('seek'),x=sk.getContext('2d');
let song,buf,ac,src,playing=false,pos=0,t0=0,last=0,cur=0,dirty=true,preview=!matchMedia('(prefers-reduced-motion: reduce)').matches;
// The audio clock advances in uneven lumps, so the picture runs on its own even clock and leans gently towards the audio.
let vis=null;const heard=()=>ac.currentTime-t0-(ac.outputLatency||ac.baseLatency||0),now=()=>playing?Math.max(0,vis??heard()):pos;
function follow(ms){const h=heard();if(vis===null||Math.abs(h-vis)>.12)vis=h;else{const d=Math.min(.1,(ms-last)/1000);vis+=d;vis+=(h-vis)*Math.min(1,d*.7)}}
const label=()=>$('play').textContent=playing?'Pause':'Play with sound';
function stop(){if(src){src.onended=null;src.stop();src=null}}
async function start(p){
  ac=ac||new AudioContext();ac.resume();
  if(!buf){$('play').textContent='Loading…';try{const r=await fetch('track.mp3');buf=await ac.decodeAudioData(await r.arrayBuffer())}catch(e){$('play').textContent='Track did not load';return}}
  stop();src=ac.createBufferSource();src.buffer=buf;src.connect(ac.destination);src.start(0,p);t0=ac.currentTime-p;playing=true;vis=null;preview=false;src.onended=()=>{playing=false;pos=0;src=null;dirty=true;label()};label()}
function pause(){pos=now();stop();playing=false;preview=false;dirty=true;label()}
function seek(p){pos=clamp(p,0,song.end-.05);dirty=true;if(playing)start(pos)}
let fresh=true;
function toggle(){if(playing)return pause();start(fresh&&preview?0:pos);fresh=false}
$('play').onclick=toggle;c.onclick=toggle;
function pick(i,h){cur=i;const s=SCENES[i];document.documentElement.style.cssText=`--bg:${s.bg};--ink:${s.ink}`;c.setAttribute('aria-label',s.n+'. '+s.l);[...$('nav').children].forEach((b,j)=>b.setAttribute('aria-pressed',j===i));dirty=true;if(h)history.replaceState(null,'','#'+s.id)}
SCENES.forEach((s,i)=>{const b=document.createElement('button'),n=document.createElement('b'),l=document.createElement('span');n.textContent=s.k+'. '+s.n;l.textContent=s.l;b.append(n,l);b.onclick=()=>{pick(i,true);c.scrollIntoView({block:'nearest'})};$('nav').append(b)});
addEventListener('resize',()=>dirty=true);document.fonts?.ready.then(()=>dirty=true);
let drag=false;const at=e=>{const r=sk.getBoundingClientRect();seek((e.clientX-r.left)/r.width*song.end)};
sk.onpointerdown=e=>{drag=true;preview=false;fresh=false;sk.setPointerCapture(e.pointerId);at(e)};sk.onpointermove=e=>drag&&at(e);sk.onpointerup=()=>drag=false;
sk.onkeydown=e=>{const d={ArrowRight:song.bar,ArrowLeft:-song.bar}[e.key];if(d){e.preventDefault();fresh=false;preview=false;seek(now()+d)}};
function line(t){const d=devicePixelRatio||1,w=sk.clientWidth,h=44,ink=SCENES[cur].ink;if(sk.width!==w*d|0){sk.width=w*d;sk.height=h*d}x.setTransform(d,0,0,d,0,0);x.clearRect(0,0,w,h);x.font="500 13px 'Familjen Grotesk',sans-serif";x.fillStyle=ink;
  for(const[n,a,z]of song.sec){const X=a/song.end*w,Y=z/song.end*w,big=n==='chorus'?12:n==='verse'?8:4;x.globalAlpha=.32;x.fillRect(X+1,34-big,Y-X-2,big);if(t>a){x.globalAlpha=1;x.fillRect(X+1,34-big,(Math.min(t,z)-a)/song.end*w-2,big)}x.globalAlpha=.9;if(Y-X>44)x.fillText(n[0].toUpperCase()+n.slice(1),X+2,14)}x.globalAlpha=1;sk.setAttribute('aria-valuenow',Math.round(t))}
function frame(t,dt){SCENES[cur].draw(g,t,song,dt)}
function tick(ms){requestAnimationFrame(tick);const dt=Math.min(.05,(ms-last)/1000);if(playing)follow(ms);last=ms;if(!song)return;
  if(preview&&!playing){pos+=dt;if(pos>song.end-.1)pos=0}
  if(!playing&&!preview&&!dirty)return;dirty=false;const t=clamp(now(),0,song.end);frame(t,playing||preview?dt:0);line(t)}
fetch('notes.json').then(r=>r.json()).then(n=>{song=n;const h=()=>pick(Math.max(0,SCENES.findIndex(s=>'#'+s.id===location.hash)));addEventListener('hashchange',h);h();pos=preview?37:0;requestAnimationFrame(tick)}).catch(()=>$('play').textContent='Could not load the song');
window.lab={pick,at(i,t){lab.go(i,t/song.bar)},go(i,b,steps=0){preview=false;pick(i);const t=b*song.bar;for(let s=steps;s>=0;s--)frame(t-s/60,1/60);pos=t;line(t);dirty=false},cost(i,b){pick(i);const a=performance.now();for(let s=0;s<40;s++)frame(b*song.bar+s/60,1/60);g.getImageData(0,0,1,1);return+((performance.now()-a)/40).toFixed(1)}};
}
