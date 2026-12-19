// Arama sinyalleri: kime gider, kim gönderemez.
import { connect, finish, got, ok, sleep, user, waitEv } from './api.mjs';
const a = await user('sa'), b = await user('sb'), c = await user('sc');
for (const u of [a, b, c]) await connect(u);
for (const [x, y] of [[a, b], [a, c], [b, c]]) { await x.call('PUT', `/friends/${y.id}`); await y.call('PUT', `/friends/${x.id}`); }
const dm = (await a.call('POST', '/conversations', { user_id: b.id })).body.id;
const id = crypto.randomUUID(), client = crypto.randomUUID();
const send = (u, where, signal) => u.call('POST', `/calls/${where}`, { call_id: id, client, signal });
let r = await send(a, dm, { kind: 'invite', video: true });
ok(r.status === 204, 'arama gönderilir', r);
ok(await waitEv(b, 'call', d => d.from === a.id && d.conversation_id === dm && d.message.signal.kind === 'invite' && d.message.signal.video), 'B aramayı alır');
ok(await waitEv(a, 'call', d => d.message.call_id === id), 'A’nın diğer sekmeleri de görür');
await sleep(300); ok(!got(c, 'call'), 'C görmez');
r = await send(c, dm, { kind: 'end' }); ok(r.status === 404, 'sohbette olmayan gönderemez', r);
r = await send(b, dm, { kind: 'offer', sdp: 'x'.repeat(70000) }); ok(r.status === 400, 'çok büyük bilgi reddedilir', r.status);
const group = (await a.call('POST', '/groups', { name: 'Üçlü', user_ids: [b.id, c.id] })).body;
r = await send(a, group.id, { kind: 'invite', video: false }); ok(r.status === 400 && r.body.code === 'not_direct', 'grupta arama yok', r);
await b.call('PUT', `/blocks/${a.id}`);
r = await send(a, dm, { kind: 'invite', video: false }); ok(r.status === 403, 'engellenen arayamaz', r);
r = await send(a, dm, { kind: 'end' }); ok(r.status === 204, 'ama açık aramayı kapatabilir', r);
finish();
