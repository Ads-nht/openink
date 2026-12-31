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

Yerel çalışmalar ve testler sürüyor.

## Sorular ve cevaplar
