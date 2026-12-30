# Git: kodu alma, güncelleme, gönderme

Bu dosya yapay zekâ ajanları içindir. Komutlar PowerShell'de çalışır.

## Depolar ve dallar

| Yer | Ne |
|---|---|
| `Ads-nht/openink`, dal `windows` | **Bu proje.** Rust ile Windows sürümü, varsayılan dal. Bütün iş burada |
| `Ads-nht/openink`, dal `main` | Android sürümünün kopyası (Kotlin). Yalnız okumak için, buraya iş koyma |
| `Parth-Kinkar/openink` | Özgün Android projesi. Buraya hiçbir şey gönderilmez |

`windows` ile `main` dallarının ortak geçmişi yoktur. Birbirine birleştirme (merge) ya da rebase yapma.

## Yapma

- GitHub'da `windows` dalındayken **Sync fork > Discard commits**: Rust kodunu Android koduyla değiştirir.
- **Özgün projeye pull request açma.** GitHub'ın "Contribute" ve "Compare & pull request" düğmeleri ile
  `gh pr create` hedef olarak onu seçebilir. Göndermeden önce hedefi oku: `Ads-nht/openink`, dal `windows`.
- `windows` dalına `git push --force`, kaydedilmemiş değişiklik varken `git reset --hard`.
- `target`, `.cargo-home`, `.work`, `paket` klasörlerini ya da notların durduğu klasörü commit etme.

Push ve pull request herkese açık bir yere yazmaktır; kullanıcı istemeden yapma.

## İlk kez alma

```powershell
git clone https://github.com/Ads-nht/openink.git openink-windows
cd openink-windows
git status        # "On branch windows" yazmalı
cargo test
cargo run
```

Klasörde `Cargo.toml` yoksa yanlış daldasın: `git switch windows`.

## Her işe başlarken güncelleme (pull)

```powershell
git switch windows
git status                  # boş olmalı; değilse önce commit et
git pull --ff-only
```

`--ff-only` hata verirse yerelde GitHub'da olmayan commit var demektir. Onları silme:

```powershell
git pull --rebase
```

Çakışma çıkarsa iki tarafın da ne yapmak istediğini oku ve ikisini de koru, sonra
`git add <dosya>` ve `git rebase --continue`. Emin değilsen `git rebase --abort` ile eski hale dön ve
kullanıcıya sor. `Cargo.lock` çakışırsa GitHub'daki halini al ve `cargo build` çalıştır; eksikleri
kendisi ekler.

Güncelledikten sonra `docs/ortak/isler/` kartlarını yeniden oku: başkası senin yapacağın işe başlamış
olabilir.

## Çalışma

Önce işin kartını aç ve gönder (`docs/ortak/README.md`), sonra:

```powershell
git switch -c is/kisa-ad     # örnek: is/metin-kutusu
```

- Bir dal, bir iş. Küçük ve çalışan adımlarla commit at.
- Commit öncesi `cargo test` geçmeli. Sonucu ve neyin elle denenmediğini `docs/DURUM.md`'ye,
  özelliğin işaretini `docs/OZELLIKLER.md`'ye yaz.
- Aynı anda birden fazla ajan çalışıyorsa her birine ayrı çalışma kopyası ver, aynı klasörde
  çalışmasınlar: `git worktree add .work/<ad> -b is/<ad>`

## Gönderme

Kullanıcının `Ads-nht/openink` deposuna yazma izni **varsa**:

```powershell
git push -u origin is/kisa-ad
```

**Yoksa** kullanıcı önce GitHub'da `Ads-nht/openink` deposunu fork'lar, sonra:

```powershell
git remote add benim https://github.com/<kullanici>/openink.git
git push -u benim is/kisa-ad
```

İki durumda da pull request'in hedefi elle belirtilir:

```powershell
gh pr create --repo Ads-nht/openink --base windows
```

`gh` yoksa tarayıcıda aç: base repository `Ads-nht/openink`, base `windows`.

GitHub girişi istenirse kullanıcı kendisi yapar; şifre ya da anahtar isteme, dosyalara yazma.

## Özgün Openink'in koduna bakma

Bir özelliğin asıl davranışını oradan oku. Proje klasörünün **dışına** indir:

```powershell
git clone --depth 1 https://github.com/Parth-Kinkar/openink.git ..\openink-android
```

Bu projenin baktığı sürüm `36e070a`. Daha yenisi farklı davranabilir.
