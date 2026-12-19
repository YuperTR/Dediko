// Mikrofon ve kamera listesi, seçimi ve denemesi (pages/devices.rs).
// Seçim bilgisayara özeldir, bu yüzden hesapta değil tarayıcıda saklanır;
// call.js ve voice.js aynı anahtarları okur.
const KEYS = { audio: 'dediko-mic', video: 'dediko-camera' };
const say = (t, data = {}) => dioxus.send({ t, ...data });
const media = navigator.mediaDevices, open = {};
let ctx, timer, closed = false;

const list = async () => {
  const all = await media.enumerateDevices().catch(() => []);
  // İzin verilmeden kimlikler boş gelir; "default" ise zaten ilk seçenek.
  const of = kind => all.filter(d => d.kind === kind && d.deviceId && !['default', 'communications'].includes(d.deviceId)).map(d => ({ id: d.deviceId, label: d.label }));
  if (!closed) say('list', { mics: of('audioinput'), cameras: of('videoinput'), mic: localStorage.getItem(KEYS.audio) ?? '', camera: localStorage.getItem(KEYS.video) ?? '' });
};
const stop = kind => {
  open[kind]?.getTracks().forEach(t => t.stop()); delete open[kind];
  if (kind === 'audio') { clearInterval(timer); ctx?.close().catch(() => {}); ctx = undefined; }
};
const test = async kind => {
  stop(kind);
  const id = localStorage.getItem(KEYS[kind]);
  try {
    // `ideal` yetmez, nedeni call.js'te.
    const ask = c => media.getUserMedia({ [kind]: c });
    const s = id ? await ask({ deviceId: { exact: id } }).catch(e => e.name === 'OverconstrainedError' ? ask(true) : Promise.reject(e)) : await ask(true);
    if (closed) return s.getTracks().forEach(t => t.stop());
    open[kind] = s;
    s.getTracks()[0].onended = () => { stop(kind); say('test', { kind, on: false }); };
  } catch (e) { return say('denied', { kind, blocked: e?.name === 'NotAllowedError' }); }
  if (kind === 'audio') {
    ctx = new AudioContext();
    const meter = ctx.createAnalyser(); meter.fftSize = 1024; ctx.createMediaStreamSource(open.audio).connect(meter);
    const samples = new Float32Array(meter.fftSize);
    timer = setInterval(() => {
      meter.getFloatTimeDomainData(samples);
      say('level', { level: Math.min(1, Math.sqrt(samples.reduce((s, x) => s + x * x, 0) / samples.length) * 5) });
    }, 100);
  } else {
    const el = document.getElementById('device-preview');
    if (el) { el.srcObject = open.video; el.play().catch(() => {}); }
  }
  say('test', { kind, on: true }); await list();
};

if (!media) { say('unsupported'); return; }
media.addEventListener('devicechange', list);
try {
  await list();
  while (true) {
    const m = await dioxus.recv();
    if (m.t === 'close') break;
    if (m.t === 'pick') {
      if (m.id) localStorage.setItem(KEYS[m.kind], m.id); else localStorage.removeItem(KEYS[m.kind]);
      if (open[m.kind]) await test(m.kind); else await list();
    } else if (m.on) await test(m.kind);
    else { stop(m.kind); say('test', { kind: m.kind, on: false }); }
  }
} finally {
  closed = true; media.removeEventListener('devicechange', list); stop('audio'); stop('video');
}
