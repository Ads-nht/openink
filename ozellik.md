# Openink Windows 0.3.1-local.2

## 0.3.1-local.2 — Her yönde karalayarak silme

- [x] Karalayarak silme için kalem çubuğundaki dişliden Araçlar → Karalayarak sil seçeneğini aç. Kalemi kaldırmadan yazının üzerinde herhangi bir yönde ileri, geri, tekrar ileri git. Düzeltilmiş kelimenin bir harfi üzerinde karalamak tüm kelimeyi siler. Normal mürekkepte kesişen çizgiler silinir. Ctrl+Z geri alır.
- [x] Yatay, dikey ve çapraz hareketler, iki yönden başlama, komşu kelimeyi koruma ve geri alma 72 açıda ve üç yakınlaştırma düzeyinde sınandı.

## 0.3.1-local.1 — Silgi ve yazı tanıma

- [x] Silgi ilk geçişten sonra seçili kalır. Eski sürümlerin otomatik dönüş ayarı sıfırlanır. Tek seferlik silme tekrar açılabilir.
- [x] Kısmi silmede ekrandaki harflerle silinecek mürekkep aynı yazı tipi sınırlarından hesaplanır. Kısa çizginin dokunulmayan ucu korunur.
- [x] Kalem veya fareyle aynı kelimeyi art arda silme, geri alma, yineleme ve yeniden açma.
- [x] Silinen çizgiler geç gelen tanıma sonucuyla geri gelmez.
- [x] Yazı büyüklüğüne göre tanıma ölçeği, yuvarlak harfler ve sonradan eklenen noktalar için komşu çizgileri gruplama. Yazı tanıma son çizgiden 900 ms sonra başlar.
- [x] Kementle seçilen düzeltilmiş kelimede **Diğer okumalar** ile Windows önerilerine erişim. Öneri yoksa elle düzenleme veya özgün çizgileri yükleme.
- [x] Türkçe ve İngilizce tanıma sınamaları ile Windows sanal kaleminde iki ayrı silme geçişi.
- [ ] Bu sürümle fiziksel S640 kontrolü.

## 0.2.0 yerel deneme

- [x] 0.1.1 özellikleriyle birlikte görevler ve not grafiği.
- [x] 18 şablonun PDF ve PNG çıktıları.
- [x] Kendi şablonların ve sayfa düzenleyici.
- [x] Sayfa çoğaltıldığında dönüştürülmüş metni ve düzenlenen bölgeleri bağımsız kopyalama.
- [x] Düzenlenmiş alanları PDF ve PNG olarak dışa aktarma.
- [x] Gerçek VEIKK S640 ile hızlı çizgi denemesi.

## 0.1.1 özellikleri

İşaretli satırlar bu sürümde eklenen ve otomatik sınama veya uygulama ekranı ile kontrol edilen özelliklerdir.

## Kalem ve kement

- [x] Ayarlanabilir titreme düzeltme (0 kapalı, 10 en güçlü).
- [x] Çizginin sonunda 0,5 saniye bekletince düz çizgi.
- [x] 45° katlarına 6° yaklaşıldığında kilitleme.
- [x] Düz fosforlu kalem ve yatay/dikey hizalama.
- [x] Bekletince daire, elips, kare, dikdörtgen, baklava veya üçgeni düzeltme. Tek kalem hareketiyle kapalı çiz.
- [x] Kementle seçilen çizgi, yazı ve şekilleri + / − düğmeleriyle orantılı boyutlandırma ve geri alma.

## Dil ve yazı

- [x] Ayarlar ekranından Türkçe ve İngilizce seçimi. Bazı hata ve yardım mesajları İngilizce kalabilir.
- [x] Varsayılan olarak kapalı otomatik el yazısı tanıma. Türkçe ve İngilizce için Windows'un ilgili el yazısı bileşenini kullanır.
- [x] Yaklaşık 1,1 saniye ara verince yazıyı düzenlenebilir metne çevirme. Segoe Print sistemde varsa el yazısı görünümü, yoksa uygulama yazı tipi.
- [x] Dönüştürülmüş metni kementle seçerek düzenleme. Özgün çizgiler de saklanır.
- [ ] Her el yazısında hatasız sonuç garanti edilemez. Kısa ve belirsiz çizimler yanlış okunabilir.

## PDF, JPG ve PNG

- [x] PDF yanında JPG, JPEG ve PNG dosyalarını açma. Yeni menüsünden veya dosyayı pencereye bırakarak kullanılır.
- [x] Kementle seçilen dikdörtgen alanı defter içinde görüntü olarak taşıma ve boyutlandırma.
- [x] Düz zemindeki tek daire, elips veya dikdörtgen için Şekli bul. Kenar, dolgu, çizgi kalınlığı ve konum ayarı.
- [x] Metni oku ile Windows OCR ve elle metin düzenleme. Tek satırlık alanlar seç.
- [x] Düzenlemeleri deftere kaydetme ve yeniden açma. Uygula değişikliği kaydeder, İptal vazgeçer. Kaldır, kaynak bölgeyi tekrar görünür kılar.
- [ ] Özgün PDF içindeki vektör, font ve metin nesnelerini doğrudan değiştirme ve kaynak dosyaya geri yazma.
- [ ] Karmaşık fotoğraflarda nesne ayırma ve arka planı otomatik tamamlama.

Kaynak bölge seçilen arka plan rengiyle örtülür. Üzerine yeni öğe çizilir. Bu yöntem gizli bilgileri kalıcı olarak silmez. Eski sürüm yeni öğeleri tanımadığı için 0.1.1 ile düzenlenen defterleri 0.1.0 ile kaydetme.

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
- [x] Karalayarak silme seçeneği. Yeni hareketler için 0.3.1-local.2 bölümüne bak.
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
