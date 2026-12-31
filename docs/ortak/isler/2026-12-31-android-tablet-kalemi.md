# Android tabletini kablosuz grafik tablet olarak kullanma

- **Durum:** bitti, `windows`'a birleşti
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** `is/android-kalem`
- **Başladı / son güncelleme:** 2026-12-31 13:55 / 2026-12-31 14:45

## Ne yapılıyor

Uygulamanın içinden, kablosuz hata ayıklama (ADB) ile bir Android tableti eşleştirip kalemini bu programda
basınçlı kalem gibi kullanma. İlk hedef Galaxy Tab S9 FE+ ve S Pen.

## Dokunulan dosyalar

- Yeni: `android_pen.rs`, `tablet_ui.rs`, `tablet/` (yardımcının kaynağı), `assets/openink-pen-arm64`
- Değişen: `pen.rs` (yalnız `push` eklendi, VEIKK yolu aynı), `main.rs` (`Action::Tablet`, `Cx::show_tablet`),
  `editor_ui/panels.rs`, `editor_ui/widgets.rs`, `library_ui/dialogs.rs` (ayarlar)

## Ortak değişiklik

Kalem paketleri yine `pen::drain()` üzerinden gelir; `Sample` değişmez.

## Ne değişti

- Kullanıcı açısından: Ayarlar ya da defterde More > "Android tablet as pen". Eşleştirme, bağlanma, basınç
  göstergesi, tabletin yönü, tabletin dokunmatiğini yok sayma.
- Nasıl: root gerekmiyor. `shell` kullanıcısı `/dev/input`'u okuyabiliyor ve kalemi ödünç alabiliyor
  (`EVIOCGRAB`). Yardımcı kapanınca ya da 5 saniye ses çıkmayınca kalem tablete döner.
- Denendi: Galaxy Tab S9 FE+ (Android 16) ile bağlanma, kalemi alma, kapanınca geri verme. 49 sınama geçti.
- İlk kullanımda yazı çok geriden geldi. Sebep: ADB her paketten sonra onay bekliyor, tabletin uyuklayan
  Wi-Fi'ı onayı 50-130 ms geciktiriyor. Artık kalem verisi ADB'den değil, tabletten doğrudan şifreli UDP ile
  geliyor (`chacha20poly1305`). Yapay veriyle ölçüm: ortanca 109 -> 21 ms, 8 saniyede ulaşan nokta 276 -> 1771.
  Kablo takılıysa ya da ağ izin vermezse ADB yolu kullanılır.
- Bilgisayar bir Wi-Fi'a bağlıyken başka kanaldan internet paylaşıyorsa 40-50 ms'lik duraklar kalır; bu
  Wi-Fi kartının kanal değiştirmesidir. Aynı ağa bağlanmak, telefon paylaşımı ya da kablo çözer.
- Kullanıcı düzeltmeden sonra S Pen ile yazdı: kasma geçti, küçük bir gecikme kalıyor.
- Denenmedi: yan tuş, Wi-Fi kopunca yeniden bağlanma, USB kablo.
- ADB programın içinde gelmiyor; `adb.exe` PATH'te ya da `Openink.exe`'nin yanında olmalı.

## Sorular ve cevaplar
