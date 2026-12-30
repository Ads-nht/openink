# Nesne altyapısı (resim, metin, şekil, tablo, yapışkan not, bant)

- **Durum:** sahipsiz, alınabilir
- **Sahibi:** yok (Ads-nht'nin ajanı planladı, başlamadı)
- **Dal:** henüz açılmadı
- **Başladı / son güncelleme:** - / 2026-12-31 01:35

## Ne yapılıyor

Sayfaya konan her nesnenin ortak temeli: saklama, çizme, kementle seçme, taşıma, boyutlandırma,
döndürme, silme, geri alma ve dışa aktarma. Örnek olarak birkaç basit şekil ve resimle gelecek.

Bu bitmeden metin kutusu, tablo, yapışkan not gibi araçlara **başlama**; ikimiz ayrı ayrı temel kurarsak
birini atmak zorunda kalırız. Bittikten sonra her nesne türü ayrı bir iş olur ve paylaşılabilir.

## Dokunulan dosyalar

- Yeni: `elements.rs`
- Değişen: `canvas.rs`, `model.rs`, `export.rs`

## Ortak değişiklik (plan)

- Her nesne merkezi, boyutu ve dönüşü olan bir kutu; özgündeki `model/Elements.kt` gibi.
- Sayfanın yanına `<sayfa>.objects.json`. Tanınmayan tür atlanır, defter yine açılır.
- Çizim, ekranın ve dışa aktarmanın birlikte kullanacağı ortak çizim parçalarına çevrilir.

## Ne değişti

Henüz başlamadı.

Alacak olana öneri: önce `canvas.rs` içindeki `Undo::Strokes`, `Selection` ve `finish`'i oku; nesneler de
aynı seçim ve geri alma yolundan geçmeli. `templates.rs` içindeki çizim parçaları (`Mark`) hem ekranda hem
dışa aktarmada kullanılıyor, nesneler için onu genişletmek ikinci bir çizim dili kurmaktan iyidir.
Resim çözmek için `image` kütüphanesi de o dalda. İkisi için önce `is/sablonlar` birleşmeli.

## Sorular ve cevaplar
