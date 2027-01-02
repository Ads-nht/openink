# Kement seçimini yatay ve dikey çevirme

- **Durum:** bitti (yerel; kaynak gönderilmedi)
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

- Güncel windows 0.4.0 (`a6c3892`) üzerine tamamlandı; pano/resim ve F11 değişiklikleri korundu.
- Seçim çubuğunda Copy öncesindeki Turn / Çevir menüsüne yatay ve dikey çevirme eklendi. Kayıt biçimi aynı; tek adım geri al/yinele. Resimli veya karma seçimde menü gizli, mürekkep dışındaki nesneler kapsam dışında.
- Ücretsiz DeepSeek incelemeyi uzattığı için değişiklik üretmeden durduruldu. Ücretsiz Nemotron taslağı hazırladı. Codex seçimi erken boşaltan işlev hatasını, yanlış simge/konum/menü düzenini düzeltti; koruma ve dört bağımsız test ekledi. İşçinin tamamlandı raporu doğruluk kanıtı sayılmadı.
- Codex: `cargo test --locked --offline --bin openink -- --test-threads=1`: 111 geçti, 0 başarısız, 4 yardımcı test atlandı. `cargo build --locked --offline --bin openink --features screenshots` geçti. Yalnız mevcut PLACEHOLDER_ICON uyarısı var.
- Ayrı OPENINK_DATA ile gerçek pencerede iki menü seçeneği, Ctrl+Z/Ctrl+Y, kayıt ve yeniden açma denendi. Diskteki üç çizginin tüm konumları ile stil/basınç/zaman değerleri ayrıca okundu ve beklenen sonuçla eşleşti.
- Önce/sonra görüntüleri, özgün lasso.webp ve Kotlin ContextBars/SelectionUi konumu karşılaştırıldı. Açık/koyu/tam siyah ve Türkçe menü incelendi; komşu düzenleyici yerleşimi korundu.
- Sınır: fiziksel tablet denenmedi. Otomasyonla dikdörtgen kement sürüklemesi seçim oluşturmadı; menü denemelerinde mevcut debug seçim hazırlığı kullanıldı. Kement giriş kodu değişmedi, mevcut kement testleri geçti.
- Yerel deneme uygulaması hazır; sürüm numarası/release değişmedi. Kaynak yayını ayrıca kullanıcı onayına bağlı.
