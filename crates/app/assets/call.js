// WebRTC motoru: kamera, mikrofon, ekran ve eşler arası bağlantı. Kararları Rust
// tarafı verir (pages/call.rs); burası gelen komutları uygular, olanları bildirir.
const cfg = await dioxus.recv();
const say = (t, data = {}) => dioxus.send({ t, data: null, ...data });
const local = new MediaStream(), remote = new MediaStream(), localScreen = new MediaStream(), remoteScreen = new MediaStream();
const pc = new RTCPeerConnection({ iceServers: [] });
// Üç yol baştan açılır; kamera ya da ekran sonradan açılınca yeniden anlaşmak gerekmez.
const SLOTS = ['audio', 'video', 'screen'], tracks = {};
let deaf = false, micBefore = true; // kulaklık kapalı: karşı duyulmaz, mikrofon da kapanır
window.__dedikoCall = { tracks }; // testler mikrofonu buradan okur (önizlemede ses yok)
const waiting = []; // karşı tarafın bilgisi gelmeden ulaşan adresler
let closed = false, picking = false, lost;

const attach = () => {
  for (const [id, stream] of [['call-remote', remote], ['call-local', local], ['call-remote-screen', remoteScreen], ['call-local-screen', localScreen]]) {
    const el = document.getElementById(id);
    if (el && el.srcObject !== stream) { el.muted = id !== 'call-remote' || deaf; el.srcObject = stream; el.play().catch(() => {}); } // karşının sesi yalnız call-remote'tan çalar
  }
};
const track = kind => tracks[kind] ?? null;
const sender = kind => pc.getTransceivers()[SLOTS.indexOf(kind)]?.sender;
const hear = () => { const el = document.getElementById('call-remote'); if (el) el.muted = deaf; };
const report = (t = 'media') => say(t, { mic: !!track('audio')?.enabled, deaf, camera: !!track('video'), screen: !!track('screen'), can_share: !!navigator.mediaDevices?.getDisplayMedia });
const put = async (kind, t) => {
  tracks[kind] = t; if (kind !== 'audio') (kind === 'screen' ? localScreen : local).addTrack(t); // önizlemeye ses girmez: kişi kendini duymasın
  // Aygıt çıkarıldı ya da paylaşım tarayıcının kendi düğmesiyle bitirildi.
  t.onended = async () => { if (tracks[kind] === t) { await drop(kind); report(); } };
  await sender(kind)?.replaceTrack(t); attach();
};
const CHOICE = { audio: 'dediko-mic', video: 'dediko-camera' }; // seçen: devices.js
// Chromium mikrofonda `ideal` tercihini yok sayar; `exact` istenir, aygıt çıkarılmışsa varsayılana dönülür.
const open = async (kind, id = localStorage.getItem(CHOICE[kind])) => {
  try {
    const ask = device => navigator.mediaDevices.getUserMedia(kind === 'audio' ? { audio: { echoCancellation: true, noiseSuppression: localStorage.getItem('dediko-noise') !== 'off', ...device } } : { video: { width: { ideal: 1280 }, height: { ideal: 720 }, ...device } });
    const s = id ? await ask({ deviceId: { exact: id } }).catch(e => e.name === 'OverconstrainedError' ? ask() : Promise.reject(e)) : await ask();
    const t = s.getTracks()[0];
    if (closed) { t.stop(); return false; }
    await put(kind, t); return true;
  } catch { return false; }
};
const drop = async kind => { const t = track(kind); if (t) { delete tracks[kind]; await sender(kind)?.replaceTrack(null); t.stop(); (kind === 'screen' ? localScreen : local).removeTrack(t); } };
// Beklenmeden çağrılır: seçim penceresi açıkken de arama sürer ve kapatılabilir.
const share = async () => {
  if (picking || track('screen')) return;
  picking = true;
  try {
    const s = await navigator.mediaDevices.getDisplayMedia({ video: { frameRate: { ideal: 15, max: 30 } } });
    const t = s.getVideoTracks()[0];
    if (closed) t.stop(); else { t.contentHint = 'detail'; await put('screen', t); report(); }
  } catch { /* vazgeçti */ } finally { picking = false; }
};
const ready = async () => { for (const c of waiting.splice(0)) await pc.addIceCandidate(c).catch(() => {}); };

pc.ontrack = e => { (pc.getTransceivers().indexOf(e.transceiver) === 2 ? remoteScreen : remote).addTrack(e.track); attach(); };
pc.onicecandidate = e => { if (e.candidate) say('ice', { data: JSON.stringify(e.candidate) }); };
pc.onconnectionstatechange = () => {
  clearTimeout(lost);
  if (pc.connectionState === 'connected') say('connected');
  if (pc.connectionState === 'failed') say('failed');
  // Kısa kopmalar kendiliğinden düzelebilir.
  if (pc.connectionState === 'disconnected') lost = setTimeout(() => say('failed'), 8000);
};
// Sekme kapanırsa karşı taraf beklemesin.
const bye = () => fetch(cfg.end_url, { method: 'POST', keepalive: true, credentials: 'include', headers: { 'Content-Type': 'application/json' }, body: cfg.end_body });
addEventListener('pagehide', bye);

try {
  await open('audio'); if (cfg.video) await open('video');
  report('ready');
  while (true) {
    const m = await dioxus.recv();
    if (m.t === 'close') break;
    try {
      if (m.t === 'call') {
        for (const kind of SLOTS) pc.addTransceiver(track(kind) ?? (kind === 'audio' ? 'audio' : 'video'), { direction: 'sendrecv' });
        await pc.setLocalDescription(); say('offer', { data: pc.localDescription.sdp });
      } else if (m.t === 'offer') {
        await pc.setRemoteDescription({ type: 'offer', sdp: m.data });
        for (const [i, t] of pc.getTransceivers().entries()) { t.direction = 'sendrecv'; await t.sender.replaceTrack(track(SLOTS[i])); }
        await pc.setLocalDescription(); say('answer', { data: pc.localDescription.sdp }); await ready();
      } else if (m.t === 'answer') {
        await pc.setRemoteDescription({ type: 'answer', sdp: m.data }); await ready();
      } else if (m.t === 'ice') {
        const c = JSON.parse(m.data);
        if (pc.remoteDescription) await pc.addIceCandidate(c).catch(() => {}); else waiting.push(c);
      } else if (m.t === 'attach') attach();
      else if (m.t === 'deafen') {
        deaf = m.on;
        if (deaf) { micBefore = !!track('audio')?.enabled; const t = track('audio'); if (t) t.enabled = false; }
        else if (micBefore) { if (!track('audio')) await open('audio'); const t = track('audio'); if (t) t.enabled = true; }
        hear(); report();
      }
      else if (m.t === 'mic') {
        if (m.on && deaf) { deaf = false; hear(); } // mikrofonu açan kulaklığını da açar
        if (m.on && !track('audio')) await open('audio');
        const t = track('audio'); if (t) t.enabled = m.on;
        report();
      } else if (m.t === 'camera') {
        if (m.on) await open('video'); else await drop('video');
        report();
      } else if (m.t === 'screen') {
        if (m.on) share(); else { await drop('screen'); report(); }
      } else if (m.t === 'device' && track(m.kind)) {
        // Önce eskisi bırakılır: bazı tarayıcılar iki mikrofonu birden açmaz.
        const on = track(m.kind).enabled; await drop(m.kind); await open(m.kind, m.id);
        if (track(m.kind)) track(m.kind).enabled = on;
        report();
      }
    } catch (e) { console.warn('arama:', e); say('failed'); }
  }
} finally {
  closed = true; clearTimeout(lost); removeEventListener('pagehide', bye);
  Object.values(tracks).forEach(t => t.stop()); pc.close();
}
