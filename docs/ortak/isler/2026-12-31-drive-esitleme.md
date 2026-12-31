# Google Drive ile Android Openink'le ortak notlar

- **Durum:** askıda (kullanıcı şimdilik durdurdu)
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** henüz açılmadı
- **Başladı / son güncelleme:** 2026-12-31 13:55 / 2026-12-31 14:25

## Ne yapılıyor

Android uygulamasının Drive'daki notlarını burada açmak, buradakileri orada göstermek. Önceki "ortak dosya
gerekmiyor" kararı kullanıcı tarafından değiştirildi.

## Bilinenler

- Android uygulaması yalnız `drive.file` izni ister ve dosyalarını `appProperties` ile işaretler. İkisi de
  Google Cloud **projesine** özeldir: başka projeden giriş yapan bir program bu işaretleri okuyamaz, onun
  koyduğu dosyaları da Android göremez. Yani iki uygulama aynı Google Cloud projesinden giriş yapmalı.
- Drive düzeni `sync/SyncEngine.kt` başında yazıyor: `<id>.openink` zip'leri, `library.json`, `assets/`.
- Çizgiler `androidx.ink` biçiminde; burada okuyup yazan kod gerekiyor. Burada desteklenmeyen nesneler
  okunup **olduğu gibi** geri yazılmalı, yoksa Android'deki notlardan silinir.

## Dokunulan dosyalar

Henüz yok.

## Ortak değişiklik

`model.rs` kayıt biçimini etkileyebilir. Nesne altyapısıyla birlikte düşünülmeli.

## Sorular ve cevaplar
