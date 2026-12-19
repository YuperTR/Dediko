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

const dm = await ayse.call('POST', '/conversations', { user_id: burak.id });
if (!dm.last_message) {
  await ayse.call('POST', `/channels/${dm.id}/messages`, { content: 'Proje nasıl gidiyor?' });
  await burak.call('POST', `/channels/${dm.id}/messages`, { content: 'DM çalışıyor, sırada düzenler var.' });
}
console.log(`Hazır: ${accounts.map(a => a.username).join(', ')}. Şifreler demo/hesaplar.json dosyasında.`);
