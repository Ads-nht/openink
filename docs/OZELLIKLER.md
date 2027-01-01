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
- [~] Geri al / yinele
- [ ] Hızlı silerken büyüyen silgi, karalayarak silme
- [~] Düz fosforlu, kalemi bekletince düz çizgi (45° kilidi), titreme düzeltme kaydırıcısı
- [~] Bekletince şekle dönüşen çizim (temel şekiller)
- [ ] Kement: [~] seç, taşı, sil, çoğalt, renk, boyut · [ ] döndür, çevir, yalnız belli türler, ekran görüntüsü
- [~] İsteğe bağlı Windows el yazısı tanıma ve özgün yazıyı geri yükleme. Tidy up ayrı iş.
- [ ] Boşluk ekleme

## 2. Sayfa ve defter

- [~] Sayfalı defter ve sonsuz tuval, otomatik kayıt
- [~] Çizgisiz, çizgili, kareli, noktalı kâğıt · [~] kalan 14 şablon, kendi şablonların
- [~] Sayfa düzenleyici: sırala, çoğalt, çoklu seçim · [~] ekle, sil, yer imi
- [ ] Sonsuz tuvalde küçük harita, hızlı kaydırma tutamağı
- [ ] Sekmeler, iki defter yan yana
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

- [ ] Resim (kırpma, çerçeve, saydamlık)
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
