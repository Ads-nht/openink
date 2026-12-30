# Görevler ve not grafiği

- **Durum:** bitti
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** `windows`'a birleşti (`0dd4e42`)
- **Başladı / son güncelleme:** 2026-12-31 00:35 / 2026-12-31 01:35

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

- Kullanıcı açısından: kenar menüde "Tasks" ve "Graph", ana sayfada "Today", defterde More > Tasks.
- Kodda başlangıç: `tasks.rs` (kayıt ve tekrar), `tasks_ui.rs` (ortak ekran parçaları), `graph.rs`.
- Eksik: kementten görev, sayfadaki onay kutuları, grafikte defterler arası bağlantı ve anahtar sözcükler.
  Bunlar nesne altyapısını bekliyor. Saati olmayan görev hatırlatılmaz.
- Denendi: sınamalar ve ekran görüntüleri; 500 defterde yerleşim 64 ms. Tıklama ve yazma denenmedi.

## Sorular ve cevaplar
