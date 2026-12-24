// Sesli mesaj kaydı. Komutlar Rust'tan gelir (pages/voice.rs):
// stop → dinlemeye hazırla, send → yükle, cancel → vazgeç.
const cfg = await dioxus.recv();
const say = (t, data = {}) => dioxus.send({ t, ...data });
const TYPES = ['audio/webm;codecs=opus', 'audio/ogg;codecs=opus', 'audio/mp4'];
let stream, ctx, timer, url, closed = false;
const release = () => { clearInterval(timer); stream?.getTracks().forEach(t => t.stop()); ctx?.close().catch(() => {}); stream = ctx = undefined; };

try {
  const mic = localStorage.getItem('dediko-mic'); // seçen: devices.js
  try {
    // `ideal` yetmez, nedeni call.js'te.
    const ask = device => navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: localStorage.getItem('dediko-noise') !== 'off', ...device } });
    stream = mic ? await ask({ deviceId: { exact: mic } }).catch(e => e.name === 'OverconstrainedError' ? ask() : Promise.reject(e)) : await ask();
  } catch (e) { say('denied', { blocked: e?.name === 'NotAllowedError' }); return; }
  const type = TYPES.find(t => MediaRecorder.isTypeSupported(t)) ?? '';
  const rec = new MediaRecorder(stream, { mimeType: type, audioBitsPerSecond: 32000 }), chunks = [], levels = [];
  rec.ondataavailable = e => { if (e.data.size) chunks.push(e.data); };
  ctx = new AudioContext();
  const meter = ctx.createAnalyser(); meter.fftSize = 1024; ctx.createMediaStreamSource(stream).connect(meter);
  const samples = new Float32Array(meter.fftSize);
  rec.start(1000);
  const started = performance.now();
  let ms = 0, blob, wave = '';
  timer = setInterval(() => {
    meter.getFloatTimeDomainData(samples);
    const rms = Math.sqrt(samples.reduce((s, x) => s + x * x, 0) / samples.length);
    levels.push(Math.min(1, rms * 5)); ms = Math.round(performance.now() - started);
    say('level', { ms, level: levels.at(-1) });
    if (ms >= cfg.max_ms) finish();
  }, 100);

  // Bütün kaydı eşit parçalara böler; her çubuk o parçanın en yüksek sesidir.
  const summarize = () => {
    const top = Math.max(.05, ...levels);
    return Array.from({ length: cfg.bars }, (_, i) => {
      const from = Math.floor(i * levels.length / cfg.bars), part = levels.slice(from, Math.max(from + 1, Math.floor((i + 1) * levels.length / cfg.bars)));
      return Math.round(Math.max(0, ...part) / top * 15).toString(16);
    }).join('');
  };
  let finishing;
  const finish = () => finishing ??= (async () => {
    ms = Math.max(1, Math.round(performance.now() - started)); clearInterval(timer);
    await new Promise(r => { rec.onstop = r; rec.stop(); });
    release(); if (closed) return;
    blob = new Blob(chunks, { type: rec.mimeType }); wave = summarize(); url = URL.createObjectURL(blob);
    say('recorded', { ms: Math.min(ms, cfg.max_ms), wave, url });
  })();

  while (true) {
    const command = await dioxus.recv();
    if (command === 'cancel') break;
    if (command === 'stop') await finish();
    if (command === 'send') {
      await finish();
      const ext = /ogg/.test(blob.type) ? 'ogg' : /mp4/.test(blob.type) ? 'm4a' : 'webm';
      const query = new URLSearchParams({ name: `${cfg.name}.${ext}`, voice_ms: Math.min(ms, cfg.max_ms), voice_wave: wave });
      try {
        const res = await fetch(`${cfg.url}?${query}`, { method: 'POST', credentials: 'include', headers: { 'Content-Type': blob.type, 'Accept-Language': cfg.lang }, body: blob });
        const body = await res.json();
        if (res.ok) { say('sent', { attachment: body }); break; }
        say('failed', { message: body.message });
      } catch { say('failed'); }
    }
  }
} finally {
  closed = true; release(); if (url) URL.revokeObjectURL(url);
}
