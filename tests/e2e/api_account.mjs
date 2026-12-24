// Hesap güvenliği: şifre değiştirme, açık oturumlar, giriş denemesi sınırı, yöneticinin şifre sıfırlaması.
import { API, user, ok, finish, ready, connect, sleep } from './api.mjs';
await ready();
const json = { 'content-type': 'application/json' };
// Ayrı bir cihazdan giriş: kendi çerezi olan bir oturum.
async function login(name, password, ua = 'Mozilla/5.0 (X11; Linux x86_64) Gecko/20100101 Firefox/140.0') {
  const r = await fetch(API + '/auth/login', { method: 'POST', headers: { ...json, 'user-agent': ua }, body: JSON.stringify({ login: name, password }) });
  const cookie = r.headers.get('set-cookie')?.split(';')[0];
  const call = async (method, path, b) => { const res = await fetch(API + path, { method, headers: { cookie, ...json }, body: b && JSON.stringify(b) }); const t = await res.text(); let j; try { j = JSON.parse(t); } catch { j = t; } return { status: res.status, body: j }; };
  return { status: r.status, body: r.status === 200 ? null : await r.json(), cookie, call };
}
async function admin() {
  const body = JSON.stringify({ username: 'yonetici', email: 'yonetici@ornek.com', password: 'gizli1234' });
  const r = await fetch(API + '/auth/register', { method: 'POST', headers: json, body });
  return r.status === 409 ? login('yonetici', 'gizli1234') : login('yonetici', 'gizli1234');
}

// Şifre değiştirme
const a = await user('hsa');
let r = await a.call('PUT', '/users/me/password', { current: 'yanlis1234', new: 'yenisifre1' });
ok(r.status === 400 && r.body.code === 'wrong_password', 'yanlış şimdiki şifre reddedilir', r);
r = await a.call('PUT', '/users/me/password', { current: 'gizli1234', new: 'kisa' });
ok(r.status === 400 && r.body.code === 'invalid_password', 'kısa yeni şifre reddedilir', r);
const phone = await login(a.name, 'gizli1234', 'Mozilla/5.0 (Linux; Android 14) Chrome/140.0 Mobile Safari/537.36');
const phoneWs = new WebSocket(API.replace('http', 'ws') + '/ws', { headers: { cookie: phone.cookie } });
let phoneClosed = false; phoneWs.onclose = () => { phoneClosed = true; };
await new Promise(res => { phoneWs.onmessage = res; });
r = await a.call('GET', '/users/me/sessions');
ok(r.status === 200 && r.body.length === 2 && r.body.filter(s => s.current).length === 1 && r.body.some(s => s.device?.includes('Android')), 'iki oturum görünür, biri bu cihaz', r);
r = await a.call('PUT', '/users/me/password', { current: 'gizli1234', new: 'yenisifre1' });
ok(r.status === 204, 'şifre değişir', r);
ok((await phone.call('GET', '/users/me')).status === 401, 'diğer cihazın oturumu kapanır');
for (let i = 0; i < 40 && !phoneClosed; i++) await sleep(50);
ok(phoneClosed, 'diğer cihazın bağlantısı kopar');
ok((await a.call('GET', '/users/me')).status === 200, 'bu cihaz açık kalır');
ok((await login(a.name, 'gizli1234')).status === 401, 'eski şifreyle girilmez');
ok((await login(a.name, 'yenisifre1')).status === 200, 'yeni şifreyle girilir');

// Açık oturumlar
const b = await user('hsb');
const pc = await login(b.name, 'gizli1234'), tab = await login(b.me.email, 'gizli1234');
r = await b.call('GET', '/users/me/sessions'); ok(r.body.length === 3, 'üç oturum', r.body.length);
const pcId = (await pc.call('GET', '/users/me/sessions')).body.find(s => s.current).id;
ok((await a.call('DELETE', `/users/me/sessions/${pcId}`)).status === 404, 'başkasının oturumu kapatılamaz');
ok((await b.call('DELETE', `/users/me/sessions/${pcId}`)).status === 204 && (await pc.call('GET', '/users/me')).status === 401, 'bir cihazdan çıkış yapılır');
ok((await b.call('POST', '/users/me/sessions/others')).status === 204 && (await tab.call('GET', '/users/me')).status === 401, 'diğer bütün cihazlardan çıkış');
r = await b.call('GET', '/users/me/sessions'); ok(r.body.length === 1 && r.body[0].current, 'yalnız bu cihaz kalır', r.body);

// Giriş denemesi sınırı
const c = await user('hsc');
for (let i = 0; i < 3; i++) await login(c.name, 'yanlis' + i);
for (let i = 0; i < 2; i++) await login(c.me.email, 'yanlis' + i);
r = await login(c.name, 'gizli1234');
ok(r.status === 429 && r.body.code === 'too_many_attempts' && r.body.message.includes('dakika'), '5 hatalı denemeden sonra doğru şifre de beklemeye takılır (ad ve e-posta aynı sayılır)', r);
const d = await user('hsd');
for (let i = 0; i < 4; i++) await login(d.name, 'yanlis' + i);
ok((await login(d.name, 'gizli1234')).status === 200, '4 hatadan sonra doğru şifre girer');
ok((await login(d.name, 'yanlis')).status === 401, 'başarılı giriş sayacı sıfırlar');

// Yöneticinin şifre sıfırlaması
const adm = await admin();
r = await b.call('POST', `/admin/users/${c.id}/password`); ok(r.status === 404, 'yönetici olmayan sıfırlayamaz', r.status);
r = await adm.call('POST', `/admin/users/${adm.body?.id ?? (await adm.call('GET', '/users/me')).body.id}/password`); ok(r.status === 400, 'yönetici kendi şifresini buradan sıfırlayamaz', r);
r = await adm.call('POST', `/admin/users/${c.id}/password`);
ok(r.status === 200 && /^[A-Za-z0-9]{12}$/.test(r.body.password), 'geçici şifre verilir', r);
ok((await c.call('GET', '/users/me')).status === 401, 'sıfırlanan kişinin oturumları kapanır');
ok((await login(c.name, r.body.password)).status === 200, 'geçici şifreyle girilir (kilit de kalkar)');
ok((await login(c.name, 'gizli1234')).status === 401, 'eski şifre geçmez');
phoneWs.close();
finish();
