# Kâğıt şablonları ve sayfa düzenleyici

- **Durum:** sürüyor
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** yerelde `templates`, bitince `windows`'a birleşecek
- **Başladı / son güncelleme:** 2026-12-31 00:35 / 2026-12-31 01:20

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

Henüz bitmedi.

## Sorular ve cevaplar
