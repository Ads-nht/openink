# Android tabletini kablosuz grafik tablet olarak kullanma

- **Durum:** sürüyor (araştırma)
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** `is/android-kalem`
- **Başladı / son güncelleme:** 2026-12-31 13:55 / 2026-12-31 13:55

## Ne yapılıyor

Uygulamanın içinden, kablosuz hata ayıklama (ADB) ile bir Android tableti eşleştirip kalemini bu programda
basınçlı kalem gibi kullanma. İlk hedef Galaxy Tab S9 FE+ ve S Pen.

## Dokunulan dosyalar

- Yeni: `adb.rs`, `android_pen.rs`, tablette çalışan küçük yardımcı
- Değişen: `pen.rs` (yalnız yeni bir kaynak eklenir, VEIKK yolu değişmez), ayarlar penceresi

## Ortak değişiklik

Kalem paketleri yine `pen::drain()` üzerinden gelir; `Sample` değişmez.

## Ne değişti

Henüz bitmedi.

## Sorular ve cevaplar
