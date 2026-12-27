//! Ders Dağılım komut satırı aracı.
//!
//! Kullanım:
//!   dersdagilim-cli dagit <girdi.dprg> [-o cikti.dprg] [--sure SN] [--is N]
//!                        [--ogretmen-ceza N] [--sinif-ceza N] [--sabitle] [--sifirdan]
//!   dersdagilim-cli kontrol <girdi.dprg>
//!   dersdagilim-cli rapor <girdi.dprg> <cikti.pdf|cikti.xlsx|cikti.docx>
//!   dersdagilim-cli ornek <cikti.dprg> [--sinif N] [--tohum N]
//!   dersdagilim-cli ortools-kur [--arsiv DOSYA]

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use dersdagilim::cozucu::ortools::{self, KurulumIlerleme};
use dersdagilim::cozucu::{self, CozucuAyarlari};
use dersdagilim::{dosya, kontrol, ornek, rapor};

fn kullanim() -> ExitCode {
    eprintln!(
        "Ders Dağılım {} — ders dağıtım programı (Google OR-Tools CP-SAT)\n\n\
         Kullanım:\n\
         \x20 dersdagilim-cli dagit <girdi.dprg> [-o cikti.dprg] [--sure SN] [--is N]\n\
         \x20                [--ogretmen-ceza N] [--sinif-ceza N] [--sabitle] [--sifirdan]\n\
         \x20 dersdagilim-cli kontrol <girdi.dprg>\n\
         \x20 dersdagilim-cli rapor <girdi.dprg> <cikti.pdf|cikti.xlsx|cikti.docx>\n\
         \x20 dersdagilim-cli ornek <cikti.dprg> [--sinif N] [--tohum N]\n\
         \x20 dersdagilim-cli ortools-kur [--arsiv DOSYA]",
        dersdagilim::SURUM
    );
    ExitCode::from(2)
}

fn deger<T: std::str::FromStr>(args: &[String], ad: &str) -> Option<T> {
    args.iter().position(|a| a == ad).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(komut) = args.first() else { return kullanim() };
    let sonuc = match komut.as_str() {
        "dagit" => dagit(&args[1..]),
        "kontrol" => kontrol_et(&args[1..]),
        "rapor" => rapor_yaz(&args[1..]),
        "ornek" => ornek_yaz(&args[1..]),
        "ortools-kur" => ortools_kur(deger::<PathBuf>(&args, "--arsiv")),
        _ => return kullanim(),
    };
    match sonuc {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("HATA: {e}");
            ExitCode::FAILURE
        }
    }
}

/// OR-Tools yoksa indirip kurar; ilerlemeyi yüzde onluk adımlarla yazar.
fn ortools_kur(arsiv: Option<PathBuf>) -> Result<(), String> {
    if ortools::kurulu_mu() {
        println!("OR-Tools {} hazır.", ortools::ORTOOLS_SURUMU);
        return Ok(());
    }
    println!("OR-Tools {} kuruluyor ({} MB)...", ortools::ORTOOLS_SURUMU, ortools::indirme_boyutu_mb());
    let mut son_onluk = 0;
    ortools::kur(arsiv.as_deref(), &AtomicBool::new(false), |i| match i {
        KurulumIlerleme::Indiriliyor { inen, toplam } => {
            let onluk = inen * 10 / toplam;
            if onluk > son_onluk {
                son_onluk = onluk;
                println!("  %{}", onluk * 10);
            }
        }
        KurulumIlerleme::Aciliyor => println!("  Dosyalar açılıyor..."),
    })?;
    println!("OR-Tools kuruldu: {}", ortools::kurulum_klasoru()?.display());
    Ok(())
}

fn dagit(args: &[String]) -> Result<(), String> {
    let girdi = PathBuf::from(args.first().ok_or("girdi dosyası verilmedi")?);
    let cikti = args
        .iter()
        .position(|a| a == "-o")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
        .unwrap_or_else(|| girdi.clone());
    let mut p = dosya::oku(&girdi)?;
    if args.iter().any(|a| a == "--sifirdan") {
        p.tum_yerlesimleri_kaldir();
    }
    let k = kontrol::dagitim_oncesi_kontrol(&p);
    for h in &k.hatalar {
        eprintln!("UYARI: {h}");
    }
    let v = CozucuAyarlari::default();
    let ayar = CozucuAyarlari {
        sure_siniri_sn: deger(args, "--sure").unwrap_or(v.sure_siniri_sn),
        is_parcacigi: deger(args, "--is").unwrap_or(v.is_parcacigi),
        ogretmen_bolunme_cezasi: deger(args, "--ogretmen-ceza").unwrap_or(v.ogretmen_bolunme_cezasi),
        sinif_bolunme_cezasi: deger(args, "--sinif-ceza").unwrap_or(v.sinif_bolunme_cezasi),
        yerlesmisleri_sabitle: args.iter().any(|a| a == "--sabitle"),
        ..v
    };
    ortools_kur(None)?;
    println!(
        "{} tanımlı ders, {} öğretmen, {} sınıf. Çözülüyor (en fazla {} sn)...",
        p.tanimli_dersler.len(),
        p.ogretmenler.len(),
        p.siniflar.len(),
        ayar.sure_siniri_sn
    );
    let durdur = AtomicBool::new(false);
    let s = cozucu::coz(&p, &ayar, &durdur, |i| {
        println!(
            "  [{:6.1} sn] {}. aşama, çözüm #{:<3} yerleşen: {}/{} ders, {}/{} saat, bölünme: {}",
            i.gecen_sure_sn, i.asama, i.cozum_sayisi, i.yerlesen_ders, i.toplam_ders, i.yerlesen_saat, i.toplam_saat, i.bolunme
        );
    })?;
    println!(
        "{} — {}/{} ders ({}/{} saat) yerleşti, {:.1} sn. Model: {} değişken, {} kısıt.",
        s.durum.aciklama(),
        s.yerlesen_ders,
        s.toplam_ders,
        s.yerlesen_saat,
        s.toplam_saat,
        s.sure_sn,
        s.degisken_sayisi,
        s.kisit_sayisi
    );
    if s.uygula(&mut p) {
        for y in rapor::yerlesmeyenler(&p) {
            println!("  Yerleşmedi: {y}");
        }
        dosya::yaz(&p, &cikti)?;
        println!("Kaydedildi: {}", cikti.display());
    }
    Ok(())
}

fn kontrol_et(args: &[String]) -> Result<(), String> {
    let p = dosya::oku(&PathBuf::from(args.first().ok_or("girdi dosyası verilmedi")?))?;
    let k = kontrol::dagitim_oncesi_kontrol(&p);
    for m in &k.mesajlar {
        println!("{m}");
    }
    for h in &k.hatalar {
        println!("  - {h}");
    }
    if k.hata_var() {
        Err("kontrol başarısız".into())
    } else {
        Ok(())
    }
}

fn rapor_yaz(args: &[String]) -> Result<(), String> {
    let p = dosya::oku(&PathBuf::from(args.first().ok_or("girdi dosyası verilmedi")?))?;
    let cikti = PathBuf::from(args.get(1).ok_or("çıktı dosyası verilmedi")?);
    let bicim = rapor::Bicim::yoldan(&cikti)
        .ok_or("çıktı dosyasının uzantısı .pdf (PDF), .xlsx (Excel) ya da .docx (Word) olmalı")?;
    let mut v: Vec<rapor::Varlik> = p.ogretmenler.iter().map(|o| rapor::Varlik::Ogretmen(o.id)).collect();
    v.extend(p.siniflar.iter().map(|s| rapor::Varlik::Sinif(s.id)));
    v.extend(p.derslikler.iter().map(|d| rapor::Varlik::Derslik(d.id)));
    let tarih = chrono::Local::now().format("%d.%m.%Y").to_string();
    std::fs::write(&cikti, rapor::el_programi(&p, &v, &tarih, bicim)?).map_err(|e| e.to_string())?;
    println!("{} sayfa yazıldı: {}", v.len(), cikti.display());
    Ok(())
}

fn ornek_yaz(args: &[String]) -> Result<(), String> {
    let cikti = PathBuf::from(args.first().ok_or("çıktı dosyası verilmedi")?);
    let p = ornek::ornek_program(deger(args, "--sinif").unwrap_or(12), deger(args, "--tohum").unwrap_or(1));
    dosya::yaz(&p, &cikti)?;
    println!(
        "Örnek program yazıldı: {} ({} sınıf, {} öğretmen, {} tanımlı ders)",
        cikti.display(),
        p.siniflar.len(),
        p.ogretmenler.len(),
        p.tanimli_dersler.len()
    );
    Ok(())
}
