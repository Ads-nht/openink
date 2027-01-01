# Kalem araçları ve düzeltilmiş yazıda silgi

- **Durum:** sürüyor
- **Sahibi:** ahmet-ceng adına Codex
- **Dal:** yerel is/011-uyum, bekleyen şablon birleşimi korunuyor
- **Başladı:** 31 Aralık 2026 06.50

## Ne yapılıyor

Kullanıcı düzeltilen yazının normal mürekkep gibi silinmesini ve kalem çubuğunda tanıma düğmesini istedi. Tahmin, basınç kalibrasyonu, satır ve aralık düzenleme, karalama silgisi, yan tuş işlevleri, dairesel menü, eğim, otomatik kaydırma, gecikme ölçümü ve kişisel yazı profili eklenecek.

## Dokunulan dosyalar

src/canvas.rs ve alt modülleri, src/editor_ui.rs ve alt modülleri, src/assist.rs, src/ink.rs, src/recognize.rs, gerekirse src/main.rs, src/export ve src/library_ui alt modülleri, testler ve özellik belgeleri.

## Ortak değişiklik

Ham giriş, inputs ve raw_input_hook ile kayıt biçimi ve ortak arayüz imzaları korunacak. Ayarlarda varsayılanlı yeni tercihler var. Yeni araç çubuğu düğmeleri kullanıcının isteğiyle eklenecek. Kaynak kodu onay bekliyor.

## Ne değişti

0.2.0-local.2 yerelde derlendi. Kalem çubuğunda yazı düzeltme ve tablet paneli, kısmi silgide harflerin normal mürekkebe dönüşmesi, tüm çizgi modunda kelime silme ve silgiyi seçili tutma eklendi. Tahmin, basınç, eğim, aralık, karalama, tuşlar, dairesel menü, otomatik kaydırma, paket yaşı ve kişisel profil dahil. Standart kayıt biçimi değişmedi. 82 test geçti. Windows yapay kalemiyle araç çubuğu, tanınmış yazıyı silme ve geri alma, basınç kalibrasyonu ve dairesel menü denendi. Kaynak onayı bekleniyor.

VEIKK S640 ile 0.2.0-local.2 ölçüm derlemesinde basınç verisi alındı. Kullanıcı hızlı çizgilerin akıcı olduğunu doğruladı. Son Windows kalem paketinden çizim komutunun gönderilmesine kadar ilk 9 çizgide 845 karede ortanca 2,03 ms, yüzde 95 değeri 4,34 ms. Silgi modunda 189 karede sırasıyla 2,27 ve 4,42 ms. Fiziksel ekran gecikmesi dahil değil. İlk denemede kısmi silme sonrası araç kaleme döndü. Kaleme otomatik dönüş kapalıyken iki harfin ayrı ayrı kısmen silindiği henüz doğrulanmadı.

## Silgi ve yazı tanıma takibi

Fiziksel denemeden sonra şablonlar ve güncel windows yerelde birleştiriliyor. Silginin seçili kalması, düzeltilmiş metne isabet, geç gelen tanıma sonuçları ve yuvarlak harfler sınanacak. Yukarıdaki dosyalara ek olarak birleşim için Cargo.toml, Cargo.lock, src/dialogs.rs, src/export_ui.rs, src/pen.rs ve gerekirse examples/fake_pen.rs. Neo'nun sekme, Android kalemi ve kement işlemleri korunacak. Kod gönderimi için kullanıcı onayı bekleniyor.

Şablonların yeni PageStyle alanları için src/android_file.rs içinde eski Android sayfalarına varsayılan değer eklenmesi gerekiyor. src/android_pen.rs değişmiyor.

## Sorular ve cevaplar
