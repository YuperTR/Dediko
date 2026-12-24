// Sesli oda yetkileri: susturma, odadan çıkarma; atılan, yasaklanan, gruptan çıkarılan odadan düşer.
import { connect, finish, ok, sleep, user, waitEv } from './api.mjs';
const MUTE = 64;
// a: sahip, m: moderatör (Üyeleri sustur), b ve c: düz üye
const a = await user('vm_a'), m = await user('vm_m'), b = await user('vm_b'), c = await user('vm_c');
for (const u of [a, m, b, c]) { await connect(u); u.conn = u.events.find(e => e.type === 'ready').data.conn; }
const srv = (await a.call('POST', '/servers', { name: 'Oda Yetkileri' })).body, S = srv.id;
const voice = (await a.call('POST', `/servers/${S}/channels`, { name: 'Oda', kind: 'voice' })).body.id;
const { code } = (await a.call('POST', `/servers/${S}/invites`, {})).body;
for (const u of [m, b, c]) await u.call('POST', `/invites/${code}/accept`);
const role = (await a.call('POST', `/servers/${S}/roles`, { name: 'Moderatör', permissions: MUTE })).body;
await a.call('PUT', `/servers/${S}/members/${m.id}/roles/${role.id}`);
const join = (u, room) => u.call('POST', `/voice/${room}/join`, { conn: u.conn, mic: true, camera: false });
const member = (s, u) => s.members.find(x => x.user_id === u.id);
for (const u of [a, m, b, c]) await join(u, voice);
ok(await waitEv(a, 'voice_state', s => s.room === voice && s.members.length === 4), 'dört kişi odada');

// Susturma
let r = await b.call('PUT', `/voice/${voice}/members/${c.conn}/silence`, { on: true });
ok(r.status === 403, 'düz üye susturamaz', r);
r = await m.call('PUT', `/voice/${voice}/members/${a.conn}/silence`, { on: true });
ok(r.status === 403, 'moderatör sahibi susturamaz', r);
r = await m.call('PUT', `/voice/${voice}/members/${b.conn}/silence`, { on: true });
ok(r.status === 204, 'moderatör susturur', r);
ok(await waitEv(b, 'voice_state', s => s.room === voice && member(s, b)?.silenced && !member(s, b).mic), 'susturulan kendi durumunu görür');
r = await b.call('PUT', '/voice/media', { conn: b.conn, mic: true, camera: false, screen: false });
ok(r.status === 204, 'durum güncellemesi kabul edilir', r);
r = await a.call('GET', '/voice');
ok(r.body.find(x => x.room === voice).members.some(x => x.user_id === b.id && x.silenced && !x.mic), 'susturulan mikrofonunu açamaz', r.body);
r = await m.call('PUT', `/voice/${voice}/members/${b.conn}/silence`, { on: false });
ok(r.status === 204 && await waitEv(a, 'voice_state', s => s.room === voice && !member(s, b)?.silenced), 'susturma kaldırılır');
r = await m.call('PUT', `/voice/${voice}/members/999999/silence`, { on: true });
ok(r.status === 404, 'odada olmayan susturulamaz', r);

// Kulaklığı kapatma herkese görünür
r = await c.call('PUT', '/voice/media', { conn: c.conn, mic: false, camera: false, screen: false, deafened: true });
ok(r.status === 204 && await waitEv(a, 'voice_state', s => s.room === voice && member(s, c)?.deafened && !member(s, c).mic), 'kulaklığı kapatan görünür');
await c.call('PUT', '/voice/media', { conn: c.conn, mic: true, camera: false, screen: false });
ok(await waitEv(a, 'voice_state', s => s.room === voice && member(s, c) && !member(s, c).deafened), 'kulaklık açılır');

// Odadan çıkarma
c.events.length = 0;
r = await b.call('DELETE', `/voice/${voice}/members/${c.conn}`);
ok(r.status === 403, 'düz üye odadan çıkaramaz', r);
r = await m.call('DELETE', `/voice/${voice}/members/${c.conn}`);
ok(r.status === 204, 'moderatör odadan çıkarır', r);
ok(await waitEv(c, 'voice_state', s => s.room === voice && !member(s, c)), 'çıkarılana haber gider');
ok(await waitEv(a, 'voice_state', s => s.room === voice && s.members.length === 3), 'odadakiler görür');
r = await join(c, voice);
ok(r.status === 200, 'çıkarılan tekrar girebilir', r);

// Atılan ve yasaklanan odadan düşer
c.events.length = 0;
await a.call('DELETE', `/servers/${S}/members/${c.id}`);
ok(await waitEv(c, 'voice_state', s => s.room === voice && !member(s, c)), 'sunucudan atılan odadan düşer');
ok(await waitEv(a, 'voice_state', s => s.room === voice && !member(s, c)), 'odadakiler atılanın gittiğini görür');
b.events.length = 0;
await a.call('PUT', `/servers/${S}/bans/${b.id}`, {});
ok(await waitEv(b, 'voice_state', s => s.room === voice && !member(s, b)), 'yasaklanan odadan düşer');
m.events.length = 0;
await a.call('DELETE', `/servers/${S}/members/${m.id}/roles/${role.id}`);
await m.call('DELETE', `/servers/${S}/members/${m.id}`);
ok(await waitEv(a, 'voice_state', s => s.room === voice && s.members.length === 1), 'sunucudan ayrılan odadan çıkar');

// Grup odası: yalnız grubu yöneten yetkili
const d = await user('vm_d'); await connect(d); d.conn = d.events.find(e => e.type === 'ready').data.conn;
for (const x of [m, d]) { await a.call('PUT', `/friends/${x.id}`); await x.call('PUT', `/friends/${a.id}`); }
const group = (await a.call('POST', '/groups', { name: 'Grup', user_ids: [m.id, d.id] })).body.id;
for (const u of [a, m, d]) await join(u, group);
ok(await waitEv(a, 'voice_state', s => s.room === group && s.members.length === 3), 'grup odasında üç kişi');
r = await m.call('PUT', `/voice/${group}/members/${d.conn}/silence`, { on: true });
ok(r.status === 403, 'grubun düz üyesi susturamaz', r);
r = await a.call('PUT', `/voice/${group}/members/${d.conn}/silence`, { on: true });
ok(r.status === 204, 'grubu yöneten susturur', r);
r = await a.call('PUT', `/voice/${group}/members/${a.conn}/silence`, { on: true });
ok(r.status === 400, 'kendini susturamaz (mikrofonu var)', r);
d.events.length = 0;
await a.call('DELETE', `/groups/${group}/members/${d.id}`);
ok(await waitEv(d, 'voice_state', s => s.room === group && !member(s, d)), 'gruptan çıkarılan odadan düşer');
ok(await waitEv(m, 'voice_state', s => s.room === group && s.members.length === 2), 'gruptakiler görür');

// Silinen sesli kanalın odası kapanır
await join(a, voice);
await a.call('DELETE', `/channels/${voice}`);
await sleep(200);
ok(!(await a.call('GET', '/voice')).body.some(x => x.room === voice), 'silinen kanalın odası kalmaz');
finish();
