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

## Yerel birleşim (is/011-uyum)

- Windows 0.2.0 (137d0d5), önceki yerel 0.1.1 ve is/sablonlar (377ad7e) bu dalda bir araya geldi. GitHub sürümü ayrıca onay gerektirir.
- Kalem, şekil düzeltme, dil seçimi ve yerel tanıma için assist.rs, lang.rs ve recognize.rs. Ayarlar Tools içinde. Özgün el yazısı nesne kaydında korunur.
- Sayfadaki mevcut 0.1.1 düzenlemeleri notebook.json içindeki objects alanından okunur. Bu alanı silme. Gelecekte ortak nesne modeline geçerken eski kayıtlarla dönüşüm sınaması gerekli.
- Şablonlar, düzenlenmiş resim alanları ve yazıların PDF ve PNG çizim yolu export/regions.rs içinde. Kaynak PDF korunur. Bir metnin üstünü kapatmak PDF içinden kalıcı olarak silmez. Yazı biçimleri ve boyutları ekrandan biraz farklı olabilir.
- PageStyle alanları, görev bağlantıları, grafik, kütüphane ve sayfa düzenleyicisi korundu. Önceki sürümlerde yeni kayıtları düzenleme. Veriler için ayrı OPENINK_DATA kullan.
- Şablon değişiklikleri deneme kopyasında. Kullanıcı gerçek tablet sınamasını istedi. Son birleştirme kaydı ve ortak dala kod yayını ayrı adımlardır. Aşağıdaki devir notu geçmiş durumu anlatır.
- cargo test --release --locked ile 66 sınama geçti, üç elle başlatılan yardımcı sınama atlandı. 18 şablon PDF ve PNG olarak yeniden okundu. Görsel alan, şekil ve yazı çıktıları, sayfa çoğaltma ve geri alma sınandı. Geçici defterlerle görevler, grafik, yeni defter, şablon, sayfa düzenleyici, dışa aktarma ve seçim ekranları incelendi.
- Türkçe arayüzde bazı ikincil iletiler İngilizce kalabilir. Gerçek VEIKK S640 ve tüm tıklama akışları henüz doğrulanmadı. Ekran görüntüleri için araçlar sadece --features screenshots veya debug derlemesinde etkinleşir.

## Devir (31 Aralık 2026)

İlk ajan burada bıraktı, işi yeni ajan sürdürüyor. `windows` dalı 0.2.0 sürümüdür ve çalışır.
Şablonlar ve sayfa düzenleyici yazıldı ama birleştirilmedi: `is/sablonlar` dalı,
`ortak/isler/2026-12-31-sablonlar-ve-sayfalar.md` kartı.

**İlk yapılacak: gerçek tabletle deneme.** Hiçbir şey VEIKK S640 ile denenmedi. Kullanıcıyla birlikte bak:

1. Kalem yaklaşınca yalnız halka mı görünüyor, fare oku ya da Windows'un kendi noktası çıkıyor mu?
2. Bastırdıkça çizgi kalınlaşıyor mu, hafif dokunuşta kopuyor mu?
3. Yan tuş basılıyken siliyor mu, kalkınca kaleme dönüyor mu?
4. Çizgi kalemin gerisinde kalıyor mu? (Gecikme hissediliyorsa önce `gpu.rs` ve ekran eşitlemesi.)
5. VEIKK sürücüsü kuruluyken ve değilken aynı mı?

**Sonra elle tıklama turu.** Ekranlara yalnız görüntü alarak bakıldı. Kütüphanede defter ve klasör açma,
yeniden adlandırma, silme; defterde menüler ve kartlar; PDF seçme penceresi, sürükle bırak; dışa
aktarmada kaydetme penceresi; görev ekleme ve düzenleme.

## Sıradaki işler

Kimin hangi işi yaptığı: `ortak/isler/`. `OZELLIKLER.md` 1-5. bölümler, sonra 6. Önerilen sıra:

0. Şablonlar yerelde birleşti. Ortak dala geçiş öncesinde güncel kartları ve uzak dalları tekrar kontrol et.
1. **Nesne altyapısı** (`ortak/isler/2026-12-31-nesne-altyapisi.md`): resim, metin, şekil, tablo, yapışkan
   not ve bandın ortak temeli. En önemlisi bu, birçok özellik bunu bekliyor.
2. Üstüne sırayla: şekiller, metin kutusu, resim, yapışkan not, tablo, bant.
3. Bağımsız küçük işler: düz çizgi ve titreme düzeltme, karalayarak silme, kementte boyut ve döndürme,
   gece modu, sekmeler, odak sayacı, cetvel, lazer.

## Yeni sürüm yayımlama

1. `Cargo.toml` içindeki sürümü artır, `cargo test`, sonra `cargo build --release`.
2. `target\release\openink.exe`'yi temiz bir klasörde aç: bir defter, bir PDF, kapanış.
3. Zip'e `Openink.exe`, `LICENSE` ve kısa bir kullanım notu koy. GPL gereği kaynak koda bağlantı ver.
4. GitHub'da `Ads-nht/openink` > Releases > Draft a new release: etiket `vX.Y.Z`, hedef dal `windows`.
   Yayımlamak herkese açıktır, kullanıcıya sormadan yapma.
