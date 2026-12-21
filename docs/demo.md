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
7. **İngilizce.** Ayarlar > Görünüm'den dili değiştir; arayüz yenilenmeden çevrilir.

## Bir şey ters giderse

- Sayfayı yenile; mesajlar ve oturum kaybolmaz.
- Bazı tarayıcılar kamerayı aynı anda iki pencereye vermez. O zaman ikinci pencereyi sesli aç ya da kamerasını kapalı bırak.
- Diğer sorunlar: [sık karşılaşılanlar](calistirma.md#sık-karşılaşılan-sorunlar).
