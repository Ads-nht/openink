# Android tableti kabloyla kullanınca kalem sapıtıyor

- **Durum:** sürüyor
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** `is/android-kablo`
- **Başladı / son güncelleme:** 2027-01-01 15:05 / 2027-01-01 15:05 (Türkiye saati)

## Ne yapılıyor

Kullanıcı: kablosuz hata ayıklama ile tablet kalemi düzgün çalışıyor, USB kablodayla çalışmıyor, sapıtıyor.
Sebep ölçüldü: kabloda kalem verisi `adb shell` çıktısından geliyor; Windows'taki `adb.exe` bu çıktıyı metin
modunda yazıyor ve her `0x0a` baytını `0x0d 0x0a` yapıyor (`exec-out` yapmıyor, tablette PTY yok).
`read_exact(20)` bu fazladan bayttan sonra kayıyor; kanal gecikmesi değil, bayt hizası bozuluyor.
Windows tarafında akış düzeltilecek; tablet yardımcısı ve paket biçimi değişmiyor.

## Dokunulan dosyalar

- Yeni: yok
- Değişen: `src/android_pen.rs`, `docs/DURUM.md`, `docs/OZELLIKLER.md`

## Ortak değişiklik

Yok: `Sample`, kalem paketleri ve kayıt biçimi aynı. Yardımcı (`assets/openink-pen-arm64`) yeniden
derlenmiyor.

## Ne değişti

Yazılıyor.

## Sorular ve cevaplar
