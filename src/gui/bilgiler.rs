//! Genel Ayarlar, Bilgi Girişi (dersler/öğretmenler/derslikler/sınıflar)
//! ve Koşul düzenleyici pencereleri.

use eframe::egui;

use super::*;
use dersdagilim::rapor::Varlik;

// ----------------------------------------------------------------------
// Genel ayarlar
// ----------------------------------------------------------------------

pub struct GenelAyarlarDurumu {
    okul_adi: String,
    okul_muduru: String,
    okul_mudur_yrd: String,
    mudur_yrd_bas: bool,
    ogretim_yili: String,
    gunler: Vec<String>,
    saatler: Vec<String>,
    sec_gun: Option<usize>,
    gun_metni: String,
    sec_saat: Option<usize>,
    saat_metni: String,
}

impl GenelAyarlarDurumu {
    pub fn yeni(p: &DersProgrami) -> Self {
        GenelAyarlarDurumu {
            okul_adi: p.okul_adi.clone(),
            okul_muduru: p.okul_muduru.clone(),
            okul_mudur_yrd: p.okul_mudur_yrd.clone(),
            mudur_yrd_bas: p.mudur_yrd_bas,
            ogretim_yili: p.ogretim_yili.clone(),
            gunler: p.gunler.clone(),
            saatler: p.ders_saatleri.clone(),
            sec_gun: None,
            gun_metni: String::new(),
            sec_saat: None,
            saat_metni: String::new(),
        }
    }
}

/// Sıralı metin listesi düzenleyicisi (gün ve ders saati listeleri için).
fn liste_duzenleyici(
    ui: &mut egui::Ui,
    kimlik: &str,
    liste: &mut Vec<String>,
    secili: &mut Option<usize>,
    metin: &mut String,
    en_fazla: usize,
    ipucu: &str,
) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width(220.0);
        egui::ScrollArea::vertical().id_salt(kimlik).max_height(190.0).show(ui, |ui| {
            for (i, ad) in liste.iter().enumerate() {
                if ui.selectable_label(*secili == Some(i), format!("{}. {}", i + 1, ad)).clicked() {
                    *secili = Some(i);
                    *metin = ad.clone();
                }
            }
        });
    });
    ui.add(egui::TextEdit::singleline(metin).hint_text(ipucu).desired_width(220.0));
    ui.horizontal(|ui| {
        if ui.button("Ekle").clicked() && !metin.trim().is_empty() && liste.len() < en_fazla {
            liste.push(metin.trim().to_string());
            *secili = Some(liste.len() - 1);
        }
        if ui.button("Düzelt").clicked() {
            if let Some(i) = *secili {
                if i < liste.len() && !metin.trim().is_empty() {
                    liste[i] = metin.trim().to_string();
                }
            }
        }
        if ui.button("Sil").clicked() {
            if let Some(i) = *secili {
                if i < liste.len() && liste.len() > 1 {
                    liste.remove(i);
                    *secili = None;
                }
            }
        }
        if ui.button("Yukarı").clicked() {
            if let Some(i) = *secili {
                if i > 0 && i < liste.len() {
                    liste.swap(i, i - 1);
                    *secili = Some(i - 1);
                }
            }
        }
        if ui.button("Aşağı").clicked() {
            if let Some(i) = *secili {
                if i + 1 < liste.len() {
                    liste.swap(i, i + 1);
                    *secili = Some(i + 1);
                }
            }
        }
    });
}

impl Uygulama {
    fn genel_uygula(&mut self, d: &GenelAyarlarDurumu) {
        let p = self.program.as_mut().unwrap();
        p.okul_adi = d.okul_adi.trim().to_string();
        p.okul_muduru = d.okul_muduru.trim().to_string();
        p.okul_mudur_yrd = d.okul_mudur_yrd.trim().to_string();
        p.mudur_yrd_bas = d.mudur_yrd_bas;
        p.ogretim_yili = d.ogretim_yili.trim().to_string();
        let once = p.yerlesen_sayisi();
        p.genel_ayarlari_uygula(d.gunler.clone(), d.saatler.clone());
        let sonra = p.yerlesen_sayisi();
        if sonra < once {
            self.mesaj("Bilgi", format!("Yeni gün/saat ayarlarına uymayan {} dersin yerleşimi kaldırıldı.", once - sonra));
        }
    }

    pub(super) fn genel_ayarlar_penceresi(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.genel.take() else { return };
        let mut acik = true;
        let mut kapat = false;
        pencere(self.alan, "Genel Bilgiler").open(&mut acik).resizable(false).show(ctx, |ui| {
            egui::Grid::new("genel_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label("Okul Adı:");
                ui.add(egui::TextEdit::singleline(&mut d.okul_adi).desired_width(360.0));
                ui.end_row();
                ui.label("Okul Müdürü:");
                ui.add(egui::TextEdit::singleline(&mut d.okul_muduru).desired_width(360.0));
                ui.end_row();
                ui.label("Müdür Yardımcısı:");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut d.okul_mudur_yrd).desired_width(240.0));
                    ui.checkbox(&mut d.mudur_yrd_bas, "Başyardımcı");
                });
                ui.end_row();
                ui.label("Öğretim Yılı:");
                ui.add(egui::TextEdit::singleline(&mut d.ogretim_yili).desired_width(120.0));
                ui.end_row();
            });
            ui.separator();
            ui.columns(2, |c| {
                c[0].strong(format!("Günler ({})", d.gunler.len()));
                liste_duzenleyici(&mut c[0], "gunler", &mut d.gunler, &mut d.sec_gun, &mut d.gun_metni, 7, "Gün adı");
                c[1].strong(format!("Ders Saatleri ({})", d.saatler.len()));
                liste_duzenleyici(
                    &mut c[1],
                    "saatler",
                    &mut d.saatler,
                    &mut d.sec_saat,
                    &mut d.saat_metni,
                    16,
                    "08:30-09:10",
                );
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Okul Genel Koşulları…").clicked() {
                    self.genel_uygula(&d);
                    let p = self.program.as_ref().unwrap();
                    self.kosul_editoru = Some(KosulEditoru {
                        hedef: KosulHedefi::Genel,
                        baslik: "Okul Genel Koşulları".into(),
                        tablo: p.kosullar.clone(),
                    });
                }
                ui.add_space(20.0);
                if ui.button("Uygula").clicked() {
                    self.genel_uygula(&d);
                }
                if ui.button("Tamam").clicked() {
                    self.genel_uygula(&d);
                    kapat = true;
                }
                if ui.button("Kapat").clicked() {
                    kapat = true;
                }
            });
        });
        if acik && !kapat {
            self.genel = Some(d);
        }
    }
}

// ----------------------------------------------------------------------
// Koşul düzenleyici
// ----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KosulHedefi {
    Genel,
    Bilesen(Tur, Id),
}

pub struct KosulEditoru {
    pub hedef: KosulHedefi,
    pub baslik: String,
    pub tablo: Kosul,
}

impl Uygulama {
    pub fn kosul_duzenle(&mut self, tur: Tur, id: Id) {
        let p = self.program.as_ref().unwrap();
        if let Some(k) = p.bilesen_kosulu(tur, id) {
            self.kosul_editoru = Some(KosulEditoru {
                hedef: KosulHedefi::Bilesen(tur, id),
                baslik: format!("{} Koşulları — {}", tur.adi(), p.bilesen_adi(tur, id)),
                tablo: k.clone(),
            });
        }
    }

    pub(super) fn kosul_editoru_penceresi(&mut self, ctx: &egui::Context) {
        let Some(mut e) = self.kosul_editoru.take() else { return };
        let mut acik = true;
        let mut sonuc: Option<bool> = None;
        let gunler = self.program.as_ref().unwrap().gunler.clone();
        pencere(self.alan, e.baslik.clone())
            .id(egui::Id::unique("kosul_editoru"))
            .open(&mut acik)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label("Hücreye tıklayarak o saati, gün adına ya da saat numarasına tıklayarak tüm satırı/sütunu değiştirin.");
                ui.add_space(4.0);
                kosul_tablosu(ui, &gunler, &mut e.tablo, true);
                ui.add_space(4.0);
                kosul_aciklamasi(ui);
                ui.label(format!("Uygun saat: {}", e.tablo.uygun_sayisi()));
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Tümü Uygun").clicked() {
                        e.tablo = Kosul::tumu_uygun(e.tablo.gun_sayisi(), e.tablo.saat_sayisi());
                    }
                    ui.add_space(20.0);
                    if ui.button("   Tamam   ").clicked() {
                        sonuc = Some(true);
                    }
                    if ui.button("   İptal   ").clicked() {
                        sonuc = Some(false);
                    }
                });
            });
        match sonuc {
            Some(true) => {
                let p = self.program.as_mut().unwrap();
                match e.hedef {
                    KosulHedefi::Genel => p.kosullar = e.tablo.clone(),
                    KosulHedefi::Bilesen(tur, id) => {
                        if let Some(k) = p.bilesen_kosulu_mut(tur, id) {
                            *k = e.tablo.clone();
                        }
                    }
                }
                let once = p.yerlesen_sayisi();
                p.yerlesimleri_dogrula();
                let fark = once - p.yerlesen_sayisi();
                if fark > 0 {
                    self.mesaj("Bilgi", format!("Yeni koşullara uymayan {fark} dersin yerleşimi kaldırıldı."));
                }
            }
            Some(false) => {}
            None => {
                if acik {
                    self.kosul_editoru = Some(e);
                }
            }
        }
    }
}

// ----------------------------------------------------------------------
// Bilgi girişi
// ----------------------------------------------------------------------

pub struct BilgiDurumu {
    pub sekme: Tur,
    secili: Option<Id>,
    adi: String,
    kisa_adi: String,
    arama: String,
    secili_grup: Option<Id>,
    grup_adi: String,
    grup_kisa: String,
}

impl BilgiDurumu {
    pub fn yeni(sekme: Tur) -> Self {
        BilgiDurumu {
            sekme,
            secili: None,
            adi: String::new(),
            kisa_adi: String::new(),
            arama: String::new(),
            secili_grup: None,
            grup_adi: String::new(),
            grup_kisa: String::new(),
        }
    }
}

struct Satir {
    id: Id,
    adi: String,
    kisa: String,
    saat: u32,
    uygun: usize,
    kosul: Kosul,
}

impl Uygulama {
    pub(super) fn bilgi_penceresi(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.bilgi.take() else { return };
        let mut acik = true;
        pencere(self.alan, "Bilgi Girişi")
            .open(&mut acik)
            .default_size([760.0, 560.0])
            .resizable(true)
            .show(ctx, |ui| self.bilgi_ui(ui, &mut d));
        if acik {
            self.bilgi = Some(d);
        }
    }

    fn bilgi_ui(&mut self, ui: &mut egui::Ui, d: &mut BilgiDurumu) {
        ui.horizontal(|ui| {
            for (tur, ad) in [
                (Tur::Ders, "Dersler"),
                (Tur::Ogretmen, "Öğretmenler"),
                (Tur::Derslik, "Derslikler"),
                (Tur::Sinif, "Sınıflar"),
            ] {
                if ui.selectable_label(d.sekme == tur, ad).clicked() && d.sekme != tur {
                    *d = BilgiDurumu::yeni(tur);
                }
            }
        });
        ui.separator();

        let p = self.program.as_ref().unwrap();
        let satirlar: Vec<Satir> = match d.sekme {
            Tur::Sinif => p
                .siniflar
                .iter()
                .map(|s| Satir {
                    id: s.id,
                    adi: s.adi.clone(),
                    kisa: s.kisa_adi.clone(),
                    saat: p.ders_saati_toplami(Tur::Sinif, s.id),
                    uygun: p.uygun_ders_saati(&s.kosul),
                    kosul: s.kosul.ve(&p.kosullar),
                })
                .collect(),
            tur => p
                .bilesenler(tur)
                .iter()
                .map(|b| Satir {
                    id: b.id,
                    adi: b.adi.clone(),
                    kisa: b.kisa_adi.clone(),
                    saat: p.ders_saati_toplami(tur, b.id),
                    uygun: p.uygun_ders_saati(&b.kosul),
                    kosul: b.kosul.ve(&p.kosullar),
                })
                .collect(),
        };
        let arama = d.arama.to_lowercase();

        // --- Form -------------------------------------------------------
        let tur = d.sekme;
        ui.horizontal(|ui| {
            ui.label("Adı:");
            ui.add(egui::TextEdit::singleline(&mut d.adi).desired_width(240.0));
            ui.label("Kısa Adı:");
            ui.add(egui::TextEdit::singleline(&mut d.kisa_adi).desired_width(90.0));
            if ui.button("Ekle").clicked() {
                if d.adi.trim().is_empty() || d.kisa_adi.trim().is_empty() {
                    self.mesaj("Uyarı", "Adı ve kısa adı boş bırakılamaz.");
                } else {
                    let id = self.program.as_mut().unwrap().bilesen_ekle(tur, d.adi.trim(), d.kisa_adi.trim());
                    d.secili = Some(id);
                    d.adi.clear();
                    d.kisa_adi.clear();
                }
            }
            if ui.button("Düzelt").clicked() {
                if let Some(id) = d.secili {
                    let p = self.program.as_mut().unwrap();
                    let (adi, kisa) = (d.adi.trim().to_string(), d.kisa_adi.trim().to_string());
                    if !adi.is_empty() && !kisa.is_empty() {
                        match tur {
                            Tur::Sinif => {
                                if let Some(s) = p.sinif_mut(id) {
                                    s.adi = adi;
                                    s.kisa_adi = kisa;
                                }
                            }
                            _ => {
                                if let Some(b) = p.bilesenler_mut(tur).iter_mut().find(|b| b.id == id) {
                                    b.adi = adi;
                                    b.kisa_adi = kisa;
                                }
                            }
                        }
                    }
                }
            }
            if ui.button("Sil").clicked() {
                if let Some(id) = d.secili {
                    let p = self.program.as_ref().unwrap();
                    let ad = p.bilesen_adi(tur, id);
                    self.onay_iste(
                        "Sil",
                        format!("'{ad}' silinecek. Bu bileşene bağlı tanımlı dersler de güncellenecek ya da silinecek. Emin misiniz?"),
                        Eylem::BilesenSil(tur, id),
                    );
                    d.secili = None;
                }
            }
        });
        ui.horizontal(|ui| {
            let secili = d.secili;
            ui.add_enabled_ui(secili.is_some(), |ui| {
                if ui.button("Koşullar…").clicked() {
                    self.kosul_duzenle(tur, secili.unwrap());
                }
                if ui.button("Tanımlı Dersleri…").clicked() {
                    self.tanimli_liste = Some(TanimliListeDurumu::yeni(Some((tur, secili.unwrap()))));
                }
                if tur != Tur::Ders && ui.button("Ders Programı…").clicked() {
                    let v = match tur {
                        Tur::Ogretmen => Varlik::Ogretmen(secili.unwrap()),
                        Tur::Derslik => Varlik::Derslik(secili.unwrap()),
                        _ => Varlik::Sinif(secili.unwrap()),
                    };
                    self.onizleme = Some(OnizlemeDurumu::yeni(Some(v)));
                }
            });
            ui.add_space(16.0);
            ui.label("Ara:");
            ui.add(egui::TextEdit::singleline(&mut d.arama).hint_text("Ara").desired_width(140.0));
        });
        ui.separator();

        // --- Liste --------------------------------------------------------
        let sinif_sekmesi = tur == Tur::Sinif;
        let liste_yuk = if sinif_sekmesi { ui.available_height() * 0.55 } else { ui.available_height() };
        egui::ScrollArea::vertical().id_salt("bilgi_liste").max_height(liste_yuk).auto_shrink([false, false]).show(
            ui,
            |ui| {
                egui::Grid::new("bilgi_grid").striped(true).num_columns(6).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong("No");
                    ui.strong("Adı");
                    ui.strong("Kısa Adı");
                    ui.strong("Ders Saati");
                    ui.strong("Uygun Saat");
                    ui.strong("Koşul");
                    ui.end_row();
                    for s in satirlar.iter().filter(|s| {
                        arama.is_empty() || s.adi.to_lowercase().contains(&arama) || s.kisa.to_lowercase().contains(&arama)
                    }) {
                        ui.label(s.id.to_string());
                        let yanit = ui.selectable_label(d.secili == Some(s.id), &s.adi);
                        if yanit.clicked() {
                            d.secili = Some(s.id);
                            d.adi = s.adi.clone();
                            d.kisa_adi = s.kisa.clone();
                            d.secili_grup = None;
                        }
                        if yanit.double_clicked() {
                            self.kosul_duzenle(tur, s.id);
                        }
                        ui.label(&s.kisa);
                        ui.label(s.saat.to_string());
                        let renk = if s.uygun < s.saat as usize { KIRMIZI } else { ui.visuals().text_color() };
                        ui.label(egui::RichText::new(s.uygun.to_string()).color(renk));
                        kucuk_kosul(ui, &s.kosul);
                        ui.end_row();
                    }
                });
            },
        );

        // --- Sınıf grupları -------------------------------------------------
        if sinif_sekmesi {
            ui.separator();
            let Some(sid) = d.secili else {
                ui.label("Grupları görmek için bir sınıf seçin.");
                return;
            };
            let p = self.program.as_ref().unwrap();
            let Some(sinif) = p.sinif(sid) else { return };
            ui.strong(format!("{} — Gruplar", sinif.adi));
            let gruplar: Vec<(Id, String, String, u32)> =
                sinif.gruplar.iter().map(|g| (g.id, g.adi.clone(), g.kisa_adi.clone(), p.grup_ders_saati(sid, g.id))).collect();
            egui::ScrollArea::vertical().id_salt("grup_liste").max_height(120.0).show(ui, |ui| {
                egui::Grid::new("grup_grid").striped(true).num_columns(3).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong("Grup");
                    ui.strong("Kısa Adı");
                    ui.strong("Ders Saati");
                    ui.end_row();
                    for (gid, ad, kisa, saat) in &gruplar {
                        if ui.selectable_label(d.secili_grup == Some(*gid), ad).clicked() {
                            d.secili_grup = Some(*gid);
                            if *gid != TUM_SINIF {
                                d.grup_adi = ad.clone();
                                d.grup_kisa = kisa.clone();
                            }
                        }
                        ui.label(kisa);
                        ui.label(saat.to_string());
                        ui.end_row();
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label("Grup Adı:");
                ui.add(egui::TextEdit::singleline(&mut d.grup_adi).desired_width(140.0));
                ui.label("Kısa:");
                ui.add(egui::TextEdit::singleline(&mut d.grup_kisa).desired_width(60.0));
                if ui.button("Grup Ekle").clicked() && !d.grup_adi.trim().is_empty() && !d.grup_kisa.trim().is_empty() {
                    let gid = self.program.as_mut().unwrap().grup_ekle(sid, d.grup_adi.trim(), d.grup_kisa.trim());
                    d.secili_grup = gid;
                    d.grup_adi.clear();
                    d.grup_kisa.clear();
                }
                if ui.button("Düzelt").clicked() {
                    if let Some(gid) = d.secili_grup.filter(|g| *g != TUM_SINIF) {
                        if let Some(g) = self.program.as_mut().unwrap().sinif_mut(sid).and_then(|s| s.grup_mut(gid)) {
                            g.adi = d.grup_adi.trim().to_string();
                            g.kisa_adi = d.grup_kisa.trim().to_string();
                        }
                    }
                }
                if ui.button("Sil").clicked() {
                    if let Some(gid) = d.secili_grup.filter(|g| *g != TUM_SINIF) {
                        self.onay_iste(
                            "Grup Sil",
                            "Grup silinecek; bu gruba tanımlanmış dersler de güncellenecek. Emin misiniz?",
                            Eylem::GrupSil(sid, gid),
                        );
                        d.secili_grup = None;
                    }
                }
            });
            ui.weak("\"Tüm Sınıf\" grubu silinemez. Farklı gruplar aynı saatte paralel ders yapabilir.");
        }
    }
}
