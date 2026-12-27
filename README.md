# Ders Dağılım v2

Ders Dağılım v2, ders programlarını **Google OR-Tools CP-SAT** kısıt çözücüsüyle
oluşturan bir Rust masaüstü uygulamasıdır.

## Özellikler

| Özellik | Açıklama |
|---|---|
| Dil / arayüz | Rust + egui (Windows, Linux, macOS) |
| Dağıtım | Google OR-Tools CP-SAT |
| Sonuç kalitesi | Önce tüm dersleri yerleştirmeyi dener, olmazsa en çok saati yerleştirir; ardından boş saatleri azaltır |
| Durdurma | Durdurulduğunda o ana kadarki en iyi çözüm uygulanır |
| Program iyileştirme | Mevcut yerleşim ipucu olarak kullanılabilir; istenirse yerleşmiş dersler sabitlenir |
| Dosya biçimi | `.dprg` |
| El programları | PDF, Excel (`.xlsx`) ve Word (`.docx`) |
| Komut satırı | `dersdagilim-cli` |
| Çözücü kurulumu | OR-Tools yoksa ilk dağıtımda otomatik indirilir ve kurulur |

Korunan kurallar:

* Yerleşim şekli (ör. `2+2+1`): her bölüm **farklı bir güne**, **ardışık saatlerle** yerleşir.
* Bir dersin konabileceği saatler: okul ∧ ders ∧ sınıf ∧ öğretmen ∧ derslik koşulları.
* Aynı öğretmen ve aynı derslik aynı saatte tek derse girer.
* Sınıf grupları: "Tüm Sınıf" dersi sınıfın bütün gruplarıyla çakışır; **farklı gruplar
  (ör. Kız / Erkek Beden Eğitimi) aynı saatte paralel ders yapabilir.**
* Derslik seçilmemiş derslerde derslik denetlenmez.

## Dağıtım modeli (özet)

`src/cozucu/mod.rs` içinde kurulur:

* `x[t,b,g,s]` — t dersinin b. bölümü g günü s. saatte başlar (yalnızca tüm saatleri
  uygun olan başlangıçlar için değişken üretilir).
* `y[t]` — t dersi yerleşti. Her bölüm için `Σx = y[t]` (ders ya tamamen yerleşir ya hiç).
* Her ders her gün en fazla bir bölüm; eşit uzunluktaki bölümler gün sırasına dizilir
  (simetri kırma).
* Her öğretmen / derslik / sınıf-grup için her saatte en fazla bir ders.

Çözüm aşamaları:

1. **Hepsi birlikte:** tüm dersler zorunlu tutulur (saf uygunluk problemi; genellikle
   saniyeler sürer).
2. **En çok saat:** hepsi sığmıyorsa yerleşen toplam ders saati en büyüklenir;
   yerleşmeyen dersler listelenir.
3. **Düzeltme:** yerleşen saat korunarak öğretmen ve sınıf programlarındaki
   bölünmeler (boş saatler; öğretmenler için dağınık günler) azaltılır.
   Ağırlıkları dağıtım penceresinden ayarlanır (0 = kapalı).

Örnek ölçümler (tek çekirdekli test makinesi): 12 sınıf / 168 ders → tüm dersler
0,6 sn'de; 20 sınıf / 280 ders → 5 sn'de yerleşti. Çok çekirdekli bilgisayarlarda
daha hızlıdır.

## Hazır paketler

[Releases](https://github.com/volkansari/ders-dagilim/releases) sayfasından sisteminize uygun
64-bit paketi indirip klasörün tamamını açın ve `dersdagilim` uygulamasını çalıştırın.

Uygulama OR-Tools olmadan açılır; bilgi girişi, elle yerleştirme ve raporlar için OR-Tools
gerekmez. İlk otomatik dağıtımda OR-Tools 9.15 Google'ın GitHub sayfasından indirilir (45–90 MB),
SHA-256 özeti doğrulanır ve kullanıcının veri klasörüne kurulur. Yönetici yetkisi gerekmez.

| Sistem | Kurulum klasörü |
|---|---|
| Windows | `%LOCALAPPDATA%\DersDagilim` |
| Linux | `~/.local/share/DersDagilim` |
| macOS | `~/Library/Application Support/DersDagilim` |

`DERSDAGILIM_VERI` ortam değişkeni bu klasörü değiştirir. İnternete kapalı bilgisayarda aşağıdaki
"Google OR-Tools (C++)" bölümündeki arşivi başka yerden indirip şu komutla kurun:

```bash
dersdagilim-cli ortools-kur --arsiv or-tools_x64_VisualStudio2022_cpp_v9.15.6755.zip
```

## Kaynaktan derleme

### 1. Rust

<https://rustup.rs> adresinden kurun (Rust **1.95 veya üstü** gerekir).

### 2. Google OR-Tools (C++)

<https://github.com/google/or-tools/releases> adresinden işletim sisteminize uygun
**C++** arşivini indirip açın (test edilen sürüm: **v9.15**):

* Linux: `or-tools_amd64_ubuntu-24.04_cpp_v9.15.6755.tar.gz` (dağıtımınıza uygun olanı)
* macOS: `or-tools_arm64_macOS-..._cpp_v9.15....tar.gz`
* Windows: `or-tools_x64_VisualStudio2022_cpp_v9.15.6755.zip`

Sonra `ORTOOLS_PREFIX` ortam değişkenini arşivin açıldığı klasöre ayarlayın:

```bash
# Linux / macOS
sudo mkdir -p /opt/ortools
sudo tar xzf or-tools_*_cpp_v9.15.*.tar.gz -C /opt/ortools --strip-components=1
export ORTOOLS_PREFIX=/opt/ortools      # /opt/ortools ise bu satır gerekmez
```

```powershell
# Windows (PowerShell) — Visual Studio 2022 "C++ ile masaüstü geliştirme" gerekir
$env:ORTOOLS_PREFIX = "C:\ortools"
```

### 3. Derleme

```bash
cargo build --release
```

Komut çözücü köprüsünü de derler. OR-Tools yalnızca köprü için gerekir; yalnız uygulamayı
derlemek için `cargo build --release -p dersdagilim` yeterlidir.

Çıktılar `target/release/` altındadır:

* `dersdagilim` — masaüstü uygulaması
* `dersdagilim-cli` — komut satırı aracı
* `dd_cpsat_kopru.dll` / `libdd_cpsat_kopru.so` / `.dylib` — çözücü köprüsü; uygulamayla
  aynı klasörde durmalıdır

Yalnızca komut satırı aracı (arayüz kütüphaneleri olmadan, ör. sunucu için):

```bash
cargo build --release --no-default-features
```

Testler (OR-Tools ile gerçek çözümler dahil):

```bash
cargo build --release                                     # köprüyü derler
cargo run --release --bin dersdagilim-cli -- ortools-kur  # OR-Tools kurulu değilse
cargo test --release
```

## Flutter Web istemcisi

Flutter istemcisi `flutter_client/` içindedir ve kurulu masaüstü uygulamasının yerel API'sine
bağlanır. Masaüstü uygulamasında **Bağlantı → Web Köprüsü** ile API'yi başlatın. Servis
yalnızca `127.0.0.1:41731` üzerinde dinler.

Geliştirme:

```bash
cd flutter_client
flutter pub get
flutter run -d chrome --web-port 5000
```

Flutter Web üretim paketi `flutter build web` ile `flutter_client/build/web/` altına çıkar.

Flutter sayfasında API adresini ve masaüstü penceresindeki tek kullanımlık eşleştirme kodunu
girin. Üretim web sitesi için masaüstü uygulaması başlatılmadan önce `DERSDAGILIM_WEB_ORIGIN`
ortam değişkenini sitenin tam origin değerine (ör. `https://program.ornek.com`) ayarlayın.
API yalnızca geliştirme origin'lerini ve bu açıkça yapılandırılan origin'i CORS üzerinden kabul
eder. Pairing sonrasında istemci, program API'sinde rastgele bearer token kullanır.

Program senkronizasyonu masaüstü uygulamasında varsayılan olarak kapalıdır. İzin açılınca
Flutter istemcisi `.dprg` dosyası gönderebilir veya açık programı indirebilir. İçe aktarma
isteği masaüstü uygulamasında ayrıca onaylanır; program verisi uzak sunucuya gönderilmez.

### Platform notları

* **Linux x64:** glibc 2.38 veya üstü gerekir (Ubuntu 24.04 ve benzeri).
* **macOS:** paketler imzasızdır. macOS açmayı engellerse klasörde
  `xattr -dr com.apple.quarantine .` komutunu çalıştırın.
* **Windows x64:** güncel
  [Microsoft Visual C++ 2015-2022 (x64)](https://aka.ms/vs/17/release/vc_redist.x64.exe)
  paketi gerekir.
* OR-Tools kitaplıkları uygulamanın yanına konursa kurulum yapılmadan oradan yüklenir.
* GitHub Actions, Windows x64, Linux x64, macOS Intel (x86_64) ve macOS Apple Silicon
  (arm64) için derler, testleri ve otomatik OR-Tools kurulumunu çalıştırır, paketleri artifact
  olarak sunar. `v*` etiketi gönderilince aynı paketlerle release yayınlar.
* **32-bit derleme desteklenmez:** Google OR-Tools'un bu projede kullanılan C++ dağıtımlarında
  32-bit Windows/Linux/macOS paketi yoktur; OR-Tools olmadan uygulamanın çözücü köprüsü
  bağlanamaz.
* Önemli: köprü dosyası OR-Tools ile aynı ayarlarla (`NDEBUG`) derlenmelidir; aksi halde
  Abseil veri yapılarının bellek düzeni uyuşmaz ve program çöker. Windows'ta ayrıca
  `PROTOBUF_USE_DLLS`, `OR_BUILD_DLL` ve `OR_PROTO_DLL` tanımları gerekir.
  `kopru/build.rs` bunları otomatik yapar.

### Paket indirme hataları (`failed to download from https://static.crates.io/...`)

Bu hata Cargo'nun crates.io'dan bağımlılık indiremediğini gösterir; genellikle ağ
kaynaklıdır (okul/kurum güvenlik duvarı, vekil sunucu, geçici bağlantı sorunu ya da
yeni yayımlanmış bir sürümü henüz almamış bir ayna sunucu). Sırayla deneyin:

```bash
cargo build --release                       # geçici sorunsa yeniden denemek yeter
cargo fetch                                 # önce yalnızca indirmeyi dene

# Windows'ta kurum ağlarında sık görülen sertifika iptal denetimi hatası için:
set CARGO_HTTP_CHECK_REVOKE=false           # PowerShell: $env:CARGO_HTTP_CHECK_REVOKE="false"

# Vekil sunucu kullanılıyorsa:
set HTTPS_PROXY=http://vekil.adresi:port

# Yavaş bağlantılarda:
set CARGO_NET_RETRY=10
set CARGO_HTTP_TIMEOUT=120
```

Belirli bir paket sürümü indirilemiyorsa bir önceki sürüme sabitlenebilir:
`cargo update -p <paket> --precise <sürüm>`.

## Kullanım

### Masaüstü

```bash
dersdagilim [dosya.dprg]
```

Menüler: **Dosya**, **Bilgiler** (Genel Bilgiler, Dersler,
Öğretmenler, Derslikler, Sınıflar), **Tanımlı Dersler**, **Ders Dağıtımı**
(Yeni Dağıtım Yap, Programı İyileştir), **Ders Programı** (Önizleme), **Raporlar**
(El Programları), **Yardım**. Denemek için *Dosya → Örnek Programı Yükle*.

Kısayollar: `Ctrl+S` kaydet, `Ctrl+O` aç.

### Komut satırı

```bash
dersdagilim-cli ornek okul.dprg --sinif 12          # örnek okul üret
dersdagilim-cli kontrol okul.dprg                   # dağıtım öncesi kontroller
dersdagilim-cli dagit okul.dprg --sure 120          # dağıt ve aynı dosyaya kaydet
dersdagilim-cli dagit okul.dprg -o yeni.dprg --sifirdan --sure 300 --ogretmen-ceza 2
dersdagilim-cli dagit okul.dprg --sabitle           # yalnızca yerleşmemişleri yerleştir
dersdagilim-cli rapor okul.dprg el_programlari.pdf  # tüm el programları (PDF)
dersdagilim-cli rapor okul.dprg el_programlari.xlsx # Excel; Word için .docx
dersdagilim-cli ortools-kur                         # OR-Tools'u önceden kur
```

`--is N` paralel arama işçisi sayısıdır (varsayılan: çekirdek sayısı, en az 8).

## Proje yapısı

```
kopru/                    OR-Tools'a bağlanan, çalışırken yüklenen köprü kitaplığı
  build.rs                OR-Tools'u bulur, C++ köprüsünü derler ve bağlar
  cpp/dd_cpsat.cc         ~100 satırlık C ABI köprüsü (durdurma + canlı çözüm bildirimi)
proto/*.proto             OR-Tools v9.15 protobuf tanımları (Apache-2.0)
src/
  lib.rs
  kosul.rs                gün × saat uygunluk tablosu
  model.rs                veri modeli, çakışma ve yerleşim denetimi
  dosya.rs                .dprg okuma/yazma (gzip + UTF-16LE XML)
  kontrol.rs              dağıtım öncesi kontroller, olasılık sayımı
  cozucu/mod.rs           CP-SAT modeli ve aşamalı çözüm
  cozucu/kurucu.rs        küçük CP-SAT model kurucusu
  cozucu/ffi.rs           C++ köprüsünün Rust sarmalayıcısı
  cozucu/ortools.rs       OR-Tools'u indirme, doğrulama, kurma ve yükleme
  cozucu/ortools_proto.rs proto dosyalarından üretilmiş Rust tipleri
  rapor.rs, rapor/        çizelgeler ve PDF, Excel, Word el programları
  ornek.rs                örnek okul üreteci
  main.rs, gui/           masaüstü arayüzü (egui/eframe)
  bin/dersdagilim-cli.rs   komut satırı aracı
```

Model Rust'ta kurulur ve protobuf olarak OR-Tools'a gönderilir; C++ tarafında
modelleme kodu yoktur. Proto tipleri önceden üretilip projeye eklendiği için derlemede
`protoc` gerekmez.

### Başka bir OR-Tools sürümüne geçmek

Protobuf biçimi geriye uyumlu olduğundan yakın sürümler genellikle olduğu gibi çalışır.
Sürüm değişince `src/cozucu/ortools.rs` içindeki sürüm, adres ve SHA-256 özetleri de
güncellenmelidir.
Proto tiplerini yeniden üretmek için ilgili sürümün `ortools/sat/cp_model.proto` ve
`ortools/sat/sat_parameters.proto` dosyalarını `proto/` klasörüne koyup `prost-build`
0.14 ile derleyin ve çıktıyı `src/cozucu/ortools_proto.rs` dosyasına yazın:

```rust
prost_build::Config::new()
    .out_dir("cikti")
    .compile_protos(&["proto/cp_model.proto", "proto/sat_parameters.proto"], &["proto"])?;
```

## Lisans

Bu kod MIT lisanslıdır. `proto/` altındaki dosyalar ve bunlardan üretilen
`src/cozucu/ortools_proto.rs` Google LLC'ye aittir ve Apache-2.0 lisanslıdır.
`yazitipi/` altındaki Roboto yazı tipi Apache-2.0 lisanslıdır (`yazitipi/LICENSE.txt`).
Google OR-Tools Apache-2.0 lisanslıdır.
