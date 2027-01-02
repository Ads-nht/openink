# Kement seçimini yatay ve dikey çevirme

- **Durum:** sürüyor
- **Sahibi:** Codex denetiminde ücretsiz OpenCode işçisi
- **Dal:** is/ajan-kement-cevirme
- **Başladı / son güncelleme:** 2027-01-02

## Ne yapılıyor

Özgün SelectionUi.kt içindeki Turn grubuna uygun olarak seçilen mürekkebi yatay/dikey çevirme. Döndürme ayrı iş; çalışmayan düğme eklenmeyecek. Kullanıcı uygulamada görülebilen küçük bir özellik istedi.

## Dokunulan dosyalar

src/canvas.rs, yeni src/canvas/selection_transform.rs, src/editor_ui.rs, src/editor_ui/panels.rs, src/editor_ui/debug.rs, src/lang.rs, docs/DURUM.md, docs/OZELLIKLER.md. Gerekirse yalnız ilgili simgeler için src/sym.rs.

## Ortak değişiklik

Kayıt biçimi, ham kalem yolu ve ortak işlev imzaları değişmiyor. Mevcut seçim/geri alma altyapısı kullanılıyor. Her işçi ayrı çalışma kopyasında; kaynak gönderimi kullanıcı onayına bağlı.

## Kabul ve deneme

Seçim merkezine göre iki eksende çevirme; seçilmeyen çizgilere dokunmama; tek adım geri al/yinele; iki kez çevirince başlangıca dönüş; salt okunur koruması. Özgün Turn konumu ve menü görünümü karşılaştırılacak. Açık/koyu/tam siyah temada uygulama görüntüsü ve ayrı deneme defterinde gerçek tıklama/kayıt kontrolü. Codex işçi farkını ve tüm sınamaları ayrıca inceleyecek.

## Ne değişti

İş başladı.
