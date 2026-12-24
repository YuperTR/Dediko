// Sesli odalar: girme, çıkma, kimin içeride olduğu, bağlantı bilgisini iletme.
import { connect, finish, got, ok, sleep, user, waitEv } from './api.mjs';
const a = await user('ra'), b = await user('rb'), c = await user('rc'), d = await user('rd');
for (const u of [a, b, c, d]) { await connect(u); u.conn = u.events.find(e => e.type === 'ready').data.conn; }
const conn = u => u.conn;
const srv = (await a.call('POST', '/servers', { name: 'Ses' })).body;
const text = srv.channels[0].id;
const voice = (await a.call('POST', `/servers/${srv.id}/channels`, { name: 'Sohbet odası', kind: 'voice' })).body.id;
const inv = (await a.call('POST', `/servers/${srv.id}/invites`, {})).body.code;
await b.call('POST', `/invites/${inv}/accept`);
ok(conn(a) > 0 && conn(a) !== conn(b), 'her bağlantının numarası var', [conn(a), conn(b)]);

let r = await a.call('POST', `/voice/${voice}/join`, { conn: conn(a), mic: true, camera: false });
ok(r.status === 200 && r.body.members.length === 1 && r.body.members[0].user_id === a.id, 'A odaya girer', r);
ok(await waitEv(b, 'voice_state', s => s.room === voice && s.members.length === 1), 'sunucudaki B görür');
await sleep(200); ok(!got(c, 'voice_state'), 'sunucuda olmayan C görmez');
r = await c.call('POST', `/voice/${voice}/join`, { conn: conn(c), mic: true, camera: false }); ok(r.status === 404, 'üye olmayan giremez', r.status);
r = await a.call('POST', `/voice/${text}/join`, { conn: conn(a), mic: true, camera: false }); ok(r.status === 400 && r.body.code === 'not_voice', 'yazı kanalı oda değil', r);
r = await b.call('POST', `/voice/${voice}/join`, { conn: conn(a), mic: true, camera: false }); ok(r.status === 400 && r.body.code === 'no_connection', 'başkasının bağlantısıyla girilmez', r);

r = await b.call('POST', `/voice/${voice}/join`, { conn: conn(b), mic: false, camera: true });
ok(r.status === 200 && r.body.members.length === 2, 'B de girer', r);
r = await b.call('GET', '/voice'); ok(r.body.some(x => x.room === voice && x.server_id === srv.id && x.members.length === 2), 'odalar listelenir', r);
ok((await c.call('GET', '/voice')).body.length === 0, 'C hiçbir oda görmez');

r = await b.call('POST', '/voice/signal', { conn: conn(b), to: conn(a), signal: { kind: 'offer', sdp: 'teklif' } });
ok(r.status === 204, 'bağlantı bilgisi gönderilir', r);
ok(await waitEv(a, 'voice_signal', s => s.room === voice && s.from === conn(b) && s.signal.sdp === 'teklif'), 'A alır');
r = await b.call('POST', '/voice/signal', { conn: conn(b), to: conn(c), signal: { kind: 'offer', sdp: 'x' } });
ok(r.status === 400 && r.body.code === 'not_in_room', 'odada olmayana gitmez', r);

r = await b.call('PUT', '/voice/media', { conn: conn(b), mic: true, camera: false, screen: true });
ok(r.status === 204 && await waitEv(a, 'voice_state', s => s.members.some(m => m.user_id === b.id && m.screen && m.mic && !m.camera)), 'ekran paylaşımı odadakilere görünür');

// Grup sohbetinin odası
for (const [x, y] of [[a, c], [a, d]]) { await x.call('PUT', `/friends/${y.id}`); await y.call('PUT', `/friends/${x.id}`); }
const group = (await a.call('POST', '/groups', { name: 'Grup', user_ids: [c.id, d.id] })).body.id;
r = await c.call('POST', `/voice/${group}/join`, { conn: conn(c), mic: true, camera: false });
ok(r.status === 200, 'grupta oda açılır', r);
ok(await waitEv(d, 'voice_state', s => s.room === group && s.server_id === null), 'grubun üyesi görür');
const dm = (await a.call('POST', '/conversations', { user_id: c.id })).body.id;
r = await a.call('POST', `/voice/${dm}/join`, { conn: conn(a), mic: true, camera: false }); ok(r.status === 400 && r.body.code === 'not_voice', 'birebir sohbette oda yok (orada arama var)', r);

r = await a.call('POST', `/voice/${group}/join`, { conn: conn(a), mic: true, camera: false });
ok(r.status === 200 && await waitEv(b, 'voice_state', s => s.room === voice && s.members.length === 1), 'başka odaya geçen eskisinden çıkar');

// Bağlantı kopunca odadan çıkılır
b.events.length = 0; c.ws.close();
ok(await waitEv(d, 'voice_state', s => s.room === group && !s.members.some(m => m.user_id === c.id)), 'bağlantısı kopan odadan çıkar');
r = await b.call('POST', '/voice/leave', { conn: conn(b), mic: true, camera: false, screen: false });
ok(r.status === 204 && await waitEv(a, 'voice_state', s => s.room === voice && s.members.length === 0), 'çıkınca oda boşalır');
ok(!(await a.call('GET', '/voice')).body.some(x => x.room === voice), 'boş oda listede yok');
finish();
