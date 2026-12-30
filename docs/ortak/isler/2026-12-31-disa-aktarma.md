# PDF ve PNG olarak dışa aktarma

- **Durum:** bitti
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** `windows`'a birleşti (`7dd160a`)
- **Başladı / son güncelleme:** 2026-12-31 00:35 / 2026-12-31 01:15

## Ne yapılıyor

Defteri, tek sayfayı ya da seçilen sayfaları PDF veya PNG olarak kaydetme.

## Dokunulan dosyalar

- Yeni: `export.rs`, `export/`, `export_ui.rs`
- Değişen: `main.rs`, `dialogs.rs`, `pdf.rs`, `editor_ui/panels.rs`, `library_ui.rs`, `library_ui/cards.rs`

## Ortak değişiklik

- `Action::Export` eklendi. Yeni kütüphane: `lopdf` (saf Rust).
- Kâğıt desenleri dışa aktarmada `export::paper_marks` içinden gelir. Yeni desen eklenince orası da
  güncellenmeli, yoksa derleme durur.

## Ne değişti

- Kullanıcı açısından: defterde More panelinde "Export", kütüphanede defter menüsünde "Export…".
- Kodda başlangıç: `export.rs`.
- Eksik: kalite seçimi, uzun tuvali A4'lere bölme, paylaşma, birden çok defteri birden aktarma.
- Denendi: çıkan PDF Windows'un okuyucusuyla çizilip karşılaştırıldı. Pencerenin düğmeleri ve kaydetme
  penceresi elle denenmedi.

## Sorular ve cevaplar
