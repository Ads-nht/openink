# Panodan resim yapıştırma ve tam ekran

- **Durum:** bitti
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** `is/pano-ve-resim`
- **Başladı / son güncelleme:** 2027-01-02 18:00 / 2027-01-02 18:30 (Türkiye saati)

## Ne yapılıyor

Kullanıcının isteği: uygulama dışında kopyalanan resim (ekran görüntüsü, tarayıcıdan resim, Gezgin'den resim
dosyası) Ctrl+V ile sayfaya gelsin. Resim kementle seçilir; taşınır, köşesinden büyütülür, kopyalanır, silinir.
Bir de tam ekran: F11 ve defter menüsünde satır.

## Dokunulan dosyalar

- Yeni: `src/clipboard.rs`, `src/canvas/pictures.rs`
- Değişen: `canvas.rs` (seçim, yapıştırma, çizim), `canvas/objects.rs` (Picture çizimi, `select_object`), `model.rs`,
  `export/regions.rs`, `android_file.rs`, `main.rs`, `editor_ui/panels.rs`, `pen.rs`, `lang.rs`, `Cargo.toml`

`is/ajan-kement-cevirme` de `canvas.rs` seçimine dokunuyor. Seçime `pictures` alanı geliyor; çevirme yalnız
mürekkebi çevirirse birlikte çalışır.

## Ortak değişiklik

- `model::Object`'e isteğe bağlı `asset` alanı (varsayılanı yok). Eski sürüm resmi göstermez, defter yine açılır.
- Yeni kütüphane yok; `image`'ın `bmp` özelliği açılıyor.
- F11 tam ekran.

## Ne değişti

- Kullanıcı açısından: Ctrl+V (ya da kement çubuğundaki Paste) panodaki resmi fare halkasının olduğu yere koyar ve
  seçili bırakır. Kementle dokununca ya da çevresini çizince yeniden seçilir. Üstündeki yazıyı seçmek resmi almaz.
  F11 ve menüdeki "Full screen" tam ekranı açar, kapatır.
- Kodda: `clipboard.rs` (PNG, dosya, bitmap sırasıyla okur; en uzun kenar 2400), `canvas/pictures.rs`.
  `Selection.pictures`, sayfanın `objects` listesindeki sıra numaralarıdır.
- Uygulama içinde kopyalanan yazı, panoya sonradan başka yerde bir şey kopyalanmadıysa geçerlidir.
- `pen.rs`: tam ekranda pencere ekrandan 1 piksel uzun. Tam oturunca ekran kartı sürücüsü masaüstünün dışında çiziyor,
  ekran görüntülerinde eski resim kalıyordu. Bunu kaldırma.
- Resimler tablete gider ve tabletten gelir (`android_file.rs`); döndürülmüş, kırpılmış, çerçeveli olanlar gizli kalır.
- Eksik: döndürme, kırpma, çerçeve, saydamlık; silgi resmi silmez (Delete siler).
- Denendi: 107 sınama, gerçek pencerede Ctrl+V ve F11. Denenmedi: tablete giden resim, tarayıcıdan ve
  WhatsApp'tan kopyalama tek tek.

## Sorular ve cevaplar
