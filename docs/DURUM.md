# Durum

Son güncelleme: 31 Aralık 2026. Bu dosya her adımda güncellenir.

## Dosyalar

| Dosya | Durum |
|---|---|
| `src/pen.rs` | Yazıldı, henüz derlenmedi, tabletle denenmedi |
| Diğerleri | Henüz yazılmadı |

## Tablet hakkında ölçülenler

VEIKK S640, USB kimliği `2FEB:0001`, Windows 11, VEIKK sürücüsü kurulu değilken:

- Windows cihazı harici kalem olarak tanıyor.
- Bildirdiği alan 0-32767 × 0-32767, basınç 0-16383, eğim -127..127; yan tuş ve silgi var.
- Bunlar cihazın **bildirdiği** özellikler. Kalemin gerçekten ne gönderdiği çizilerek denenmedi.

## Sıradaki işler

1. Temel: pencere, halka imleç, basınçlı çizim.
2. Defterler: sayfalı ve sonsuz tuval, kalem türleri, fosforlu, silgi, geri al, otomatik kayıt.
3. Arayüz: kütüphane ve defter ekranı, ölçüler `spec-*.md` dosyalarından.
4. Ders özellikleri: PDF açıp üstüne yazma, PDF/PNG çıktısı, kement, sekmeler.
5. Kurulum dosyası.
6. Zengin araçlar: şekil, metin, tablo, yapışkan not, cetvel, bant, lazer, şablonlar, ses kaydı.
7. Kalanlar: görevler, not grafiği, odak, Google Drive eşitleme, yapay zekâ özeti, el yazısı arama.
   El yazısı tanıma (özellikle Türkçe) ve cihazda çalışan yapay zekâ en riskli kısımlar.

## Defter ekranının çubukları (`editor` dalı)

`src/editor_ui.rs` + `src/editor_ui/`: üç çubuk, araç ayar çubukları ve kartları, renk seçici, sayfa
şablonu, Pages şeridi, sayfa/yakınlaştırma etiketi, kement seçim çubuğu yazıldı.

Yalnız ekran görüntüsüyle bakıldı (`OPENINK_VIEW`, yalnız geliştirme derlemesinde). Tıklama, kalem ve
tabletle hiçbiri denenmedi.
