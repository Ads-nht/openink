# Özellik listesi

Hedef Openink 2.0'ın özellikleri; yapay zekâ özeti, açıklaması ve modelleri hariç (istenmedi).
Tarifleri özgün deponun README'sinde ("Features"), asıl davranış kaynak kodunda: bir özelliğe
başlamadan önce ilgili Kotlin dosyasını oku, tahmin etme. Bir satır ancak uygulamada denenince işaretlenir.

İşaretler: `[x]` denendi, çalışıyor · `[~]` yazıldı ama eksik ya da denenmedi · `[ ]` yapılmadı

Yerel birleşim için [0.1.1 kontrol listesi](../ozellik.md) ve [uyum kartı](ortak/isler/2026-12-31-011-uyum.md) birlikte okunmalı.

## 1. Yazma

- [~] Basınca duyarlı kalem, ara noktaları kaçırmadan (yapay kalemle denendi, gerçek tabletle değil)
- [x] İçi boş halka imleç, fare oku yok
- [x] Dört kalem: Ballpoint, Fountain, Calligraphy, Brush
- [x] Çizgi türleri: düz, kesikli, uzun kesikli, noktalı
- [x] Yazının altında kalan fosforlu
- [~] Silgi: parça ya da bütün çizgi, üç boy, yalnız yazı / yalnız fosforlu
- [~] Kalemin yan tuşuyla silme
- [x] Android tabletinin kalemiyle yazma (ADB ile bağlanır; Openink'te yok, kullanıcının isteği)
- [~] Geri al / yinele
- [ ] Hızlı silerken büyüyen silgi
- [x] Her yönde karalayarak silme
- [~] Düz fosforlu, kalemi bekletince düz çizgi (45° kilidi), titreme düzeltme kaydırıcısı
- [~] Bekletince şekle dönüşen çizim (temel şekiller)
- [ ] Kement: [~] seç, sayfalar arası taşı, sil, çoğalt, renk, boyut · [ ] döndür, çevir, yalnız belli türler, ekran görüntüsü
- [~] İsteğe bağlı Windows el yazısı tanıma ve özgün yazıyı geri yükleme. Tidy up ayrı iş.
- [ ] Boşluk ekleme

## 2. Sayfa ve defter

- [~] Sayfalı defter ve sonsuz tuval, otomatik kayıt
- [~] Çizgisiz, çizgili, kareli, noktalı kâğıt · [~] kalan 14 şablon, kendi şablonların
- [~] Sayfa düzenleyici: sırala, çoğalt, çoklu seçim · [~] ekle, sil, yer imi
- [ ] Sonsuz tuvalde küçük harita, hızlı kaydırma tutamağı
- [~] Sekmeler, iki defter yan yana · [ ] yan notlar, birlikte kayma
- [ ] Gece modu, defter kilidi, yalnız görüntüleme

## 3. PDF

- [~] PDF'i defter olarak açma, üstüne yazma, her yakınlıkta net görüntü
- [~] Var olan deftere PDF sayfası ekleme (menüden ya da pencereye bırakarak)
- [ ] PDF içindekiler listesi, PDF'teki bağlantılar, metin seçme
- [ ] PDF ve notlar yan yana, alıntıyı notlara gönderme
- [ ] Özgün PDF dosyasının içine kaydetme
- [ ] Klasörü PDF'leriyle içe aktarma
- [~] PDF ve PNG olarak dışa aktarma · [ ] uzun tuvali A4'lere bölme, kalite seçimi

## 4. Sayfaya eklenenler

- [x] Resim: başka programda kopyalananı Ctrl+V ile yapıştırma, kementle seçip taşıma, büyütme, kopyalama, silme
- [ ] Resimde kırpma, çerçeve, saydamlık, döndürme
- [x] Tam ekran (F11); Openink'te yok, kullanıcının isteği
- [ ] Metin kutusu, yazı tipleri, Google Fonts
- [ ] 34 şekil ve sonradan düzenleme, hizalama çizgileri
- [ ] Tablo
- [ ] Yapışkan not (katlama, üstüne yazma), parçaya bağlı not
- [ ] Bant (cevap kapatma)
- [ ] Cetvel, iletki, gönye
- [ ] Lazer işaretçi
- [ ] Son 20 kopyayı tutan pano
- [ ] Bağlantılar (web, defterler arası)

## 5. Kütüphane

- [~] Openink görünüşünde kütüphane: klasör, etiket, favori, sıralama, ızgara/liste
- [~] Görevler: listeler, tekrar, alt görev, bugün, defterde panel · [ ] kementten görev, Todoist
- [~] Not grafiği (klasör ve etiketlerle) · [ ] bağlantılar ve anahtar sözcükler, ilgili notlar
- [ ] Odak sayacı, sesleri ve istatistiği
- [ ] Vurgular ve notlar listesi, özellik arama

## 6. Ses, arama, yedek (sonraya bırakıldı: önce 1-5 bitecek)

- [ ] Yazıya bağlı ses kaydı, sessizliği atlama
- [ ] Başlık, yazı, PDF ve el yazısında arama (el yazısı tanıma riskli, Türkçesi daha da)
- [ ] Google Drive eşitleme (Google'da uygulama kaydı gerekir, bunu bir kişi yapmalı)
- [ ] Notlar klasörüne yedek
- [ ] Kurulum dosyası ve güncelleme denetimi

## Yerel kalem düzeltmeleri

- [x] Tek çizgiyle kapatılan kare, dikdörtgen, eşkenar dörtgen, üçgen, daire ve elips için kalemi kaldırınca şekil denetimi. Yeterince benzemeyen büyük kapalı çizimler mürekkep olarak kalır.
- [x] Tanınan komşu kelimelere ortak satır hizası. Ayrı noktalama çizimlerini koruma.
- [x] Düzeltilmiş yazıyı silgi ve yan tuşla silme, geri alma ve yineleme. Tüm çizgi modunda eski defterlerde tek nesne olan cümle tek parça silinir.
- [x] Değişmeyen canlı çizimi yeniden kullanma, yumuşatma sapmasını sınırlama. Bekletme 380 ms, yazı tanıma beklemesi 750 ms.
- [ ] S640 ile uçtan ekrana gecikme ölçümü ve gerçek el yazısı denemesi.

## 0.2.0-local.2 — Kalem ve tablet

- [x] Kalem hareketi tahmini. Düz ilerleyen vuruşlarda en fazla 5 ms ileriye, 3,5 ekran birimiyle sınırlı önizleme. Deftere yalnız ölçülen hareket yazılır.
- [x] Basınç kalibrasyonu. Hafiften serte çizilen en az 24 örneğin yüzde 5–95 aralığı ve basınç eğrisi.
- [x] Yakın kelimelerin satır çizgisi, boyut ve boşluk hizalaması. Yeni satır ve geniş sütun boşlukları korunur.
- [x] Karalayarak silme için kalem çubuğundaki dişliden Araçlar → Karalayarak sil seçeneğini aç. Kalemi kaldırmadan yazının üzerinde herhangi bir yönde ileri, geri, tekrar ileri git. Düzeltilmiş kelimenin bir harfi üzerinde karalamak tüm kelimeyi siler. Normal mürekkepte kesişen çizgiler silinir. Ctrl+Z geri alır.
- [x] Yan tuş ve silgi sinyaline ayrı görev. Windows'un bildirdiği tuşlar için silgi, geri alma, yineleme, menü, fosforlu veya kalem.
- [x] Dairesel menü. R, sağ tıklama veya atanmış kalem tuşu. Ortası ve Esc kapatır.
- [x] Eğim. Destekli cihazda fırça ve dolma kalemin kalınlığı, kaligrafi ucunun başlangıç açısı.
- [x] Otomatik kaydırma. Alt kenara yakın yazarken kalem kalkınca sayfa yukarı kayar. Varsayılan olarak kapalıdır.
- [x] Gecikme paneli. FPS, paket hızı, son Windows paketinin işlendiği andaki yaşı, basınç ve eğim. Ekranın fiziksel gecikmesini ölçmez.
- [x] Kişisel yazı profili. En az üç tanınmış kelimeden ölçü öğrenme, boy, en ve aralık ayarları. Kendi harflerimi koru seçeneği özgün kalem izlerini hizalar.
- [x] Üst araç çubuğunda yazı düzeltme ve tablet ayarları. Silgi çubuğunda silgiyi seçili tutma.
- [x] Kısmi silgi düzeltilmiş kelimeyi dokunulduğunda mürekkebe çevirir. Geri kalan izler normal kalem çizgileridir. Tek adımda geri alma metin düzenlemeyi geri getirir. Tüm çizgi modu sözcük nesnesini kaldırır. Yalnız fosforlu filtresi yazıyı korur.
- [x] S640 basınç verisi ve çizim gecikmesi kontrolü. Hızlı çizgiler akıcıydı.
- [ ] S640 yan tuşları, eğim ve düzeltilmiş yazıda art arda kısmi silme.

## 0.3.1-local.1 — Silgi ve yazı tanıma

- [x] Silgi ilk geçişten sonra seçili kalır. Eski sürümlerin otomatik dönüş ayarı sıfırlanır. Tek seferlik silme tekrar açılabilir.
- [x] Kısmi silmede ekrandaki harflerle silinecek mürekkep aynı yazı tipi sınırlarından hesaplanır. Kısa çizginin dokunulmayan ucu korunur.
- [x] Kalem veya fareyle aynı kelimeyi art arda silme, geri alma, yineleme ve yeniden açma.
- [x] Silinen çizgiler geç gelen tanıma sonucuyla geri gelmez.
- [x] Yazı büyüklüğüne göre tanıma ölçeği, yuvarlak harfler ve sonradan eklenen noktalar için komşu çizgileri gruplama. Yazı tanıma son çizgiden 900 ms sonra başlar.
- [x] Kementle seçilen düzeltilmiş kelimede **Diğer okumalar** ile Windows önerilerine erişim. Öneri yoksa elle düzenleme veya özgün çizgileri yükleme.
- [x] Türkçe ve İngilizce tanıma sınamaları ile Windows sanal kaleminde iki ayrı silme geçişi.
- [ ] Bu sürümle fiziksel S640 kontrolü.
