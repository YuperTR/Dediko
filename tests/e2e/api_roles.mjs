// Roller, kanal izinleri, özel kanallar ve moderasyon. API + WebSocket testi.
import { connect, finish, got, ok, ready, sleep, user, waitEv } from './api.mjs';
await ready();
const P = { admin: 1, server: 2, roles: 4, channels: 8, kick: 16, ban: 32, mute: 64, invite: 128, view: 256, send: 512, files: 1024, react: 2048, everyone: 4096, messages: 8192, announce: 16384 };
// a: sahip, m: moderatör, b ve c: düz üye
const a = await user('r_a'), m = await user('r_m'), b = await user('r_b'), c = await user('r_c');
for (const u of [a, m, b, c]) await connect(u);
const srv = (await a.call('POST', '/servers', { name: 'Rol Testi' })).body, S = srv.id;
const { code } = (await a.call('POST', `/servers/${S}/invites`, {})).body;
for (const u of [m, b, c]) await u.call('POST', `/invites/${code}/accept`);
const general = srv.channels[0].id;
const say = (u, where, content, extra = {}) => u.call('POST', `/channels/${where}/messages`, { content, ...extra });
const detail = async u => (await u.call('GET', `/servers/${S}`)).body;
const sees = async (u, ch) => (await detail(u)).channels.some(x => x.id === ch);
const status = async (p, want, name) => { const r = await p; ok(r.status === want, `${name} → ${want}`, r); return r.body; };
const mkRole = (u, body) => u.call('POST', `/servers/${S}/roles`, body);
const give = (u, who, role, method = 'PUT') => u.call(method, `/servers/${S}/members/${who.id}/roles/${role}`);

// Rol oluşturma
ok(srv.roles.length === 1 && srv.roles[0].id === S && srv.roles[0].name === 'herkes', 'Yeni sunucuda @herkes rolü var', srv.roles);
const mod = await status(mkRole(a, { name: ' Takım   Lideri ', color: '#E8A33D', permissions: P.kick | P.ban | P.mute | P.messages | P.roles | P.invite | P.channels }), 201, 'Sahip rol oluşturur');
ok(mod.name === 'Takım Lideri' && mod.color === '#e8a33d' && mod.position === 1, 'Ad ve renk düzenlenir', mod);
ok(await waitEv(b, 'roles_updated', d => d.roles.some(r => r.id === mod.id)), 'Roller herkese anında gider');
await status(mkRole(b, { name: 'x1' }), 403, 'İzni olmayan rol oluşturamaz');
await status(mkRole(a, { name: 'takım lideri' }), 409, 'Aynı adlı rol');
await status(mkRole(a, { name: 'Herkes' }), 409, 'Adı "herkes" olan rol');
await status(mkRole(a, { name: '!!!' }), 400, 'Harfsiz ad');
await status(mkRole(a, { name: 'Renkli', color: 'red;background:url(x)' }), 400, 'Geçersiz renk');
await status(mkRole(a, { name: 'Bitli', permissions: 1 << 20 }), 400, 'Bilinmeyen izin');
const team = (await mkRole(a, { name: 'Ekip' })).body;
ok((await detail(a)).roles.map(r => r.name).join() === 'Takım Lideri,Ekip,herkes', 'Yeni rol en alta eklenir', (await detail(a)).roles);

// Rol verme ve sıra kuralı
await status(give(b, b, mod.id), 403, 'Üye kendine rol veremez');
await status(give(a, m, mod.id), 200, 'Sahip M’yi moderatör yapar');
ok(await waitEv(b, 'member_updated', d => d.member.user.id === m.id && d.member.roles.includes(mod.id)), 'Rol değişikliği herkese gider');
await status(give(m, b, team.id), 200, 'Moderatör alttaki rolü verir');
await status(give(m, b, mod.id), 403, 'Moderatör kendi rolünü veremez');
await status(give(m, b, S), 400, '@herkes verilemez');
await status(m.call('PATCH', `/roles/${mod.id}`, { permissions: P.admin }), 403, 'Moderatör kendi rolünü büyütemez');
await status(m.call('PATCH', `/roles/${team.id}`, { permissions: P.admin }), 403, 'Moderatör kendinde olmayan izni veremez');
await status(m.call('PATCH', `/roles/${team.id}`, { name: 'Çekirdek Ekip', color: null }), 200, 'Moderatör alttaki rolü düzenler');
await status(a.call('PATCH', `/roles/${S}`, { name: 'hepsi' }), 400, '@herkes yeniden adlandırılamaz');
await status(a.call('DELETE', `/roles/${S}`), 400, '@herkes silinemez');
await status(m.call('PUT', `/servers/${S}/roles/order`, { role_ids: [team.id, mod.id] }), 403, 'Moderatör kendi üstüne rol taşıyamaz');
await status(a.call('PUT', `/servers/${S}/roles/order`, { role_ids: [team.id] }), 409, 'Eksik sıralama');
let order = await status(a.call('PUT', `/servers/${S}/roles/order`, { role_ids: [team.id, mod.id] }), 200, 'Sahip sırayı değiştirir');
ok(order.map(r => r.id).join() === [team.id, mod.id, S].join(), 'Sıra doğru', order);
await a.call('PUT', `/servers/${S}/roles/order`, { role_ids: [mod.id, team.id] });
const stranger = await user('r_d');
await status(stranger.call('PATCH', `/roles/${team.id}`, { name: 'x1' }), 404, 'Üye olmayan rolü göremez');
await status(give(a, stranger, team.id), 404, 'Üye olmayana rol verilemez');

// Özel kanal: sadece Ekip rolü (B) ve sahip
await status(m.call('POST', `/servers/${S}/channels`, { name: 'kendime-kapali', kind: 'text', is_private: true }), 400, 'Moderatör göremeyeceği kanalı açamaz');
const secret = (await status(a.call('POST', `/servers/${S}/channels`, { name: 'gizli', kind: 'text', is_private: true, overrides: [{ role_id: team.id, allow: P.view, deny: 0 }] }), 201, 'Özel kanal açılır')).id;
await sleep(200);
ok(await sees(b, secret) && !(await sees(c, secret)) && !(await sees(m, secret)), 'Özel kanalı sadece rolü olan görür');
ok(got(b, 'channel_created', d => d.id === secret) && !got(c, 'channel_created', d => d.id === secret), 'Kanal olayı göremeyene gitmez');
const hidden = await status(say(a, secret, 'gizli bilgi @herkes'), 201, 'Özel kanala yazılır');
ok(await waitEv(b, 'message_created', d => d.id === hidden.id), 'Mesaj rolü olana gider'); await sleep(200);
ok(!got(c, 'message_created', d => d.id === hidden.id) && !got(m, 'message_created', d => d.id === hidden.id), 'Mesaj göremeyene gitmez');
await status(c.call('GET', `/channels/${secret}/messages`), 404, 'Göremeyen mesajları okuyamaz');
await status(c.call('PUT', `/messages/${hidden.id}/reactions/👍`), 404, 'Göremeyen tepki veremez');
await status(m.call('PATCH', `/channels/${secret}`, { name: 'acik' }), 404, 'Göremeyen moderatör kanalı yönetemez');
ok(!(await c.call('GET', '/unread')).body.some(u => u.channel_id === secret) && (await b.call('GET', '/unread')).body.some(u => u.channel_id === secret), 'Gizli kanalın okunmamışı sızmaz');
const file = (await a.upload('gizli.txt', 'text/plain', 'sır')).body; await say(a, secret, 'dosya', { attachments: [file.id] });
ok((await c.raw('GET', `/attachments/${file.id}`)).status === 404 && (await b.raw('GET', `/attachments/${file.id}`)).status === 200, 'Gizli kanalın dosyası sızmaz');
c.events.length = 0; await give(a, c, team.id);
ok(await waitEv(c, 'channels_synced', d => d.channels.some(x => x.id === secret)), 'Rol verilince kanal anında görünür');
c.events.length = 0; await give(a, c, team.id, 'DELETE');
ok(await waitEv(c, 'channels_synced', d => !d.channels.some(x => x.id === secret)), 'Rol alınınca kanal anında kaybolur');

// Kanala özel izinler
await status(a.call('PATCH', `/channels/${general}`, { overrides: [{ role_id: S, allow: 0, deny: P.send }, { role_id: team.id, allow: P.send, deny: 0 }] }), 200, 'Kanalda @herkes yazamaz, Ekip yazar');
await status(say(c, general, 'olmaz'), 403, 'Rolsüz üye yazamaz');
await status(say(b, general, 'olur'), 201, 'Ekip üyesi yazar');
await status(m.call('PATCH', `/channels/${general}`, { overrides: [{ role_id: S, allow: P.announce, deny: P.send }] }), 403, 'Kendinde olmayan kanal izni verilemez');
await status(a.call('PATCH', `/channels/${general}`, { overrides: [{ role_id: S, allow: P.send, deny: P.send }] }), 400, 'Çelişkili izin');
await status(a.call('PATCH', `/channels/${general}`, { overrides: [] }), 200, 'Kanal izinleri temizlenir');
await status(say(c, general, 'artık olur'), 201, 'Üye yine yazar');

// Duyuru, @herkes, @rol
const news = (await a.call('POST', `/servers/${S}/channels`, { name: 'duyurular', kind: 'announcement' })).body.id;
await status(say(b, news, 'olmaz'), 403, 'Duyuruya üye yazamaz');
await a.call('PATCH', `/roles/${team.id}`, { permissions: P.announce });
await status(say(b, news, 'olur'), 201, 'Duyuru izni olan yazar');
const ping = await status(say(c, general, 'selam @çekirdek-ekip'), 201, 'Rol anılır');
ok(ping.mention_roles.length === 1 && ping.mention_roles[0].members.includes(b.id), 'Anılan rol üyeleriyle gelir', ping);
ok((await b.call('GET', '/unread')).body.find(u => u.channel_id === general)?.mentions === 1, 'Rolü olan anılmış sayılır');
ok((await m.call('GET', '/unread')).body.find(u => u.channel_id === general)?.mentions === 0, 'Rolü olmayan anılmış sayılmaz');
await a.call('PATCH', `/roles/${S}`, { permissions: P.view | P.send });
const noPing = (await say(c, general, '@herkes @çekirdek-ekip')).body;
ok(!noPing.mentions_everyone && noPing.mention_roles.length === 0, 'İzni olmayanın @herkes’i düz yazı kalır', noPing);
await status(c.call('POST', `/servers/${S}/invites`, {}), 403, 'Davet izni olmayan davet oluşturamaz');
await status(c.call('PUT', `/messages/${ping.id}/reactions/👍`), 403, 'Tepki izni olmayan tepki veremez');
const f2 = (await c.upload('a.txt', 'text/plain', 'a')).body;
await status(say(c, general, 'dosya', { attachments: [f2.id] }), 403, 'Dosya izni olmayan dosya gönderemez');
await a.call('PATCH', `/roles/${S}`, { permissions: srv.roles[0].permissions });

// Mesaj yönetimi
await status(b.call('DELETE', `/messages/${ping.id}`), 403, 'Üye başkasının mesajını silemez');
await status(m.call('DELETE', `/messages/${ping.id}`), 204, 'Moderatör siler');

// Susturma ve zaman aşımı
const M = u => `/servers/${S}/members/${u.id}`;
await status(b.call('PUT', M(c) + '/mute', { minutes: 5 }), 403, 'Üye susturamaz');
await status(m.call('PUT', M(a) + '/mute', { minutes: 5 }), 403, 'Sahip susturulamaz');
await status(m.call('PUT', M(m) + '/mute', {}), 400, 'Kendini susturamaz');
await status(m.call('PUT', M(c) + '/mute', { minutes: 0 }), 400, 'Geçersiz süre');
let member = await status(m.call('PUT', M(c) + '/mute', { minutes: 5 }), 200, 'Zaman aşımı');
ok(!member.muted && new Date(member.timeout_until) > Date.now() + 4 * 60e3, 'Bitiş zamanı gelir', member);
await status(say(c, general, 'x'), 403, 'Zaman aşımındaki yazamaz');
await status(c.call('GET', `/channels/${general}/messages`), 200, 'Ama okuyabilir');
await c.call('POST', `/servers/${S}/leave`); await c.call('POST', `/invites/${code}/accept`);
await status(say(c, general, 'x'), 403, 'Çıkıp girmek susturmayı kaldırmaz');
member = await status(m.call('PUT', M(c) + '/mute', {}), 200, 'Süresiz susturma');
ok(member.muted && member.timeout_until === null, 'Süresiz susturma görünür', member);
await status(m.call('DELETE', M(c) + '/mute'), 200, 'Susturma kalkar');
await status(say(c, general, 'döndüm'), 201, 'Yeniden yazar');

// Atma ve yasaklama
await status(b.call('DELETE', M(c)), 403, 'Üye atamaz');
await status(m.call('DELETE', M(a)), 403, 'Sahip atılamaz');
c.events.length = 0; b.events.length = 0;
await status(m.call('DELETE', M(c)), 204, 'Moderatör atar');
ok(await waitEv(c, 'server_removed', d => d.server_id === S) && await waitEv(b, 'member_left', d => d.user_id === c.id), 'Atılana ve diğerlerine haber gider');
await status(c.call('GET', `/servers/${S}`), 404, 'Atılan sunucuyu göremez');
await status(c.call('POST', `/invites/${code}/accept`), 200, 'Atılan davetle dönebilir');
await status(m.call('PUT', `/servers/${S}/bans/${c.id}`, { reason: ' spam ' }), 204, 'Moderatör yasaklar');
await status(c.call('POST', `/invites/${code}/accept`), 403, 'Yasaklanan dönemez');
let bans = await status(m.call('GET', `/servers/${S}/bans`), 200, 'Yasaklılar listesi');
ok(bans.length === 1 && bans[0].user.id === c.id && bans[0].reason === 'spam' && bans[0].banned_by, 'Sebep ve yasaklayan görünür', bans);
await status(b.call('GET', `/servers/${S}/bans`), 403, 'Üye yasaklıları göremez');
await status(m.call('DELETE', `/servers/${S}/bans/${c.id}`), 204, 'Yasak kalkar');
await status(c.call('POST', `/invites/${code}/accept`), 200, 'Yasağı kalkan döner');

// Yönetici
const admin = (await mkRole(a, { name: 'Yönetici', permissions: P.admin })).body;
await give(a, b, admin.id);
await status(b.call('PATCH', `/servers/${S}`, { name: 'Yeni Ad' }), 200, 'Yönetici sunucuyu düzenler');
await status(b.call('GET', `/servers/${S}/invites`), 200, 'Yönetici davetleri görür');
await status(m.call('PUT', M(b) + '/mute', {}), 400, 'Yönetici susturulamaz');
await status(b.call('DELETE', `/servers/${S}`), 403, 'Sunucuyu sadece sahibi siler');
await status(m.call('PATCH', `/servers/${S}`, { name: 'Olmaz' }), 403, 'Moderatör sunucuyu düzenleyemez');

// Rol silme
await status(a.call('DELETE', `/roles/${team.id}`), 204, 'Rol silinir');
const d = (await a.call('GET', `/servers/${S}/members`)).body.find(x => x.user.id === b.id);
ok(!d.roles.includes(team.id) && (await detail(a)).channels.find(x => x.id === secret).overrides.length === 0, 'Silinen rol üyelerden ve kanallardan da gider', d);
finish();
