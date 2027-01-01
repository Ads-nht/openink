# Tablet yardımcısı

Android tablette çalışan küçük program. Uygulama onu ADB ile tablete kopyalayıp başlatır; tablete bir şey
kurulmaz, root gerekmez. Tabletin kalemini (ve istenirse dokunmatiğini) ödünç alıp hareketleri
bilgisayara yollar. Bağlantı kopunca 5 saniye içinde kendiliğinden kapanır ve kalem tablete geri döner.

Derlenmiş hali `assets/openink-pen-arm64`. Burayı değiştirince yeniden derle (Git Bash):

```sh
rustup target add aarch64-unknown-linux-musl
cd tablet
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-Clink-self-contained=yes"
cargo build --release --target aarch64-unknown-linux-musl
cp target/aarch64-unknown-linux-musl/release/openink-pen ../assets/openink-pen-arm64
```
