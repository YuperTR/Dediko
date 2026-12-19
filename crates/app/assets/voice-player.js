// Sesli mesajı oynatmaya hazırlar (pages/voice.rs). Tarayıcının kaydettiği dosyada
// süre ve konum dizini yoktur; Firefox böyle bir dosyayı ileri saramaz. Bu yüzden ses
// ilk kullanımda çözülüp sarılabilen WAV'a çevrilir. Dosyanın kendisi değişmez.
const RATE = 24000, urls = window.__dedikoVoices ??= {};
const toWav = audio => {
  const n = audio.length, out = new DataView(new ArrayBuffer(44 + n * 2)), channels = Array.from({ length: audio.numberOfChannels }, (_, i) => audio.getChannelData(i));
  const text = (at, s) => [...s].forEach((c, i) => out.setUint8(at + i, c.charCodeAt(0)));
  text(0, 'RIFF'); out.setUint32(4, 36 + n * 2, true); text(8, 'WAVEfmt '); out.setUint32(16, 16, true); out.setUint16(20, 1, true); out.setUint16(22, 1, true);
  out.setUint32(24, RATE, true); out.setUint32(28, RATE * 2, true); out.setUint16(32, 2, true); out.setUint16(34, 16, true); text(36, 'data'); out.setUint32(40, n * 2, true);
  for (let i = 0; i < n; i++) {
    let x = 0; for (const c of channels) x += c[i];
    out.setInt16(44 + i * 2, Math.max(-1, Math.min(1, x / channels.length)) * 32767, true);
  }
  return new Blob([out.buffer], { type: 'audio/wav' });
};
const ready = a => a.ready ??= (async () => {
  let src = a.dataset.src;
  try {
    const bytes = await (await fetch(src, { credentials: 'include' })).arrayBuffer();
    src = URL.createObjectURL(toWav(await new OfflineAudioContext(1, 1, RATE).decodeAudioData(bytes)));
    // Çözülürken ekrandan kalktıysa adres boşuna tutulmasın.
    if (a.isConnected) urls[a.id] = src; else return URL.revokeObjectURL(src);
  } catch (e) { console.warn('sesli mesaj:', e); /* olduğu gibi çalınır */ }
  await new Promise(done => { a.onloadedmetadata = a.onerror = done; a.preload = 'auto'; a.src = src; });
})();
const start = async (a, speed, from) => {
  await ready(a);
  document.querySelectorAll('audio.voice').forEach(x => x !== a && x.pause());
  if (from !== undefined) a.currentTime = from;
  a.playbackRate = speed; await a.play().catch(() => {});
};
