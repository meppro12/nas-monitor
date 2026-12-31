"use strict";
/* NAS Monitor 3.4 kit: page registry, icons, charts and small widgets. READ ONLY for the builder. */
window.NM = { pages: {}, page: function (name, fn) { window.NM.pages[name] = fn; } };
(function () {
const esc = (s) => String(s == null ? "" : s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const num = (v) => (v == null || v === "" || !isFinite(Number(v)) ? null : Number(v));
/* fmtBytes(1536) is "1.5 KB"; an unknown value is "not known" */
const fmtBytes = (b) => { b = num(b); if (b == null) return "not known"; const u = ["B", "KB", "MB", "GB", "TB"]; let i = 0; while (b >= 1024 && i < 4) { b /= 1024; i++; } return (i === 0 || b >= 100 ? Math.round(b) : b.toFixed(1)) + " " + u[i]; };
const fmtRate = (b) => (num(b) == null ? "not known" : fmtBytes(b) + "/s");
/* span(93600) is "1 d 2 h" */
const span = (s) => { s = num(s); if (s == null) return "not known"; const d = Math.floor(s / 86400), h = Math.floor(s % 86400 / 3600), m = Math.floor(s % 3600 / 60); return d ? d + " d " + h + " h" : h ? h + " h " + m + " min" : m + " min"; };
const list = (x) => (Array.isArray(x) ? x.filter((i) => i && typeof i === "object") : []);
const attrs = (a) => Object.keys(a || {}).filter((k) => k !== "dis").map((k) => " data-" + k + '="' + esc(a[k]) + '"').join("");
const IC={
 dash:'<rect x="3" y="3" width="7" height="8" rx="1.5"/><rect x="14" y="3" width="7" height="5" rx="1.5"/><rect x="14" y="12" width="7" height="9" rx="1.5"/><rect x="3" y="15" width="7" height="6" rx="1.5"/>',
 issues:'<path d="M12 4 3 20h18z"/><path d="M12 10v4M12 17.2v.1"/>',
 storage:'<ellipse cx="12" cy="6" rx="8" ry="3"/><path d="M4 6v6c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6"/>',
 box:'<path d="M12 3 4 7v10l8 4 8-4V7z"/><path d="M4 7l8 4 8-4M12 11v10"/>',
 net:'<path d="M8 4v14M4.5 14.5 8 18l3.5-3.5M16 20V6M12.5 9.5 16 6l3.5 3.5"/>',
 perf:'<path d="M4.5 18a8.5 8.5 0 1 1 15 0"/><path d="m12 14 4-4.5"/><circle cx="12" cy="14" r="1"/>',
 jobs:'<circle cx="12" cy="12" r="8.5"/><path d="M12 7v5l3.5 2"/>',
 pie:'<path d="M12 3.5a8.5 8.5 0 1 0 8.5 8.5H12z"/><path d="M15 3.8A8.5 8.5 0 0 1 20.2 9H15z"/>',
 laptop:'<rect x="5" y="5" width="14" height="10" rx="1.5"/><path d="M3 19h18"/>',
 log:'<path d="M5 6h14M5 12h14M5 18h9"/>',
 set:'<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
 bell:'<path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15z"/><path d="M10 20.5h4"/>',
 search:'<circle cx="11" cy="11" r="6.5"/><path d="m20 20-4.2-4.2"/>',
 check:'<path d="m5 12.5 4.5 4.5L19 7.5"/>',
 restart:'<path d="M4 12a8 8 0 0 1 14-5.3L20 9M20 4v5h-5M20 12a8 8 0 0 1-14 5.3L4 15M4 20v-5h5"/>',
 info:'<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5M12 7.8v.1"/>',
 alert:'<path d="M12 4 3 20h18z"/><path d="M12 10v4M12 17.2v.1"/>',
 up:'<path d="m6 14 6-6 6 6"/>', down:'<path d="m6 10 6 6 6-6"/>',
 disk:'<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><circle cx="16.5" cy="12" r="2.2"/><path d="M7 9h3"/>',
 shield:'<path d="M12 3.5 5 6.5v5.5c0 4.2 3 7.2 7 8.5 4-1.3 7-4.3 7-8.5V6.5z"/><path d="m9 12 2.2 2.2L15.5 10"/>',
 mark:'<path d="M6.75 17.4V6.6L17.25 17.4V12.2"/><circle cx="17.25" cy="6.7" r="1.4"/>',
 ext:'<path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>',
 stop:'<rect x="6" y="6" width="12" height="12" rx="2"/>', play:'<path d="M8 5.5v13l11-6.5z"/>',
 dl:'<path d="M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14"/>',
 snap:'<rect x="3.5" y="7" width="17" height="12" rx="2"/><circle cx="12" cy="13" r="3.2"/><path d="M8.5 7l1.2-2.5h4.6L15.5 7"/>',
 scan:'<circle cx="12" cy="12" r="8.5"/><path d="M12 12 18 7.5"/><circle cx="12" cy="12" r="1"/>',
 doctor:'<path d="M6 4v6a4 4 0 0 0 8 0V4M10 14v2a4 4 0 0 0 8 0v-1.5"/><circle cx="18" cy="12.5" r="2"/>',
 kebab:'<circle cx="12" cy="5.5" r="1.3"/><circle cx="12" cy="12" r="1.3"/><circle cx="12" cy="18.5" r="1.3"/>',
 x:'<path d="M6 6l12 12M18 6 6 18"/>', pause:'<path d="M8 5v14M16 5v14"/>',
 file:'<path d="M7 3.5h7l4 4v13H7z"/><path d="M14 3.5v4h4M9.5 12h6M9.5 15.5h6"/>',
 clean:'<path d="M14 4l6 6M12.5 8.5 4 17l3 3 8.5-8.5M9 15l2 2"/>',
 trash:'<path d="M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13M10 11v6M14 11v6"/>',
 chev:'<path d="m9 6 6 6-6 6"/>', chevd:'<path d="m6 9 6 6 6-6"/>',
 grip:'<circle cx="9" cy="6" r="1.3"/><circle cx="15" cy="6" r="1.3"/><circle cx="9" cy="12" r="1.3"/><circle cx="15" cy="12" r="1.3"/><circle cx="9" cy="18" r="1.3"/><circle cx="15" cy="18" r="1.3"/>',
 eye:'<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.8"/>',
 grid:'<rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="17" height="7" rx="1.5"/>',
 plus:'<path d="M12 5v14M5 12h14"/>',
 test:'<path d="M9 3.5h6M10 3.5v6L5 19a1.5 1.5 0 0 0 1.4 2h11.2A1.5 1.5 0 0 0 19 19l-5-9.5v-6"/>'
};
const ico=(k)=>`<svg viewBox="0 0 24 24">${IC[k]}</svg>`;
function spark(v,w,h,cls,area){const mx=Math.max(...v),mn=Math.min(...v),rg=(mx-mn)||1;const p=v.map((y,i)=>[(i/(v.length-1))*w,h-2-((y-mn)/rg)*(h-4)]);const d=p.map((q,i)=>(i?'L':'M')+q[0].toFixed(1)+' '+q[1].toFixed(1)).join('');
 return `<svg class="draw spk" preserveAspectRatio="none" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">${area===false?'':`<path class="ar f-${cls}" d="${d}L${w} ${h}L0 ${h}z"/>`}<path class="sl s-${cls}" d="${d}"/><path class="sl dot s-${cls}" d="M${p[p.length-1][0]} ${p[p.length-1][1]}h.01"/></svg>`}
function sparkFlat(v,w,h,cls,lo,hi){const p=v.map((y,i)=>[(i/(v.length-1))*w,h-2-((y-lo)/(hi-lo))*(h-4)]);const d=p.map((q,i)=>(i?'L':'M')+q[0].toFixed(1)+' '+q[1].toFixed(1)).join('');return `<svg class="draw" width="${w}" height="${h}"><path class="sl s-${cls}" d="${d}"/></svg>`}
function strip(arr,sm){return `<div class="strip${sm?' sm':''}">${arr.map((c,i)=>`<i class="${c==='w'?'w':c==='f'?'f':''}" style="animation-delay:${i*12}ms"></i>`).join('')}</div>`}
function bars(n,over){const a=Array(n).fill('o');for(const k in over)a[k]=over[k];return a}
/* what is drawn now, for the line under the mouse; a ring, so old ones go */
let turn=0;window.NM.charts={};
function keep(o){turn=(turn+1)%400;window.NM.charts[turn]=o;return turn}
function chart(o){/* o: w,h,series[{v,cls,area}],min,max,ticks[],fmt,xl[],forecast,limit */
 const L=o.L||38,R=8,T=8,B=22,W=o.w-L-R,H=o.h-T-B;const y=v=>T+H-((v-o.min)/(o.max-o.min))*H;
 let s=`<svg class="draw chart" data-ch="${keep(o)}" viewBox="0 0 ${o.w} ${o.h}" width="${o.w}" height="${o.h}">`;
 o.ticks.forEach(t=>{s+=`<line class="gl" x1="${L}" x2="${o.w-R}" y1="${y(t)}" y2="${y(t)}"/><text class="ax" x="${L-8}" y="${y(t)+4}" text-anchor="end">${o.fmt(t)}</text>`});
 o.xl.forEach((t,i)=>{const x=L+(i/(o.xl.length-1))*W;s+=`<text class="ax" x="${x}" y="${o.h-5}" text-anchor="${i==0?'start':i==o.xl.length-1?'end':'middle'}">${t}</text>`});
 const xs=(i,n,frac)=>L+(i/(n-1))*W*(frac||1);
 o.series.forEach(se=>{const n=se.v.length;const pts=se.v.map((v,i)=>[xs(i,n,se.frac),y(v)]);const d=pts.map((q,i)=>(i?'L':'M')+q[0].toFixed(1)+' '+q[1].toFixed(1)).join('');
  if(se.area!==false)s+=`<path class="ar f-${se.cls}" d="${d}L${pts[n-1][0]} ${T+H}L${pts[0][0]} ${T+H}z"/>`;
  s+=`<path class="sl s-${se.cls}" d="${d}"/><path class="sl dot s-${se.cls}" d="M${pts[n-1][0]} ${pts[n-1][1]}h.01"/>`;
  if(se.fc){const a=pts[n-1];s+=`<path class="sl s-${se.cls} dash" d="M${a[0]} ${a[1]}L${o.w-R} ${y(se.fc)}"/>`}
 });
 if(o.limit){s+=`<line class="s-mute dash" stroke-width="1" x1="${L}" x2="${o.w-R}" y1="${y(o.limit)}" y2="${y(o.limit)}"/><text class="ax" x="${o.w-R}" y="${y(o.limit)-5}" text-anchor="end">${o.limitLabel}</text>`}
 return s+'</svg>'}
const seg=(a,on)=>`<div class="seg" role="group" aria-label="Time range">${a.map(x=>`<button class="${x==on?'on':''}">${x}</button>`).join('')}</div>`;
const cnt=(v,d,u)=>`<span class="num" data-c="${v}" data-d="${d||0}">${v}</span>`;
function evRow(e,full){
 const tag=e.rec?`<span class="tag ok">recovered</span>`:'';
 const detail=e.rec?`<small>${e.rec}</small>`:e.cur?`<small>${e.cur}</small>`:'';
 let act='';
 if(full&&e.fault)act=`<div class="evact">${bt('ext','Open service')}${bt('file','View logs')}${bt('check','Acknowledge')}${e.open?bt('jobs','Snooze 1 h'):''}</div>`;
 if(!full&&e.open)act=`<div class="evact">${bt('check','Acknowledge')}${bt('jobs','Snooze 1 h')}</div>`;
 if(full)return `<div class="ev"><span class="ei ${e.st}">${ico(e.i)}</span><div class="tx">${e.tx}${tag}${detail}${act}</div><span class="src">${e.src}</span><span class="tm num">${e.rel}</span></div>`;
 return `<div class="ev"><span class="ei ${e.st}">${ico(e.i)}</span><div class="tx">${e.tx}${tag}${detail}${act}</div><span class="tm num">${e.rel}</span></div>`}
function evList(list,full){let d='',o='';list.forEach(e=>{if(e.day!==d){d=e.day;o+=`<div class="day">${d}</div>`}o+=evRow(e,full)});return o}
const chips=(a)=>`<div class="chips">${a.map((c,i)=>`<button class="chip ${i==0?'on':''}">${c[0]}<em class="num">${c[1]}</em></button>`).join('')}</div>`;
const lum=h=>{const c=[1,3,5].map(i=>{const v=parseInt(h.slice(i,i+2),16)/255;return v<=.03928?v/12.92:Math.pow((v+.055)/1.055,2.4)});return .2126*c[0]+.7152*c[1]+.0722*c[2]};
const cr=(a,b)=>{const x=lum(a),y=lum(b);return ((Math.max(x,y)+.05)/(Math.min(x,y)+.05)).toFixed(1)};
const TH={g:['#161718','#1d1f20','#484c4f','#ecedea'],m:['#10151b','#171e26','#41505f','#e6edf5'],h:['#000000','#0d0d0d','#5c5c5c','#ffffff'],d:['#dfe2e1','#f3f5f4','#ced3d1','#181b1b'],s:['#e9eef4','#f9fbfd','#cbd5e1','#0f1b2a'],o:['#0b181d','#12242b','#3d6470','#35c2b4'],f:['#111712','#1a221b','#4b5e4e','#d9a441'],n:['#ece4d8','#fcf9f4','#ddd2c2','#a3491f']};
const thx=(n,k,on)=>`<div class="thx ${on?'on':''}"><div class="thp" style="background:${TH[k][0]};border-color:${TH[k][2]}"><i style="background:${TH[k][1]};width:70%"></i><i style="background:${TH[k][3]};width:40%"></i></div><span>${n}</span></div>`;
const fld=(l,b,nw)=>`<div><div class="fl">${l}${nw?'<span class="tag new">New</span>':''}</div>${b}</div>`;
const sld=(l,v,u)=>`<div><div class="slr"><span>${l}</span><span class="num">${v}${u}</span></div><div class="sl2"><i style="width:${v}%"></i><b style="left:${v}%"></b></div></div>`;

/* bt("restart", "Restart", "", { act: "container.restart", target: name, label: "Restart" }) */
const bt = (k, t, c, a) => `<button type="button" class="btn sm ${c || ""}"${attrs(a)}${a && a.dis ? " disabled" : ""}><svg viewBox="0 0 24 24">${IC[k]}</svg>${esc(t)}</button>`;
const ib = (k, tip, c, a) => `<button type="button" class="ib ${c || ""}" title="${esc(tip)}" aria-label="${esc(tip)}" data-tip="${esc(tip)}"${attrs(a)}><svg viewBox="0 0 24 24">${IC[k]}</svg></button>`;
/* names.js knows every container: original icon, else a symbol */
const { known, done, events, inUse } = window.NM_NAMES;
const sic = (name) => { const k = known(name); return k.icon ? `<span class="sic img ic-${k.icon}"><img src="icons/${k.icon}.png" alt="" decoding="sync"></span>` : `<span class="sic gly"${k.color ? ` style="color:${k.color}"` : ""}><svg viewBox="0 0 24 24">${k.glyph}</svg></span>`; };
/* the four states of a card */
const loading = () => '<div class="lbl" role="status">Reading</div><div class="skel" aria-hidden="true"><i></i><i></i><i></i></div>';
const empty = (t) => `<div class="lbl nil">${ico("info")}<span>${esc(t)}</span></div>`;
const failed = (t, a) => `<div class="lbl nil bad" role="alert">${ico("alert")}<span>${esc(t)}</span></div>${bt("restart", "Retry", "", a)}`;
/* shown where the server agent has no route yet; never invent a value instead */
const needsAgent = (what) => `<div class="lbl" data-needs-agent="${esc(what)}">${esc(what)}: needs NAS Agent 3.0</div>`;
window.NM.kit = { esc, num, fmtBytes, fmtRate, span, list, attrs, IC, ico, spark, sparkFlat, strip, bars, chart, seg, cnt, evRow, evList, keep, chips, lum, cr, TH, thx, fld, sld, bt, ib, sic, loading, empty, failed, needsAgent, known, done, events, inUse };
})();
