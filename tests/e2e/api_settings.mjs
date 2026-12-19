// Bildirim tercihleri, yazıyor ve okundu bilgisi, dil ve hesap silme. API + WebSocket testi.
import { connect, finish, got, ok, ready, sleep, user, waitEv } from './api.mjs';
await ready();
const [a, b, c] = [await user('s_a'), await user('s_b'), await user('s_c')];
for (const u of [a, b, c]) await connect(u);
const status = async (p, want, name) => { const r = await p; ok(r.status === want, `${name} → ${want}`, r); return r.body; };
const set = (u, s) => u.call('PATCH', '/users/me/settings', s);
const say = async (u, where, content) => (await u.call('POST', `/channels/${where}/messages`, { content })).body;
const srv = (await a.call('POST', '/servers', { name: 'Ayar Testi' })).body, S = srv.id, general = srv.channels[0].id;
const { code } = (await a.call('POST', `/servers/${S}/invites`, {})).body;
await b.call('POST', `/invites/${code}/accept`);
await a.call('PUT', `/friends/${b.id}`); await b.call('PUT', `/friends/${a.id}`);
const dm = (await a.call('POST', '/conversations', { user_id: b.id })).body.id;

// Bildirim tercihleri
ok(a.me.settings.notify_level === 'all' && !a.me.settings.show_typing && !a.me.settings.send_read_receipts, 'Varsayılanlar', a.me.settings);
ok((await status(set(a, { notify_level: 'mentions' }), 200, 'Genel tercih')).settings.notify_level === 'mentions', 'Genel tercih kaydedilir');
const mute = (u, id, level) => u.call('PUT', `/notifications/${id}`, { level });
for (const [id, name] of [[S, 'Sunucu'], [general, 'Kanal'], [dm, 'Sohbet']]) await status(mute(b, id, 'none'), 204, name + ' sessize alınır');
ok(await waitEv(b, 'notify_updated', x => x.target_id === dm && x.level === 'none'), 'Diğer sekmelere gider');
ok((await b.call('GET', '/notifications')).body.length === 3 && !(await a.call('GET', '/notifications')).body.length, 'Liste kişiye özel');
await status(mute(b, S, null), 204, 'Ayrı tercih kaldırılır');
ok((await b.call('GET', '/notifications')).body.length === 2, 'Kaldırıldı');
await status(mute(c, general, 'none'), 404, 'Göremediği kanal');
await status(mute(b, general, 'bazen'), 422, 'Geçersiz değer');

// Yazıyor: varsayılan kapalı
const typing = u => u.call('POST', `/channels/${dm}/typing`);
await status(typing(a), 204, 'Ayar kapalıyken yazıyor'); await sleep(200);
ok(!got(b, 'typing'), 'Ayar kapalıyken kimseye gitmez');
await set(a, { show_typing: true }); await typing(a);
ok(await waitEv(b, 'typing', x => x.channel_id === dm && x.user_id === a.id), 'Ayar açıkken karşıya gider');
ok(!got(a, 'typing'), 'Kendine gitmez');
await status(c.call('POST', `/channels/${dm}/typing`), 404, 'Yabancı yazıyor gönderemez');

// Okundu bilgisi: iki taraf da açmalı
const m = await say(a, dm, 'okudun mu?');
const read = (u, id) => u.call('PUT', `/channels/${dm}/read`, { message_id: id });
const reads = async u => (await u.call('GET', `/channels/${dm}/reads`)).body;
await read(b, m.id); await set(b, { send_read_receipts: true }); await read(b, m.id); await sleep(200);
ok(!got(a, 'read_receipt') && !(await reads(a)).length, 'Kendisi kapatmışsa başkasınınkini göremez');
ok(!(await reads(b)).length, 'Karşı taraf kapatmışsa görünmez');
await set(a, { send_read_receipts: true }); await read(b, m.id);
ok(await waitEv(a, 'read_receipt', x => x.channel_id === dm && x.user_id === b.id && x.message_id === m.id), 'İki taraf da açıksa anında gider');
ok((await reads(a)).some(r => r.user_id === b.id && r.message_id === m.id), 'Listede');
ok(!(await a.call('GET', `/channels/${general}/reads`)).body.length, 'Kanallarda okundu bilgisi yok');
await status(c.call('GET', `/channels/${dm}/reads`), 404, 'Yabancı göremez');
await b.call('PUT', `/blocks/${a.id}`); ok(!(await reads(a)).length, 'Engel varken görünmez'); await b.call('DELETE', `/blocks/${a.id}`);

// Dil
const en = await a.raw('GET', `/channels/${crypto.randomUUID()}/messages`, undefined, { 'accept-language': 'en' }).then(r => r.json());
const tr = (await a.call('GET', `/channels/${crypto.randomUUID()}/messages`)).body;
ok(en.message === 'Channel not found.' && tr.message === 'Kanal bulunamadı.', 'Hata mesajı isteğin dilinde', [en, tr]);

// Hesap silme
await say(b, general, 'benden kalan mesaj'); await a.call('PUT', `/friends/${c.id}`); await c.call('PUT', `/friends/${a.id}`); await b.call('PUT', `/friends/${a.id}`); await a.call('PUT', `/friends/${b.id}`);
const g = (await b.call('POST', '/groups', { name: 'Kalan', user_ids: [a.id] })).body.id;
const del = (u, password) => u.call('POST', '/users/me/delete', { password });
await status(del(b, 'yanlis123'), 400, 'Yanlış şifreyle silinmez');
await status(del(a, 'gizli1234'), 409, 'Sunucu sahibi önce sunucusunu silmeli');
let closed = false; b.ws.onclose = () => closed = true;
await status(del(b, 'gizli1234'), 204, 'Hesap silinir');
await sleep(300);
ok(closed, 'Açık bağlantıları kapanır');
await status(b.call('GET', '/users/me'), 401, 'Oturumu kapanır');
ok((await fetch('http://localhost:3000/api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ login: b.name, password: 'gizli1234' }) })).status === 401, 'Yeniden giriş yapılamaz');
ok(got(a, 'member_left', x => x.user_id === b.id) && got(a, 'user_updated', x => x.id === b.id && x.display_name === 'Silinmiş kullanıcı') && got(a, 'relation_removed', x => x.user_id === b.id), 'Diğerleri haber alır');
const left = (await a.call('GET', `/channels/${general}/messages`)).body.find(x => x.content === 'benden kalan mesaj');
ok(left?.author.display_name === 'Silinmiş kullanıcı' && !JSON.stringify(left).includes(b.name), 'Mesaj adsız kalır', left);
ok((await a.call('GET', '/conversations')).body.find(x => x.id === g)?.owner_id === a.id, 'Grup yönetimi devredilir');
await status(a.call('POST', `/channels/${dm}/messages`, { content: 'orada mısın' }), 403, 'Silinen hesaba yazılamaz');
ok(!(await a.call('GET', `/users/search?q=${b.name}`)).body.length, 'Aramada çıkmaz');
finish();
