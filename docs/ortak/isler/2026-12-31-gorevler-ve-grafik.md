# Görevler ve not grafiği

- **Durum:** sürüyor
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** yerelde `tasks`, bitince `windows`'a birleşecek
- **Başladı / son güncelleme:** 2026-12-31 00:35 / 2026-12-31 01:20

## Ne yapılıyor

Kütüphanede görevler sayfası ve ana sayfada "Today", defterde görev paneli, uygulama açıkken hatırlatma
şeridi, defterlerin grafiği. Todoist ve Google eşitlemesi kapsam dışında.

## Dokunulan dosyalar

- Yeni: `tasks.rs`, `tasks_ui.rs`, `graph.rs`, `library_ui/tasks_page.rs`, `library_ui/graph_page.rs`,
  `editor_ui/tasks_panel.rs`
- Değişen: `main.rs`, `editor_ui.rs`, `editor_ui/panels.rs`, `library_ui.rs`, `library_ui/pages.rs`,
  `library_ui/sidebar.rs`, `library_ui/time.rs`

## Ortak değişiklik

- `Cx`'e `tasks`, `Action`'a `OpenAt` (defteri belli sayfada açma) ekleniyor.
- Yeni dosya: `<veri klasörü>/tasks.json`.

## Ne değişti

Henüz bitmedi.

## Sorular ve cevaplar
