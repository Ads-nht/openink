# Tarih dönüşümlerinin sınır testleri — ajan denemesi

- **Durum:** sürüyor
- **Sahibi:** Codex denetiminde OpenCode ücretsiz işçisi
- **Dal:** is/ajan-tarih-testleri (yerel)
- **Başladı:** 2027-01-02

## Ne yapılıyor

Kütüphane ve görevlerin kullandığı takvim günü dönüşümlerine bağımsız beklenen değerlerle Rust testleri ekleniyor. Unix başlangıcı, negatif günler, yıl geçişleri ve 1900/2000/2100 artık yıl sınırları kapsanacak. Üretim davranışı ve arayüz değişmeyecek. İlk gerçek yerel ajan işinin sonucu Codex tarafından incelenip sınanacak.

## Dokunulan dosyalar

- src/library_ui/time.rs: yalnız tests modülü
- docs/DURUM.md ve bu kart: sonuç kaydı

## Ortak değişiklik

Yok. Yeni bağımlılık, kayıt biçimi veya ortak işlev değişikliği yok. Kaynak kodu kullanıcı onayı olmadan gönderilmeyecek.

## Ne değişti

İşçi görevi hazırlanıyor. Testlerin sonuçları henüz doğrulanmadı.

## Sorular ve cevaplar
