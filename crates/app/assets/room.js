// Sesli oda motoru: her katılımcıyla ayrı bir eşler arası bağlantı (en fazla 8 kişi).
// Kararları Rust tarafı verir (pages/voice.rs); burası komutları uygular, olanları bildirir.
// Bağlantıyı numarası büyük olan taraf başlatır, böylece iki taraf aynı anda teklif göndermez.
const cfg = await dioxus.recv();
const me = cfg.me;
const say = (t, data = {}) => dioxus.send({ t, ...data });
const SLOTS = ['audio', 'video', 'screen'], CHOICE = { audio: 'dediko-mic', video: 'dediko-camera' };
const tracks = {}, local = new MediaStream(), localScreen = new MediaStream();
const peers = new Map(); // conn → { pc, cam, screen, audio, waiting }
const users = new Map(); // conn → kullanıcı id (ses seviyesi kişiye göre saklanır)
// Kişinin sesi bu bilgisayarda ne kadar açık (0-1).
const volume = conn => { const p = peers.get(conn), v = Number(localStorage.getItem('dediko-vol-' + users.get(conn)) ?? 1); if (p) p.audio.volume = Math.min(1, Math.max(0, isNaN(v) ? 1 : v)); };
let closed = false, picking = false, micOn = true;
let ptt = localStorage.getItem('dediko-ptt') === '1', held = false;
let silenced = false; // yetkili susturdu: mikrofon açılamaz
let deaf = false, micBefore = true; // kulaklık kapalı: kimse duyulmaz, mikrofon da kapanır

const track = kind => tracks[kind] ?? null;
// Bas-konuş açıksa mikrofon yalnız tuş basılıyken gider.
const live = () => micOn && !silenced && (!ptt || held);
const applyMic = () => { const t = track('audio'); if (t) t.enabled = live(); };
const report = () => say('media', { mic: micOn, deaf, camera: !!track('video'), screen: !!track('screen'), ptt, can_share: !!navigator.mediaDevices?.getDisplayMedia });
const applyDeaf = () => { for (const p of peers.values()) p.audio.muted = deaf; };

// Görüntüler, ekranda o an duran kutulara bağlanır (sayfa değişince kutular yeniden çizilir).
const bind = (id, stream) => { const el = document.getElementById(id); if (el && el.srcObject !== stream) { el.muted = true; el.srcObject = stream; el.play().catch(() => {}); } };
const attach = () => {
  bind(`room-v-${me}`, local); bind(`room-s-${me}`, localScreen);
  for (const [conn, p] of peers) { bind(`room-v-${conn}`, p.cam); bind(`room-s-${conn}`, p.screen); }
};
const timer = setInterval(attach, 700);

const open = async (kind, id = localStorage.getItem(CHOICE[kind])) => {
  try {
    const ask = d => navigator.mediaDevices.getUserMedia(kind === 'audio' ? { audio: { echoCancellation: true, noiseSuppression: localStorage.getItem('dediko-noise') !== 'off', ...d } } : { video: { width: { ideal: 640 }, height: { ideal: 360 }, ...d } });
    const s = id ? await ask({ deviceId: { exact: id } }).catch(e => e.name === 'OverconstrainedError' ? ask() : Promise.reject(e)) : await ask();
    const t = s.getTracks()[0];
    if (closed) { t.stop(); return false; }
    await put(kind, t); return true;
  } catch { return false; }
};
const put = async (kind, t) => {
  tracks[kind] = t; if (kind !== 'audio') (kind === 'screen' ? localScreen : local).addTrack(t); // önizlemeye ses girmez: kişi kendini duymasın
  if (kind === 'audio') { t.enabled = live(); watch(me, new MediaStream([t])); }
  t.onended = async () => { if (tracks[kind] === t) { await drop(kind); report(); } };
  for (const p of peers.values()) await p.pc.getTransceivers()[SLOTS.indexOf(kind)]?.sender.replaceTrack(t);
  attach();
};
const drop = async kind => {
  const t = track(kind); if (!t) return;
  delete tracks[kind];
  for (const p of peers.values()) await p.pc.getTransceivers()[SLOTS.indexOf(kind)]?.sender.replaceTrack(null);
  t.stop(); (kind === 'screen' ? localScreen : local).removeTrack(t);
};
const share = async () => {
  if (picking || track('screen')) return;
  picking = true;
  try {
    const s = await navigator.mediaDevices.getDisplayMedia({ video: { frameRate: { ideal: 15, max: 30 } } });
    const t = s.getVideoTracks()[0];
    if (closed) t.stop(); else { t.contentHint = 'detail'; await put('screen', t); report(); }
  } catch { /* vazgeçti */ } finally { picking = false; }
};

// Konuşanı bulmak: her sesin yüksekliği ölçülür.
const ctx = new AudioContext();
const meters = new Map(); // conn → analyser
const watch = (conn, stream) => {
  try {
    const a = ctx.createAnalyser(); a.fftSize = 2048;
    ctx.createMediaStreamSource(stream).connect(a); meters.set(conn, a);
  } catch { /* ses yok */ }
};
let speaking = '';
const buf = new Uint8Array(2048), loud = new Map(); // conn → son yüksek sesin zamanı
const meter = setInterval(() => {
  if (ctx.state !== 'running') ctx.resume().catch(() => {});
  const t = performance.now(), now = [];
  for (const [conn, a] of meters) {
    if (conn === me && !live()) { loud.delete(conn); continue; }
    a.getByteTimeDomainData(buf);
    let sum = 0; for (const v of buf) sum += (v - 128) ** 2;
    if (Math.sqrt(sum / buf.length) > 4) loud.set(conn, t);
    // Hecelerin arasındaki kısa sessizlikte işaret sönmesin.
    if (t - (loud.get(conn) ?? -1e9) < 600) now.push(conn);
  }
  const key = now.sort((a, b) => a - b).join(',');
  if (key !== speaking) { speaking = key; say('speaking', { conns: now }); }
}, 100);

// Testler bağlantıların durumuna buradan bakar.
window.__dedikoRoom = { peers, tracks, live: () => live() };

const peer = conn => {
  let p = peers.get(conn);
  if (p) return p;
  const pc = new RTCPeerConnection({ iceServers: [] });
  p = { pc, cam: new MediaStream(), screen: new MediaStream(), audio: new Audio(), waiting: [] };
  p.audio.autoplay = true; p.audio.muted = deaf;
  peers.set(conn, p);
  pc.ontrack = e => {
    const i = pc.getTransceivers().indexOf(e.transceiver);
    if (i === 0) { const s = new MediaStream([e.track]); p.audio.srcObject = s; volume(conn); p.audio.play().catch(() => {}); watch(conn, s); }
    else (i === 2 ? p.screen : p.cam).addTrack(e.track);
    attach();
  };
  pc.onicecandidate = e => { if (e.candidate) say('signal', { to: conn, kind: 'ice', data: JSON.stringify(e.candidate) }); };
  pc.onconnectionstatechange = () => { if (pc.connectionState === 'failed') say('failed', { to: conn }); };
  return p;
};
const flush = async p => { for (const c of p.waiting.splice(0)) await p.pc.addIceCandidate(c).catch(() => {}); };
const forget = conn => {
  const p = peers.get(conn); if (!p) return;
  p.pc.close(); p.audio.srcObject = null; peers.delete(conn); meters.delete(conn);
};
// Kendi aygıtlarımı yeni bağlantının üç yoluna koyar.
const fill = async p => { for (const [i, t] of p.pc.getTransceivers().entries()) { t.direction = 'sendrecv'; await t.sender.replaceTrack(track(SLOTS[i])); } };

const onKey = down => e => {
  if (!ptt || e.code !== 'KeyV' || e.repeat) return;
  const el = document.activeElement;
  if (el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName))) return;
  held = down; applyMic(); say('held', { on: down });
};
const keydown = onKey(true), keyup = onKey(false), blur = () => { if (held) { held = false; applyMic(); say('held', { on: false }); } };
addEventListener('keydown', keydown); addEventListener('keyup', keyup); addEventListener('blur', blur);

try {
  if (!await open('audio')) micOn = false;
  if (cfg.video) await open('video');
  report();
  say('ready');
  while (true) {
    const m = await dioxus.recv();
    if (m.t === 'close') break;
    try {
      if (m.t === 'peers') {
        for (const { conn, user } of m.list) { users.set(conn, user); volume(conn); }
        const conns = m.list.map(x => x.conn);
        for (const conn of [...peers.keys()]) if (!conns.includes(conn)) forget(conn);
        for (const conn of conns) {
          if (peers.has(conn) || conn > me) continue; // büyük numaralı taraf teklif eder
          const p = peer(conn);
          for (const kind of SLOTS) p.pc.addTransceiver(track(kind) ?? (kind === 'audio' ? 'audio' : 'video'), { direction: 'sendrecv' });
          await p.pc.setLocalDescription(); say('signal', { to: conn, kind: 'offer', data: p.pc.localDescription.sdp });
        }
      } else if (m.t === 'offer') {
        if (peers.get(m.from)?.pc.remoteDescription) forget(m.from);
        const p = peer(m.from);
        await p.pc.setRemoteDescription({ type: 'offer', sdp: m.data }); await fill(p);
        await p.pc.setLocalDescription(); say('signal', { to: m.from, kind: 'answer', data: p.pc.localDescription.sdp }); await flush(p);
      } else if (m.t === 'answer') {
        const p = peers.get(m.from); if (p) { await p.pc.setRemoteDescription({ type: 'answer', sdp: m.data }); await flush(p); }
      } else if (m.t === 'ice') {
        const p = peers.get(m.from) ?? peer(m.from), c = JSON.parse(m.data);
        if (p.pc.remoteDescription) await p.pc.addIceCandidate(c).catch(() => {}); else p.waiting.push(c);
      } else if (m.t === 'silence') {
        silenced = m.on; if (silenced) micOn = false; applyMic(); report();
      } else if (m.t === 'deafen') {
        deaf = m.on;
        if (deaf) { micBefore = micOn; micOn = false; }
        else if (micBefore && !silenced) { if (!track('audio')) await open('audio'); micOn = !!track('audio'); }
        applyMic(); applyDeaf(); report();
      } else if (m.t === 'mic') {
        if (silenced && m.on) { report(); continue; }
        if (m.on && deaf) { deaf = false; applyDeaf(); } // mikrofonu açan kulaklığını da açar
        if (m.on && !track('audio')) await open('audio');
        micOn = m.on && !!track('audio'); applyMic(); report();
      } else if (m.t === 'camera') {
        if (m.on) await open('video'); else await drop('video');
        report();
      } else if (m.t === 'screen') {
        if (m.on) share(); else { await drop('screen'); report(); }
      } else if (m.t === 'ptt') {
        ptt = m.on; localStorage.setItem('dediko-ptt', ptt ? '1' : '0'); held = false; applyMic(); report();
      } else if (m.t === 'device' && track(m.kind)) {
        await drop(m.kind); await open(m.kind, m.id); applyMic(); report();
      } else if (m.t === 'volume') {
        localStorage.setItem('dediko-vol-' + m.user, String(m.value));
        for (const [conn, user] of users) if (user === m.user) volume(conn);
      } else if (m.t === 'attach') attach();
    } catch (e) { console.warn('sesli oda:', e); }
  }
} finally {
  closed = true; delete window.__dedikoRoom; clearInterval(timer); clearInterval(meter);
  removeEventListener('keydown', keydown); removeEventListener('keyup', keyup); removeEventListener('blur', blur);
  Object.values(tracks).forEach(t => t.stop());
  for (const conn of [...peers.keys()]) forget(conn);
  ctx.close().catch(() => {});
}
