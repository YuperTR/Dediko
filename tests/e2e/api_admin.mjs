// Yönetici paneli: yetki, istatistik, kullanıcı arama, askıya alma, sunucu silme.
// Test sunucusu ADMIN_USERS=yonetici ile açılır (test_server.sh); bu hesap yoksa açılır, varsa girilir.
import { API, user, ok, finish, ready, connect, waitEv, sleep } from './api.mjs';
await ready();
async function admin() {
  const body = JSON.stringify({ username: 'yonetici', email: 'yonetici@ornek.com', password: 'gizli1234' });
  let r = await fetch(API + '/auth/register', { method: 'POST', headers: { 'content-type': 'application/json' }, body });
  if (r.status === 409) r = await fetch(API + '/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ login: 'yonetici', password: 'gizli1234' }) });
  const cookie = r.headers.get('set-cookie').split(';')[0], me = await r.json();
  const call = async (method, path, b) => { const res = await fetch(API + path, { method, headers: { cookie, 'content-type': 'application/json' }, body: b && JSON.stringify(b) }); const t = await res.text(); let j; try { j = JSON.parse(t); } catch { j = t || null; } return { status: res.status, body: j }; };
  return { me, call };
}
const boss = await admin(), a = await user('adma'), b = await user('admb');
ok(boss.me.is_admin === true && !a.me.is_admin, 'Yönetici bilgisi sadece listedeki hesapta', boss.me);
ok((await a.call('GET', '/admin/stats')).status === 404 && (await a.call('GET', '/admin/users')).status === 404 && (await a.call('DELETE', `/admin/servers/${a.id}`)).status === 404, 'Yönetici olmayan uçları görmez (404)');

const before = (await boss.call('GET', '/admin/stats')).body;
const srv = (await a.call('POST', '/servers', { name: 'Silinecek Kulüp' })).body;
await a.call('POST', `/channels/${srv.channels[0].id}/messages`, { content: 'merhaba' });
const after = (await boss.call('GET', '/admin/stats')).body;
ok(after.servers >= before.servers + 1 && after.messages >= before.messages + 1 && after.messages_today >= 1, 'İstatistikler artar', { before, after });
ok(after.daily.length === 14 && after.daily.at(-1).messages >= 1 && after.daily.at(-1).users >= 2, 'Son 14 gün, bugün en sonda', after.daily.at(-1));
ok(after.users >= 3 && after.new_users_week >= 2, 'Kullanıcı sayıları');

let users = (await boss.call('GET', `/admin/users?q=${a.name}`)).body;
ok(users.length === 1 && users[0].id === a.id && users[0].servers === 1 && users[0].messages === 1 && !users[0].suspended, 'Kullanıcı aranır, sayılarıyla', users);
ok((await boss.call('GET', '/admin/users?q=%25')).body.length === 0, '% düz karakter sayılır');
ok((await boss.call('PUT', `/admin/users/${boss.me.id}/suspend`)).status === 400, 'Yönetici kendini askıya alamaz');

await connect(b);
ok((await boss.call('PUT', `/admin/users/${b.id}/suspend`)).status === 204, 'Hesap askıya alınır');
ok((await b.call('GET', '/users/me')).status === 401, 'Askıdaki hesabın oturumu kapanır');
let closed = false; for (let i = 0; i < 40 && !closed; i++) { closed = b.ws?.readyState === 3; await sleep(50); }
ok(closed, 'Açık bağlantısı da kapanır');
let r = await fetch(API + '/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ login: b.name, password: 'gizli1234' }) });
ok(r.status === 403 && (await r.json()).message.includes('askıya'), 'Askıdaki hesap giriş yapamaz');
users = (await boss.call('GET', `/admin/users?q=${b.name}`)).body; ok(users[0].suspended, 'Listede askıda görünür');
ok((await boss.call('GET', '/admin/stats')).body.suspended >= 1, 'İstatistikte askıdakiler');
ok((await boss.call('DELETE', `/admin/users/${b.id}/suspend`)).status === 204, 'Askı kaldırılır');
r = await fetch(API + '/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ login: b.name, password: 'gizli1234' }) });
ok(r.status === 200, 'Sonra tekrar giriş yapabilir');

const list = (await boss.call('GET', '/admin/servers?q=Silinecek')).body;
const row = list.find(s => s.server.id === srv.id);
ok(row && row.owner === a.name && row.members === 1 && row.messages === 1, 'Sunucu listesi: sahibi, üye ve mesaj', row);
await connect(a);
ok((await boss.call('DELETE', `/admin/servers/${srv.id}`)).status === 204, 'Yönetici sunucuyu siler');
ok(await waitEv(a, 'server_removed', d => d.server_id === srv.id), 'Üyelere haber gider');
ok((await a.call('GET', `/servers/${srv.id}`)).status === 404, 'Sunucu gerçekten silindi');
ok((await boss.call('DELETE', `/admin/servers/${srv.id}`)).status === 404, 'Olmayan sunucu 404');
finish();
