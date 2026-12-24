//! Sesli odalar: sesli kanallar ve grup sohbetleri. Kimin hangi odada olduğu bellekte
//! (`Hub`) tutulur; bağlantı kopunca kişi odadan çıkar. Ses ve görüntü tarayıcılar
//! arasında doğrudan akar, sunucu sadece bağlantı bilgilerini iletir.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use shared::{ChannelKind, Perm, ServerEvent, VOICE_ROOM_MAX, VoiceJoin, VoiceMedia, VoiceMember, VoiceRoom, VoiceSignal, VoiceSilence, t, ts};
use uuid::Uuid;

use super::{messages::Place, place_for_user};
use crate::{
    AppState,
    auth::AuthUser,
    error::{AppError, AppResult},
};

/// Odanın yeri ve sunucusu. Sadece sesli kanallar ve grup sohbetleri oda olabilir.
async fn room_place(state: &AppState, room: Uuid, user: Uuid) -> AppResult<(Place, Option<Uuid>)> {
    let place = place_for_user(state, room, user).await?;
    let server_id = match &place {
        Place::Channel(c, _) if c.kind == ChannelKind::Voice => Some(c.server_id),
        Place::Conversation(_, _, true) => None,
        _ => return Err(AppError::bad_request("not_voice", ts!("Burası sesli oda değil.", "This isn't a voice room."))),
    };
    Ok((place, server_id))
}

/// Odanın son halini odayı görenlere gönderir (boşaldıysa boş liste).
async fn announce(state: &AppState, room: Uuid, user: Uuid) {
    let Ok((place, server_id)) = room_place(state, room, user).await else { return };
    let event = state.hub.voice_room(room).unwrap_or(VoiceRoom { room, server_id, members: vec![] });
    place.broadcast(state, &ServerEvent::VoiceState(event)).await;
}

fn require_conn(state: &AppState, user: Uuid, conn: u64) -> AppResult<()> {
    if state.hub.owns(user, conn) {
        Ok(())
    } else {
        Err(AppError::bad_request("no_connection", ts!("Bağlantı kopmuş; sayfayı yenile.", "Connection lost; reload the page.")))
    }
}

/// `GET /api/voice`: görebildiğim dolu odalar.
pub async fn rooms(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<VoiceRoom>>> {
    let mut out = vec![];
    for room in state.hub.voice_rooms() {
        if room_place(&state, room.room, auth.user.id).await.is_ok() {
            out.push(room);
        }
    }
    Ok(Json(out))
}

/// `POST /api/voice/{room}/join`: odaya katılır (başka odadaysa oradan çıkar).
pub async fn join(State(state): State<AppState>, auth: AuthUser, Path(room): Path<Uuid>, Json(req): Json<VoiceJoin>) -> AppResult<Json<VoiceRoom>> {
    let me = auth.user.id;
    require_conn(&state, me, req.conn)?;
    let (_, server_id) = room_place(&state, room, me).await?;
    let member = VoiceMember { conn: req.conn, user_id: me, mic: req.mic, camera: req.camera, screen: false, deafened: false, silenced: false };
    let left = state.hub.voice_join(room, server_id, member, VOICE_ROOM_MAX).map_err(|_| {
        AppError::bad_request("room_full", t!("Oda dolu: en fazla {VOICE_ROOM_MAX} kişi.", "The room is full: at most {VOICE_ROOM_MAX} people."))
    })?;
    for other in left {
        announce(&state, other, me).await;
    }
    announce(&state, room, me).await;
    Ok(Json(state.hub.voice_room(room).unwrap_or(VoiceRoom { room, server_id, members: vec![] })))
}

/// `POST /api/voice/leave`
pub async fn leave(State(state): State<AppState>, auth: AuthUser, Json(req): Json<VoiceMedia>) -> AppResult<StatusCode> {
    require_conn(&state, auth.user.id, req.conn)?;
    if let Some(room) = state.hub.voice_leave(req.conn) {
        announce(&state, room, auth.user.id).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/voice/media`: mikrofon, kamera, ekran durumu.
pub async fn media(State(state): State<AppState>, auth: AuthUser, Json(req): Json<VoiceMedia>) -> AppResult<StatusCode> {
    require_conn(&state, auth.user.id, req.conn)?;
    if let Some(room) = state.hub.voice_media(req.conn, req.mic, req.camera, req.screen, req.deafened) {
        announce(&state, room, auth.user.id).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/voice/signal`: aynı odadaki bir kişiye bağlantı bilgisi iletir.
pub async fn signal(State(state): State<AppState>, auth: AuthUser, Json(req): Json<VoiceSignal>) -> AppResult<StatusCode> {
    require_conn(&state, auth.user.id, req.conn)?;
    if req.signal.is_too_big() {
        return Err(AppError::bad_request("signal_too_big", ts!("Arama bilgisi çok büyük.", "The call data is too large.")));
    }
    let not_here = || AppError::bad_request("not_in_room", ts!("Bu kişi odada değil.", "That person isn't in the room."));
    let (room, _) = state.hub.voice_room_of(req.conn).ok_or_else(not_here)?;
    let (to_room, to) = state.hub.voice_room_of(req.to).ok_or_else(not_here)?;
    if room != to_room {
        return Err(not_here());
    }
    state.hub.send_to_conn(to.user_id, to.conn, &ServerEvent::VoiceSignal { room, from: req.conn, signal: req.signal });
    Ok(StatusCode::NO_CONTENT)
}

/// Odanın son hali, odada kalan birinin gözünden yayınlanır (çıkarılan artık göremez).
/// Kimse kalmadıysa sunucunun bütün üyelerine ya da grubun kişilerine boş oda gider.
async fn announce_after(state: &AppState, room: Uuid, server: Option<Uuid>) {
    match state.hub.voice_room(room).and_then(|r| r.members.first().map(|m| m.user_id)) {
        Some(viewer) => announce(state, room, viewer).await,
        None => {
            let event = ServerEvent::VoiceState(VoiceRoom { room, server_id: server, members: vec![] });
            match server {
                Some(s) => state.hub.send_to_server(&state.db, s, &event).await,
                None => {
                    if let Ok(members) = crate::db::social::conversation_member_ids(&state.db, room).await {
                        state.hub.send_to(&members, &event);
                    }
                }
            }
        }
    }
}

/// Kişiyi seçilen odalardan çıkarır ve haber verir; kendisine de (sekmesi odayı kapatsın).
pub async fn evict(state: &AppState, user: Uuid, pick: impl Fn(Uuid, Option<Uuid>) -> bool) {
    for (room, server, _) in state.hub.voice_evict(user, pick) {
        announce_after(state, room, server).await;
        let left = state.hub.voice_room(room).unwrap_or(VoiceRoom { room, server_id: server, members: vec![] });
        state.hub.send_to_user(user, &ServerEvent::VoiceState(left));
    }
}

/// Sunucudan atılan, yasaklanan ya da ayrılan kişi sunucunun odalarından çıkar.
pub async fn left_server(state: &AppState, server: Uuid, user: Uuid) {
    evict(state, user, |_, s| s == Some(server)).await;
}

/// Gruptan çıkarılan ya da ayrılan kişi grubun odasından çıkar.
pub async fn left_group(state: &AppState, group: Uuid, user: Uuid) {
    evict(state, user, |room, _| room == group).await;
}

/// Sunucu silindi: odaları kapanır (içindekiler `ServerRemoved` ile odadan çıkar).
pub fn server_deleted(state: &AppState, server: Uuid) {
    state.hub.voice_close_server(server);
}

/// Sesli kanal silindi: odası kapanır (içindekiler `ChannelDeleted` ile odadan çıkar).
pub fn room_deleted(state: &AppState, room: Uuid) {
    state.hub.voice_close_room(room);
}

/// Odadaki birine yetkili işlemi yapılabilir mi? Dönen: hedef kişi.
async fn moderate(state: &AppState, room: Uuid, actor: Uuid, conn: u64) -> AppResult<VoiceMember> {
    let target = state
        .hub
        .voice_room(room)
        .and_then(|r| r.members.into_iter().find(|m| m.conn == conn))
        .ok_or_else(|| AppError::not_found(ts!("Bu kişi odada değil.", "That person isn't in the room.")))?;
    match room_place(state, room, actor).await? {
        (Place::Channel(c, _), _) => {
            super::moderation::check_target(state, c.server_id, actor, target.user_id, Perm::MuteMembers).await?;
        }
        (Place::Conversation(..), _) => {
            let owner = crate::db::social::conversation_info(&state.db, room).await?.map(|(_, o)| o);
            if owner != Some(actor) {
                return Err(AppError::forbidden(ts!("Bunu sadece grubu yöneten kişi yapabilir.", "Only the group owner can do that.")));
            }
            if target.user_id == actor {
                return Err(AppError::bad_request("self", ts!("Bunu kendine yapamazsın.", "You can't do that to yourself.")));
            }
        }
    }
    Ok(target)
}

/// `PUT /api/voice/{room}/members/{conn}/silence`: odada susturur ya da açar.
pub async fn silence(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((room, conn)): Path<(Uuid, u64)>,
    Json(req): Json<VoiceSilence>,
) -> AppResult<StatusCode> {
    moderate(&state, room, auth.user.id, conn).await?;
    state.hub.voice_silence(room, conn, req.on);
    announce(&state, room, auth.user.id).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /api/voice/{room}/members/{conn}`: odadan çıkarır (tekrar girebilir).
pub async fn disconnect(State(state): State<AppState>, auth: AuthUser, Path((room, conn)): Path<(Uuid, u64)>) -> AppResult<StatusCode> {
    let target = moderate(&state, room, auth.user.id, conn).await?;
    let (_, server) = room_place(&state, room, auth.user.id).await?;
    state.hub.voice_leave(conn);
    announce_after(&state, room, server).await;
    let left = state.hub.voice_room(room).unwrap_or(VoiceRoom { room, server_id: server, members: vec![] });
    state.hub.send_to_conn(target.user_id, conn, &ServerEvent::VoiceState(left));
    Ok(StatusCode::NO_CONTENT)
}

/// WebSocket kapandı: odadaysa çıkar.
pub async fn disconnected(state: &AppState, user: Uuid, conn: u64) {
    if let Some(room) = state.hub.voice_leave(conn) {
        announce(state, room, user).await;
    }
}
