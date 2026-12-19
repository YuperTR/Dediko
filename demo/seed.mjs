// Yerel deneme hesaplarını ve örnek verileri oluşturur: node demo/seed.mjs
// Hesap bilgileri hesaplar.json'da. Tekrar çalıştırmak güvenli, veriler çoğalmaz.
import { readFileSync } from 'node:fs';
const API = 'http://localhost:3000/api';
const accounts = JSON.parse(readFileSync(new URL('./hesaplar.json', import.meta.url)));

async function request(method, path, body, cookie) {
  const res = await fetch(API + path, {
    method, headers: { 'content-type': 'application/json', ...(cookie && { cookie }) }, body: body && JSON.stringify(body),
  });
  const text = await res.text();
  if (!res.ok) throw Object.assign(new Error(`${method} ${path}: ${res.status} ${text}`), { status: res.status });
  return { data: text ? JSON.parse(text) : null, cookie: res.headers.get('set-cookie')?.split(';')[0] };
}

async function signIn({ username, email, password, display_name, layout }) {
  let r, created = false;
  try {
    r = await request('POST', '/auth/register', { username, email, password });
    created = true;
  } catch (e) {
    if (e.status !== 409) throw e;
    r = await request('POST', '/auth/login', { login: username, password });
  }
  const call = async (method, path, body) => (await request(method, path, body, r.cookie)).data;
  if (created) {
    await call('PATCH', '/users/me', { display_name });
    await call('PATCH', '/users/me/settings', { layout });
  }
  return { id: r.data.id, call };
}

const [ayse, burak, ceren] = await Promise.all(accounts.map(signIn));

// Ayşe ile Burak arkadaş; Ceren'in isteği Ayşe'de bekliyor.
const known = new Set((await ayse.call('GET', '/relationships')).map(r => r.user.id));
if (!known.has(burak.id)) { await ayse.call('PUT', `/friends/${burak.id}`); await burak.call('PUT', `/friends/${ayse.id}`); }
if (!known.has(ceren.id)) await ceren.call('PUT', `/friends/${ayse.id}`);

const NAME = 'Dediko Demo';
if (!(await ayse.call('GET', '/servers')).some(s => s.name === NAME)) {
  const server = await ayse.call('POST', '/servers', { name: NAME });
  const { code } = await ayse.call('POST', `/servers/${server.id}/invites`, {});
  for (const u of [burak, ceren]) await u.call('POST', `/invites/${code}/accept`);
  const channel = `/channels/${server.channels[0].id}/messages`;
  await ayse.call('POST', channel, { content: 'Herkese merhaba! 👋' });
  await burak.call('POST', channel, { content: 'Selam, ben farklı bir düzen kullanıyorum.' });
  await ceren.call('POST', channel, { content: 'Ben de! Ama hepimiz aynı sohbetteyiz.' });
}

// İkinci sunucu Burak'ın: roller, özel kanal, duyuru, anket, sabitleme ve tepkiler burada görünür.
const CLUB = 'Yazılım Kulübü';
if (!(await burak.call('GET', '/servers')).some(s => s.name === CLUB)) {
  const KICK = 16, MUTE = 64, VIEW = 256, SEND = 512, MESSAGES = 8192, ANNOUNCE = 16384; // shared/src/roles.rs
  const { id, channels: [general] } = await burak.call('POST', '/servers', { name: CLUB });
  const { code } = await burak.call('POST', `/servers/${id}/invites`, {});
  for (const u of [ayse, ceren]) await u.call('POST', `/invites/${code}/accept`);

  const role = (name, color, permissions) => burak.call('POST', `/servers/${id}/roles`, { name, color, permissions });
  const design = await role('Tasarım ekibi', '#e067a8', 0);
  const mod = await role('Moderatör', '#3d9be0', KICK | MUTE | MESSAGES | ANNOUNCE);
  await burak.call('PUT', `/servers/${id}/members/${ayse.id}/roles/${mod.id}`);
  await burak.call('PUT', `/servers/${id}/members/${ceren.id}/roles/${design.id}`);

  const projects = await burak.call('POST', `/servers/${id}/categories`, { name: 'Projeler' });
  const channel = (name, kind, extra) => burak.call('POST', `/servers/${id}/channels`, { name, kind, ...extra });
  const news = await channel('duyurular', 'announcement', { topic: 'Etkinlikler ve önemli haberler' });
  const rust = await channel('rust', 'text', { category_id: projects.id, topic: 'Rust soruları ve kod paylaşımı' });
  const team = await channel('tasarım', 'text', {
    category_id: projects.id, topic: 'Afiş ve logo çalışmaları', is_private: true,
    overrides: [{ role_id: design.id, allow: VIEW | SEND, deny: 0 }],
  });

  const say = (u, c, content, extra) => u.call('POST', `/channels/${c.id}/messages`, { content, ...extra });
  const react = (u, m, emoji) => u.call('PUT', `/messages/${m.id}/reactions/${encodeURIComponent(emoji)}`);
  const welcome = await say(burak, news, '## Kulübe hoş geldiniz! 🎉\nHer **çarşamba 17.00**’de buluşuyoruz. Sorularınızı #genel kanalına yazabilirsiniz.');
  await burak.call('PUT', `/messages/${welcome.id}/pin`);
  await react(ayse, welcome, '🎉'); await react(ceren, welcome, '🎉');
  await say(ayse, news, 'Bu hafta Rust’a giriş atölyesi var, bilgisayarınızı getirmeyi unutmayın.');

  const question = await say(ceren, general, 'Çarşambaki atölyeye hiç Rust bilmeyen de gelebilir mi?');
  await react(burak, question, '👍');
  await say(burak, general, 'Tabii, en baştan başlıyoruz.', { reply_to: question.id });
  const poll = await say(ayse, general, 'Atölyeden sonra ne yapalım?', { poll: { options: ['Küçük bir oyun yazalım', 'Web sitesi yapalım', 'Soru cevap'] } });
  await burak.call('PUT', `/messages/${poll.id}/vote`, { options: [0] });
  await ceren.call('PUT', `/messages/${poll.id}/vote`, { options: [0] });

  await say(ceren, rust, 'İlk programım çalıştı!\n```rust\nfn main() {\n    println!("Merhaba Dediko!");\n}\n```').then(m => react(burak, m, '🚀'));
  await say(ceren, team, 'Yeni afiş için iki renk denemesi hazırladım.');
  await say(burak, team, 'Harika, çarşamba birlikte bakalım.');
}

const dm = await ayse.call('POST', '/conversations', { user_id: burak.id });
if (!dm.last_message) {
  await ayse.call('POST', `/channels/${dm.id}/messages`, { content: 'Proje nasıl gidiyor?' });
  await burak.call('POST', `/channels/${dm.id}/messages`, { content: 'Üç düzen de hazır, sıra sunumda! 🎉' });
}
console.log(`Hazır: ${accounts.map(a => a.username).join(', ')}. Şifreler demo/hesaplar.json dosyasında.`);
