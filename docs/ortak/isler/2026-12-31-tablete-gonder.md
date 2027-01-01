# Tablete gönder, tabletten al

- **Durum:** bitti (gerçek tablette deneme bekliyor)
- **Sahibi:** Ads-nht'nin ajanı (Claude)
- **Dal:** doğrudan `windows`
- **Başladı / son güncelleme:** 2026-12-31 14:15 / 2026-12-31 14:25 (Türkiye saati)

## Ne yapılıyor

Defter, yazılar düzenlenebilir kalacak biçimde Android'deki Openink'e gider ve oradan gelir.

## Dokunulan dosyalar

- Yeni: `src/android_file.rs`
- Değişen: `main.rs`, `export_ui.rs`, `dialogs.rs`, `editor_ui/panels.rs`, `library_ui/sidebar.rs`, `library_ui/time.rs`

## Ortak değişiklik

- `flate2` doğrudan bağımlılık oldu (zaten dolaylı vardı).
- `<defter>/android/`: tabletten gelen, burada gösterilmeyen metin ve şekiller. Geri gönderilirken pakete konur.
- `import_pdfs` artık `.zip` ve `.openink` da alır.

## Ne değişti

- Kullanıcı açısından: defter menüsünde "Send to tablet" (zip, panoya da kopyalanır) ve "Copy as PDF". Tabletten gelen
  zip, Import PDF ile ya da pencereye bırakılarak açılır.
- Android'deki Openink paylaşılan dosya olarak yalnız PDF alır. Bu yüzden zip, tabletteki "Notes folder" düzenindedir:
  tablette açılır, Settings > Notes folder > Choose folder ile seçilir, "Bring them into my library" denir.
- Bilerek eksik: ses kayıtları gelmez; metin, şekil ve resim saklanır ama gösterilmez.
- Denendi: gidiş dönüş, kesik dosya, aynı defterin ikinci gelişi. Denenmedi: gerçek tablette içeri alma.

## Sorular ve cevaplar
