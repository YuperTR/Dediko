//! WebSocket olayları. Sunucu, kullanıcının görebildiği yerlerde olan her
//! değişikliği bu olaylarla bildirir; istemci de yerel verisini günceller.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{CallMessage, CallSignal, VoiceRoom, Category, Channel, Conversation, Me, Member, Message, NotifyLevel, Poll, Presence, PublicUser, Reaction, Relationship, Role, ServerSummary, ThreadSummary};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum ServerEvent {
    /// Bağlantı kuruldu. İstemci, bağlantı koptuğu sürede kaçırdıklarını
    /// tamamlamak için verisini yeniden yükler.
    /// `conn`: bu bağlantının numarası; sesli odalarda kişiyi tanıtır.
    Ready {
        me: Me,
        #[serde(default)]
        conn: u64,
    },

    MessageCreated(Message),
    MessageUpdated(Message),
    MessageDeleted { channel_id: Uuid, message_id: Uuid },
    /// Mesajın altındaki yanıt dizisi değişti. `None`: dizide yanıt kalmadı.
    ThreadUpdated { channel_id: Uuid, message_id: Uuid, thread: Option<ThreadSummary> },
    /// Takip ettiğim ya da anıldığım dizide başkasının yeni yanıtı. Mesajın kendisi
    /// herkese `MessageCreated` ile gider; bu, okunmamış sayısı ve bildirim içindir.
    ThreadActivity(Message),
    /// Mesajın bütün tepkilerinin son hali.
    ReactionsUpdated { channel_id: Uuid, message_id: Uuid, reactions: Vec<Reaction> },
    /// Anketin son hali.
    PollUpdated { channel_id: Uuid, message_id: Uuid, poll: Poll },
    /// Mesajı kaydettim ya da kayıtlardan çıkardım (diğer sekmelerim için).
    BookmarkUpdated { message_id: Uuid, saved: bool },
    /// Bu kullanıcı, kanalı bu mesaja kadar okudu (diğer sekmeleri için).
    ReadUpdated { channel_id: Uuid, thread: Option<Uuid>, message_id: Uuid },

    /// Biri yazıyor. Birkaç saniye içinde yenisi gelmezse yazmayı bırakmıştır.
    Typing { channel_id: Uuid, thread: Option<Uuid>, user_id: Uuid },
    /// Sohbetteki biri bu mesaja kadar okudu (iki taraf da okundu bilgisini açtıysa).
    ReadReceipt { channel_id: Uuid, user_id: Uuid, message_id: Uuid },
    /// Bildirim tercihim değişti (diğer sekmelerim için). `None`: ayrı tercih yok.
    NotifyUpdated { target_id: Uuid, level: Option<NotifyLevel> },

    /// Birebir aramanın sinyali; gönderenin kendi sekmelerine de gider.
    Call { conversation_id: Uuid, from: Uuid, message: CallMessage },
    /// Sesli odada kimler var (biri katıldı, ayrıldı ya da mikrofonunu kapattı). Boş oda da gelir.
    VoiceState(VoiceRoom),
    /// Odadaki bir kişiden bu bağlantıya gelen bağlantı bilgisi.
    VoiceSignal { room: Uuid, from: u64, signal: CallSignal },

    /// Kullanıcının başkalarına görünen durumu değişti (bağlandı, ayrıldı, durum seçti).
    PresenceUpdated { user_id: Uuid, presence: Presence, custom_status: Option<String> },
    /// Profil (ad, avatar, hakkında) değişti.
    UserUpdated(PublicUser),
    /// Kendi hesabım başka bir sekmede değişti (ayarlar, durum).
    MeUpdated(Me),

    /// Arkadaşlık, istek ya da engel eklendi veya değişti.
    RelationUpdated(Relationship),
    RelationRemoved { user_id: Uuid },
    /// Yeni sohbet ya da sohbetteki kişilerin bilgisi değişti.
    ConversationUpdated(Conversation),
    /// Gruptan ayrıldım ya da çıkarıldım.
    ConversationRemoved { conversation_id: Uuid },

    /// Bu kullanıcı bir sunucuya katıldı ya da sunucu oluşturdu (diğer sekmeleri için).
    ServerAdded(ServerSummary),
    ServerUpdated(ServerSummary),
    /// Sunucu silindi ya da kullanıcı sunucudan ayrıldı/atıldı.
    ServerRemoved { server_id: Uuid },

    CategoryCreated(Category),
    CategoryUpdated(Category),
    CategoryDeleted { server_id: Uuid, category_id: Uuid },

    ChannelCreated(Channel),
    ChannelUpdated(Channel),
    ChannelDeleted { server_id: Uuid, channel_id: Uuid },

    /// Görebildiğim kanalların tamamı: rol ya da kanal izni değişince, kişiye özel.
    ChannelsSynced { server_id: Uuid, channels: Vec<Channel> },

    /// Rollerin tamamı (eklendi, değişti, silindi ya da sırası değişti).
    RolesUpdated { server_id: Uuid, roles: Vec<Role> },

    MemberJoined { server_id: Uuid, member: Member },
    /// Üyenin rolleri ya da susturulması değişti.
    MemberUpdated { server_id: Uuid, member: Member },
    MemberLeft { server_id: Uuid, user_id: Uuid },
}

/// İstemciden sunucuya. İstemci her şeyi REST ile gönderir; bu yol şimdilik boş.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum ClientEvent {
    Ping,
}
