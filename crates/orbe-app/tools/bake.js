// Gera os recursos pre-renderizados a partir do proprio mockup (audio.js e o CSS de index.html),
// usando o Edge sem janela. Uso:
//   node tools/bake.js <pasta-do-mockup> <pasta-assets-img> <pasta-wav> [img|som]
// Os WAV sao depois codificados em Ogg Vorbis (ver tools/README no fim deste ficheiro).
'use strict';
const { spawn } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const [MOCK, IMG, WAV, ONLY] = process.argv.slice(2);
if (!MOCK || !IMG || !WAV) { console.error('uso: node bake.js <mockup> <img> <wav> [img|som]'); process.exit(2); }
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function launch() {
  const prof = fs.mkdtempSync(path.join(os.tmpdir(), 'orbe-bake-'));
  const proc = spawn(EDGE, ['--headless=new', '--remote-debugging-port=0', '--user-data-dir=' + prof,
    '--no-first-run', '--no-default-browser-check', '--disable-extensions', '--disable-sync', 'about:blank'], { stdio: 'ignore' });
  let port;
  for (let i = 0; i < 150 && !port; i++) {
    try { port = fs.readFileSync(path.join(prof, 'DevToolsActivePort'), 'utf8').split('\n')[0]; } catch {}
    await sleep(100);
  }
  let target;
  for (let i = 0; i < 50 && !target; i++) {
    target = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((t) => t.type === 'page');
    await sleep(100);
  }
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r) => (ws.onopen = r));
  let id = 0;
  const pending = new Map();
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (!d.id) return;
    const p = pending.get(d.id);
    pending.delete(d.id);
    if (d.error) p.rej(new Error(d.error.message)); else p.res(d.result);
  };
  const send = (method, params = {}) => new Promise((res, rej) => { pending.set(++id, { res, rej }); ws.send(JSON.stringify({ id, method, params })); });
  await send('Page.enable');
  await send('Runtime.enable');
  const ev = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  const close = async () => {
    try { await Promise.race([send('Browser.close'), sleep(1500)]); } catch {}
    ws.close();
    await sleep(600);
    if (proc.exitCode === null) proc.kill();
    await sleep(400);
    try { fs.rmSync(prof, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch {}
  };
  return { send, ev, close };
}

/* ---------- imagens ---------- */
async function shot(b, name, w, h, css, body) {
  await b.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
  await b.send('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } });
  const { frameTree } = await b.send('Page.getFrameTree');
  await b.send('Page.setDocumentContent', { frameId: frameTree.frame.id,
    html: `<!DOCTYPE html><style>html,body{margin:0;padding:0;width:${w}px;height:${h}px;overflow:hidden;background:transparent}${css}</style>${body}` });
  await sleep(250);
  const r = await b.send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
  fs.writeFileSync(path.join(IMG, name + '.png'), Buffer.from(r.data, 'base64'));
  console.log('img', name);
}

async function images(b) {
  // As mesmas camadas de .aurora, .aurora::before, #decor e drawBand() do mockup.
  const aurora = 'radial-gradient(ellipse 48% 40% at 62% 56%,#a8fff0 0,rgba(90,232,220,.85) 28%,transparent 70%),radial-gradient(ellipse 60% 34% at 18% 74%,rgba(46,214,206,.85),transparent 70%),radial-gradient(ellipse 46% 30% at 92% 36%,rgba(70,190,235,.8),transparent 72%),radial-gradient(ellipse 40% 24% at 6% 40%,rgba(150,96,232,.8),transparent 72%),linear-gradient(180deg,#0b1788 0%,#1638c4 24%,#2476d8 46%,#2fb4cc 70%,#1d7fb6 100%)';
  await shot(b, 'aurora', 640, 360, `div{width:100%;height:100%;background:${aurora}}`, '<div></div>');
  // feixes: 120% x 140% da janela, desfocados
  await shot(b, 'beams', 768, 504, 'div{position:absolute;inset:0;background:linear-gradient(104deg,transparent 20%,rgba(186,128,255,.5) 26%,transparent 33%,transparent 46%,rgba(160,255,245,.45) 52%,transparent 57%,transparent 68%,rgba(168,118,250,.42) 72%,transparent 78%),linear-gradient(98deg,transparent 8%,rgba(255,255,255,.2) 12%,transparent 15%,transparent 60%,rgba(255,255,255,.22) 63%,transparent 66%);filter:blur(7px)}', '<div></div>');
  await shot(b, 'decor_home', 427, 240, 'div{width:100%;height:100%;background:radial-gradient(ellipse 34% 46% at 46% 45%,rgba(204,216,236,.5),transparent 72%),radial-gradient(ellipse 80% 70% at 50% 50%,transparent 55%,rgba(10,22,54,.42))}', '<div></div>');
  await shot(b, 'decor_inner', 427, 240, 'div{width:100%;height:100%;background:radial-gradient(ellipse 34% 70% at 4% 55%,rgba(110,190,255,.55),transparent 70%),radial-gradient(ellipse 80% 70% at 50% 50%,transparent 55%,rgba(8,18,52,.45))}', '<div></div>');
  // fundo da faixa de ligacao (as partes paradas de drawBand)
  await shot(b, 'band', 853, 150, '', `<canvas id="c" width="853" height="150"></canvas><script></script>`);
  await b.ev(`(()=>{const c=document.getElementById('c'),x=c.getContext('2d'),w=c.width,h=c.height;
    let g=x.createLinearGradient(0,0,w,0);g.addColorStop(0,'#0c3d72');g.addColorStop(.28,'#1f8aaa');g.addColorStop(.62,'#c9fbf6');g.addColorStop(.82,'#58c4da');g.addColorStop(1,'#1a62a0');x.fillStyle=g;x.fillRect(0,0,w,h);
    g=x.createLinearGradient(0,0,0,h);g.addColorStop(0,'rgba(8,40,90,.55)');g.addColorStop(.5,'rgba(8,40,90,0)');g.addColorStop(1,'rgba(8,40,90,.5)');x.fillStyle=g;x.fillRect(0,0,w,h);
    const vx=w*.26,vy=h*.52;
    g=x.createRadialGradient(vx,vy,0,vx,vy,h*.55);g.addColorStop(0,'rgba(255,255,255,.95)');g.addColorStop(.3,'rgba(180,250,255,.45)');g.addColorStop(1,'rgba(180,250,255,0)');x.fillStyle=g;x.fillRect(0,0,w,h);
    g=x.createRadialGradient(w*.68,h*.3,0,w*.68,h*.3,h*.9);g.addColorStop(0,'rgba(255,255,255,.55)');g.addColorStop(1,'rgba(255,255,255,0)');x.fillStyle=g;x.fillRect(0,0,w,h);return 1})()`);
  const r = await b.send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync(path.join(IMG, 'band.png'), Buffer.from(r.data, 'base64'));
}

/* ---------- som ---------- */
const SR = 44100;
function wav(file, pcm) { // pcm: Buffer int16 estereo intercalado
  const h = Buffer.alloc(44);
  h.write('RIFF', 0); h.writeUInt32LE(36 + pcm.length, 4); h.write('WAVEfmt ', 8); h.writeUInt32LE(16, 16);
  h.writeUInt16LE(1, 20); h.writeUInt16LE(2, 22); h.writeUInt32LE(SR, 24); h.writeUInt32LE(SR * 4, 28);
  h.writeUInt16LE(4, 32); h.writeUInt16LE(16, 34); h.write('data', 36); h.writeUInt32LE(pcm.length, 40);
  fs.writeFileSync(file, Buffer.concat([h, pcm]));
}
async function pull(b, name) {
  const total = await b.ev('window.__b64.length');
  const parts = [];
  for (let i = 0; i < total; i += 4e6) parts.push(await b.ev(`window.__b64.slice(${i},${i + 4e6})`));
  const pcm = Buffer.from(parts.join(''), 'base64');
  wav(path.join(WAV, name + '.wav'), pcm);
  console.log('som', name, (pcm.length / 4 / SR).toFixed(2) + 's', 'pico', await b.ev('window.__peak.toFixed(3)'));
}
const HELPERS = `
window.__pack=(L,R)=>{const n=L.length,out=new Int16Array(n*2);let pk=0;for(let i=0;i<n;i++){const l=Math.max(-1,Math.min(1,L[i])),r=Math.max(-1,Math.min(1,R[i]));pk=Math.max(pk,Math.abs(l),Math.abs(r));out[i*2]=Math.round(l*32767);out[i*2+1]=Math.round(r*32767)}
  const u=new Uint8Array(out.buffer);let s='';for(let i=0;i<u.length;i+=32768)s+=String.fromCharCode.apply(null,u.subarray(i,i+32768));window.__b64=btoa(s);window.__peak=pk};
window.__sfx=async(name,rnd)=>{const keep=Math.random;if(rnd!==null)Math.random=()=>rnd;const p=Som.render(name,3,${SR});Math.random=keep;const b=await p,L=b.getChannelData(0),R=b.getChannelData(1);
  let end=L.length;while(end>1&&Math.abs(L[end-1])<0.0007&&Math.abs(R[end-1])<0.0007)end--;__pack(L.slice(0,end),R.slice(0,end))};
/* laco sem emenda: a segunda passagem (ja com as caudas da primeira), cruzada com o inicio da terceira */
window.__loop=async(kind,bars,bpm)=>{const sr=${SR},len=bars*4*60/bpm,n=Math.round(len*sr),start=Math.round(0.02*sr)+n,fade=Math.round(0.25*sr);
  const b=await Som.render(kind,2*len+1.5,sr);const ch=[0,1].map(c=>{const d=b.getChannelData(c),o=d.slice(start,start+n);for(let i=0;i<fade;i++){const w=i/fade;o[i]=d[start+i]*w+d[start+n+i]*(1-w)}return o});__pack(ch[0],ch[1])};
`;
async function sounds(b) {
  await b.ev(fs.readFileSync(path.join(MOCK, 'audio.js'), 'utf8') + ';1');
  await b.ev(HELPERS + 'Som.config({music:true,sfx:true,musicVol:100,sfxVol:100});1');
  for (const n of ['select', 'back', 'tab', 'open', 'close', 'alert', 'error', 'toggle', 'type', 'connect', 'connected', 'launch', 'notify', 'found', 'slide']) {
    await b.ev(`__sfx('${n}',null)`);
    await pull(b, n);
  }
  for (let i = 0; i < 3; i++) { await b.ev(`__sfx('move',${(i + 0.5) / 3})`); await pull(b, 'move' + i); }
  await b.ev("__loop('login',16,122)"); await pull(b, 'login');
  await b.ev("__loop('main',56,130)"); await pull(b, 'main');
}

(async () => {
  const b = await launch();
  try {
    if (ONLY !== 'som') await images(b);
    if (ONLY !== 'img') await sounds(b);
  } finally {
    await b.close();
  }
})().catch((e) => { console.error(e); process.exit(1); });

// Codificacao: cargo run --release --manifest-path tools/oggenc/Cargo.toml -- <pasta-wav> assets/sound
