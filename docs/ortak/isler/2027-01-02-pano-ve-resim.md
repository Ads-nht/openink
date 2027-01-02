# Panodan resim yapıştırma ve tam ekran

- **Durum:** sürüyor
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** `is/pano-ve-resim`
- **Başladı / son güncelleme:** 2027-01-02 18:00 / 2027-01-02 18:00 (Türkiye saati)

## Ne yapılıyor

Kullanıcının isteği: uygulama dışında kopyalanan resim (ekran görüntüsü, tarayıcıdan resim, Gezgin'den resim
dosyası) Ctrl+V ile sayfaya gelsin. Resim kementle seçilir; taşınır, köşesinden büyütülür, kopyalanır, silinir.
Bir de tam ekran: F11 ve defter menüsünde satır.

## Dokunulan dosyalar

- Yeni: `src/clipboard.rs`, `src/canvas/pictures.rs`
- Değişen: `canvas.rs` (seçim, yapıştırma, çizim), `canvas/objects.rs` (Picture çizimi, `select_object`), `model.rs`,
  `export/regions.rs`, `android_file.rs`, `main.rs`, `editor_ui/panels.rs`, `sym.rs`, `lang.rs`, `Cargo.toml`

`is/ajan-kement-cevirme` de `canvas.rs` seçimine dokunuyor. Seçime `pictures` alanı geliyor; çevirme yalnız
mürekkebi çevirirse birlikte çalışır.

## Ortak değişiklik

- `model::Object`'e isteğe bağlı `asset` alanı (varsayılanı yok). Eski sürüm resmi göstermez, defter yine açılır.
- Yeni kütüphane yok; `image`'ın `bmp` özelliği açılıyor.
- F11 tam ekran.

## Ne değişti

Yazılıyor.

## Sorular ve cevaplar
