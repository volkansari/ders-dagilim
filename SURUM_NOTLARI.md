## Yenilikler

- **OR-Tools otomatik kurulur.** Uygulama artık OR-Tools olmadan açılır. İlk otomatik dağıtımda OR-Tools 9.15'i Google'ın GitHub sayfasından indirir (45–90 MB), SHA-256 özetini doğrular ve kullanıcının veri klasörüne kurar. Yönetici yetkisi gerekmez.
- İnternete kapalı bilgisayarlar için: `dersdagilim-cli ortools-kur --arsiv <dosya>`.
- **Windows'ta dağıtım başlarken çökme giderildi.** "Durdur" düğmesi de artık Windows'ta aramayı kesiyor.
- Flutter Web istemcisi pakete eklendi.

## Paketler (yalnızca 64-bit)

| Dosya | Sistem |
|---|---|
| `dersdagilim-windows-x64.zip` | Windows x64 |
| `dersdagilim-linux-x64.tar.gz` | Linux x64 (glibc 2.38+, ör. Ubuntu 24.04) |
| `dersdagilim-macos-intel.tar.gz` | macOS Intel |
| `dersdagilim-macos-apple-silicon.tar.gz` | macOS Apple Silicon |
| `dersdagilim-flutter-web.zip` | Flutter Web istemcisi (bir web sunucusuyla yayınlanır) |

Klasörün tamamını çıkarın; köprü kitaplığı uygulamayla aynı klasörde durmalıdır.

- **Windows:** güncel [Visual C++ 2015-2022 (x64)](https://aka.ms/vs/17/release/vc_redist.x64.exe) paketi gerekir. Uygulama imzasız olduğu için SmartScreen uyarı verebilir.
- **macOS:** uygulama imzasızdır. Açılması engellenirse klasörde `xattr -dr com.apple.quarantine .` komutunu çalıştırın.
