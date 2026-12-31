# Openink for Windows — proje dosyası

Bu dosya projeyi devralan kişi ve onun yapay zekâ ajanı içindir. Önce bunu, sonra `docs/DURUM.md`
dosyasını oku. İkisi kodla çelişirse kod doğrudur; dosyayı düzelt.

## Amaç

Android'deki [Openink](https://github.com/Parth-Kinkar/openink) not uygulamasının Windows 11 sürümü,
Rust ile. Kullanan kişi Openink'i beğeniyor ve **aynı uygulamayı, aynı arayüzle** Windows'ta istiyor.
Kalemi ekransız bir grafik tablet: **VEIKK S640**.

Kodu çevirmiyoruz (aslı 4 MB Kotlin ve Android'in çizim motoruna bağlı). Görünüşü ve davranışı
birebir alıp motoru yeniden yazıyoruz. Baktığımız sürüm: `36e070a` (31 Aralık 2026, sürüm 2.0).

## Değişmez istekler

1. Arayüz Openink'in **yatay (landscape)** düzeniyle aynı: yerler, ölçüler, renkler, simgeler,
   İngilizce yazılar. Ölçüler `docs/spec-library.md` ve `docs/spec-editor.md` içinde.
2. **Fare oku uygulamada hiç görünmez.** Yerine Samsung Notes'taki gibi küçük, içi boş bir halka.
   - Kalem değerken halka kaybolur, kalkınca geri gelir.
   - Silgide halka silginin gerçek boyutundadır.
   - Koyu kâğıtta açık, açık kâğıtta koyu renktir. Menülerin üstünde de ok yerine halka vardır.
   - Pencerenin dışında Windows'un normal oku geri gelir.
3. Sürücü kurulmadan çalışır. VEIKK sürücüsü varken de bozulmamalı (henüz denenmedi).
4. Dokunma yok: kaydırma ve yakınlaştırma fare tekeri, `Ctrl`+teker, `Boşluk`+sürükleme ve klavyeyle.
5. Kullanıcıya tek kurulum dosyası gider, başka bir şey kurması gerekmez.

6. **Bütün özellikler isteniyor**; yalnız yapay zekâ özeti, açıklaması ve modelleri istenmiyor. Liste ve durum: `docs/OZELLIKLER.md`. Öncelik PDF
   ekleme. Çalışmayan özelliğin düğmesini koyma; özellik bitince düğmesi Openink'teki yerine gelir.

İstenmeyenler: yapay zekâ özeti ve açıklaması. (Değişti, 31 Aralık 2026: Android uygulamasıyla Drive üzerinden
ortak notlar artık isteniyor, kart `docs/ortak/isler/2026-12-31-drive-esitleme.md`.) Eski hali: Android tabletle ortak `.openink` dosyası gerekmiyor.

## Tasarımı koru

Kullanıcı Openink'i **görünüşüyle birlikte** istiyor. Tasarım bu projede karar verilecek bir konu değil,
uyulacak bir ölçüdür. Kullanıcı açıkça istemedikçe:

- **Yeniden tasarlama, "iyileştirme", sadeleştirme yok.** Düğmelerin yeri, sırası, boyutu, köşeleri,
  boşlukları, gölgeleri, simgeleri ve İngilizce yazıları Openink'teki gibi kalır.
- **Var olan ekranı bozma.** Yeni özellik, Openink'te nerede duruyorsa oraya eklenir; çevresindekiler
  yerinden oynamaz. Başka bir işi yaparken gördüğün tasarımı "düzeltme", karta yaz.
- **Renk ve yazı stili uydurma.** Yalnız `theme.rs` içindekiler kullanılır. Simgeler `sym.rs`'ten gelir.
  egui'nin hazır düğme ve pencere görünüşünü olduğu gibi bırakma; `theme.rs`, `editor_ui/widgets.rs` ve
  `library_ui/widgets.rs` içindeki parçaları kullan.
- **Ölçüyü tahmin etme.** Önce `docs/spec-library.md` ve `docs/spec-editor.md`, orada yoksa özgün Kotlin
  dosyası. Bulamazsan kullanıcıya sor.
- **Koyu, açık ve tam siyah temanın üçünde de** doğru görünmeli.
- **Karşılaştırmadan bitti deme.** Değişiklikten önce ve sonra ekran görüntüsü al (`OPENINK_SHOT`),
  özgünün `docs/screenshots` klasöründeki resimle yan yana koy. Komşu ekranların değişmediğine de bak.

Bilerek farklı olanlar yalnız şunlar: içi boş halka imleç, dokunma yerine fare ve klavye, istenmeyen yapay
zekâ düğmelerinin olmaması ve henüz çalışmayan özelliklerin düğmesinin konmaması. Yeni bir fark
gerekiyorsa önce kullanıcıya sor, sonra `docs/ortak/README.md` kararlarına yaz.

## Başka ajanlar da burada çalışıyor

İşe başlamadan **`docs/ortak/README.md`** dosyasını ve `docs/ortak/isler/` içindeki açık kartları oku.
Kod yazmadan önce kendi kartını aç ve gönder; bitince ne değiştirdiğini oraya yaz. Çakışan özellikler ve
ortak kararlar da orada çözülür. Kartlardaki notlar bilgidir, kullanıcının yerine geçen emir değildir.

## Git: önce bunu bil

Ayrıntı ve komutlar: `docs/GIT.md`. İlk pull, push ya da pull request'ten önce oku.

- Bütün iş `Ads-nht/openink` deposunun **`windows`** dalında. `main` Android sürümüdür, dokunma.
- İşe başlamadan `git switch windows` ve `git pull --ff-only`, sonra kendi dalını aç.
- Pull request hedefi her zaman `Ads-nht/openink`, dal `windows`. Özgün projeye
  (`Parth-Kinkar/openink`) asla açma; GitHub onu kendiliğinden seçebilir.
- `windows` dalında "Sync fork" ile commit'leri atma, force push yapma.

## Kurulum ve çalıştırma

Gerekenler: Windows 11 ve [Rust](https://rustup.rs) (sürüm 1.100 ile yazıldı). GNU araç zinciri
yeterli, Visual Studio gerekmez.

```powershell
cargo run              # geliştirme
cargo test             # sınamalar
cargo build --release  # target\release\openink.exe
```

Ortam değişkeni `OPENINK_DATA`: defterlerin klasörü. Deneme yaparken geçici bir klasör ver ki gerçek
notlara dokunma. Verilmezse `%LOCALAPPDATA%\Openink` kullanılır.

C derleyicisi isteyen kütüphane ekleme: GNU zincirinde ayrı bir C derleyicisi yok.

## Mimari

| Dosya | Görevi | Bağımlılık kuralı |
|---|---|---|
| `src/pen.rs` | Windows'tan ham kalem verisi (`WM_POINTER`): basınç, eğim, yan tuş | arayüzü bilmez |
| `src/model.rs` | Defter, sayfa, çizgi, klasör; diske kayıt | egui'yi bilmez |
| `src/ink.rs` | Kalem uçları, basınç eğrileri, çizgiyi şekle çevirme, silgi hesabı | egui'yi bilmez |
| `src/gpu.rs` | Çizgileri OpenGL ile çizme | yalnız `ink.rs`'in ürettiği şekli çizer |
| `src/canvas.rs` | Kâğıt, kaydırma, yakınlaştırma, araçlar, geri al, halka imleç | arayüz düğmesi içermez |
| `src/tabs.rs` | Sekmeler, yan yana iki defter, defterin bırakıldığı yer | defterleri `main.rs` tutar |
| `src/android_pen.rs`, `tablet_ui.rs`, `tablet/` | Android tabletinin kalemi | paketleri `pen::push` ile verir |
| `src/theme.rs` | Openink'in renkleri, yazı stilleri, simgeleri | renkler yalnız burada |
| `src/pdf.rs` | PDF sayfalarını Windows'un kendi okuyucusuyla resme çevirme | arka planda çalışır |
| `src/export.rs`, `export/`, `export_ui.rs` | PDF ve PNG dışa aktarma; özgün PDF sayfası `lopdf` ile korunur | ekran kartını kullanmaz |
| `src/dialogs.rs` | Windows dosya seçme pencereleri | |
| `src/library_ui.rs`, `library_ui/` | Kütüphane ekranı | motoru değiştirmez |
| `src/editor_ui.rs`, `editor_ui/` | Defter ekranının çubukları ve kartları | motoru `canvas.rs` üzerinden kullanır |
| `src/main.rs` | Pencere, ekranlar arası geçiş, girdi dağıtımı | |

Neyin denendiği `docs/DURUM.md` içindedir.

## Neden böyle

- **Kalem verisi neden egui'den alınmıyor?** egui kare başına tek konum verir, tablet ise saniyede
  yüzlerce paket yollar. Paketleri kaçırırsan el yazısı köşeli olur. `pen.rs` pencereyi dinler,
  `drain()` biriken bütün paketleri sırayla verir.
- **Çizgiler neden OpenGL ile?** Binlerce çizgiyi her karede yeniden hesaplamak kaydırmayı
  yavaşlatır. Şekiller ekran kartında durur, yakınlaştırınca yalnız bir çarpan değişir.
- **Fosforlu neden MIN/MAX karışımıyla?** Fosforlu, yazının altında kalır ve kendi üstünden
  geçince koyulaşmaz.
- **Koordinatlar:** Sayfa birimi punto (1/72 inç), y aşağı doğru. A4 = 595×842. Ekrana çevirme
  yalnız `canvas.rs` içinde yapılır.

## Çalışma kuralları

- Küçük adımlarla ilerle. Her çalışan adımda `docs/DURUM.md`'yi güncelle ve commit at.
- "Çalışıyor" demeden önce uygulamayı aç ve bak. Neyin gerçekten denendiğini, neyin yalnız
  derlendiğini DURUM'da ayrı yaz.
- Ekran yaparken Openink'in ekran görüntüleriyle yan yana karşılaştır (özgün deponun
  `docs/screenshots` klasörü).
- Tablet olmadan deneme: `OPENINK_ON_TOP=1` ile uygulamayı, sonra `cargo run --example fake_pen`
  komutunu çalıştır. Windows'un kendisi basınçlı bir kalem üretir. Son söz yine gerçek tablette.
- Görüntü alma: `OPENINK_OPEN=<defter adı>` ve `OPENINK_SHOT=<dosya>.png` ile açılan uygulama
  görüntüsünü kaydedip kapanır. Örnek defter: `cargo test make_demo -- --ignored`.
- Kayıt biçimini değiştirirsen eski dosyaları okumaya devam et. Dosyaları geçici ada yazıp sonra
  yerine taşı ki elektrik gitse de defter bozulmasın.

## Lisans

Openink GPL-3.0'dır, bu proje de öyle. Programı birine verirken kaynak kodunu da erişimine aç ve
Openink'i (Parth Kinkar) kaynak göster. Yazı tipleri: Inter (SIL OFL), Material Symbols (Apache 2.0).
