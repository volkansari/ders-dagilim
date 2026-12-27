//! Ders Dağılım ders dağıtım programının çekirdek kütüphanesi.
//!
//! * [`model`]   — veri modeli (dersler, öğretmenler, derslikler, sınıflar, tanımlı dersler)
//! * [`dosya`]   — `.dprg` dosyalarını okuma/yazma (özgün C# sürümüyle uyumlu)
//! * [`kontrol`] — dağıtım öncesi tutarlılık kontrolleri
//! * [`cozucu`]  — Google OR-Tools CP-SAT ile ders dağıtımı
//! * [`rapor`]   — çizelgeler ve PDF, Excel, Word el programları

pub mod cozucu;
pub mod dosya;
pub mod kontrol;
pub mod kosul;
pub mod model;
pub mod ornek;
pub mod rapor;

pub const SURUM: &str = env!("CARGO_PKG_VERSION");
