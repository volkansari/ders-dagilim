//! Ders dağıtımı penceresi: ön kontrol, çözücü ayarları, OR-Tools çözümü
//! (arka plan iş parçacığında) ve canlı ilerleme.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use eframe::egui;

use super::*;
use dersdagilim::cozucu::ortools::{self, KurulumIlerleme};
use dersdagilim::cozucu::{self, CozucuAyarlari, CozumSonucu, Ilerleme};
use dersdagilim::kontrol::{self, KontrolSonucu};
use dersdagilim::rapor;

#[derive(Default)]
struct Paylasim {
    /// OR-Tools kuruluyorsa son durumu; çözüm başlayınca `None` olur.
    kurulum: Option<KurulumIlerleme>,
    /// Kurulum bitip çözüm başladığında bir kez dolar.
    cozum_basladi: Option<Instant>,
    ilerleme: Vec<Ilerleme>,
    sonuc: Option<Result<CozumSonucu, String>>,
}

struct Is {
    durdur: Arc<AtomicBool>,
    paylasim: Arc<Mutex<Paylasim>>,
    baslangic: Instant,
    kurulum: Option<KurulumIlerleme>,
    /// Çözüm başladığındaki tanımlı ders kimlikleri; sonuç uygulanırken
    /// programın bu arada değişmediği denetlenir.
    kimlikler: Vec<Id>,
}

pub struct DagitimDurumu {
    iyilestir: bool,
    kontrol: KontrolSonucu,
    ayar: CozucuAyarlari,
    sifirdan: bool,
    is: Option<Is>,
    son_ilerleme: Option<Ilerleme>,
    sonuc: Option<CozumSonucu>,
    yerlesmeyenler: Vec<String>,
    hata: Option<String>,
}

impl DagitimDurumu {
    pub fn yeni(p: &DersProgrami, iyilestir: bool) -> Self {
        let ayar = CozucuAyarlari {
            mevcut_yerlesimi_ipucu_yap: true,
            yerlesmisleri_sabitle: false,
            ..Default::default()
        };
        DagitimDurumu {
            iyilestir,
            kontrol: kontrol::dagitim_oncesi_kontrol(p),
            ayar,
            sifirdan: !iyilestir,
            is: None,
            son_ilerleme: None,
            sonuc: None,
            yerlesmeyenler: Vec::new(),
            hata: None,
        }
    }

    pub fn calisiyor(&self) -> bool {
        self.is.is_some()
    }

    pub fn durdur(&self) {
        if let Some(is) = &self.is {
            is.durdur.store(true, Ordering::Relaxed);
        }
    }

    fn baslat(&mut self, p: &DersProgrami, ctx: &egui::Context) {
        let mut kopya = p.clone();
        if self.sifirdan {
            kopya.tum_yerlesimleri_kaldir();
        }
        let durdur = Arc::new(AtomicBool::new(false));
        let paylasim = Arc::new(Mutex::new(Paylasim::default()));
        let ayar = self.ayar.clone();
        let (d2, p2, ctx2) = (durdur.clone(), paylasim.clone(), ctx.clone());
        std::thread::Builder::new()
            .name("or-tools".into())
            .spawn(move || {
                let kurulum = if ortools::kurulu_mu() {
                    Ok(())
                } else {
                    ortools::kur(None, &d2, |i| {
                        if let Ok(mut s) = p2.lock() {
                            s.kurulum = Some(i);
                        }
                        ctx2.request_repaint();
                    })
                };
                let sonuc = kurulum.and_then(|_| {
                    if let Ok(mut s) = p2.lock() {
                        s.kurulum = None;
                        s.cozum_basladi = Some(Instant::now());
                    }
                    cozucu::coz(&kopya, &ayar, &d2, |i| {
                        if let Ok(mut s) = p2.lock() {
                            s.ilerleme.push(i.clone());
                        }
                        ctx2.request_repaint();
                    })
                });
                if let Ok(mut s) = p2.lock() {
                    s.sonuc = Some(sonuc);
                }
                ctx2.request_repaint();
            })
            .expect("iş parçacığı başlatılamadı");
        self.is = Some(Is {
            durdur,
            paylasim,
            baslangic: Instant::now(),
            kurulum: None,
            kimlikler: p.tanimli_dersler.iter().map(|t| t.id).collect(),
        });
        self.sonuc = None;
        self.son_ilerleme = None;
        self.hata = None;
        self.yerlesmeyenler.clear();
    }
}

impl Uygulama {
    pub(super) fn dagitim_penceresi(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dagitim.take() else { return };

        // Arka plandaki işin durumunu al
        let mut biten: Option<Result<CozumSonucu, String>> = None;
        let mut kimlikler = Vec::new();
        let mut kurulum_birakildi = false;
        if let Some(is) = &mut d.is {
            if let Ok(mut s) = is.paylasim.lock() {
                is.kurulum = s.kurulum;
                if let Some(t) = s.cozum_basladi.take() {
                    is.baslangic = t;
                }
                if let Some(i) = s.ilerleme.last() {
                    d.son_ilerleme = Some(i.clone());
                }
                s.ilerleme.clear();
                biten = s.sonuc.take();
            }
            // Ağ takılmış olsa bile kullanıcı beklemesin: kurulum sırasında
            // durdurulursa iş bırakılır, iş parçacığı kendini temizleyip biter.
            kurulum_birakildi =
                biten.is_none() && is.kurulum.is_some() && is.durdur.load(Ordering::Relaxed);
            kimlikler = is.kimlikler.clone();
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        if kurulum_birakildi {
            d.is = None;
            d.hata = Some("OR-Tools kurulumu durduruldu.".into());
        }
        if let Some(sonuc) = biten {
            d.is = None;
            match sonuc {
                Err(e) => d.hata = Some(e),
                Ok(s) => {
                    let p = self.program.as_mut().unwrap();
                    let ayni = p.tanimli_dersler.iter().map(|t| t.id).eq(kimlikler.iter().copied());
                    if !ayni {
                        d.hata = Some("Dağıtım sürerken tanımlı dersler değiştirildi; sonuç uygulanmadı.".into());
                    } else if s.uygula(p) {
                        d.yerlesmeyenler = rapor::yerlesmeyenler(p);
                        // Yerleşen dersleri çizelgede göster; yerleşmeyenler
                        // varsa elle yerleştirmeye hazır olarak açılır.
                        self.elle = Some(ElleDurumu::yeni(p));
                    }
                    d.sonuc = Some(s);
                }
            }
        }

        let mut acik = true;
        let baslik = if d.iyilestir { "Programı İyileştir" } else { "Yeni Dağıtım Yap" };
        pencere(self.alan, baslik)
            .id(egui::Id::unique("dagitim"))
            .open(&mut acik)
            .default_size([620.0, 560.0])
            .show(ctx, |ui| self.dagitim_ui(ui, &mut d));
        if acik {
            self.dagitim = Some(d);
        } else {
            d.durdur();
            if d.calisiyor() {
                // İş bitince sonucu uygulayabilmek için pencereyi kapatma.
                self.dagitim = Some(d);
            }
        }
    }

    fn dagitim_ui(&mut self, ui: &mut egui::Ui, d: &mut DagitimDurumu) {
        let calisiyor = d.calisiyor();

        egui::CollapsingHeader::new("Ön Kontrol").default_open(d.kontrol.hata_var()).show(ui, |ui| {
            for m in &d.kontrol.mesajlar {
                ui.label(m);
            }
            egui::ScrollArea::vertical().id_salt("kontrol_hatalari").max_height(140.0).show(ui, |ui| {
                for h in &d.kontrol.hatalar {
                    ui.colored_label(KIRMIZI, format!("• {h}"));
                }
            });
            if ui.button("Yeniden Kontrol Et").clicked() {
                d.kontrol = kontrol::dagitim_oncesi_kontrol(self.program.as_ref().unwrap());
            }
        });
        if d.kontrol.hata_var() {
            ui.colored_label(
                KIRMIZI,
                "Kontrolde sorunlar bulundu. Dağıtım yine de yapılabilir; sığmayan dersler yerleşmemiş olarak kalır.",
            );
        }

        ui.separator();
        ui.add_enabled_ui(!calisiyor, |ui| {
            egui::Grid::new("dagitim_ayar").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label("En uzun süre:");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut d.ayar.sure_siniri_sn).range(5.0..=36000.0).speed(5.0).suffix(" sn"));
                    for (s, ad) in [(60.0, "1 dk"), (300.0, "5 dk"), (900.0, "15 dk"), (3600.0, "1 sa")] {
                        if ui.small_button(ad).clicked() {
                            d.ayar.sure_siniri_sn = s;
                        }
                    }
                });
                ui.end_row();
                ui.label("İş parçacığı:");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut d.ayar.is_parcacigi).range(0..=64));
                    ui.weak("(0 = otomatik: çekirdek sayısı, en az 8)");
                });
                ui.end_row();
                ui.label("Öğretmen boşlukları:");
                ui.horizontal(|ui| {
                    ui.add(egui::Slider::new(&mut d.ayar.ogretmen_bolunme_cezasi, 0..=10));
                    ui.weak("Öğretmen derslerini daha az güne, boşluksuz toplar (0 = kapalı)");
                });
                ui.end_row();
                ui.label("Sınıf boşlukları:");
                ui.horizontal(|ui| {
                    ui.add(egui::Slider::new(&mut d.ayar.sinif_bolunme_cezasi, 0..=10));
                    ui.weak("Sınıf programındaki boş saatleri azaltır (0 = kapalı)");
                });
                ui.end_row();
                ui.label("Başlangıç:");
                ui.vertical(|ui| {
                    ui.radio_value(&mut d.sifirdan, true, "Mevcut yerleşimi sil, sıfırdan dağıt");
                    ui.radio_value(&mut d.sifirdan, false, "Mevcut yerleşimden başla (iyileştir)");
                    ui.add_enabled_ui(!d.sifirdan, |ui| {
                        ui.checkbox(&mut d.ayar.yerlesmisleri_sabitle, "Yerleşmiş dersleri sabitle (yalnızca boştakileri yerleştir)");
                    });
                });
                ui.end_row();
            });
        });

        ui.separator();
        ui.horizontal(|ui| {
            if !calisiyor {
                if ui.add(egui::Button::new(egui::RichText::new("Dağıtımı Başlat").strong())).clicked() {
                    let p = self.program.as_ref().unwrap().clone();
                    if !d.sifirdan && d.ayar.yerlesmisleri_sabitle && p.tumu_yerlesmis() {
                        self.mesaj("Bilgi", "Tüm dersler zaten yerleşmiş ve sabitlenmiş; yapılacak bir şey yok.");
                    } else {
                        if d.sifirdan {
                            d.ayar.yerlesmisleri_sabitle = false;
                        }
                        d.baslat(&p, ui.ctx());
                    }
                }
            } else if ui.button("Durdur").on_hover_text("Arama durur, o ana kadarki en iyi çözüm uygulanır").clicked() {
                d.durdur();
            }
        });
        if !calisiyor && !ortools::kurulu_mu() {
            ui.weak(format!(
                "Çözücü (Google OR-Tools) bu bilgisayarda kurulu değil. Dağıtımı başlattığınızda GitHub'dan \
                 otomatik indirilip kurulur (bir kez, yaklaşık {} MB).",
                ortools::indirme_boyutu_mb()
            ));
        }

        if let Some(kurulum) = d.is.as_ref().and_then(|is| is.kurulum) {
            match kurulum {
                KurulumIlerleme::Indiriliyor { inen, toplam } => {
                    ui.add(egui::ProgressBar::new(inen as f32 / toplam as f32).text(format!(
                        "OR-Tools indiriliyor: {:.0} / {:.0} MB",
                        inen as f64 / 1e6,
                        toplam as f64 / 1e6
                    )));
                }
                KurulumIlerleme::Aciliyor => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("OR-Tools kuruluyor…");
                    });
                }
            }
            return;
        }

        if let Some(is) = &d.is {
            let gecen = is.baslangic.elapsed().as_secs_f64();
            let oran = (gecen / d.ayar.sure_siniri_sn).clamp(0.0, 1.0) as f32;
            ui.add(egui::ProgressBar::new(oran).text(format!("Süre: {:.0} / {:.0} sn", gecen, d.ayar.sure_siniri_sn)));
            if is.durdur.load(Ordering::Relaxed) {
                ui.label("Durduruluyor…");
            }
        }

        if let Some(i) = &d.son_ilerleme {
            let oran = if i.toplam_saat > 0 { i.yerlesen_saat as f32 / i.toplam_saat as f32 } else { 0.0 };
            ui.add(egui::ProgressBar::new(oran).text(format!(
                "Yerleşen: {}/{} ders, {}/{} saat",
                i.yerlesen_ders, i.toplam_ders, i.yerlesen_saat, i.toplam_saat
            )));
            let asama = if i.asama == 1 { "1. aşama: dersler yerleştiriliyor" } else { "2. aşama: boş saatler azaltılıyor" };
            ui.label(format!(
                "{asama} · bulunan çözüm: {} · bölünme: {} · {:.1} sn",
                i.cozum_sayisi, i.bolunme, i.gecen_sure_sn
            ));
        } else if calisiyor {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Model kuruluyor ve ilk çözüm aranıyor…");
            });
        }

        if let Some(h) = &d.hata {
            ui.colored_label(KIRMIZI, h);
        }
        if let Some(s) = &d.sonuc {
            ui.separator();
            ui.strong(s.durum.aciklama());
            ui.label(format!(
                "{}/{} ders ({}/{} saat) yerleşti · {:.1} sn · model: {} değişken, {} kısıt",
                s.yerlesen_ders, s.toplam_ders, s.yerlesen_saat, s.toplam_saat, s.sure_sn, s.degisken_sayisi, s.kisit_sayisi
            ));
            if !d.yerlesmeyenler.is_empty() {
                ui.colored_label(KIRMIZI, format!("Yerleşmeyen dersler ({}):", d.yerlesmeyenler.len()));
                egui::ScrollArea::vertical().id_salt("yerlesmeyenler").max_height(150.0).show(ui, |ui| {
                    for y in &d.yerlesmeyenler {
                        ui.label(format!("• {y}"));
                    }
                });
                ui.weak("İpucu: süreyi uzatıp \"Mevcut yerleşimden başla\" ile yeniden çalıştırabilir ya da ilgili koşulları gevşetebilirsiniz.");
            } else if s.durum.cozum_var() {
                ui.colored_label(YESIL, "Tüm dersler yerleşti.");
            }
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Köprü uygulamanın yanında aranır; test ikilisi ise `target/<profil>/`
    /// altında daha derindedir. Köprüyü pakette olduğu gibi yanına kopyalar.
    fn kopruyu_yanina_koy() {
        let exe = std::env::current_exe().unwrap();
        let ad = format!("{}dd_cpsat_kopru{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX);
        let kaynak = exe.ancestors().skip(2).map(|k| k.join(&ad)).find(|y| y.is_file());
        let kaynak = kaynak.expect("önce `cargo build --release` ile köprü derlenmeli");
        std::fs::copy(kaynak, exe.with_file_name(&ad)).unwrap();
    }

    /// Pencereyi ekransız çalıştırır: "Dağıtımı Başlat" ile aynı yoldan işi
    /// başlatır; OR-Tools kurulu değilse otomatik kurulum da sınanmış olur.
    #[test]
    fn arayuzden_dagitim_sonucu_programa_uygular() {
        kopruyu_yanina_koy();
        let ctx = egui::Context::default();
        let p = dersdagilim::ornek::ornek_program(4, 1);
        let mut d = DagitimDurumu::yeni(&p, false);
        d.ayar.sure_siniri_sn = 10.0;
        d.baslat(&p, &ctx);
        let mut u = Uygulama { program: Some(p), dagitim: Some(d), ..Default::default() };

        let son = Instant::now() + std::time::Duration::from_secs(600);
        while u.dagitim.as_ref().unwrap().calisiyor() {
            assert!(Instant::now() < son, "dağıtım bitmedi");
            let _ = ctx.run_ui(Default::default(), |ui| u.dagitim_penceresi(&ui.ctx().clone()));
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(u.dagitim.as_ref().unwrap().hata, None);
        assert!(u.program.as_ref().unwrap().tumu_yerlesmis());
    }
}
