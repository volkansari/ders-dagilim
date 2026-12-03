//! OR-Tools C++ kütüphanesini bulur, `cpp/dd_cpsat.cc` köprüsünü derler ve bağlar.
//!
//! OR-Tools konumu sırasıyla şu yerlerde aranır:
//!   1. `ORTOOLS_PREFIX` ortam değişkeni
//!   2. /opt/ortools, /usr/local, /usr, /opt/homebrew, C:\ortools, C:\or-tools
//!
//! Ek olarak:
//!   * `ORTOOLS_LINK_LIBS` — virgülle ayrılmış kütüphane adları verilirse
//!     otomatik seçim yerine bunlar bağlanır (ör. "ortools,protobuf").

use std::env;
use std::path::{Path, PathBuf};

const ADAYLAR: &[&str] = &[
    "/opt/ortools",
    "/usr/local",
    "/usr",
    "/opt/homebrew",
    "/home/linuxbrew/.linuxbrew",
    "C:\\ortools",
    "C:\\or-tools",
];

fn ortools_bul() -> Option<PathBuf> {
    if let Ok(p) = env::var("ORTOOLS_PREFIX") {
        return Some(PathBuf::from(p));
    }
    ADAYLAR
        .iter()
        .map(PathBuf::from)
        .find(|p| p.join("include/ortools/sat/cp_model_solver.h").exists())
}

fn lib_dizinleri(onek: &Path) -> Vec<PathBuf> {
    ["lib", "lib64"]
        .iter()
        .map(|d| onek.join(d))
        .filter(|d| d.exists())
        .collect()
}

fn main() {
    println!("cargo:rerun-if-changed=cpp/dd_cpsat.cc");
    println!("cargo:rerun-if-env-changed=ORTOOLS_PREFIX");
    println!("cargo:rerun-if-env-changed=ORTOOLS_LINK_LIBS");

    if env::var("DOCS_RS").is_ok() {
        return;
    }

    let onek = match ortools_bul() {
        Some(p) => p,
        None => {
            eprintln!(
                "\nHATA: Google OR-Tools (C++) bulunamadı.\n\
                 https://github.com/google/or-tools/releases adresinden işletim sisteminize\n\
                 uygun 'cpp' arşivini indirip açın ve ORTOOLS_PREFIX ortam değişkenini\n\
                 arşivin açıldığı klasöre ayarlayın. Ör:\n\
                 \x20  export ORTOOLS_PREFIX=/opt/ortools\n"
            );
            std::process::exit(1);
        }
    };

    let hedef_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let hedef_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let msvc = hedef_env == "msvc";

    // --- C++ köprüsünü derle ---------------------------------------------
    let mut derleyici = cc::Build::new();
    derleyici
        .cpp(true)
        .file("cpp/dd_cpsat.cc")
        .include(onek.join("include"))
        .define("OR_PROTO_DLL", Some(""))
        .define("NDEBUG", None)
        .warnings(false);
    if msvc {
        derleyici
            .flag("/std:c++20")
            .flag("/EHsc")
            .flag("/bigobj")
            .flag("/utf-8")
            .define("NOMINMAX", None)
            .define("_USE_MATH_DEFINES", None);
    } else {
        derleyici.flag("-std=c++17").flag("-fwrapv");
    }
    derleyici.compile("dd_cpsat");

    // --- OR-Tools'u bağla ---------------------------------------------------
    let dizinler = lib_dizinleri(&onek);
    for d in &dizinler {
        println!("cargo:rustc-link-search=native={}", d.display());
    }

    if let Ok(liste) = env::var("ORTOOLS_LINK_LIBS") {
        for ad in liste.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            println!("cargo:rustc-link-lib={ad}");
        }
    } else if msvc {
        // Windows arşivinde OR-Tools ve tüm bağımlılıkları ayrı statik .lib
        // dosyaları olarak gelir; gerekenleri bağlayıcı kendisi seçer.
        let mut kutuphaneler = Vec::new();
        for d in &dizinler {
            if let Ok(okuyucu) = std::fs::read_dir(d) {
                for g in okuyucu.flatten() {
                    let yol = g.path();
                    if yol.extension().and_then(|e| e.to_str()) != Some("lib") {
                        continue;
                    }
                    let ad = yol.file_stem().unwrap().to_string_lossy().to_string();
                    let dislanan = ["protobuf-lite", "libprotoc", "gtest", "gmock", "benchmark"];
                    if dislanan.iter().any(|x| ad.contains(x)) {
                        continue;
                    }
                    kutuphaneler.push(ad);
                }
            }
        }
        kutuphaneler.sort();
        for ad in &kutuphaneler {
            println!("cargo:rustc-link-lib=static={ad}");
        }
        // Bu iki arşiv başka statik kütüphanelerden de kullanıldığı için
        // MSVC'nin tek geçişli aramasında sona yeniden eklenir.
        for ad in ["absl_hash", "absl_raw_hash_set"] {
            if kutuphaneler.iter().any(|k| k == ad) {
                println!("cargo:rustc-link-lib=static={ad}");
            }
        }
    } else {
        println!("cargo:rustc-link-lib=dylib=ortools");
        println!("cargo:rustc-link-lib=dylib=protobuf");
        // Köprü, Abseil'in satır içi (header) kodunu kullandığı için Abseil
        // kütüphaneleri de bağlanır; kullanılmayanları bağlayıcı atar (--as-needed).
        let uzanti = if hedef_os == "macos" { "dylib" } else { "so" };
        let mut abseil = Vec::new();
        for d in &dizinler {
            if let Ok(okuyucu) = std::fs::read_dir(d) {
                for g in okuyucu.flatten() {
                    let ad = g.file_name().to_string_lossy().to_string();
                    if let Some(govde) = ad.strip_prefix("libabsl_").and_then(|a| a.strip_suffix(&format!(".{uzanti}"))) {
                        abseil.push(format!("absl_{govde}"));
                    }
                }
            }
        }
        abseil.sort();
        abseil.dedup();
        for ad in abseil {
            println!("cargo:rustc-link-lib=dylib={ad}");
        }
    }

    // Çalışma zamanında paylaşımlı kütüphanelerin bulunabilmesi için RPATH.
    if hedef_os == "linux" || hedef_os == "macos" {
        for d in &dizinler {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", d.display());
        }
    }
    if hedef_os == "linux" {
        println!("cargo:rustc-link-lib=dylib=stdc++");
    } else if hedef_os == "macos" {
        println!("cargo:rustc-link-lib=dylib=c++");
    }
}
