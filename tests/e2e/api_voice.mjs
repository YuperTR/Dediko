// Sesli mesaj: yükleme, doğrulama, iletme.
import { API, finish, ok, user } from './api.mjs';
const a = await user('va'), b = await user('vb');
await a.call('PUT', `/friends/${b.id}`); await b.call('PUT', `/friends/${a.id}`);
const dm = (await a.call('POST', '/conversations', { user_id: b.id })).body.id, wave = '0123456789abcdef'.repeat(3);
const up = async (ms, w, type = 'audio/webm;codecs=opus') => {
  const r = await a.raw('POST', `/attachments?${new URLSearchParams({ name: 'ses.webm', voice_ms: ms, voice_wave: w })}`, 'ses verisi', { 'content-type': type });
  return { status: r.status, body: await r.json() };
};
let r = await up(5200, wave); const file = r.body;
ok(r.status === 201 && file.voice.ms === 5200 && file.voice.wave === wave && file.content_type === 'audio/webm', 'sesli mesaj yüklenir', r);
for (const [ms, w, type, name] of [[0, wave, undefined, 'süresiz'], [700000, wave, undefined, 'çok uzun'], [100, 'zz', undefined, 'bozuk dalga'], [100, wave, 'text/html', 'ses olmayan']]) {
  r = await up(ms, w, type); ok(r.status === 400 && r.body.code === 'invalid_voice', `${name} reddedilir`, r);
}
r = await a.call('POST', `/channels/${dm}/messages`, { content: '', attachments: [file.id] });
ok(r.status < 300 && r.body.attachments[0].voice?.ms === 5200, 'mesajla gider', r);
const got = (await b.call('GET', `/channels/${dm}/messages`)).body; ok(JSON.stringify(got).includes(wave), 'karşı taraf dalgayı görür');
r = await a.call('POST', `/messages/${r.body.id}/forward`, { to: [dm] });
const all = JSON.stringify((await b.call('GET', `/channels/${dm}/messages`)).body); ok(all.split(wave).length === 3, 'iletilen kopya da sesli mesajdır', r);
ok((await (await a.raw('GET', `/attachments/${file.id}`)).text()) === 'ses verisi', 'dosya iner');
finish();
