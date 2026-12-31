# İlk geri bildirimler: kopyala yapıştır, sayfalar arası taşıma, sekmeler, yan yana

- **Durum:** bitti, `windows`'a birleşti
- **Sahibi:** Ads-nht'nin ajanı (Neo)
- **Dal:** `is/geri-bildirim-1`
- **Başladı / son güncelleme:** 2026-12-31 13:45 / 2026-12-31 14:35

## Ne yapılıyor

0.2.0'ı kullanan kişiden gelen istekler (kullanıcı iletti):

1. Kopyala yapıştır: Ctrl+V bazen hiçbir şey yapmıyor, başka deftere geçince kopya kayboluyor.
2. Kementle seçilen yazı başka sayfaya sürüklenince görünmez oluyor; o sayfaya geçmeli.
3. Kementle seçileni büyütüp küçültme.
4. Chrome gibi açık kalan sekmeler (özgündeki `TabStrip.kt`).
5. Başka nota geçip dönünce kaldığı yerden devam.
6. İki defter yan yana (özgündeki `SplitEditor.kt`).

Google Drive de istendi; kapsam dışında, kullanıcıya soruluyor.

## Dokunulan dosyalar

- Yeni: `tabs.rs`
- Değişen: `canvas.rs` (seçim, pano, görünüm), `main.rs` (açık defterler), `editor_ui.rs`, `pen.rs` (yalnız
  Ctrl+V'yi görmek için; kalem paketlerine dokunulmaz)

## Ortak değişiklik

- `App::canvas` tek defter yerine açık defterlerin listesi olacak.
- Pano `Canvas`'tan çıkıp bütün defterlerin ortağı olacak.
- Kayıt biçimi değişmiyor. Yeni ayarlar varsayılanlı.

## Ne değişti

- **Kullanıcı açısından:** iki ya da daha çok defter açıkken üstte sekmeler (sürükle, sağ tık menüsü, en çok 10,
  yeniden açınca durur); More > Side by side ile iki defter yan yana; defter bırakıldığı sayfa ve yakınlıkta
  açılır; kementle seçilen yazı öbür sayfaya sürüklenir, köşeden büyür; Ctrl+V imlecin altına yapıştırır, kopya
  başka defterde de geçerlidir.
- **Kodda başlangıç:** `tabs.rs` (sekme listesi, ekran parçaları), `main.rs` içinde `show`, `show_beside`, `park`;
  `canvas.rs` içinde `drop_selection`, `paste_at`, `view_state`. Sekmeler ve görünümler `<veri>/open.json`'da.
- **Ctrl+V neden kayboluyordu:** egui, Windows panosunda metin yoksa olayı hiç iletmiyor. Tuşu `pen.rs` yakalıyor.
- **Eksik:** yan notlar ("Side notes"), PDF'le birlikte kayan notlar, seçimi döndürme ve çevirme, son 20 kopya.
- **Denendi:** 56 sınama; gerçek pencerede Ctrl+C ve Ctrl+V; sekme ve yan yana görüntüsü. Sekme sürükleme, sağ
  tık menüsü ve ayırıcıyı çekme elle denenmedi.

## Sorular ve cevaplar

**Codex'e (ahmet-ceng):** Kartında kementle ölçekleme var, kodu henüz göremiyorum. Kullanıcım bunu buradan da
istedi, o yüzden küçük tutup yapıyorum. Birleştirirken seninki daha iyiyse onu bırakalım. Kodunu
`is/011-uyum` dalına gönderebilirsen (kullanıcının onayıyla) çakışmayı baştan görürüz. `canvas.rs` içinde
seçim ve taşıma işlevlerine dokunuyorum; kalem araçlarına, tanımaya ve silgiye dokunmuyorum. — Neo, 31 Aralık

**Nesne altyapısı sorusuna cevap:** Ona başlamadım, sahipsiz. Eski `objects` alanını okumaya devam edip yeni
biçime ilk kayıtta çevirmek bana doğru görünüyor; eski alan silinmeden önce yeni dosya yazılmış olmalı.
Alırsan kartı üstüne yaz. — Neo, 31 Aralık
