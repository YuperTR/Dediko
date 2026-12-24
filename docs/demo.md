# Demo

Yaklaşık 10 dakikalık gösterim. Her adım tek başına da gösterilebilir; süre azsa 1, 2 ve 3 yeter.

## Önceden hazırla

1. Uygulamayı [başlat](calistirma.md) ve `node demo/seed.mjs` çalıştır. İlk derleme uzun sürdüğü için bunu gösterimden epey önce yap.
2. Üç ayrı pencere aç. Her pencerede farklı hesap olması için farklı tarayıcı ya da tarayıcı profili kullan (normal pencere + gizli pencere de olur).
3. Hesaplarla giriş yap. Bilgiler [demo/hesaplar.json](../demo/hesaplar.json) dosyasında.

| Hesap | Düzen | Yazılım Kulübü'nde |
|---|---|---|
| Yusuf | Sunucu düzeni | Moderatör |
| Mustafa | Sohbet düzeni | Sahibi |
| Aziz | Çalışma alanı düzeni | Tasarım ekibi |

Bir hesabın düzeni değişmişse Ayarlar > Görünüm'den geri al.

## Göster

1. **Aynı sohbet, üç arayüz.** Üç pencerede de Yazılım Kulübü > genel kanalını aç. Yusuf bir mesaj yazsın; diğer iki pencereye anında, farklı görünümde düşer.
2. **Düzen değiştirme.** Yusuf Ayarlar > Görünüm'den Sohbet düzenini seçsin. Ayarlar ekranı da o anda değişir. Sonra geri al.
3. **Mesaj özellikleri.** Mustafa bir mesaja tepki ve yanıt versin, resim sürükleyip bıraksın, ankette oy versin. Kutu boşken sağdaki mikrofonla sesli mesaj göndersin.
   Bir mesajda "Dizide yanıtla"ya bassın: konuşma yan panelde sürer, diğer pencerelerde mesajın altında yanıt sayısı artar.
4. **Roller ve özel kanal.** Aziz "tasarım" kanalını görür, Yusuf görmez. Mustafa, Yusuf'a "Tasarım ekibi" rolünü verince kanal Yusuf'ta anında belirir.
5. **Arama ve kısayollar.** `Ctrl+K` ile kanala atla, `Ctrl+Shift+F` ile aramayı aç, yerini "Bu kanalda"dan "Her yerde"ye çevir, "atölye" yaz ve sonuca tıkla.
6. **Sesli ve görüntülü arama.** Yusuf, Mustafa ile direkt mesajını açıp sağ üstteki kamera simgesine bassın. İki pencere aynı bilgisayardaysa ses yankı yapar; birinin mikrofonunu kapat. Arama sürerken ekran düğmesiyle bir pencere paylaş; karşı taraf tam ekran yapabilir.
7. **Otomatik moderasyon ve denetim kaydı.** Mustafa sunucu ayarlarında "Otomatik moderasyon"a bir kelime yazıp kaydetsin. Aziz o kelimeyle mesaj atınca mesaj gitmez, altında nedeni yazar (Yusuf moderatör olduğu için kurala takılmaz). Sonra "Denetim kaydı"nda engel ve kural değişikliği görünür.
8. **Keşfet ve çıkartma.** Aziz katılma penceresindeki "Keşfet" ile herkese açık "Oyun Geliştirme" sunucusunu bulup davetsiz katılsın. Bir sohbette yazma kutusundaki çıkartma düğmesiyle çıkartma göndersin.
9. **Yönetici paneli.** Yusuf Ayarlar > Hesap'taki "Paneli aç" ile istatistikleri, kullanıcıları ve sunucuları görsün (`.env`'de `ADMIN_USERS=yusuf` satırı olmalı). Aynı sekmede "Açık oturumlar" kartında Yusuf'un giriş yaptığı tarayıcılar görünür. Panelde "Şifreyi sıfırla" da var, ama demo hesaplarında deneme: şifre değişir ve `demo/hesaplar.json` artık tutmaz.
10. **Sesli kanal.** Üç pencerede de Yazılım Kulübü > "Sohbet odası"nı açıp "Odaya katıl"a basın. Kenar çubuğunda içeridekiler, konuşanın yeşil çerçevesi ve alt köşede oda çubuğu görünür. Biri kamerasını, biri ekranını açsın (kenar çubuğunda CANLI yazar). Çubuktaki V düğmesiyle bas-konuş açılır: V basılıyken ses gider. Aynı bilgisayarda yankı olur; iki pencerenin mikrofonunu kapatın. Sayfa değiştirince odada kalınır, sayfayı yenileyen çıkar. Yusuf (sunucunun sahibi) bir kutunun üstüne gelince kişinin sesini kısabilir, onu odada susturabilir ya da odadan çıkarabilir; ses kaydırıcısını herkes görür. Gürültü engelleme Ayarlar > Ses ve görüntü'de açılıp kapatılır. Çubuktaki kulaklık düğmesi kimseyi duymamayı sağlar (mikrofon da kapanır); diğerleri kulaklık işaretini görür.
11. **İngilizce.** Ayarlar > Görünüm'den dili değiştir; arayüz yenilenmeden çevrilir.

## Bir şey ters giderse

- Sayfayı yenile; mesajlar ve oturum kaybolmaz.
- Bazı tarayıcılar kamerayı aynı anda iki pencereye vermez. O zaman ikinci pencereyi sesli aç ya da kamerasını kapalı bırak.
- Diğer sorunlar: [sık karşılaşılanlar](calistirma.md#sık-karşılaşılan-sorunlar).
