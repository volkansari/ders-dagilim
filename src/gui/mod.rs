//! Ders Dağılım masaüstü arayüzü (egui/eframe).
//!
//! Özgün WinForms MDI düzeni, ana pencere içinde serbestçe taşınabilen
//! alt pencerelerle korunmuştur.

mod bilgiler;
mod dagitim;
mod dersler;
mod elle;
mod raporlar;
mod web_bridge;

use std::path::PathBuf;

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use dersdagilim::dosya;
use dersdagilim::kosul::Kosul;
use dersdagilim::model::*;

pub use bilgiler::{BilgiDurumu, GenelAyarlarDurumu, KosulEditoru};
pub use dagitim::DagitimDurumu;
pub use dersler::{AnalizDurumu, TanimlamaDurumu, TanimliListeDurumu};
pub use elle::ElleDurumu;
pub use raporlar::{ElProgramiDurumu, OnizlemeDurumu};
use web_bridge::WebBridge;

pub const YESIL: Color32 = Color32::from_rgb(46, 160, 67);
pub const KIRMIZI: Color32 = Color32::from_rgb(207, 34, 46);
pub const SARI: Color32 = Color32::from_rgb(240, 200, 60);

/// Onay gerektiren eylemler.
#[derive(Clone, Debug)]
pub enum Eylem {
    YeniProgram,
    DosyaAc,
    OrnekYukle,
    Cikis,
    BilesenSil(Tur, Id),
    GrupSil(Id, Id),
    TanimliDersSil(Id),
    YerlesimleriSil,
}

pub struct Onay {
    pub baslik: String,
    pub metin: String,
    pub eylem: Eylem,
}

#[derive(Default)]
pub struct Uygulama {
    pub program: Option<DersProgrami>,
    pub dosya: Option<PathBuf>,
    kayitli_hali: Option<DersProgrami>,
    cikis_onaylandi: bool,

    mesajlar: Vec<(String, String)>,
    onay: Option<Onay>,
    /// Onay gerekmeyen durumda eylemi bir sonraki karede doğrudan uygula.
    onay_hemen: bool,

    pub genel: Option<GenelAyarlarDurumu>,
    pub bilgi: Option<BilgiDurumu>,
    pub kosul_editoru: Option<KosulEditoru>,
    pub tanimlama: Option<TanimlamaDurumu>,
    pub tanimli_liste: Option<TanimliListeDurumu>,
    pub analiz: Option<AnalizDurumu>,
    pub dagitim: Option<DagitimDurumu>,
    pub elle: Option<ElleDurumu>,
    pub onizleme: Option<OnizlemeDurumu>,
    pub el_programi: Option<ElProgramiDurumu>,
    web_bridge: Option<WebBridge>,
    web_bridge_penceresi: bool,
    hakkinda: bool,
    /// Alt pencerelerin taşabileceği alan (menü ve durum çubuğu hariç).
    alan: Option<Rect>,
}

/// Menü ve durum çubuğunun üstüne taşmayan alt pencere.
pub fn pencere<'a>(alan: Option<Rect>, baslik: impl Into<egui::WidgetText>) -> egui::Window<'a> {
    let baslik: egui::WidgetText = baslik.into();
    // Pencereler üst üste açılmasın diye başlığa göre kaydırılmış konum
    let kaydirma = baslik.text().bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) % 7;
    let w = egui::Window::new(baslik);
    match alan {
        Some(a) => w
            .constrain_to(a)
            .default_pos(a.left_top() + Vec2::new(16.0 + 36.0 * kaydirma as f32, 16.0 + 24.0 * kaydirma as f32)),
        None => w,
    }
}

impl Uygulama {
    pub fn yeni(cc: &eframe::CreationContext<'_>, acilacak: Option<PathBuf>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        let mut u = Uygulama::default();
        if let Some(yol) = acilacak {
            u.dosyadan_ac(yol);
        }
        u
    }

    // ------------------------------------------------------------------
    // Mesaj ve onay
    // ------------------------------------------------------------------

    pub fn mesaj(&mut self, baslik: impl Into<String>, metin: impl Into<String>) {
        self.mesajlar.push((baslik.into(), metin.into()));
    }

    pub fn onay_iste(&mut self, baslik: impl Into<String>, metin: impl Into<String>, eylem: Eylem) {
        self.onay = Some(Onay { baslik: baslik.into(), metin: metin.into(), eylem });
    }

    fn kaydedilmemis_degisiklik_var(&self) -> bool {
        match (&self.program, &self.kayitli_hali) {
            (None, _) => false,
            (Some(p), Some(k)) => p != k,
            (Some(p), None) => !(p.dersler.is_empty() && p.ogretmenler.is_empty() && p.siniflar.is_empty()),
        }
    }

    fn eylemi_uygula(&mut self, ctx: &egui::Context, eylem: Eylem) {
        match eylem {
            Eylem::YeniProgram => {
                self.pencereleri_kapat();
                self.program = Some(DersProgrami::yeni());
                self.kayitli_hali = None;
                self.dosya = None;
                self.genel = Some(GenelAyarlarDurumu::yeni(self.program.as_ref().unwrap()));
            }
            Eylem::DosyaAc => {
                if let Some(yol) = rfd::FileDialog::new().add_filter("Ders Programı Dosyası", &["dprg"]).pick_file() {
                    self.dosyadan_ac(yol);
                }
            }
            Eylem::OrnekYukle => {
                self.pencereleri_kapat();
                self.program = Some(dersdagilim::ornek::ornek_program(12, 1));
                self.kayitli_hali = None;
                self.dosya = None;
                self.mesaj(
                    "Örnek Program",
                    "12 sınıflı örnek bir lise yüklendi. Ders Dağıtımı → Yeni Dağıtım Yap ile deneyebilirsiniz.",
                );
            }
            Eylem::Cikis => {
                self.cikis_onaylandi = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Eylem::BilesenSil(tur, id) => {
                if let Some(p) = &mut self.program {
                    p.bilesen_sil(tur, id);
                }
            }
            Eylem::GrupSil(s, g) => {
                if let Some(p) = &mut self.program {
                    p.grup_sil(s, g);
                }
            }
            Eylem::TanimliDersSil(id) => {
                if let Some(p) = &mut self.program {
                    p.tanimli_ders_sil(id);
                }
            }
            Eylem::YerlesimleriSil => {
                if let Some(p) = &mut self.program {
                    p.tum_yerlesimleri_kaldir();
                }
            }
        }
    }

    fn pencereleri_kapat(&mut self) {
        self.genel = None;
        self.bilgi = None;
        self.kosul_editoru = None;
        self.tanimlama = None;
        self.tanimli_liste = None;
        self.analiz = None;
        if let Some(d) = &self.dagitim {
            d.durdur();
        }
        self.dagitim = None;
        self.elle = None;
        self.onizleme = None;
        self.el_programi = None;
    }

    // ------------------------------------------------------------------
    // Dosya işlemleri
    // ------------------------------------------------------------------

    fn dosyadan_ac(&mut self, yol: PathBuf) {
        let ham = match std::fs::read(&yol) {
            Ok(h) => h,
            Err(e) => return self.mesaj("Hata", format!("Dosya okunamadı:\n{e}")),
        };
        // Yerleşim doğrulamasının kaç dersi düşürdüğünü görebilmek için önce say.
        match dosya::bayttan_oku(&ham) {
            Ok(p) => {
                self.pencereleri_kapat();
                let yerlesen = p.yerlesen_sayisi();
                let toplam = p.tanimli_dersler.len();
                self.kayitli_hali = Some(p.clone());
                self.program = Some(p);
                self.dosya = Some(yol);
                if toplam > 0 && yerlesen < toplam && yerlesen > 0 {
                    self.mesaj("Bilgi", format!("{toplam} tanımlı dersin {yerlesen} tanesi yerleşmiş durumda."));
                }
            }
            Err(e) => self.mesaj("Hata", format!("Dosya okumada hata oluştu!\n{e}")),
        }
    }

    fn kaydet(&mut self, farkli: bool) {
        let Some(p) = &self.program else {
            return self.mesaj("Uyarı", "Ders programı oluşturulmamış!");
        };
        let yol = if farkli || self.dosya.is_none() {
            let mut d = rfd::FileDialog::new().add_filter("Ders Programı Dosyası", &["dprg"]);
            if let Some(ad) = self.dosya.as_ref().and_then(|y| y.file_name()) {
                d = d.set_file_name(ad.to_string_lossy());
            } else {
                d = d.set_file_name("ders_programi.dprg");
            }
            match d.save_file() {
                Some(mut y) => {
                    if y.extension().is_none() {
                        y.set_extension("dprg");
                    }
                    y
                }
                None => return,
            }
        } else {
            self.dosya.clone().unwrap()
        };
        match dosya::yaz(p, &yol) {
            Ok(()) => {
                self.kayitli_hali = Some(p.clone());
                self.dosya = Some(yol);
            }
            Err(e) => self.mesaj("Hata", e),
        }
    }

    // ------------------------------------------------------------------
    // Menü
    // ------------------------------------------------------------------

    fn program_gerekli(&mut self) -> bool {
        if self.program.is_none() {
            self.mesaj("Uyarı", "Açık ders programı yok!");
            false
        } else {
            true
        }
    }

    fn yeni_program_iste(&mut self) {
        if self.kaydedilmemis_degisiklik_var() {
            self.onay_iste(
                "Uyarı",
                "Açık ders programında kaydedilmemiş değişiklikler var.\nYine de yeni program oluşturulsun mu?",
                Eylem::YeniProgram,
            );
        } else {
            self.onay = Some(Onay { baslik: String::new(), metin: String::new(), eylem: Eylem::YeniProgram });
            self.onay_hemen = true;
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Dosya", |ui| {
                if ui.button("Yeni").clicked() {
                    self.yeni_program_iste();
                }
                if ui.button("Aç…  (Ctrl+O)").clicked() {
                    self.ac_iste();
                }
                if ui.button("Kaydet  (Ctrl+S)").clicked() {
                    self.kaydet(false);
                }
                if ui.button("Farklı Kaydet…").clicked() {
                    self.kaydet(true);
                }
                ui.separator();
                if ui.button("Örnek Programı Yükle").clicked() {
                    if self.kaydedilmemis_degisiklik_var() {
                        self.onay_iste("Uyarı", "Kaydedilmemiş değişiklikler kaybolacak. Devam edilsin mi?", Eylem::OrnekYukle);
                    } else {
                        self.eylemi_uygula(&ctx, Eylem::OrnekYukle);
                    }
                }
                ui.separator();
                if ui.button("Çıkış").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Bilgiler", |ui| {
                if ui.button("Genel Bilgiler").clicked() && self.program_gerekli() {
                    self.genel = Some(GenelAyarlarDurumu::yeni(self.program.as_ref().unwrap()));
                }
                ui.separator();
                for tur in [Tur::Ders, Tur::Ogretmen, Tur::Derslik, Tur::Sinif] {
                    let ad = match tur {
                        Tur::Ders => "Dersler",
                        Tur::Ogretmen => "Öğretmenler",
                        Tur::Derslik => "Derslikler",
                        Tur::Sinif => "Sınıflar",
                    };
                    if ui.button(ad).clicked() && self.program_gerekli() {
                        self.bilgi_ac(tur);
                    }
                }
            });
            ui.menu_button("Tanımlı Dersler", |ui| {
                if ui.button("Yeni Ders Tanımlama").clicked() && self.program_gerekli() {
                    self.tanimlama = Some(TanimlamaDurumu::yeni(None));
                }
                if ui.button("Tüm Tanımlı Dersler").clicked() && self.program_gerekli() {
                    self.tanimli_liste = Some(TanimliListeDurumu::yeni(None));
                }
            });
            ui.menu_button("Ders Dağıtımı", |ui| {
                if ui.button("Yeni Dağıtım Yap").clicked() && self.program_gerekli() {
                    self.dagitim_ac(false);
                }
                if ui.button("Programı İyileştir").clicked() && self.program_gerekli() {
                    self.dagitim_ac(true);
                }
                if ui.button("Elle Yerleştirme").clicked() && self.program_gerekli() {
                    self.elle = Some(ElleDurumu::yeni(self.program.as_ref().unwrap()));
                }
                ui.separator();
                if ui.button("Tüm Yerleşimleri Kaldır").clicked() && self.program_gerekli() {
                    self.onay_iste("Uyarı", "Yerleşmiş ders dağılımı silinecek. Emin misiniz?", Eylem::YerlesimleriSil);
                }
            });
            ui.menu_button("Ders Programı", |ui| {
                if ui.button("Önizleme").clicked() && self.program_gerekli() {
                    self.onizleme = Some(OnizlemeDurumu::yeni(None));
                }
            });
            ui.menu_button("Raporlar", |ui| {
                if ui.button("El Programları").clicked() && self.program_gerekli() {
                    self.el_programi = Some(ElProgramiDurumu::default());
                }
            });
            ui.menu_button("Bağlantı", |ui| {
                if ui.button("Web Köprüsü").clicked() {
                    self.web_bridge_penceresi = true;
                }
            });
            ui.menu_button("Yardım", |ui| {
                if ui.button("Hakkında").clicked() {
                    self.hakkinda = true;
                }
            });
        });
    }

    fn ac_iste(&mut self) {
        if self.kaydedilmemis_degisiklik_var() {
            self.onay_iste(
                "Uyarı",
                "Açık olan ders programı kapatılarak yeni ders programı açılacaktır.\nKaydedilmemiş değişiklikler kaybolacak. Onaylıyor musunuz?",
                Eylem::DosyaAc,
            );
        } else {
            self.onay = Some(Onay { baslik: String::new(), metin: String::new(), eylem: Eylem::DosyaAc });
            self.onay_hemen = true;
        }
    }

    pub fn bilgi_ac(&mut self, tur: Tur) {
        match &mut self.bilgi {
            Some(b) => b.sekme = tur,
            None => self.bilgi = Some(BilgiDurumu::yeni(tur)),
        }
    }

    pub fn dagitim_ac(&mut self, iyilestir: bool) {
        let p = self.program.as_ref().unwrap();
        if p.tanimli_dersler.is_empty() {
            return self.mesaj("Uyarı", "Tanımlı ders yok.");
        }
        if let Some(d) = &self.dagitim {
            if d.calisiyor() {
                return self.mesaj("Uyarı", "Bir dağıtım zaten çalışıyor.");
            }
        }
        self.dagitim = Some(DagitimDurumu::yeni(p, iyilestir));
    }

    // ------------------------------------------------------------------
    // Ana ekran
    // ------------------------------------------------------------------

    fn durum_cubugu(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            match &self.program {
                None => {
                    ui.label("Açık ders programı yok.");
                }
                Some(p) => {
                    let ad = self
                        .dosya
                        .as_ref()
                        .and_then(|y| y.file_name())
                        .map(|f| f.to_string_lossy().to_string())
                        .unwrap_or_else(|| "(kaydedilmemiş)".into());
                    ui.label(format!("Dosya: {ad}"));
                    if self.kaydedilmemis_degisiklik_var() {
                        ui.label(egui::RichText::new("(değişti)").color(KIRMIZI));
                    }
                    ui.separator();
                    ui.label(format!(
                        "{} ders · {} öğretmen · {} derslik · {} sınıf · {} tanımlı ders",
                        p.dersler.len(),
                        p.ogretmenler.len(),
                        p.derslikler.len(),
                        p.siniflar.len(),
                        p.tanimli_dersler.len()
                    ));
                    ui.separator();
                    ui.label(format!(
                        "Yerleşim: {}/{} (%{:.0})",
                        p.yerlesen_sayisi(),
                        p.tanimli_dersler.len(),
                        p.yerlesim_yuzde()
                    ));
                }
            }
        });
    }

    fn karsilama(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.25);
            ui.heading(egui::RichText::new("Ders Dağılım").size(34.0).strong());
            ui.label("Ders Dağıtım Programı — Google OR-Tools CP-SAT ile");
            ui.add_space(24.0);
            if ui.add_sized([260.0, 32.0], egui::Button::new("Yeni Ders Programı")).clicked() {
                self.eylemi_uygula(&ctx, Eylem::YeniProgram);
            }
            if ui.add_sized([260.0, 32.0], egui::Button::new("Ders Programı Aç…")).clicked() {
                self.eylemi_uygula(&ctx, Eylem::DosyaAc);
            }
            if ui.add_sized([260.0, 32.0], egui::Button::new("Örnek Programı Yükle")).clicked() {
                self.eylemi_uygula(&ctx, Eylem::OrnekYukle);
            }
        });
    }

    fn diyaloglar(&mut self, ctx: &egui::Context) {
        if let Some((baslik, metin)) = self.mesajlar.first().cloned() {
            let r = egui::Modal::new(egui::Id::unique("mesaj")).show(ctx, |ui| {
                ui.set_max_width(520.0);
                ui.heading(&baslik);
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| ui.label(&metin));
                ui.add_space(8.0);
                ui.vertical_centered(|ui| ui.button("   Tamam   ").clicked()).inner
            });
            if r.inner || r.should_close() {
                self.mesajlar.remove(0);
            }
            return;
        }
        if self.onay_hemen {
            self.onay_hemen = false;
            if let Some(o) = self.onay.take() {
                self.eylemi_uygula(ctx, o.eylem);
            }
            return;
        }
        if let Some(o) = &self.onay {
            let (baslik, metin) = (o.baslik.clone(), o.metin.clone());
            let mut sonuc = None;
            let r = egui::Modal::new(egui::Id::unique("onay")).show(ctx, |ui| {
                ui.set_max_width(480.0);
                ui.heading(&baslik);
                ui.add_space(6.0);
                ui.label(&metin);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("   Evet   ").clicked() {
                        sonuc = Some(true);
                    }
                    if ui.button("   Hayır   ").clicked() {
                        sonuc = Some(false);
                    }
                });
            });
            if r.should_close() {
                sonuc = Some(false);
            }
            match sonuc {
                Some(true) => {
                    let e = self.onay.take().unwrap().eylem;
                    self.eylemi_uygula(ctx, e);
                }
                Some(false) => self.onay = None,
                None => {}
            }
        }
    }

    fn web_bridge_guncelle(&mut self) {
        let Some(bridge) = &mut self.web_bridge else { return };
        if !bridge.calisiyor() || !bridge.senkronizasyon() {
            return;
        }
        if let Some(program) = &self.program {
            if let Ok(bytes) = dosya::bayta_yaz(program) {
                bridge.program_guncelle(bytes);
            }
        }
    }

    fn web_bridge_penceresi(&mut self, ctx: &egui::Context) {
        let (calisiyor, kod, eslestirildi, senkronizasyon, bekleyen) =
            if let Some(bridge) = &self.web_bridge {
                (bridge.calisiyor(), bridge.eslestirme_kodu(), bridge.eslestirildi_mi(),
                 bridge.senkronizasyon(), bridge.bekleyen_import())
            } else {
                (false, String::new(), false, false, None)
            };
        let mut acik = self.web_bridge_penceresi;
        pencere(self.alan, "Web Köprüsü").open(&mut acik).resizable(false).collapsible(false).show(ctx, |ui| {
            ui.label("Sadece bu bilgisayardaki tarayıcıya açılan yerel köprü.");
            ui.weak("Internet üzerinden veri aktarımı yapılmaz.");
            ui.horizontal(|ui| {
                if !calisiyor && ui.button("Köprüyü Başlat").clicked() {
                    match WebBridge::baslat() {
                        Ok(bridge) => self.web_bridge = Some(bridge),
                        Err(hata) => self.mesaj("Web Köprüsü", hata),
                    }
                }
                if calisiyor && ui.button("Köprüyü Durdur").clicked() {
                    if let Some(bridge) = &mut self.web_bridge { bridge.durdur(); }
                }
            });
            if calisiyor {
                ui.add_space(8.0);
                ui.label(format!("Eşleştirme kodu: {kod}"));
                ui.label("Adres: http://127.0.0.1:41731/");
                if ui.link("Tarayıcıda Aç").clicked() {
                    let _ = opener::open_browser("http://127.0.0.1:41731/");
                }
                ui.label(if eslestirildi { "Eşleştirme durumu: Bağlı" } else { "Eşleştirme durumu: Bekleniyor" });

                let mut izin = senkronizasyon;
                if ui.checkbox(&mut izin, "Tarayıcı ile program senkronizasyonuna izin ver").changed() {
                    if let Some(bridge) = &mut self.web_bridge { bridge.senkronizasyonu_ayarla(izin); }
                }
                if izin && ui.button("Masaüstü programını tarayıcıyla paylaş").clicked() {
                    self.web_bridge_guncelle();
                }

                if let Some(bytes) = bekleyen {
                    ui.separator();
                    ui.strong("Tarayıcıdan program içe aktarma isteği");
                    ui.horizontal(|ui| {
                        if ui.button("İçe Aktar").clicked() {
                            match dosya::bayttan_oku(&bytes) {
                                Ok(mut program) => {
                                    program.yerlesimleri_dogrula();
                                    self.program = Some(program);
                                    self.kayitli_hali = None;
                                    self.dosya = None;
                                    if let Some(bridge) = &mut self.web_bridge { bridge.bekleyen_importi_tamamla(); }
                                    self.mesaj("Web Köprüsü", "Tarayıcıdan program içe aktarıldı.");
                                }
                                Err(hata) => {
                                    if let Some(bridge) = &mut self.web_bridge {
                                        bridge.import_hatasi_bildir(hata.clone());
                                        bridge.bekleyen_importi_reddet();
                                    }
                                    self.mesaj("Web Köprüsü", hata);
                                }
                            }
                        }
                        if ui.button("Reddet").clicked() {
                            if let Some(bridge) = &mut self.web_bridge { bridge.bekleyen_importi_reddet(); }
                        }
                    });
                }
            }
        });
        self.web_bridge_penceresi = acik;
    }

    fn hakkinda_penceresi(&mut self, ctx: &egui::Context) {
        pencere(self.alan, "Hakkında").open(&mut self.hakkinda).resizable(false).collapsible(false).show(ctx, |ui| {
            ui.heading("Ders Dağılım");
            ui.label(format!("Sürüm: v{}", dersdagilim::SURUM));
            ui.add_space(6.0);
            ui.label("Ders dağıtım programı. Rust ile yeniden yazılmış sürüm;");
            ui.label("dağıtım Google OR-Tools CP-SAT çözücüsü ile yapılır.");
            ui.add_space(6.0);
            ui.label("Volkan SARI — Bilişim Teknolojileri Öğretmeni");
            if ui.link("https://github.com/volkansari").clicked() {
                let _ = opener::open_browser("https://github.com/volkansari");
            }
        });
    }
}

impl eframe::App for Uygulama {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Kısayollar
        let (kaydet, ac) = ctx.input_mut(|i| {
            (
                i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S)),
                i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O)),
            )
        });
        if kaydet {
            self.kaydet(false);
        }
        if ac {
            self.ac_iste();
        }

        // Kapatma isteği
        if ctx.input(|i| i.viewport().close_requested()) && !self.cikis_onaylandi {
            let calisiyor = self.dagitim.as_ref().map(|d| d.calisiyor()).unwrap_or(false);
            if self.kaydedilmemis_degisiklik_var() || calisiyor {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.onay_iste(
                    "Uyarı",
                    "Açık ders programında kaydedilmemiş değişiklikler var. Çıkmak istediğinizden emin misiniz?",
                    Eylem::Cikis,
                );
            }
        }
        if self.cikis_onaylandi {
            if let Some(d) = &self.dagitim {
                d.durdur();
            }
            if let Some(bridge) = &mut self.web_bridge {
                bridge.durdur();
            }
        }

        self.web_bridge_guncelle();

        egui::Panel::top("menu").show(ui, |ui| self.menu(ui));
        egui::Panel::bottom("durum").show(ui, |ui| self.durum_cubugu(ui));
        let merkez = egui::CentralPanel::default_margins().show(ui, |ui| {
            if self.program.is_none() {
                self.karsilama(ui);
            }
        });
        self.alan = Some(merkez.response.rect);

        if self.program.is_some() {
            self.genel_ayarlar_penceresi(&ctx);
            self.bilgi_penceresi(&ctx);
            self.tanimli_liste_penceresi(&ctx);
            self.tanimlama_penceresi(&ctx);
            self.analiz_penceresi(&ctx);
            self.dagitim_penceresi(&ctx);
            self.elle_penceresi(&ctx);
            self.onizleme_penceresi(&ctx);
            self.el_programi_penceresi(&ctx);
            self.kosul_editoru_penceresi(&ctx);
        }
        self.web_bridge_penceresi(&ctx);
        self.hakkinda_penceresi(&ctx);
        self.diyaloglar(&ctx);
    }
}

// ----------------------------------------------------------------------
// Ortak çizim yardımcıları
// ----------------------------------------------------------------------

/// Listelerde gösterilen küçük koşul resmi.
pub fn kucuk_kosul(ui: &mut egui::Ui, k: &Kosul) {
    let (g, s) = (k.gun_sayisi().max(1), k.saat_sayisi().max(1));
    let hucre = Vec2::new(7.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(hucre.x * s as f32, hucre.y * g as f32), Sense::hover());
    let p = ui.painter_at(rect);
    for gi in 0..g {
        for si in 0..s {
            let r = Rect::from_min_size(
                Pos2::new(rect.left() + si as f32 * hucre.x, rect.top() + gi as f32 * hucre.y),
                hucre,
            )
            .shrink(0.5);
            p.rect_filled(r, CornerRadius::ZERO, if k.al(gi, si) { YESIL } else { KIRMIZI });
        }
    }
}

/// Düzenlenebilir koşul tablosu: satırlar günler, sütunlar ders saatleri.
/// Hücreye tıklamak o saati, gün adına tıklamak tüm günü, saat başlığına
/// tıklamak o saatin tüm günlerini değiştirir. Değişiklik olduysa true döner.
pub fn kosul_tablosu(ui: &mut egui::Ui, gunler: &[String], k: &mut Kosul, duzenlenebilir: bool) -> bool {
    let (g, s) = (k.gun_sayisi(), k.saat_sayisi());
    let bas_gen = 96.0;
    let bas_yuk = 26.0;
    let hucre = Vec2::new(46.0, 34.0);
    let boyut = Vec2::new(bas_gen + hucre.x * s as f32, bas_yuk + hucre.y * g as f32);
    let algi = if duzenlenebilir { Sense::click() } else { Sense::hover() };
    let (rect, cevap) = ui.allocate_exact_size(boyut, algi);
    let p = ui.painter_at(rect.expand(1.0));
    let metin_rengi = ui.visuals().text_color();
    let cizgi = Stroke::new(1.0, ui.visuals().widgets.noninteractive.fg_stroke.color);
    let fare = cevap.hover_pos();
    let mut degisti = false;

    let gun_rect = |gi: usize| {
        Rect::from_min_size(Pos2::new(rect.left(), rect.top() + bas_yuk + gi as f32 * hucre.y), Vec2::new(bas_gen, hucre.y))
    };
    let saat_rect = |si: usize| {
        Rect::from_min_size(Pos2::new(rect.left() + bas_gen + si as f32 * hucre.x, rect.top()), Vec2::new(hucre.x, bas_yuk))
    };
    let hucre_rect = |gi: usize, si: usize| {
        Rect::from_min_size(
            Pos2::new(rect.left() + bas_gen + si as f32 * hucre.x, rect.top() + bas_yuk + gi as f32 * hucre.y),
            hucre,
        )
    };

    if cevap.clicked() {
        if let Some(pos) = cevap.interact_pointer_pos() {
            for gi in 0..g {
                if gun_rect(gi).contains(pos) {
                    k.gunu_tersle(gi);
                    degisti = true;
                }
                for si in 0..s {
                    if hucre_rect(gi, si).contains(pos) {
                        k.tersle(gi, si);
                        degisti = true;
                    }
                }
            }
            for si in 0..s {
                if saat_rect(si).contains(pos) {
                    k.saati_tersle(si);
                    degisti = true;
                }
            }
        }
    }

    for gi in 0..g {
        let r = gun_rect(gi);
        if duzenlenebilir && fare.map(|f| f.y >= r.top() && f.y < r.bottom()).unwrap_or(false) {
            p.rect_filled(r, CornerRadius::ZERO, SARI);
        }
        p.rect_stroke(r, CornerRadius::ZERO, cizgi, StrokeKind::Inside);
        let ad = gunler.get(gi).cloned().unwrap_or_else(|| format!("{}. gün", gi + 1));
        p.text(r.left_center() + Vec2::new(6.0, 0.0), egui::Align2::LEFT_CENTER, ad, egui::FontId::proportional(13.0), metin_rengi);
    }
    for si in 0..s {
        let r = saat_rect(si);
        if duzenlenebilir && fare.map(|f| f.x >= r.left() && f.x < r.right()).unwrap_or(false) {
            p.rect_filled(r, CornerRadius::ZERO, SARI);
        }
        p.rect_stroke(r, CornerRadius::ZERO, cizgi, StrokeKind::Inside);
        p.text(r.center(), egui::Align2::CENTER_CENTER, (si + 1).to_string(), egui::FontId::proportional(13.0), metin_rengi);
    }
    for gi in 0..g {
        for si in 0..s {
            let r = hucre_rect(gi, si);
            p.rect_filled(r.shrink(3.0), CornerRadius::same(2), if k.al(gi, si) { YESIL } else { KIRMIZI });
            p.rect_stroke(r, CornerRadius::ZERO, cizgi, StrokeKind::Inside);
        }
    }
    degisti
}

/// Renk açıklaması (uygun / uygun değil).
pub fn kosul_aciklamasi(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(2), YESIL);
        ui.label("Uygun");
        ui.add_space(10.0);
        let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(2), KIRMIZI);
        ui.label("Uygun değil");
    });
}
