/* C. A true hyperbolic {6,4} tiling seen through the band model. The generating point wanders inside one triangle (Wythoff's
   construction), so every tile in the plane changes shape together without a seam. A strum travels out by hyperbolic distance. */
const infinite={id:'infinite',k:'C',n:'Infinite',bg:'#3b0f1e',ink:'#ffeccf',l:'Pure mathematics: tiles that shrink forever and never reach the edge, always turning into a new pattern. Each strum travels outward through them.',
src:`#version 300 es
precision highp float;uniform vec2 R;uniform float T,F,A,O;uniform vec3 V;uniform float E[48];out vec4 C;
float L(vec3 a,vec3 b){return a.x*b.x+a.y*b.y-a.z*b.z;}
vec3 X(vec3 a,vec3 b){vec3 c=cross(a,b);return vec3(c.x,c.y,-c.z);}
float ash(float x){return sign(x)*log(abs(x)+sqrt(x*x+1.));}
float hear(float d){float i=clamp(d*30.,0.,46.);int k=int(i);return mix(E[k],E[k+1],fract(i));}
// distance to the strand running from V to mirror n
float strand(vec3 p,vec3 n,float dv){vec3 m=X(V,n);m/=sqrt(max(L(m,m),1e-6));vec3 w=n+L(n,V)*V;return L(p,w)<0.?abs(ash(L(p,m))):dv;}
void main(){
  vec2 q=(gl_FragCoord.xy-R*vec2(.5,.56))/(R.x*.5);float th=q.x*1.46,u=q.y*1.46,ct=cos(th);
  vec3 p=vec3(sinh(u)/ct,tan(th),cosh(u)/ct);float D=acosh(max(p.z,1.)),px=1.46/(R.x*.5)/ct;
  float s=sin(A),c=cos(A);p.xy=mat2(c,s,-s,c)*p.xy;
  float f=mod(F,1.7627472)-.8813736,ch=cosh(f),sh=sinh(f);p=vec3(ch*p.x+sh*p.z,p.y,sh*p.x+ch*p.z);
  vec3 a=vec3(0,1,0),b=vec3(.5,-.8660254,0),g=vec3(-1.4142136,0,-1);float par=0.;
  for(int i=0;i<18;i++){float k=0.,d=L(p,a);if(d<0.){p-=2.*d*a;k++;}d=L(p,b);if(d<0.){p-=2.*d*b;k++;}d=L(p,g);if(d<0.){p-=2.*d*g;k++;}if(k==0.)break;par+=k;}
  p.z=sqrt(1.+dot(p.xy,p.xy));vec3 dl=p-V;float dv=2.*ash(.5*sqrt(max(L(dl,dl),0.))),da=strand(p,a,dv),db=strand(p,b,dv),dg=strand(p,g,dv),d=min(da,min(db,dg));
  // which of the three kinds of tile this point is in
  vec3 ma=X(V,a),mb=X(V,b),mg=X(V,g);vec3 P0=vec3(0,0,1),P1=vec3(1,0,1.4142136);
  float sa=L(p,ma)*L(P0,ma),sb=L(p,mb)*L(P0,mb),s2=L(p,ma)*L(P1,ma),s3=L(p,mg)*L(P1,mg);
  int kind=sa>0.&&sb>0.?0:(s2>0.&&s3>0.?1:2);
  float e=hear(D*.17),slow=T*.05;
  vec3 c0=mix(vec3(.62,.07,.13),vec3(.80,.24,.10),.5+.5*sin(slow)),c1=mix(vec3(.03,.27,.30),vec3(.05,.17,.36),.5+.5*sin(slow*.8+2.)),c2=mix(vec3(.86,.45,.30),vec3(.80,.30,.42),.5+.5*sin(slow*.7+4.));
  vec3 col=kind==0?c0:kind==1?c1:c2;
  // enamel: deeper towards the strands, with fine engraved echoes of the tile's own outline
  float w=.022+.012*O,fine=smoothstep(.16,.03,px);
  float ring=abs(fract(d/.085)-.5)*.085;col*=mix(1.,.62+.38*smoothstep(.004,.004+px*1.5,ring),fine*.8);
  col*=.25+.74*smoothstep(0.,.42,d)+.12*mod(par,2.)*fine;
  col+=col*e*(1.45+1.1*smoothstep(.3,0.,d))+vec3(1.,.55,.25)*e*.16*exp(-d*9.);
  // gold strand with a rounded top lit from one side
  float g2=smoothstep(w+px,w-px*.5,d),top=sqrt(max(0.,1.-pow(d/w,2.)));
  vec3 gold=mix(vec3(.36,.19,.07),vec3(1.,.80,.50),top*(.55+.6*e));
  col=mix(col,gold,g2);
  col=mix(col,vec3(.42,.17,.12)*(.6+e),smoothstep(.12,.5,px));
  float v=smoothstep(1.62,.5,abs(th))*(1.-.35*smoothstep(1.2,3.,abs(u)));
  C=vec4(pow(1.-exp(-col*v*1.9),vec3(.92)),1);
}`,
init(){const c=this.c=document.createElement('canvas');c.width=W*1.5;c.height=H*1.5;const g=this.g=c.getContext('webgl2',{antialias:false,preserveDrawingBuffer:true});if(!g)return this.useFilm();
  const mk=(t,s)=>{const o=g.createShader(t);g.shaderSource(o,s);g.compileShader(o);if(!g.getShaderParameter(o,g.COMPILE_STATUS))console.error(this.bad=g.getShaderInfoLog(o)||'shader failed');return o},p=g.createProgram();
  g.attachShader(p,mk(g.VERTEX_SHADER,'#version 300 es\nvoid main(){vec2 p=vec2(gl_VertexID%2*4-1,gl_VertexID/2*4-1);gl_Position=vec4(p,0,1);}'));g.attachShader(p,mk(g.FRAGMENT_SHADER,this.src));g.linkProgram(p);if(this.bad)return;g.useProgram(p);
  this.u=n=>g.getUniformLocation(p,n);this.U=Object.fromEntries(['R','T','F','A','O','V','E'].map(n=>[n,this.u(n)]));c.addEventListener('webglcontextlost',e=>{e.preventDefault();this.bad='The graphics chip stopped this sketch. Reload the page to try again'})},
useFilm(){this.bad='Loading the film of this sketch…';const v=document.createElement('video');v.muted=v.playsInline=true;v.preload='auto';v.onloadeddata=()=>{this.bad='';this.film=v;window.redraw?.()};v.onseeked=()=>window.redraw?.();v.onerror=()=>this.bad='This browser could not show the shader or its film';fetch('infinite.mp4').then(r=>{if(!r.ok)throw 0;return r.blob()}).then(b=>v.src=URL.createObjectURL(b)).catch(v.onerror)},
rest(){this.film?.pause()},
draw(x,t,song,live){ground(x,'#14040a');if(!this.c)this.init();
  if(this.bad){x.fillStyle=this.ink;x.font="500 20px 'Familjen Grotesk',sans-serif";x.textAlign='center';this.bad.match(/.{1,38}(\s|$)/g).forEach((s,i)=>x.fillText(s,W/2,420+i*28));x.textAlign='left';return}
  if(this.film){const v=this.film;if(live){if(v.paused)v.play().catch(()=>{});if(Math.abs(v.currentTime-t)>.12&&!v.seeking)v.currentTime=t}else{v.pause();if(Math.abs(v.currentTime-t)>.04&&!v.seeking)v.currentTime=t}x.drawImage(v,0,0,W,H);return}
  const g=this.g,U=this.U,r=Math.acosh(Math.SQRT2);
  // Wander strictly inside the triangle: a positive blend of its three corners, put back on the hyperboloid.
  const w=[1+.92*Math.sin(t*.105),1+.92*Math.sin(t*.081+2.1),1+.92*Math.sin(t*.127+4.2)],cs=[[0,0,1],[Math.sinh(r),0,Math.cosh(r)]];
  // third corner: where the mirror at 30 degrees meets the edge mirror; cosh = cot(30)·cot(45)
  const ch=Math.sqrt(3),sh=Math.SQRT2;cs.push([sh*Math.cos(Math.PI/6),sh*.5,ch]);
  const v=[0,1,2].map(k=>cs.reduce((a,c,i)=>a+c[k]*w[i],0)),m=Math.sqrt(v[2]**2-v[0]**2-v[1]**2);
  g.viewport(0,0,this.c.width,this.c.height);g.uniform2f(U.R,this.c.width,this.c.height);g.uniform1f(U.T,t);g.uniform1f(U.F,t*.115);g.uniform1f(U.A,.5+t*.021);g.uniform1f(U.O,lift(t));g.uniform3f(U.V,v[0]/m,v[1]/m,v[2]/m);
  g.uniform1fv(U.E,Float32Array.from({length:48},(_,i)=>P(t-i/30)));g.drawArrays(g.TRIANGLES,0,3);x.drawImage(this.c,0,0,W,H)}};
SKETCHES.push(infinite);
