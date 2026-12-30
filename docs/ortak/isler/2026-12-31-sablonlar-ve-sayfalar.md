# Kâğıt şablonları ve sayfa düzenleyici

- **Durum:** kod yazıldı, birleştirilmeyi bekliyor; alınabilir
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** `is/sablonlar`
- **Başladı / son güncelleme:** 2026-12-31 00:35 / 2026-12-31 01:40

## Ne yapılıyor

18 kâğıt şablonu ve ayarları, kendi şablonların, sayfaları sıralama, çoğaltma ve topluca seçme.

## Dokunulan dosyalar

- Yeni: `templates.rs`, `template_ui.rs`, `own_templates.rs`, `editor_ui/organizer.rs`
- Değişen: `canvas.rs`, `model.rs`, `main.rs`, `dialogs.rs`, `theme.rs`, `editor_ui.rs`,
  `editor_ui/panels.rs`, `library_ui.rs`, `library_ui/dialogs.rs`

## Ortak değişiklik

- `Template` listesi 4'ten 18'e çıkıyor; `match` yazan her yer etkilenir (dışa aktarma dahil).
- `PageStyle`'a yeni alanlar: çizgi ve vurgu rengi, sütun dolgusu, ters Cornell, haftanın ilk günü,
  kendi şablonu. Hepsinin varsayılanı var.
- `Canvas`'a sayfa taşıma ve çoğaltma işlevleri. `draw_paper` şablon dosyasını kullanacak.

## Ne değişti

18 şablon, şablon düzenleyici, kendi şablonların ve sayfa düzenleyici `is/sablonlar` dalında. Dal kendi
başına derlenip sınanıyor, ama dışa aktarma ve görevlerden **önceki** sürümden ayrıldı.

**Alacak olana, ilk iş bu olsun:**

1. `git switch -c is/sablonlar-birlestir origin/is/sablonlar`, sonra `git merge origin/windows`.
2. Çakışan dosyalar: `Cargo.toml`, `Cargo.lock`, `main.rs`, `dialogs.rs`, `library_ui.rs`, `editor_ui.rs`,
   `editor_ui/debug.rs`. Hepsinde iki taraf da yeni satır eklemiş, ikisini de koru.
3. `export.rs` içindeki `paper_marks` kendi 4 desenini taşıyor. Onu kaldırıp `templates.rs`'i kullan ki 18
   şablon PDF ve PNG'de de çıksın; renk, daire ve yazı parçaları da çizilmeli.
4. Sınamalar geçince ekranlara bak: şablon penceresi, sayfa düzenleyici, yeni defter penceresi.

## Sorular ve cevaplar
