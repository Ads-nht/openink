# Durum

Son güncelleme 1 Ocak 2027. Özelliklerin listesi `OZELLIKLER.md` dosyasında.

## Yerel 0.3.1-local.2

0.3.1-local.2 sürümünde beş yatay geçiş ve kelime genişliğinin %45’ini kaplama koşulları kaldırıldı. Kalem aracıyla her yönde karalama destekleniyor. Düzeltilmiş kelimenin içine birden çok geçiş yapılırsa kelime, ham mürekkepte kesişen çizgiler siliniyor. Seçenek başlangıçta kapalı. Ctrl+Z geri alıyor.

108 sınama geçti. Jeton sözcüğü 72 yönde üç yakınlaştırmada sınandı. Komşu kelime, fosforlu, tek çizgi, küçük titreme, tek çember ve geri alma kontrol edildi. Windows sanal kalemiyle JETON yazıldı ve yatay, dikey, iki çapraz ve serbest karalama ayrı ayrı denendi. Her denemede kelime ve karalama izi kayıttan kalktı. Fiziksel tablet bu sürümde denenmedi. Kaynak gönderilmedi.

## Yerel 0.3.1-local.1

Şablonlar ve windows 0.3.0 değişiklikleri yerelde birleşti. 0.3.1-local.1 sürümünde kaleme otomatik dönüş varsayılan olarak kapalı. Önceki ayar tek seferlik sıfırlanır. Ekran, silgi ve dışa aktarma aynı harf sınırlarını kullanıyor. Kısa çizgilerin silgi dışında kalan bölümü korunuyor. Tanıma ölçeği, harf gruplama ve geç gelen sonuçlar düzeltildi. Kement menüsünden Windows'un diğer okumaları seçilebiliyor.

105 sınama geçti, atlanan yok. Önceki davranışta ilk geçişte kaleme dönüş ve kısa çizginin tamamının kaybolması ayrı sınamalarda tekrarlandı. Windows el yazısı tanıma örnekleri Türkçede REHBER ve GÖL, İngilizcede REHBER ve HELLO. Windows sanal kalemiyle ayrı deftere REHBER yazıldı. E tuşuyla silgi seçildi. H ve B üzerinde iki ayrı geçişten sonra araç silgi olarak kaldı. Kaydedilmiş mürekkep her geçişte azaldı ve yeniden açılan defterin görüntüsü kontrol edildi. Bu sürüm fiziksel S640 üzerinde denenmedi. Clippy hatasız tamamlandı, uyarılar var. Kod gönderilmedi.

## Şu an ne var

Uygulama açılıyor; kütüphane, defter ekranı, kalemler, silgi, kement, PDF alma ve otomatik kayıt var.

| Kısım | Dosyalar | Nasıl denendi |
|---|---|---|
| Kalem verisi | `pen.rs` | Windows'un ürettiği yapay kalemle: basınç ve yan tuşla silme doğru. Fiziksel basınç ve akıcılık denemesi önceki sürümde yapıldı. |
| Çizgi şekli, silgi | `ink.rs`, `gpu.rs` | Sınamalar ve ekran görüntüsü |
| Tuval | `canvas.rs` | Sınamalar ve yapay kalem |
| Kayıt | `model.rs` | Sınamalar: geri okuma, bozuk dosya, kopyalama |
| PDF | `pdf.rs`, `dialogs.rs` | Sınamalar ve ekran görüntüsü. Dosya seçme penceresi ve sürükle bırak elle denenmedi |
| Dışa aktarma | `export.rs`, `export/`, `export_ui.rs` | Sınamalar: çıkan PDF Windows'un okuyucusuyla çizilip karşılaştırıldı. Pencerenin düğmeleri ve kaydetme penceresi elle denenmedi |
| Görevler, not grafiği | `tasks.rs`, `tasks_ui.rs`, `graph.rs`, `library_ui/tasks_page.rs`, `library_ui/graph_page.rs`, `editor_ui/tasks_panel.rs` | Sınamalar ve ekran görüntüsü; tıklamalar denenmedi |
| Sekmeler, yan yana, kaldığı yer | `tabs.rs`, `main.rs` | Sınamalar ve ekran görüntüsü |
| Panodan resim, tam ekran | `clipboard.rs`, `canvas/pictures.rs` | Sınamalar; gerçek pencerede Ctrl+V ve F11 |
| Android Openink defterleri | `android_file.rs` | Sınamalar ve bağımsız zip okuyucu. **Gerçek tablette "Bring in" denenmedi**, tabletten gelen gerçek dosya da okunmadı |
| Android tabletinin kalemi | `android_pen.rs`, `tablet_ui.rs`, `tablet/` | Galaxy Tab S9 FE+ ile kullanıcı yazdı |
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
- Şablonlar fiziksel deneme sonrasında yerel dala alındı. Kaynak yayını kullanıcı onayı bekliyor. Aşağıdaki devir notu geçmiş durumu anlatır.
- cargo test --release --locked ile 66 sınama geçti, üç elle başlatılan yardımcı sınama atlandı. 18 şablon PDF ve PNG olarak yeniden okundu. Görsel alan, şekil ve yazı çıktıları, sayfa çoğaltma ve geri alma sınandı. Geçici defterlerle görevler, grafik, yeni defter, şablon, sayfa düzenleyici, dışa aktarma ve seçim ekranları incelendi.
- Türkçe arayüzde bazı ikincil iletiler İngilizce kalabilir. VEIKK S640 ile bazı kontroller ve tıklama akışları henüz doğrulanmadı. Ekran görüntüleri için araçlar sadece --features screenshots veya debug derlemesinde etkinleşir.

## Devir (31 Aralık 2026)

İlk ajan burada bıraktı, işi yeni ajan sürdürüyor. `windows` dalı 0.3.0 sürümüdür ve çalışır.
Şablonlar ve sayfa düzenleyici yazıldı ama birleştirilmedi: `is/sablonlar` dalı,
`ortak/isler/2026-12-31-sablonlar-ve-sayfalar.md` kartı.

**Tablet:** 31 Aralık 2026'da kullanıcılar 0.2.0'ı tabletle denedi ve çalıştığını söyledi. Ayrıntı
bildirilmedi; şunlar tek tek doğrulanmadı:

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

## Kalem ve el yazısı denemesi

31 Aralık — Kalem düzeltmeleri yerel denemede. Kapalı tek çizimler yazı tanımadan ayrıldı. Tanınan kelimeler hizalanıyor ve silgiyle geri alınabilir şekilde siliniyor. Ekran ve çıktı için ortak satır hizası kullanılıyor. 71 sınama geçti, 3 isteğe bağlı sınama atlandı. Ayrıca demo defteri ve Windows yapay kalemiyle kare çizimi ve tek kelime silme denendi. Fiziksel S640 testi bekliyor. Kaynak gönderilmedi.

Türkçe ve İngilizce Windows tanıyıcıları örnek REHBER çizimini okudu. Örnek cümlenin hizası tanıma sonrasına yapay veri verilerek denendi. Demo defteri öncesi ve sonrası ekran görüntüleri karşılaştırıldı. Geçici Rust ölçümünde 301 noktalı daire için guess, aynı test profilinde 11 kez 100 tekrarlı ölçümün ortancasında 217,30 µs yerine 63,14 µs sürdü. Ekran veya tablet gecikmesi ölçülmedi. Kaynak kodunun yayımlanması ve şablonların birleştirme kaydı bekliyor.

## 0.2.0-local.2

0.2.0-local.2 yerelde derlendi. Kalem çubuğunda yazı düzeltme ve tablet paneli, kısmi silgide harflerin normal mürekkebe dönüşmesi, tüm çizgi modunda kelime silme ve silgiyi seçili tutma eklendi. Tahmin, basınç, eğim, aralık, karalama, tuşlar, dairesel menü, otomatik kaydırma, paket yaşı ve kişisel profil dahil. Standart kayıt biçimi değişmedi. 82 test geçti. Windows yapay kalemiyle araç çubuğu, tanınmış yazıyı silme ve geri alma, basınç kalibrasyonu ve dairesel menü denendi. S640 sonuçları aşağıda. Kaynak onayı bekleniyor.

cargo test --locked --offline --all-targets -- --include-ignored --nocapture --test-threads=1 ile 82/82. OPENINK_DATA geçici deftere, OPENINK_OCR_TEST örnek görsele ayarlandı. TR ve EN tanıma ve OCR denemelerinde REHBER okundu. Clippy hatasız tamamlandı, eski kodda uyarılar sürüyor. Açık, koyu, siyah arayüz ve defterin tekrar açılması ekran görüntüsüyle kontrol edildi. Gerçek kalem-ekran gecikmesi ve sürücü davranışı ölçülmedi. Canlı panel son paketin işlenene kadarki yaşını gösterir.

Kısmi silgi ilk temasta harflerin vektör sınırlarını yatay mürekkep çizgilerine dönüştürür. Bu kelimenin kalan kısmı yalnız mürekkeptir. Düzenlenebilir metne dönmek için geri al. Eski tek nesneli uzun cümleler kısmi silmeden sonra daha çok çizgi içerebilir. Kişisel profil son 32 ölçüyü oturumda tutar, seçili boyutları ayarlara kaydeder. Özgün harfleri koruma açıksa yazı doğrudan kalem izleri olarak hizalanır. Şablon birleşimi fiziksel denemeden önce kaydedilmedi.

### Gerçek tablet denemesi

VEIKK S640 ile 0.2.0-local.2 ölçüm derlemesinde basınç verisi alındı. Kullanıcı hızlı çizgilerin akıcı olduğunu doğruladı. Son Windows kalem paketinden çizim komutunun gönderilmesine kadar ilk 9 çizgide 845 karede ortanca 2,03 ms, yüzde 95 değeri 4,34 ms. Silgi modunda 189 karede sırasıyla 2,27 ve 4,42 ms. Fiziksel ekran gecikmesi dahil değil. İlk denemede kısmi silme sonrası araç kaleme döndü. Kaleme otomatik dönüş kapalıyken iki harfin ayrı ayrı kısmen silindiği henüz doğrulanmadı.
