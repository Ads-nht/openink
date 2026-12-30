# Durum

Son güncelleme: 31 Aralık 2026. Her adımda güncellenir. Özellik özellik durum: `OZELLIKLER.md`.

## Şu an ne var

Uygulama açılıyor; kütüphane, defter ekranı, kalemler, silgi, kement, PDF alma ve otomatik kayıt var.

| Kısım | Dosyalar | Nasıl denendi |
|---|---|---|
| Kalem verisi | `pen.rs` | Windows'un ürettiği yapay kalemle: basınç ve yan tuşla silme doğru. **Gerçek VEIKK tabletle denenmedi** |
| Çizgi şekli, silgi | `ink.rs`, `gpu.rs` | Sınamalar ve ekran görüntüsü |
| Tuval | `canvas.rs` | Sınamalar ve yapay kalem |
| Kayıt | `model.rs` | Sınamalar: geri okuma, bozuk dosya, kopyalama |
| PDF | `pdf.rs`, `dialogs.rs` | Sınamalar ve ekran görüntüsü. Dosya seçme penceresi ve sürükle bırak elle denenmedi |
| Dışa aktarma | `export.rs`, `export/`, `export_ui.rs` | Sınamalar: çıkan PDF Windows'un okuyucusuyla çizilip karşılaştırıldı. Pencerenin düğmeleri ve kaydetme penceresi elle denenmedi |
| Görevler, not grafiği | `tasks.rs`, `tasks_ui.rs`, `graph.rs`, `library_ui/tasks_page.rs`, `library_ui/graph_page.rs`, `editor_ui/tasks_panel.rs` | Sınamalar ve ekran görüntüsü; tıklamalar denenmedi |
| Kütüphane ekranı | `library_ui.rs`, `library_ui/` | Yalnız ekran görüntüsü; tıklamalar denenmedi |
| Defter çubukları | `editor_ui.rs`, `editor_ui/` | Yalnız ekran görüntüsü; tıklamalar denenmedi |

## Tablet hakkında ölçülenler

VEIKK S640, USB kimliği `2FEB:0001`, Windows 11, VEIKK sürücüsü kurulu değilken:

- Windows cihazı harici kalem olarak tanıyor.
- Bildirdiği alan 0-32767 × 0-32767, basınç 0-16383, eğim -127..127; yan tuş ve silgi var.
- Bunlar cihazın **bildirdiği** özellikler. Kalemin gerçekten ne gönderdiği çizilerek denenmedi.

## Öğrenilenler (aynı tuzağa düşmemek için)

- Kalem kâğıttayken paketsiz kareler olur. egui o karelerde kalemi basılı fare sanar; `canvas.rs`
  `pen_down` ile bunu eler. Kaldırırsan çizgide boğumlar oluşur.
- Windows'un PDF kütüphanesi bir sayfa çizdikten sonra normal çıkışta program asılı kalıyor (her
  denemede) ve bir işlemci çekirdeğini boşuna döndürüyor. Bu yüzden `main` kayıttan sonra süreci
  `TerminateProcess` ile bitirir, sınamalar da `quick_exit.rs` ile aynısını yapar. PDF okuyan yeni bir
  program ya da örnek yazarsan aynı önlemi al.
- `StorageFile::GetFileFromPathAsync` yalnız ters bölülü tam yol kabul eder.
- Çalışan `openink.exe` varken derleme "Erişim engellendi" der; önce uygulamayı kapat.

## Sıradaki işler

Kimin hangi işi yaptığı: `ortak/isler/`.

`OZELLIKLER.md` 1-5. bölümler, sonra 6. Sıra:

1. Nesne altyapısı: kementle seçilen, taşınan, silinen ve kaydedilen resim, metin, şekil, tablo, not.
2. Kalan kâğıt şablonları ve sayfa düzenleyici (yazılıyor).
3. Odak sayacı. Görevlerin kementten ve sayfadaki onay kutularından gelen kısmı nesne altyapısını bekliyor.
4. Sekmeler, yan yana, gece modu.
