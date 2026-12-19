// Düzenleme, silme, yanıt, tepki, anma, dosya ve okunmamış sayaçları. API + WebSocket testi.
import { API, PNG, connect, finish, got, ok, ready, sleep, user, waitEv } from './api.mjs';
await ready();
const a = await user('m_a'), b = await user('m_b'), c = await user('m_c');
await connect(a); await connect(b); await connect(c);
const srv = (await a.call('POST', '/servers', { name: 'Mesaj Testi' })).body;
const ch = srv.channels[0].id, other = (await a.call('POST', `/servers/${srv.id}/channels`, { name: 'diger', kind: 'text' })).body.id;
const { code } = (await a.call('POST', `/servers/${srv.id}/invites`, {})).body;
const before = (await a.call('POST', `/channels/${ch}/messages`, { content: 'B katılmadan önce' })).body;
await b.call('POST', `/invites/${code}/accept`);
const say = async (u, content, extra = {}, where = ch) => u.call('POST', `/channels/${where}/messages`, { content, ...extra });
const unread = async (u, where = ch) => (await u.call('GET', '/unread')).body.find(x => x.channel_id === where);

// Okunmamış
ok(await unread(b) === undefined, 'Katılmadan önceki mesajlar okunmamış sayılmaz');
const m1 = (await say(a, 'bir')).body, m2 = (await say(a, `iki @${b.name.toUpperCase()}.`)).body, m3 = (await say(a, 'üç @herkes `@x`')).body;
let u = await unread(b);
ok(u?.count === 3 && u.mentions === 2 && u.first_id === m1.id && u.last_id === m3.id && u.server_id === srv.id, 'B: 3 okunmamış, 2 anma', u);
ok(m2.mentions.length === 1 && m2.mentions[0].id === b.id && m3.mentions_everyone && m2.server_id === srv.id, 'Anmalar çözülür (büyük harf ve nokta önemsiz)', [m2, m3]);
ok(await unread(a) === undefined, 'Yazan için okunmamış yok');
ok((await b.call('PUT', `/channels/${ch}/read`, { message_id: m2.id })).status === 204, 'B ikinciye kadar okur');
ok(await waitEv(b, 'read_updated', d => d.channel_id === ch && d.message_id === m2.id), 'Okundu bilgisi diğer sekmelere gider');
ok(!got(a, 'read_updated', d => d.message_id === m2.id), 'Okundu bilgisi başkasına gitmez');
await b.call('PUT', `/channels/${ch}/read`, { message_id: m1.id });
u = await unread(b); ok(u?.count === 1 && u.first_id === m3.id, 'Okunma durumu geri gitmez', u);
ok((await b.call('PUT', `/channels/${ch}/read`, { message_id: 'ffffffff-ffff-7fff-bfff-ffffffffffff' })).status === 404, 'Uydurma mesaja kadar okunamaz');
ok((await c.call('PUT', `/channels/${ch}/read`, { message_id: m1.id })).status === 404, 'Üye olmayan okundu işaretleyemez');
await say(b, 'ben de yazdım'); ok(await unread(b) === undefined, 'Yazınca kanal okunmuş olur');
const notMember = (await say(a, `@${c.name} burada yok`)).body; ok(notMember.mentions.length === 0, 'Üye olmayan anılamaz', notMember);

// Yanıt
let r = await say(b, 'katılıyorum', { reply_to: m1.id }); const reply = r.body;
ok(r.status === 201 && reply.reply.id === m1.id && reply.reply.author.id === a.id && reply.reply.summary === 'bir', 'Yanıt alıntıyla gelir', r);
ok(reply.mentions.some(x => x.id === a.id), 'Yanıtlanan kişi anılmış sayılır');
ok((await say(b, 'x', { reply_to: m1.id }, other)).status === 400, 'Başka kanaldaki mesaja yanıt yazılamaz');
const secret = (await say(a, '**kalın** ||gizli||')).body;
ok((await say(b, 'y', { reply_to: secret.id })).body.reply.summary === 'kalın ▒▒▒', 'Alıntıda spoiler gizli kalır');

// Düzenleme
r = await a.call('PATCH', `/messages/${m1.id}`, { content: `bir (düzeltildi) @${b.name}` });
ok(r.status === 200 && r.body.edited_at && r.body.mentions.length === 1, 'A düzenler', r);
ok(await waitEv(b, 'message_updated', d => d.id === m1.id && d.content.includes('düzeltildi')), 'B düzenlemeyi anında görür');
r = await b.call('PATCH', `/messages/${reply.id}`, { content: 'katılmıyorum' });
ok(r.body.mentions.some(x => x.id === a.id) && r.body.reply.id === m1.id, 'Düzenlenen yanıt, yanıt kalır', r.body);
ok((await b.call('PATCH', `/messages/${m1.id}`, { content: 'x' })).status === 403, 'Başkasının mesajı düzenlenemez (403)');
ok((await a.call('PATCH', `/messages/${m1.id}`, { content: '  ' })).status === 400, 'Boş düzenleme olmaz');
ok((await c.call('PATCH', `/messages/${m1.id}`, { content: 'x' })).status === 404, 'Üye olmayana 404');

// Tepki
const react = (who, id, e, method = 'PUT') => who.call(method, `/messages/${id}/reactions/${encodeURIComponent(e)}`);
await react(a, m2.id, '👍'); await react(b, m2.id, '👍'); await react(b, m2.id, '👍'); r = await react(b, m2.id, '❤️');
ok(r.body.length === 2 && r.body[0].emoji === '👍' && r.body[0].users.join() === [a.id, b.id].join(), 'Tepkiler sayılır, çift tepki olmaz', r);
ok(await waitEv(a, 'reactions_updated', d => d.message_id === m2.id && d.reactions.length === 2), 'Tepki anında gelir');
r = await react(b, m2.id, '❤️', 'DELETE'); ok(r.body.length === 1, 'Tepki geri alınır', r);
ok((await react(a, m2.id, 'merhaba')).status === 400 && (await react(a, m2.id, '<b>')).status === 400, 'Emoji olmayan tepki reddedilir');
ok((await react(c, m2.id, '👍')).status === 404, 'Üye olmayan tepki veremez');

// Dosya
const img = await a.upload('kedi.png', 'image/png', PNG);
ok(img.status === 201 && img.body.width === 1 && img.body.content_type === 'image/png', 'Resim yüklenir', img);
const html = await a.upload('../sayfa.html', 'text/html', '<script>alert(1)</script>');
ok(html.body.content_type === 'application/octet-stream' && html.body.name === 'sayfa.html', 'HTML sadece indirilebilir', html);
ok((await a.upload('x.png', 'image/png', 'resim değil')).body.content_type === 'application/octet-stream', 'Sahte resim, resim sayılmaz');
ok((await a.upload('x.svg', 'image/svg+xml', '<svg/>')).body.content_type === 'application/octet-stream', 'SVG resim sayılmaz');
ok((await a.upload('bos', 'text/plain', '')).status === 400, 'Boş dosya reddedilir');
ok((await a.upload('buyuk', 'text/plain', Buffer.alloc(25 * 1024 * 1024 + 1))).status === 413, '25 MB üstü reddedilir');
ok((await b.raw('GET', `/attachments/${img.body.id}`)).status === 404, 'Gönderilmemiş dosyayı başkası göremez');
ok((await say(b, 'çaldım', { attachments: [img.body.id] })).status === 400, 'Başkasının dosyası gönderilemez');
r = await say(a, '', { attachments: [html.body.id, img.body.id] }); const files = r.body;
ok(r.status === 201 && files.attachments.map(x => x.name).join() === 'sayfa.html,kedi.png', 'Metinsiz dosya gönderilir, sıra korunur', r);
ok((await say(a, 'tekrar', { attachments: [img.body.id] })).status === 400, 'Aynı dosya iki mesaja eklenemez');
r = await b.raw('GET', `/attachments/${img.body.id}`);
ok(r.status === 200 && r.headers.get('content-type') === 'image/png' && r.headers.get('x-content-type-options') === 'nosniff' && Buffer.from(await r.arrayBuffer()).equals(PNG), 'Üye dosyayı açar');
r = await b.raw('GET', `/attachments/${html.body.id}`);
ok(r.headers.get('content-disposition').startsWith('attachment') && r.headers.get('content-type') === 'application/octet-stream', 'HTML indirme olarak gelir');
r = await b.raw('GET', `/attachments/${img.body.id}`, undefined, { range: 'bytes=0-3' }); ok(r.status === 206, 'Parça parça okunabilir (video için)', r.status);
ok((await c.raw('GET', `/attachments/${img.body.id}`)).status === 404 && (await fetch(`${API}/attachments/${img.body.id}`)).status === 401, 'Üye olmayan ve oturumsuz kişi dosyayı göremez');
ok((await fetch(`${API}/../uploads/files/${img.body.id}`)).status === 404, 'Dosyalar herkese açık klasörde değil');
ok((await say(b, 'z', { reply_to: files.id })).body.reply.summary === '📎 sayfa.html', 'Dosyalı mesajın alıntısı');
ok((await a.call('DELETE', `/attachments/${img.body.id}`)).status === 404, 'Gönderilmiş dosya ayrıca silinemez');

// Silme
const mine = (await say(b, 'silinecek')).body; await say(a, 'sonraki', { reply_to: mine.id });
ok((await b.call('DELETE', `/messages/${m1.id}`)).status === 403, 'Üye başkasının mesajını silemez (403)');
ok((await a.call('DELETE', `/messages/${mine.id}`)).status === 204, 'Sunucu sahibi üyenin mesajını siler');
ok(await waitEv(b, 'message_deleted', d => d.message_id === mine.id && d.channel_id === ch), 'Silme anında gelir');
const list = (await b.call('GET', `/channels/${ch}/messages`)).body;
ok(!list.some(x => x.id === mine.id) && list.at(-1).reply.id === mine.id && list.at(-1).reply.author === null, 'Silinen mesaj listede yok, yanıtta "silinmiş"', list.at(-1));
await a.call('DELETE', `/messages/${files.id}`);
ok((await a.raw('GET', `/attachments/${img.body.id}`)).status === 404, 'Mesajla birlikte dosyası da silinir');
ok((await a.call('PATCH', `/messages/${files.id}`, { content: 'x' })).status === 404 && (await react(a, files.id, '👍')).status === 404, 'Silinen mesaja işlem yapılamaz');
u = await unread(b); const wait = (await say(a, 'geri alınacak')).body;
const count = (await unread(b)).count; await a.call('DELETE', `/messages/${wait.id}`);
ok(((await unread(b))?.count ?? 0) === count - 1, 'Silinen mesaj okunmamış sayılmaz');

// DM
const dm = (await a.call('POST', '/conversations', { user_id: b.id })).body.id;
const d1 = (await say(a, 'ilk', {}, dm)).body, d2 = (await say(a, 'son', {}, dm)).body;
ok((await unread(b, dm))?.count === 2 && (await unread(b, dm)).server_id === null && d1.server_id === null, 'DM okunmamışları');
ok((await b.call('DELETE', `/messages/${d1.id}`)).status === 403, 'DM\'de karşının mesajı silinemez');
b.events.length = 0; await a.call('DELETE', `/messages/${d2.id}`);
ok(await waitEv(b, 'conversation_updated', d => d.id === dm && d.last_message.id === d1.id), 'DM listesinde önceki mesaj son mesaj olur');
ok((await react(b, d1.id, '😂')).status === 200, 'DM\'de tepki');
ok((await c.call('DELETE', `/messages/${d1.id}`)).status === 404 && (await react(c, d1.id, '👍')).status === 404, 'Dışarıdan biri DM mesajına erişemez');
await b.call('PUT', `/blocks/${a.id}`);
ok((await a.call('PATCH', `/messages/${d1.id}`, { content: 'kötü söz' })).status === 403 && (await react(a, d1.id, '👎')).status === 403, 'Engellenen kişi düzenleyemez, tepki veremez');
ok((await a.call('DELETE', `/messages/${d1.id}`)).status === 204, 'Engellenen kişi kendi mesajını silebilir');
await sleep(200); ok(!c.events.some(e => e.type.startsWith('message') || e.type === 'reactions_updated'), 'C hiçbir mesaj olayı almadı');
for (const x of [a, b, c]) x.ws.close();
finish();
