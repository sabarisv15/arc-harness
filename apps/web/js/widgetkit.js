// ARCNAVE: the picture kit that web/js/sandbox.js puts inside every ```widget:html frame, before the model's markup.
// The model writes bare tags and a few class names; the kit makes them look like the app and play like a short video.
//
// Sources (CLAUDE.md: proven methods only):
// - Claude's inline-visual host: form elements come pre-styled ("write bare tags"), colour ramps are classes on SVG
//   shapes (c-{ramp}, text classes t / ts / th) that switch for dark mode by themselves, explanatory text stays out of
//   the drawing, animation uses only transform and opacity and honours prefers-reduced-motion.
// - Manim (the standard tool for 3Blue1Brown-style explainer videos): a scene is a list of animations, each with a
//   run time, played one after another; Arcnave.film() is that timeline, with at(p) as the animation for one step.
// - HTML5 video / YouTube player conventions: one play-pause button, a scrubber split into chapters, chapter title
//   and subtitles under the picture (never on it), elapsed / total time, a 0.5x speed choice, Space to play-pause,
//   start playing once the player is in view (muted-autoplay convention; nothing here makes sound).
// - Material 3 motion tokens for the easing curves (standard / emphasized-decelerate), so every change glides.

export function kitCss(t) {
  return `
:root{color-scheme:${t.dark ? 'dark' : 'light'};--text:${t.text};--text-2:${t.text2};--muted:${t.muted};--line:${t.line};
--line-strong:${t.lineStrong};--brand:${t.brand};--primary:${t.primary};--on-primary:${t.onPrimary};--soft:${t.soft};
--hover:${t.hover};--focus:${t.focus};--ring:${t.ring};
--green:${t.green};--green-fg:${t.greenFg};--sky:${t.sky};--sky-fg:${t.skyFg};--marigold:${t.marigold};--marigold-fg:${t.marigoldFg};
--terracotta:${t.terracotta};--terracotta-fg:${t.terracottaFg};--jamun:${t.jamun};--jamun-fg:${t.jamunFg};--gray:${t.gray};--gray-fg:${t.grayFg};
--font:"Segoe UI Variable Text","Segoe UI","Nirmala UI","Noto Sans Tamil",system-ui,sans-serif;
--ease:cubic-bezier(.2,0,0,1);--ease-out:cubic-bezier(.05,.7,.1,1);--fast:180ms;--base:320ms}
*,*::before,*::after{box-sizing:border-box}
html,body{margin:0;background:transparent;color:var(--text);font:400 15px/1.55 var(--font);-webkit-font-smoothing:antialiased}
body{padding:2px 2px 4px}
svg{display:block;max-width:100%;height:auto}
button,input,select{font:inherit;color:inherit}
button{display:inline-flex;align-items:center;justify-content:center;gap:6px;min-height:36px;padding:0 16px;border-radius:999px;
border:1px solid var(--line-strong);background:transparent;color:var(--text);font-weight:500;font-size:14px;cursor:pointer;
transition:background var(--fast) var(--ease),border-color var(--fast) var(--ease),transform var(--fast) var(--ease);-webkit-tap-highlight-color:transparent}
button:hover{background:var(--hover)}
button:active{transform:scale(.96)}
button.primary,button.on{background:var(--primary);border-color:transparent;color:var(--on-primary)}
:focus-visible{outline:2px solid var(--focus);outline-offset:2px}
input[type=range]{-webkit-appearance:none;appearance:none;flex:1;min-width:120px;height:28px;margin:0;background:transparent;cursor:pointer;--p:50%}
input[type=range]::-webkit-slider-runnable-track{height:6px;border-radius:3px;background:linear-gradient(var(--brand),var(--brand)) 0 0/var(--p) 100% no-repeat,var(--line-strong)}
input[type=range]::-webkit-slider-thumb{-webkit-appearance:none;width:22px;height:22px;margin-top:-8px;border-radius:50%;background:#fff;
border:2px solid var(--brand);box-shadow:0 1px 3px rgba(0,0,0,.18);transition:transform var(--fast) var(--ease)}
input[type=range]:active::-webkit-slider-thumb{transform:scale(1.15)}
.ctl{display:flex;align-items:center;gap:12px;flex-wrap:wrap;margin:12px 0 0}
.ctl label,.lbl{font-size:14px;color:var(--text-2)}
.val{font-size:14px;font-weight:500;min-width:64px;font-variant-numeric:tabular-nums}
.seg{display:inline-flex;padding:3px;gap:2px;border-radius:999px;background:var(--soft);border:1px solid var(--line)}
.seg button{border:0;min-height:30px;padding:0 14px}
.stats{display:grid;grid-template-columns:repeat(auto-fit,minmax(140px,1fr));gap:10px;margin:12px 0 0}
.stat{background:var(--soft);border-radius:14px;padding:10px 14px}
.stat .k{display:block;font-size:13px;color:var(--muted)}
.stat .v{display:block;font-size:22px;font-weight:500;font-variant-numeric:tabular-nums;transition:color var(--base) var(--ease)}
.t{font:400 14px var(--font);fill:var(--text)}
.ts{font:400 12px var(--font);fill:var(--text-2)}
.th{font:600 14px var(--font);fill:var(--text)}
.c-green{--f:var(--green);--s:var(--green-fg)}.c-sky{--f:var(--sky);--s:var(--sky-fg)}.c-marigold{--f:var(--marigold);--s:var(--marigold-fg)}
.c-terracotta{--f:var(--terracotta);--s:var(--terracotta-fg)}.c-jamun{--f:var(--jamun);--s:var(--jamun-fg)}.c-gray{--f:var(--gray);--s:var(--gray-fg)}
:where(svg path:not([fill]),svg polyline:not([fill])){fill:none}
:where(svg :is(path,polyline,line):not([stroke])){stroke:var(--text-2);stroke-width:1.5}
:is(.c-green,.c-sky,.c-marigold,.c-terracotta,.c-jamun,.c-gray):is(rect,circle,ellipse,polygon,path),
:is(.c-green,.c-sky,.c-marigold,.c-terracotta,.c-jamun,.c-gray) :is(rect,circle,ellipse,polygon,path){fill:var(--f);stroke:var(--s);stroke-width:1.5}
:is(.c-green,.c-sky,.c-marigold,.c-terracotta,.c-jamun,.c-gray) text{fill:var(--s)}
.solid.solid:is(rect,circle,ellipse,polygon,path),.solid.solid :is(rect,circle,ellipse,polygon,path){fill:var(--s);stroke:none}
.leader.leader{stroke:var(--muted);stroke-width:1;stroke-dasharray:3 3;fill:none}
.arr.arr{stroke:var(--text-2);stroke-width:1.5;fill:none}
.flow{stroke-dasharray:6 8;animation:ak-flow 1.2s linear infinite}
@keyframes ak-flow{to{stroke-dashoffset:-28}}
.ask{cursor:pointer;transition:opacity var(--fast) var(--ease)}
.ask:hover{opacity:.72}
.fade{transition:opacity var(--base) var(--ease),transform var(--base) var(--ease)}
.ak-film{margin:10px 0 0}
.ak-sub{display:flex;align-items:baseline;gap:10px;min-height:48px;padding:10px 14px;border-radius:14px;background:var(--soft)}
.ak-n{flex:none;font-size:12px;font-weight:600;color:var(--brand);font-variant-numeric:tabular-nums}
.ak-say{font-size:15px;line-height:1.45}
.ak-say.in{animation:ak-in 360ms var(--ease-out)}
@keyframes ak-in{from{opacity:0;transform:translateY(6px)}}
.ak-bar{display:flex;align-items:center;gap:10px;margin:8px 0 0}
.ak-play{width:40px;height:40px;min-height:40px;padding:0;flex:none}
.ak-play svg{width:18px;height:18px;fill:currentColor}
.ak-track{flex:1;display:flex;gap:3px;height:22px;align-items:center;cursor:pointer;touch-action:none}
.ak-seg{position:relative;height:6px;border-radius:3px;background:var(--line-strong);overflow:hidden;transition:height var(--fast) var(--ease)}
.ak-track:hover .ak-seg{height:8px}
.ak-seg i{position:absolute;inset:0 auto 0 0;width:0;background:var(--brand);border-radius:inherit}
.ak-time{flex:none;font-size:12px;color:var(--muted);font-variant-numeric:tabular-nums;min-width:74px;text-align:right}
.ak-speed{flex:none;min-height:30px;padding:0 10px;font-size:12px}
@media (prefers-reduced-motion:reduce){*{transition:none!important}.flow{animation:none}}
`;
}

// Runs inside the frame (as a string: the frame cannot load files). Defines window.Arcnave before the model's script.
export const KIT_JS = String.raw`(function(){
var errs=0;addEventListener('error',function(e){if(errs++)return;try{parent.postMessage({arcnaveError:String(e.message||'error').slice(0,300)+(e.lineno?' (line '+e.lineno+')':'')},'*')}catch(x){}});
var RM=matchMedia('(prefers-reduced-motion: reduce)').matches;
function clamp(x){return x<0?0:x>1?1:x}
function ease(p){p=clamp(p);return p<.5?4*p*p*p:1-Math.pow(-2*p+2,3)/2}
function lerp(a,b,p){return a+(b-a)*p}
function $(q){return typeof q==='string'?document.querySelector(q):q}
// 2026-11-29 (owner's "AI na ena with illustration" chat t_78dfca39ea): a model put id and its drawn position on the same
// element (<g id="outBox" transform="translate(470 255)">) and place() replaced that translate, so the box jumped to the
// top-left corner and the cat and dog left the picture. The authored transform is kept once and the motion is added
// after it (SVG transform attribute: a list applied in order, so the motion happens in the element's own frame).
// Scale about the element's own centre (or about ox,oy when given), as CSS Transforms does for SVG with
// transform-box: fill-box; transform-origin: center. 2026-11-29 (owner's "AI Pathi Ena?" chat t_c79af51ad9): scale
// was about the drawing's 0,0 corner, so arrows drawn at x 380-530 and scaled 1.4 ran off the right edge and a box
// drawn at x=200 jumped to the top; models write parts at their place in the drawing, not around 0,0.
function mid(el){if(el.__akC==null){try{var b=el.getBBox();el.__akC=[b.x+b.width/2,b.y+b.height/2]}catch(e){el.__akC=[0,0]}}return el.__akC}
// The drawing's own transform: models write place() both ways. Most give motion from where the part is drawn
// (x: -35 -> 0 on <g transform="translate(140 130)">), so the drawn transform is kept and the motion added after it;
// some repeat the drawn position (place('#mag', {x: 100, y: 180}) on translate(100 180)), so when the first x or y
// given equals the drawn translate, x and y are read as the position itself. A sweep of 42 past pictures with the
// checker: 17 had parts off the picture with the old kit, 10 when always keeping, 8 with this rule (the rest are
// drawings that bleed past the edge on purpose or a needle translated twice in the drawing).
function base(el){if(el.__akBase==null){el.__akBase=el.getAttribute&&el.getAttribute('transform')||'';el.__akP=null;
 try{var l=el.transform.baseVal;if(l.numberOfItems===1&&l.getItem(0).type===2)el.__akP=[l.getItem(0).matrix.e,l.getItem(0).matrix.f]}catch(e){}}
 return el.__akBase}
function place(el,o){el=$(el);if(!el)return;o=o||{};var t='',b=base(el),p=el.__akP;
 if(el.__akAbs==null&&(o.x!=null||o.y!=null))el.__akAbs=!!(p&&((o.x!=null&&Math.abs(o.x-p[0])<.6)||(o.y!=null&&Math.abs(o.y-p[1])<.6)));
 if(el.__akAbs){b='';var q=el.__akXY||p;q=el.__akXY=[o.x!=null?+o.x:q[0],o.y!=null?+o.y:q[1]];
  if(o.x!=null||o.y!=null||o.r!=null||o.s!=null)t+='translate('+q[0].toFixed(2)+' '+q[1].toFixed(2)+')'}
 else if(o.x!=null||o.y!=null)t+='translate('+(+o.x||0).toFixed(2)+' '+(+o.y||0).toFixed(2)+')';
 if(o.r!=null)t+=' rotate('+(+o.r).toFixed(2)+(o.ox!=null?' '+o.ox+' '+o.oy:'')+')';
 if(o.s!=null){var c=o.ox!=null?[+o.ox,+o.oy||0]:mid(el);
  t+=' translate('+c[0].toFixed(2)+' '+c[1].toFixed(2)+') scale('+(+o.s).toFixed(3)+') translate('+(-c[0]).toFixed(2)+' '+(-c[1]).toFixed(2)+')'}
 if(t)el.setAttribute('transform',(b+' '+t).trim());if(o.o!=null)el.style.opacity=clamp(o.o)}
function text(el,s){el=$(el);if(el&&el.textContent!==String(s))el.textContent=s}
function fmt(n,d){return(+n).toFixed(d==null?0:d)}
function paint(r){var lo=+r.min||0,hi=+r.max||100;r.style.setProperty('--p',((r.value-lo)/(hi-lo||1)*100)+'%')}
document.addEventListener('input',function(e){if(e.target&&e.target.type==='range')paint(e.target)},true);
document.addEventListener('DOMContentLoaded',function(){document.querySelectorAll('input[type=range]').forEach(paint)});
function ask(s){if(window.arcnaveAsk)window.arcnaveAsk(s)}
// label(target, text, {side:'right'|'left'|'top'|'bottom', gap, cls}): the label is placed beside the target's
// bounding box with a dashed leader to its edge, so it always names the thing next to it (Claude's leader-line rule;
// the d3-annotation pattern of anchoring a note to its subject). Re-call it after moving the target.
function label(target,s,o){target=$(target);if(!target||!target.getBBox)return null;o=o||{};
 var svg=target.ownerSVGElement||target,NS='http://www.w3.org/2000/svg',b=target.getBBox(),m=target.getCTM&&target.getCTM(),
  sm=svg.getCTM&&svg.getCTM();if(m&&sm){var r=sm.inverse().multiply(m),p1=svg.createSVGPoint(),p2=svg.createSVGPoint();
  p1.x=b.x;p1.y=b.y;p2.x=b.x+b.width;p2.y=b.y+b.height;p1=p1.matrixTransform(r);p2=p2.matrixTransform(r);
  b={x:Math.min(p1.x,p2.x),y:Math.min(p1.y,p2.y),width:Math.abs(p2.x-p1.x),height:Math.abs(p2.y-p1.y)}}
 var side=o.side||'right',g=o.gap==null?18:o.gap,cx=b.x+b.width/2,cy=b.y+b.height/2,ax,ay,tx,ty,anc;
 if(side==='left'){ax=b.x;ay=cy;tx=b.x-g;ty=cy;anc='end'}else if(side==='top'){ax=cx;ay=b.y;tx=cx;ty=b.y-g;anc='middle'}
 else if(side==='bottom'){ax=cx;ay=b.y+b.height;tx=cx;ty=b.y+b.height+g+8;anc='middle'}else{ax=b.x+b.width;ay=cy;tx=ax+g;ty=cy;anc='start'}
 var id=o.id||('lb'+Math.random().toString(36).slice(2,7)),grp=svg.querySelector('#'+id);
 if(!grp){grp=document.createElementNS(NS,'g');grp.id=id;grp.innerHTML='<line class="leader"/><text dominant-baseline="central"/>';svg.appendChild(grp)}
 var ln=grp.firstChild,t=grp.lastChild,ex=side==='left'?tx+4:side==='right'?tx-4:tx,ey=side==='top'?ty+6:side==='bottom'?ty-12:ty;
 ln.setAttribute('x1',ax);ln.setAttribute('y1',ay);ln.setAttribute('x2',ex);ln.setAttribute('y2',ey);
 t.setAttribute('x',tx);t.setAttribute('y',ty);t.setAttribute('text-anchor',anc);t.setAttribute('class',o.cls||'t');t.textContent=s;
 return grp}
var ICON={play:'<svg viewBox="0 0 24 24"><path d="M8 5.5v13a1 1 0 0 0 1.5.86l10.2-6.5a1 1 0 0 0 0-1.72L9.5 4.64A1 1 0 0 0 8 5.5z"/></svg>',
 pause:'<svg viewBox="0 0 24 24"><rect x="6.5" y="5" width="4" height="14" rx="1.2"/><rect x="13.5" y="5" width="4" height="14" rx="1.2"/></svg>',
 again:'<svg viewBox="0 0 24 24"><path d="M12 5a7 7 0 1 1-6.6 4.7l1.9.6A5 5 0 1 0 12 7v3L7.5 6 12 2z"/></svg>',
 next:'<svg viewBox="0 0 24 24"><path d="M6 5.5v13a1 1 0 0 0 1.5.86l9-6.5a1 1 0 0 0 0-1.72l-9-6.5A1 1 0 0 0 6 5.5z"/><rect x="16.5" y="5" width="2.6" height="14" rx="1.2"/></svg>'};
function mm(s){s=Math.max(0,Math.round(s));return Math.floor(s/60)+':'+('0'+s%60).slice(-2)}
function film(opt){
 var sc=(opt.scenes||[]).filter(function(s){return s&&typeof s.at==='function'});
 if(!sc.length)return null;
 // ARCNAVE 2026-11-07: a step player draws each frame as reset() + the earlier scenes, so a part reset() forgot
 // stayed as the last scene left it: the Bernoulli picture faded its pipe out in scene 5 and "Play again" showed
 // an empty picture. Like the Web Animations API (an effect that no longer applies leaves the element's own value),
 // the drawing's starting attributes are recorded here and put back whenever time goes backwards.
 var snap=[],lastT=0;[].forEach.call(document.querySelectorAll('svg'),function(g){[g].concat([].slice.call(g.querySelectorAll('*'))).forEach(function(e){
  var a={};for(var i=0;i<e.attributes.length;i++)a[e.attributes[i].name]=e.attributes[i].value;snap.push({e:e,a:a})})});
 function restore(){snap.forEach(function(s){var e=s.e,k,i;for(i=e.attributes.length-1;i>=0;i--){k=e.attributes[i].name;if(!(k in s.a))e.removeAttribute(k)}
  for(k in s.a)if(e.getAttribute(k)!==s.a[k])e.setAttribute(k,s.a[k])})}
 // 2026-11-29 owner ("1st slide padikrakula 2nd ku poguthu"): a step lasts at least as long as its caption takes to
 // read, at Netflix's subtitle reading speeds for children's programmes (Tamil Timed Text Style Guide: up to 18
 // characters per second; English (USA): up to 17), and the player stops at the end of each step until the learner
 // presses Next (Mayer's segmenting principle: learner-paced segments rather than one continuous stream).
 sc.forEach(function(s){s.dur=Math.max(.5,+s.dur||3);var l=typeof s.say==='string'?s.say:'';
  if(l)s.dur=Math.max(s.dur,l.length/(/[஀-௿]/.test(l)?18:17))});
 var steps=!opt.loop&&opt.steps!==false,hold=false;
 var total=sc.reduce(function(a,s){return a+s.dur},0),T=0,run=false,last=null,rate=1,shown=-1,started=false;
 var box=document.createElement('div');box.className='ak-film';
 box.innerHTML='<div class="ak-sub" aria-live="polite"><span class="ak-n"></span><span class="ak-say"></span></div>'+
  '<div class="ak-bar"><button class="ak-play primary" aria-label="Play"></button><div class="ak-track" role="slider" aria-label="Timeline" aria-valuemin="0" aria-valuemax="'+Math.round(total)+'" aria-valuenow="0" tabindex="0"></div>'+
  '<span class="ak-time"></span><button class="ak-speed" aria-label="Speed">1x</button></div>';
 var anchor=$(opt.after)||document.querySelector('svg');
 if(anchor&&anchor.parentNode)anchor.parentNode.insertBefore(box,anchor.nextSibling);else document.body.appendChild(box);
 var n=box.querySelector('.ak-n'),say=box.querySelector('.ak-say'),pb=box.querySelector('.ak-play'),tr=box.querySelector('.ak-track'),
  tm=box.querySelector('.ak-time'),sp=box.querySelector('.ak-speed'),fills=[];
 sc.forEach(function(s){var d=document.createElement('div');d.className='ak-seg';d.style.flex=s.dur+' 1 0';d.title=s.say||'';
  var i=document.createElement('i');d.appendChild(i);tr.appendChild(d);fills.push(i)});
 function where(t){var a=0;for(var k=0;k<sc.length;k++){if(t<a+sc[k].dur||k===sc.length-1)return{k:k,p:clamp((t-a)/sc[k].dur)};a+=sc[k].dur}}
 function draw(){if(T<lastT)restore();lastT=T;var w=where(T);
  try{if(opt.reset)opt.reset();for(var k=0;k<w.k;k++)sc[k].at(1,1);var s=sc[w.k];s.at(s.ease===false?w.p:ease(w.p),w.p)}catch(e){console.error(e);
   // ARCNAVE 2026-11-07: an error inside a step was only logged, so the app never showed "Ask to fix" and the picture
   // just stood still (Claude artifacts show the error with "Try fixing"; js/sandbox.js)
   if(!errs++)try{parent.postMessage({arcnaveError:'step '+(w.k+1)+': '+String(e&&e.message||e).slice(0,280)},'*')}catch(x){}}
  fills.forEach(function(f,k){f.style.width=(k<w.k?100:k>w.k?0:w.p*100)+'%'});
  var line=typeof sc[w.k].say==='function'?sc[w.k].say():(sc[w.k].say||'');
  if(w.k!==shown){shown=w.k;n.textContent=(w.k+1)+'/'+sc.length;say.classList.remove('in');void say.offsetWidth;say.classList.add('in')}
  if(say.textContent!==line)say.textContent=line;
  tm.textContent=mm(T)+' / '+mm(total);tr.setAttribute('aria-valuenow',String(Math.round(T)));
  var nx=!run&&hold&&T<total;pb.innerHTML=run?ICON.pause:(T>=total?ICON.again:nx?ICON.next:ICON.play);
  pb.setAttribute('aria-label',run?'Pause':T>=total?'Play again':nx?'Next step':'Play');pb.title=nx?'Next step':'';pb.classList.toggle('ak-next',nx)}
 function end(k){var a=0;for(var i=0;i<=k;i++)a+=sc[i].dur;return a}
 function frame(ts){if(!run)return;if(last==null)last=ts;var k=where(T).k,nt=Math.min(total,T+Math.min(.1,(ts-last)/1000)*rate);last=ts;
  if(steps&&k<sc.length-1&&nt>=end(k)){T=end(k)-1e-4;run=false;hold=true;draw();return}
  T=nt;if(T>=total){if(opt.loop){T=0}else{run=false}}draw();if(run)requestAnimationFrame(frame)}
 function play(){if(T>=total)T=0;if(hold)T=end(where(T).k);hold=false;run=true;started=true;last=null;draw();requestAnimationFrame(frame)}
 function pause(){run=false;draw()}
 function seek(t){T=Math.max(0,Math.min(total,t));hold=false;last=null;draw()}
 pb.onclick=function(){run?pause():play()};
 sp.onclick=function(){rate=rate===1?.5:1;sp.textContent=rate===1?'1x':'0.5x';sp.classList.toggle('on',rate!==1)};
 function at(e){var r=tr.getBoundingClientRect();seek(clamp((e.clientX-r.left)/r.width)*total)}
 var drag=false;tr.addEventListener('pointerdown',function(e){drag=true;tr.setPointerCapture(e.pointerId);at(e)});
 tr.addEventListener('pointermove',function(e){if(drag)at(e)});tr.addEventListener('pointerup',function(){drag=false});
 tr.addEventListener('keydown',function(e){if(e.key==='ArrowRight')seek(T+2);if(e.key==='ArrowLeft')seek(T-2)});
 document.addEventListener('keydown',function(e){if(e.key===' '&&!/^(INPUT|TEXTAREA|SELECT|BUTTON|A)$/.test(e.target.tagName)){e.preventDefault();run?pause():play()}});
 if(!sc.some(function(s){return s.say}))box.querySelector('.ak-sub').style.display='none';
 if(RM){T=sc[0].dur;}draw();
 if(!RM&&opt.autoplay!==false){try{var io=new IntersectionObserver(function(es){es.forEach(function(x){if(x.isIntersecting&&!started)play()})},{threshold:.6});io.observe(box)}catch(e){play()}}
 var api={play:play,pause:pause,seek:seek,redraw:draw,replay:function(){T=0;play()},get time(){return T},total:total};
 ['play','pause','seek','redraw','replay'].forEach(function(k){film[k]=api[k]});
 return api}
window.Arcnave={film:film,place:place,text:text,label:label,ease:ease,lerp:lerp,clamp:clamp,fmt:fmt,ask:ask,reducedMotion:RM};
})();`;
