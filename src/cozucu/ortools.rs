//! OR-Tools'un çalışma zamanında bulunması, indirilip kurulması ve yüklenmesi.
//!
//! Uygulama OR-Tools'a doğrudan bağlı değildir. Çözücüye yalnızca
//! `dd_cpsat_kopru` kitaplığı bağlıdır; o da uygulamayla birlikte dağıtılır ve
//! dağıtım başlatılınca yüklenir.
//!
//! OR-Tools yoksa [`kur`], Google'ın resmî GitHub sürümünden sisteme uygun
//! arşivi indirir, SHA-256 özetini koda gömülü değerle karşılaştırır ve gereken
//! kitaplıkları kullanıcının veri klasörüne açar. Yönetici yetkisi gerekmez.

use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use libloading::Library;
use sha2::{Digest, Sha256};

/// Köprünün derlendiği OR-Tools sürümü. Değiştirilirse [`PAKET`] özetleri de güncellenmelidir.
pub const ORTOOLS_SURUMU: &str = "9.15.6755";
const INDIRME_KOKU: &str = "https://github.com/google/or-tools/releases/download/v9.15";
/// Kurulumun yarım kalmadığını gösteren işaret dosyası.
const TAMAM: &str = ".tamam";

struct Paket {
    dosya: &'static str,
    sha256: &'static str,
    boyut: u64,
}

#[cfg(all(windows, target_arch = "x86_64"))]
const PAKET: Option<Paket> = Some(Paket {
    dosya: "or-tools_x64_VisualStudio2022_cpp_v9.15.6755.zip",
    sha256: "43429c741641c8b495ee77e44ea00f0f4524519495fd2edaf929003aa2b2ea30",
    boyut: 88_735_731,
});
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const PAKET: Option<Paket> = Some(Paket {
    dosya: "or-tools_amd64_ubuntu-24.04_cpp_v9.15.6755.tar.gz",
    sha256: "6f389320672cee00b78aacefb2bde33fef0bb988c3b2735573b9fffd1047fbda",
    boyut: 56_718_833,
});
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
const PAKET: Option<Paket> = Some(Paket {
    dosya: "or-tools_x86_64_macOS-26.2_cpp_v9.15.6755.tar.gz",
    sha256: "d2d36482727520ccaff979eba16f53e6b2cabf40b6fd1126e4d3b34fad2fe851",
    boyut: 48_621_908,
});
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const PAKET: Option<Paket> = Some(Paket {
    dosya: "or-tools_arm64_macOS-26.2_cpp_v9.15.6755.tar.gz",
    sha256: "de0400a45939a66ee13cd8360c230e830fc5e03a6ed5a8a8b60f58a39e4a67bc",
    boyut: 45_909_667,
});
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "macos", any(target_arch = "x86_64", target_arch = "aarch64")),
)))]
const PAKET: Option<Paket> = None;

#[cfg(windows)]
const ORTOOLS_KITAPLIGI: &str = "ortools.dll";
#[cfg(target_os = "macos")]
const ORTOOLS_KITAPLIGI: &str = "libortools.9.dylib";
#[cfg(all(unix, not(target_os = "macos")))]
const ORTOOLS_KITAPLIGI: &str = "libortools.so.9";

// ----------------------------------------------------------------------
// Yükleme
// ----------------------------------------------------------------------

pub(super) type GeriCagri = unsafe extern "C" fn(*mut c_void, *const u8, usize);
pub(super) type CozIslevi = unsafe extern "C" fn(
    *const u8,
    usize,
    *const u8,
    usize,
    *const AtomicBool,
    Option<GeriCagri>,
    *mut c_void,
    *mut usize,
) -> *mut u8;
pub(super) type BirakIslevi = unsafe extern "C" fn(*mut u8);

pub(super) struct Kopru {
    pub coz: CozIslevi,
    pub birak: BirakIslevi,
    /// İşlevler geçerli kalsın diye kitaplık program boyunca açık tutulur.
    _kitaplik: Library,
}

static KOPRU: OnceLock<Kopru> = OnceLock::new();
static YUKLEME_KILIDI: Mutex<()> = Mutex::new(());

/// OR-Tools bu bilgisayarda var mı? (Kitaplığı yüklemeden bakar.)
pub fn kurulu_mu() -> bool {
    KOPRU.get().is_some() || kitaplik_klasoru().is_some()
}

/// İndirilecek arşivin MB cinsinden boyutu.
pub fn indirme_boyutu_mb() -> u64 {
    PAKET.map_or(0, |p| p.boyut.div_ceil(1_000_000))
}

/// Köprüyü (gerekiyorsa) yükler.
pub(super) fn kopru() -> Result<&'static Kopru, String> {
    if let Some(k) = KOPRU.get() {
        return Ok(k);
    }
    let _kilit = YUKLEME_KILIDI.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = KOPRU.get() {
        return Ok(k);
    }
    let klasor = kitaplik_klasoru().ok_or("OR-Tools bu bilgisayarda kurulu değil.")?;
    let yol = kopruyu_yerlestir(&klasor)?;
    let yuklenen = kopruyu_yukle(&yol).map_err(|e| {
        let ipucu = if cfg!(windows) {
            "\nMicrosoft Visual C++ 2015-2022 (x64) paketi eksik veya eski olabilir: \
             https://aka.ms/vs/17/release/vc_redist.x64.exe"
        } else {
            ""
        };
        format!("OR-Tools yüklenemedi ({}): {e}{ipucu}", klasor.display())
    })?;
    Ok(KOPRU.get_or_init(|| yuklenen))
}

fn kopruyu_yukle(yol: &Path) -> Result<Kopru, libloading::Error> {
    // SAFETY: Yüklenen köprü uygulamayla birlikte gelir, OR-Tools kitaplıkları
    // özeti doğrulanmış arşivden açılmıştır; imzalar `kopru/src/lib.rs` ile aynıdır.
    unsafe {
        #[cfg(windows)]
        let kitaplik: Library = {
            use libloading::os::windows::{
                Library as WinLibrary, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
            };
            // PATH'teki ilgisiz DLL'ler (ör. zlib1.dll) karışmasın.
            WinLibrary::load_with_flags(yol, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32)?.into()
        };
        #[cfg(not(windows))]
        let kitaplik = Library::new(yol)?;

        let coz = *kitaplik.get::<CozIslevi>(b"dd_kopru_coz\0")?;
        let birak = *kitaplik.get::<BirakIslevi>(b"dd_kopru_birak\0")?;
        Ok(Kopru { coz, birak, _kitaplik: kitaplik })
    }
}

/// OR-Tools kitaplıklarının bulunduğu klasör: önce kurulum, sonra uygulamanın yanı.
fn kitaplik_klasoru() -> Option<PathBuf> {
    if let Ok(k) = kurulum_klasoru() {
        if k.join(TAMAM).is_file() {
            return Some(k);
        }
    }
    uygulama_klasorleri().into_iter().find(|k| k.join(ORTOOLS_KITAPLIGI).is_file())
}

/// Uygulamanın klasörü. Test ikilileri `target/<profil>/` altında daha derinde
/// olduğundan testlerde üst klasörlere de bakılır.
fn uygulama_klasorleri() -> Vec<PathBuf> {
    let Ok(exe) = std::env::current_exe().and_then(|e| e.canonicalize()) else { return Vec::new() };
    let derinlik = if cfg!(test) { 6 } else { 1 };
    exe.ancestors().skip(1).take(derinlik).map(Path::to_path_buf).collect()
}

/// Köprüyü OR-Tools kitaplıklarının yanına kopyalar ve kopyanın yolunu döndürür.
///
/// Dosya adında içeriğin özeti bulunur; böylece çalışan başka bir kopyanın
/// kullandığı dosyanın üzerine yazılmaz ve sürüm yükseltmeleri karışmaz.
fn kopruyu_yerlestir(klasor: &Path) -> Result<PathBuf, String> {
    let ad = libloading::library_filename("dd_cpsat_kopru");
    let kaynak = uygulama_klasorleri()
        .into_iter()
        .map(|k| k.join(&ad))
        .find(|y| y.is_file())
        .ok_or_else(|| {
            format!("{} uygulamanın yanında bulunamadı. Paketteki tüm dosyaları aynı klasöre çıkarın.", ad.display())
        })?;
    if kaynak.parent() == Some(klasor) {
        return Ok(kaynak);
    }
    let icerik = fs::read(&kaynak).map_err(|e| format!("{} okunamadı: {e}", kaynak.display()))?;
    let ozet = onaltilik(&Sha256::digest(&icerik));
    let hedef = klasor.join(libloading::library_filename(format!("dd_cpsat_kopru-{}", &ozet[..12])));
    if !hedef.is_file() {
        let gecici = klasor.join(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
        fs::write(&gecici, &icerik)
            .and_then(|_| fs::rename(&gecici, &hedef))
            .or_else(|e| if hedef.is_file() { Ok(()) } else { Err(e) })
            .map_err(|e| format!("Çözücü köprüsü {} klasörüne yazılamadı: {e}", klasor.display()))?;
    }
    Ok(hedef)
}

// ----------------------------------------------------------------------
// Kurulum
// ----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KurulumIlerleme {
    Indiriliyor { inen: u64, toplam: u64 },
    Aciliyor,
}

/// OR-Tools'un kurulacağı, kullanıcıya özel klasör.
///
/// `DERSDAGILIM_VERI` ortam değişkeni veri klasörünün yerini değiştirir.
pub fn kurulum_klasoru() -> Result<PathBuf, String> {
    let kok = match std::env::var_os("DERSDAGILIM_VERI") {
        Some(k) if !k.is_empty() => PathBuf::from(k),
        _ => dirs::data_local_dir().ok_or("Kullanıcı veri klasörü bulunamadı.")?.join("DersDagilim"),
    };
    Ok(kok.join(format!("ortools-{ORTOOLS_SURUMU}-{}", std::env::consts::ARCH)))
}

/// Hata ya da durdurma halinde yarım kalan geçici klasörü siler.
struct GeciciKlasor(PathBuf);

impl Drop for GeciciKlasor {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// OR-Tools'u kurar. `arsiv` verilirse indirmek yerine o dosya kullanılır
/// (internete kapalı bilgisayarlar için); özet denetimi iki durumda da yapılır.
pub fn kur(
    arsiv: Option<&Path>,
    durdur: &AtomicBool,
    mut ilerleme: impl FnMut(KurulumIlerleme),
) -> Result<(), String> {
    let paket = PAKET.ok_or("OR-Tools bu işletim sistemi/işlemci için hazır paket sunmuyor (yalnızca 64-bit).")?;
    let hedef = kurulum_klasoru()?;
    if hedef.join(TAMAM).is_file() {
        return Ok(());
    }
    let ust = hedef.parent().ok_or("Kurulum klasörü geçersiz.")?;
    let gecici = GeciciKlasor(ust.join(format!("kurulum-{}", uuid::Uuid::new_v4().simple())));
    let kitapliklar = gecici.0.join("kitapliklar");
    fs::create_dir_all(&kitapliklar).map_err(|e| format!("{} oluşturulamadı: {e}", kitapliklar.display()))?;

    // Doğrulanan baytlarla açılan baytlar aynı olsun diye yerel arşiv de kopyalanır.
    let inen = gecici.0.join("arsiv");
    match arsiv {
        Some(yol) => {
            let mut kaynak = File::open(yol).map_err(|e| format!("{} açılamadı: {e}", yol.display()))?;
            kopyala_ve_dogrula(&mut kaynak, &inen, &paket, durdur, &mut ilerleme)?;
        }
        None => {
            let mut kaynak = indirmeyi_baslat(&paket)?;
            kopyala_ve_dogrula(&mut kaynak, &inen, &paket, durdur, &mut ilerleme)?;
        }
    }

    ilerleme(KurulumIlerleme::Aciliyor);
    arsivi_ac(&inen, &kitapliklar, durdur).map_err(|e| format!("OR-Tools arşivi açılamadı: {e}"))?;
    if !kitapliklar.join(ORTOOLS_KITAPLIGI).is_file() {
        return Err(format!("OR-Tools arşivinde {ORTOOLS_KITAPLIGI} bulunamadı."));
    }
    fs::write(kitapliklar.join(TAMAM), ORTOOLS_SURUMU).map_err(|e| e.to_string())?;
    yerine_tasi(&kitapliklar, &hedef)
}

fn indirmeyi_baslat(paket: &Paket) -> Result<impl Read, String> {
    use ureq::tls::{RootCerts, TlsConfig};
    let istemci: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .timeout_recv_body(Some(Duration::from_secs(60 * 60)))
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .build()
        .into();
    let adres = format!("{INDIRME_KOKU}/{}", paket.dosya);
    let yanit = istemci.get(&adres).call().map_err(|e| {
        format!(
            "OR-Tools indirilemedi: {e}\nİnternet bağlantısını ve kurum güvenlik duvarını denetleyin. \
             Dosyayı elle indirip \"dersdagilim-cli ortools-kur --arsiv <dosya>\" ile de kurabilirsiniz:\n{adres}"
        )
    })?;
    Ok(yanit.into_body().into_reader())
}

fn kopyala_ve_dogrula(
    kaynak: &mut impl Read,
    hedef: &Path,
    paket: &Paket,
    durdur: &AtomicBool,
    ilerleme: &mut impl FnMut(KurulumIlerleme),
) -> Result<(), String> {
    let mut cikti = File::create(hedef).map_err(|e| format!("{} yazılamadı: {e}", hedef.display()))?;
    let mut ozet = Sha256::new();
    let mut tampon = vec![0u8; 256 * 1024];
    let mut inen = 0u64;
    loop {
        durdurulduysa_cik(durdur)?;
        ilerleme(KurulumIlerleme::Indiriliyor { inen, toplam: paket.boyut });
        let n = kaynak.read(&mut tampon).map_err(|e| format!("OR-Tools indirmesi yarıda kesildi: {e}"))?;
        if n == 0 {
            break;
        }
        inen += n as u64;
        if inen > paket.boyut {
            break;
        }
        ozet.update(&tampon[..n]);
        cikti.write_all(&tampon[..n]).map_err(|e| format!("Disk yazma hatası: {e}"))?;
    }
    if inen != paket.boyut || onaltilik(&ozet.finalize()) != paket.sha256 {
        return Err("OR-Tools arşivi doğrulanamadı (dosya eksik, bozuk veya farklı bir sürüm); kurulmadı.".into());
    }
    Ok(())
}

fn durdurulduysa_cik(durdur: &AtomicBool) -> Result<(), String> {
    if durdur.load(Ordering::Relaxed) {
        Err("OR-Tools kurulumu durduruldu.".into())
    } else {
        Ok(())
    }
}

/// `…/bin/*.dll` dosyalarını düz bir klasöre açar.
#[cfg(windows)]
fn arsivi_ac(arsiv: &Path, hedef: &Path, durdur: &AtomicBool) -> Result<(), String> {
    let dosya = File::open(arsiv).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(dosya).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        durdurulduysa_cik(durdur)?;
        let mut girdi = zip.by_index(i).map_err(|e| e.to_string())?;
        let ad = girdi.name().map_err(|e| e.to_string())?.replace('\\', "/");
        let mut parcalar = ad.rsplit('/');
        let (Some(son), Some("bin")) = (parcalar.next(), parcalar.next()) else { continue };
        if !son.ends_with(".dll") || son.contains(':') {
            continue;
        }
        let mut cikti = File::create(hedef.join(son)).map_err(|e| e.to_string())?;
        std::io::copy(&mut girdi, &mut cikti).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// `…/lib/` altındaki paylaşımlı kitaplıkları (sembolik bağlarıyla) düz bir klasöre açar.
#[cfg(unix)]
fn arsivi_ac(arsiv: &Path, hedef: &Path, durdur: &AtomicBool) -> Result<(), String> {
    let dosya = File::open(arsiv).map_err(|e| e.to_string())?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(dosya));
    for girdi in tar.entries().map_err(|e| e.to_string())? {
        durdurulduysa_cik(durdur)?;
        let mut girdi = girdi.map_err(|e| e.to_string())?;
        let yol = girdi.path().map_err(|e| e.to_string())?.into_owned();
        let Some(ad) = yol.file_name().and_then(|a| a.to_str()) else { continue };
        let lib_altinda = yol.parent().and_then(Path::file_name).is_some_and(|k| k == "lib");
        if !lib_altinda || !(ad.ends_with(".dylib") || ad.ends_with(".so") || ad.contains(".so.")) {
            continue;
        }
        let cikti = hedef.join(ad);
        match girdi.header().entry_type() {
            tar::EntryType::Regular => {
                girdi.unpack(&cikti).map_err(|e| e.to_string())?;
            }
            tar::EntryType::Symlink => {
                let bag = girdi.link_name().map_err(|e| e.to_string())?.ok_or("boş sembolik bağ")?;
                // Bağlar yalnızca aynı klasördeki bir dosyayı gösterebilir.
                if bag.file_name() != Some(bag.as_os_str()) {
                    return Err(format!("beklenmeyen sembolik bağ: {ad} -> {}", bag.display()));
                }
                std::os::unix::fs::symlink(&bag, &cikti).map_err(|e| e.to_string())?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// Hazırlanan klasörü tek adımda yerine koyar.
fn yerine_tasi(kaynak: &Path, hedef: &Path) -> Result<(), String> {
    let mut deneme = 0;
    loop {
        let hata = match fs::rename(kaynak, hedef) {
            Ok(()) => return Ok(()),
            // Uygulamanın başka bir kopyası bu arada kurmuş olabilir.
            Err(_) if hedef.join(TAMAM).is_file() => return Ok(()),
            Err(e) => e,
        };
        deneme += 1;
        if deneme == 10 {
            return Err(format!("OR-Tools {} klasörüne kurulamadı: {hata}", hedef.display()));
        }
        // Windows'ta virüs tarayıcısı yeni dosyaları kısa süre açık tutabilir.
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn onaltilik(bayt: &[u8]) -> String {
    bayt.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod testler {
    use super::*;

    fn gecici() -> GeciciKlasor {
        let k = std::env::temp_dir().join(format!("dersdagilim-test-{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&k).unwrap();
        GeciciKlasor(k)
    }

    // "merhaba" sözcüğünün SHA-256 özeti
    const DENEME: Paket = Paket {
        dosya: "deneme",
        sha256: "4c6bcdd55f3153e1939669ab1ec039e4059174dc25abdfcb2f58868849b4d61b",
        boyut: 7,
    };

    fn dogrula(veri: &[u8], durdur: bool) -> Result<(), String> {
        let k = gecici();
        kopyala_ve_dogrula(&mut &veri[..], &k.0.join("a"), &DENEME, &AtomicBool::new(durdur), &mut |_| {})
    }

    #[test]
    fn yalnizca_ozeti_tutan_arsiv_kabul_edilir() {
        assert_eq!(onaltilik(&Sha256::digest(b"merhaba")), DENEME.sha256);
        assert!(dogrula(b"merhaba", false).is_ok());
        assert!(dogrula(b"merhabA", false).is_err(), "içerik değişmiş");
        assert!(dogrula(b"merhab", false).is_err(), "eksik");
        assert!(dogrula(b"merhaba!", false).is_err(), "fazla");
    }

    #[test]
    fn durdurulan_kurulum_hata_doner() {
        assert!(dogrula(b"merhaba", true).unwrap_err().contains("durduruldu"));
    }
}
