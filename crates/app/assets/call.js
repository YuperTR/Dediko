// WebRTC motoru: kamera, mikrofon ve eşler arası bağlantı. Kararları Rust
// tarafı verir (pages/call.rs); burası gelen komutları uygular, olanları bildirir.
const cfg = await dioxus.recv();
const say = (t, data = {}) => dioxus.send({ t, data: null, ...data });
const local = new MediaStream(), remote = new MediaStream();
const pc = new RTCPeerConnection({ iceServers: [] });
const waiting = []; // karşı tarafın bilgisi gelmeden ulaşan adresler
let closed = false, lost;

const attach = () => {
  for (const [id, stream] of [['call-remote', remote], ['call-local', local]]) {
    const el = document.getElementById(id);
    if (el && el.srcObject !== stream) { el.srcObject = stream; el.play().catch(() => {}); }
  }
};
const track = kind => local.getTracks().find(t => t.kind === kind) ?? null;
const sender = kind => pc.getTransceivers().find(t => t.receiver.track.kind === kind)?.sender;
const open = async kind => {
  try {
    const s = await navigator.mediaDevices.getUserMedia(kind === 'audio' ? { audio: { echoCancellation: true, noiseSuppression: true } } : { video: { width: { ideal: 1280 }, height: { ideal: 720 } } });
    const t = s.getTracks()[0];
    if (closed) { t.stop(); return false; }
    local.addTrack(t); await sender(kind)?.replaceTrack(t); attach(); return true;
  } catch { return false; }
};
const drop = async kind => { const t = track(kind); if (t) { await sender(kind)?.replaceTrack(null); t.stop(); local.removeTrack(t); } };
const ready = async () => { for (const c of waiting.splice(0)) await pc.addIceCandidate(c).catch(() => {}); };

pc.ontrack = e => { remote.addTrack(e.track); attach(); };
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
  const mic = await open('audio'), camera = cfg.video && await open('video');
  say('ready', { mic, camera });
  while (true) {
    const m = await dioxus.recv();
    if (m.t === 'close') break;
    try {
      if (m.t === 'call') {
        for (const kind of ['audio', 'video']) pc.addTransceiver(track(kind) ?? kind, { direction: 'sendrecv' });
        await pc.setLocalDescription(); say('offer', { data: pc.localDescription.sdp });
      } else if (m.t === 'offer') {
        await pc.setRemoteDescription({ type: 'offer', sdp: m.data });
        for (const t of pc.getTransceivers()) { t.direction = 'sendrecv'; await t.sender.replaceTrack(track(t.receiver.track.kind)); }
        await pc.setLocalDescription(); say('answer', { data: pc.localDescription.sdp }); await ready();
      } else if (m.t === 'answer') {
        await pc.setRemoteDescription({ type: 'answer', sdp: m.data }); await ready();
      } else if (m.t === 'ice') {
        const c = JSON.parse(m.data);
        if (pc.remoteDescription) await pc.addIceCandidate(c).catch(() => {}); else waiting.push(c);
      } else if (m.t === 'attach') attach();
      else if (m.t === 'mic') {
        if (m.on && !track('audio')) await open('audio');
        const t = track('audio'); if (t) t.enabled = m.on;
        say('media', { mic: !!t?.enabled, camera: !!track('video') });
      } else if (m.t === 'camera') {
        if (m.on) await open('video'); else await drop('video');
        say('media', { mic: !!track('audio')?.enabled, camera: !!track('video') });
      }
    } catch (e) { console.warn('arama:', e); say('failed'); }
  }
} finally {
  closed = true; clearTimeout(lost); removeEventListener('pagehide', bye);
  local.getTracks().forEach(t => t.stop()); pc.close();
}
