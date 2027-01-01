# Openink Windows 0.2.0 yerel deneme

- [x] 0.1.1 özellikleriyle birlikte görevler ve not grafiği.
- [x] 18 şablonun PDF ve PNG çıktıları.
- [x] Kendi şablonların ve sayfa düzenleyici.
- [x] Sayfa çoğaltıldığında dönüştürülmüş metni ve düzenlenen bölgeleri bağımsız kopyalama.
- [x] Düzenlenmiş alanları PDF ve PNG olarak dışa aktarma.
- [ ] Gerçek VEIKK S640 denemesi.

## 0.1.1 özellikleri

İşaretli satırlar bu sürümde eklenen ve otomatik sınama veya uygulama ekranı ile kontrol edilen özelliklerdir. Gerçek VEIKK S640 ile kullanıcı testi yapılmadı.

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
