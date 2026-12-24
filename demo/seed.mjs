// Yerel deneme hesaplarını ve örnek verileri oluşturur: node demo/seed.mjs
// Hesap bilgileri hesaplar.json'da. Tekrar çalıştırmak güvenli, veriler çoğalmaz.
import { readFileSync } from 'node:fs';
const API = process.env.API ?? 'http://localhost:3000/api'; // test ortamı için: API=http://localhost:3001/api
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

const [yusuf, mustafa, aziz] = await Promise.all(accounts.map(signIn));

// Yusuf ile Mustafa arkadaş; Aziz'in isteği Yusuf'ta bekliyor.
const known = new Set((await yusuf.call('GET', '/relationships')).map(r => r.user.id));
if (!known.has(mustafa.id)) { await yusuf.call('PUT', `/friends/${mustafa.id}`); await mustafa.call('PUT', `/friends/${yusuf.id}`); }
if (!known.has(aziz.id)) await aziz.call('PUT', `/friends/${yusuf.id}`);

const NAME = 'Dediko Demo';
if (!(await yusuf.call('GET', '/servers')).some(s => s.name === NAME)) {
  const server = await yusuf.call('POST', '/servers', { name: NAME });
  const { code } = await yusuf.call('POST', `/servers/${server.id}/invites`, {});
  for (const u of [mustafa, aziz]) await u.call('POST', `/invites/${code}/accept`);
  const channel = `/channels/${server.channels[0].id}/messages`;
  await yusuf.call('POST', channel, { content: 'Herkese merhaba! 👋' });
  await mustafa.call('POST', channel, { content: 'Selam, ben farklı bir düzen kullanıyorum.' });
  await aziz.call('POST', channel, { content: 'Ben de! Ama hepimiz aynı sohbetteyiz.' });
}

// İkinci sunucu Mustafa'nın: roller, özel kanal, duyuru, anket, sabitleme ve tepkiler burada görünür.
const CLUB = 'Yazılım Kulübü';
if (!(await mustafa.call('GET', '/servers')).some(s => s.name === CLUB)) {
  const KICK = 16, MUTE = 64, VIEW = 256, SEND = 512, MESSAGES = 8192, ANNOUNCE = 16384; // shared/src/roles.rs
  const { id, channels: [general] } = await mustafa.call('POST', '/servers', { name: CLUB });
  const { code } = await mustafa.call('POST', `/servers/${id}/invites`, {});
  for (const u of [yusuf, aziz]) await u.call('POST', `/invites/${code}/accept`);

  const role = (name, color, permissions) => mustafa.call('POST', `/servers/${id}/roles`, { name, color, permissions });
  const design = await role('Tasarım ekibi', '#e067a8', 0);
  const mod = await role('Moderatör', '#3d9be0', KICK | MUTE | MESSAGES | ANNOUNCE);
  await mustafa.call('PUT', `/servers/${id}/members/${yusuf.id}/roles/${mod.id}`);
  await mustafa.call('PUT', `/servers/${id}/members/${aziz.id}/roles/${design.id}`);

  const projects = await mustafa.call('POST', `/servers/${id}/categories`, { name: 'Projeler' });
  const channel = (name, kind, extra) => mustafa.call('POST', `/servers/${id}/channels`, { name, kind, ...extra });
  const news = await channel('duyurular', 'announcement', { topic: 'Etkinlikler ve önemli haberler' });
  const rust = await channel('rust', 'text', { category_id: projects.id, topic: 'Rust soruları ve kod paylaşımı' });
  const team = await channel('tasarım', 'text', {
    category_id: projects.id, topic: 'Afiş ve logo çalışmaları', is_private: true,
    overrides: [{ role_id: design.id, allow: VIEW | SEND, deny: 0 }],
  });
  await channel('Sohbet odası', 'voice');

  const say = (u, c, content, extra) => u.call('POST', `/channels/${c.id}/messages`, { content, ...extra });
  const react = (u, m, emoji) => u.call('PUT', `/messages/${m.id}/reactions/${encodeURIComponent(emoji)}`);
  const welcome = await say(mustafa, news, '## Kulübe hoş geldiniz! 🎉\nHer **çarşamba 17.00**’de buluşuyoruz. Sorularınızı #genel kanalına yazabilirsiniz.');
  await mustafa.call('PUT', `/messages/${welcome.id}/pin`);
  await react(yusuf, welcome, '🎉'); await react(aziz, welcome, '🎉');
  await say(yusuf, news, 'Bu hafta Rust’a giriş atölyesi var, bilgisayarınızı getirmeyi unutmayın.');

  const question = await say(aziz, general, 'Çarşambaki atölyeye hiç Rust bilmeyen de gelebilir mi?');
  await react(mustafa, question, '👍');
  await say(mustafa, general, 'Tabii, en baştan başlıyoruz.', { reply_to: question.id });
  const poll = await say(yusuf, general, 'Atölyeden sonra ne yapalım?', { poll: { options: ['Küçük bir oyun yazalım', 'Web sitesi yapalım', 'Soru cevap'] } });
  await mustafa.call('PUT', `/messages/${poll.id}/vote`, { options: [0] });
  await aziz.call('PUT', `/messages/${poll.id}/vote`, { options: [0] });

  await say(aziz, rust, 'İlk programım çalıştı!\n```rust\nfn main() {\n    println!("Merhaba Dediko!");\n}\n```').then(m => react(mustafa, m, '🚀'));
  await say(aziz, team, 'Yeni afiş için iki renk denemesi hazırladım.');
  await say(mustafa, team, 'Harika, çarşamba birlikte bakalım.');
}

// Üçüncü sunucu herkese açık ve Aziz üye değil: Keşfet'ten davetsiz katılmayı göstermek için.
const OPEN = 'Oyun Geliştirme';
if (!(await mustafa.call('GET', '/servers')).some(s => s.name === OPEN)) {
  const server = await mustafa.call('POST', '/servers', { name: OPEN });
  await mustafa.call('PATCH', `/servers/${server.id}`, { is_public: true, description: 'Küçük oyunlar yapıyoruz: fikirler, çizimler ve haftalık oyun gecesi. Herkes katılabilir.' });
  await mustafa.call('POST', `/channels/${server.channels[0].id}/messages`, { content: 'Hoş geldiniz! Bu hafta bir labirent oyunu yapıyoruz.' });
  await mustafa.call('POST', `/channels/${server.channels[0].id}/messages`, { content: '', sticker: 'selam' });
}

const dm = await yusuf.call('POST', '/conversations', { user_id: mustafa.id });
if (!dm.last_message) {
  await yusuf.call('POST', `/channels/${dm.id}/messages`, { content: 'Proje nasıl gidiyor?' });
  await mustafa.call('POST', `/channels/${dm.id}/messages`, { content: 'Üç düzen de hazır, sıra sunumda! 🎉' });
}
console.log(`Hazır: ${accounts.map(a => a.username).join(', ')}. Şifreler demo/hesaplar.json dosyasında.`);
