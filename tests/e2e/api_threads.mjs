// Yanıt dizileri: yazma, sayım, canlı olaylar, silme, izinler, okunmamışlar. Kanalda ve sohbette.
import { user, connect, waitEv, got, ok, finish, ready, sleep, PNG } from './api.mjs';
await ready();
const a = await user('diza'), b = await user('dizb'), c = await user('dizc');
const s = (await a.call('POST', '/servers', { name: 'Dizi Testi' })).body;
const inv = (await a.call('POST', `/servers/${s.id ?? s.server.id}/invites`, {})).body;
await b.call('POST', `/invites/${inv.code}/accept`);
const sid = s.id ?? s.server.id, detail = (await a.call('GET', `/servers/${sid}`)).body, ch = detail.channels.find(x => x.kind === 'text').id;
await Promise.all([connect(a), connect(b), connect(c)]);
const say = (u, content, extra = {}, where = ch) => u.call('POST', `/channels/${where}/messages`, { content, ...extra });
const list = async (u, q = '', where = ch) => (await u.call('GET', `/channels/${where}/messages${q}`)).body;
const unread = async (u, where = ch) => (await u.call('GET', '/unread')).body.find(x => x.channel_id === where)?.count ?? 0;

const root = (await say(a, 'Sunum ne zaman?')).body, other = (await say(a, 'başka konu')).body;
const before = await unread(b);
let r = await say(b, 'Cuma günü', { thread: root.id }); const r1 = r.body;
ok(r.status === 201 && r1.thread_id === root.id && r1.channel_id === ch, 'Diziye yanıt yazılır', r);
ok(await waitEv(a, 'message_created', m => m.id === r1.id && m.thread_id === root.id), 'Yanıt canlı gelir');
ok(await waitEv(a, 'thread_updated', e => e.message_id === root.id && e.thread.count === 1 && e.thread.people[0].id === b.id), 'Dizi özeti canlı güncellenir');
const r2 = (await say(a, 'Saat kaçta?', { thread: root.id, reply_to: r1.id })).body;
ok(r2.reply?.id === r1.id, 'Dizide bir yanıta yanıt verilir');
let main = await list(b);
ok(!main.some(m => m.id === r1.id) && main.find(m => m.id === root.id).thread.count === 2 && main.find(m => m.id === root.id).thread.last_id === r2.id && !main.find(m => m.id === other.id).thread, 'Kanalda sadece kök ve özeti görünür');
let t = await list(b, `?thread=${root.id}`);
ok(t.map(m => m.id).join() === [root.id, r1.id, r2.id].join(), 'Dizi: önce kök, sonra yanıtlar', t);
t = await list(b, `?thread=${root.id}&around=${r1.id}`); ok(t.length === 3 && t[0].id === root.id, 'Bir yanıtın çevresi');
t = await list(b, `?thread=${root.id}&limit=1`); ok(t.length === 1 && t[0].id === r2.id && (await list(b, `?thread=${root.id}&before=${r2.id}&limit=1`))[0].id === r1.id, 'Dizide sayfalama');
await say(a, 'okunmamış artmasın', { thread: root.id }); ok(await unread(b) === before, 'Dizi yanıtı kanalın okunmamışını artırmaz');
ok((await b.call('PUT', `/channels/${ch}/read`, { message_id: r2.id })).status === 404, 'Kanal, dizi yanıtıyla okunmuş sayılmaz');

ok((await say(b, 'x', { thread: r1.id })).status === 404, 'Dizinin içinde dizi açılmaz');
ok((await say(b, 'x', { reply_to: r1.id })).status === 400 && (await say(b, 'x', { thread: root.id, reply_to: other.id })).status === 400, 'Alıntı başka diziden olamaz');
ok((await say(b, 'x', { thread: root.id, reply_to: root.id })).status === 201, 'Dizinin kökü alıntılanabilir');
ok((await say(c, 'x', { thread: root.id })).status === 404 && (await c.call('GET', `/channels/${ch}/messages?thread=${root.id}`)).status === 404, 'Üye olmayan göremez, yazamaz');
const ch2 = (await a.call('POST', `/servers/${sid}/channels`, { name: 'ikinci', kind: 'text', category_id: null })).body.id;
ok((await say(a, 'x', { thread: root.id }, ch2)).status === 404 && (await a.call('GET', `/channels/${ch2}/messages?thread=${root.id}`)).status === 404, 'Dizi başka kanaldan açılmaz');
const file = (await b.upload('a.png', 'image/png', PNG)).body;
ok((await say(b, '', { thread: root.id, attachments: [file.id] })).body.attachments.length === 1, 'Dizide dosya');
ok((await b.call('GET', '/search?q=' + encodeURIComponent('Cuma') + `&place=${ch}`)).body[0]?.thread_id === root.id, 'Arama dizi yanıtını dizisiyle bulur');

const now = (await list(b)).find(m => m.id === root.id).thread.count;
await b.call('DELETE', `/messages/${r1.id}`);
ok(await waitEv(a, 'message_deleted', e => e.message_id === r1.id) && await waitEv(a, 'thread_updated', e => e.thread?.count === now - 1), 'Yanıt silinince sayı düşer');
a.events.length = 0; await a.call('DELETE', `/messages/${root.id}`);
ok(await waitEv(a, 'message_updated', m => m.id === root.id && m.deleted && m.content === '' && m.thread.count === now - 1) && !got(a, 'message_deleted', () => true), 'Yanıtı olan kök silinince yeri durur, metni kalkar');
ok((await list(b)).find(m => m.id === root.id)?.deleted === true && (await list(b, `?thread=${root.id}`))[0].deleted, 'Silinmiş kök listede işaretli');
ok((await say(b, 'devam', { thread: root.id })).status === 201 && (await b.call('PUT', `/messages/${root.id}/reactions/${encodeURIComponent('👍')}`)).status === 404, 'Dizi sürer, silinen köke tepki verilemez');
a.events.length = 0; for (const m of (await list(a, `?thread=${root.id}`)).slice(1)) await a.call('DELETE', `/messages/${m.id}`);
ok(await waitEv(a, 'message_deleted', e => e.message_id === root.id) && !(await list(a)).some(m => m.id === root.id), 'Son yanıt da silinince kökün yeri kalkar');
ok((await a.call('GET', `/channels/${ch}/messages?thread=${root.id}`)).status === 404, 'Biten dizi açılmaz');

await a.call('PUT', `/friends/${b.id}`); await b.call('PUT', `/friends/${a.id}`);
const dm = (await a.call('POST', '/conversations', { user_id: b.id })).body.id, d1 = (await say(a, 'selam', {}, dm)).body;
ok((await say(b, 'dizide', { thread: d1.id }, dm)).status === 201 && (await list(a, `?thread=${d1.id}`, dm)).length === 2, 'Birebir sohbette dizi');
ok((await a.call('GET', '/conversations')).body.find(x => x.id === dm).last_message.id === d1.id && await unread(a, dm) === 0, 'Sohbet listesinde son mesaj değişmez');
await a.call('PUT', `/blocks/${b.id}`); ok((await say(b, 'x', { thread: d1.id }, dm)).status === 403, 'Engellenen diziye de yazamaz');
finish();
