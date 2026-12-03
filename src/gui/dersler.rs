//! Ders tanımlama, tanımlı ders listesi ve tanımlı ders analizi pencereleri.

use eframe::egui;

use super::*;
use dersdagilim::kontrol;

// ----------------------------------------------------------------------
// Ders tanımlama
// ----------------------------------------------------------------------

pub struct TanimlamaDurumu {
    /// Düzeltilen tanımlı dersin kimliği (yeni tanımlamada None).
    duzeltilen: Option<Id>,
    ders: Option<Id>,
    ogretmenler: Vec<Id>,
    derslikler: Vec<Id>,
    sinif_gruplar: Vec<SinifGrup>,
    sec_ogretmen: Option<Id>,
    sec_derslik: Option<Id>,
    sec_sinif: Option<Id>,
    sec_grup: Id,
    toplam: String,
    sekil: String,
    hata: String,
    ilk: bool,
    on_secim: Option<(Tur, Id)>,
}

impl TanimlamaDurumu {
    pub fn yeni(on_secim: Option<(Tur, Id)>) -> Self {
        TanimlamaDurumu {
            duzeltilen: None,
            ders: None,
            ogretmenler: Vec::new(),
            derslikler: Vec::new(),
            sinif_gruplar: Vec::new(),
            sec_ogretmen: None,
            sec_derslik: None,
            sec_sinif: None,
            sec_grup: TUM_SINIF,
            toplam: String::new(),
            sekil: String::new(),
            hata: String::new(),
            ilk: true,
            on_secim,
        }
    }

    pub fn duzelt(t: &TanimliDers) -> Self {
        TanimlamaDurumu {
            duzeltilen: Some(t.id),
            ders: Some(t.ders),
            ogretmenler: t.ogretmenler.clone(),
            derslikler: t.derslikler.clone(),
            sinif_gruplar: t.sinif_gruplar.clone(),
            toplam: t.toplam_saat().to_string(),
            sekil: t.yerlesim_sekli(),
            ilk: false,
            ..Self::yeni(None)
        }
    }

    fn on_secimi_uygula(&mut self) {
        if !self.ilk {
            return;
        }
        self.ilk = false;
        match self.on_secim {
            Some((Tur::Ders, id)) => self.ders = Some(id),
            Some((Tur::Ogretmen, id)) => self.ogretmenler.push(id),
            Some((Tur::Derslik, id)) => self.derslikler.push(id),
            Some((Tur::Sinif, id)) => self.sinif_gruplar.push(SinifGrup { sinif: id, grup: TUM_SINIF }),
            None => {}
        }
    }

    /// Girişi denetleyip tanımlı ders oluşturur.
    fn tanimli_ders(&self) -> Result<TanimliDers, String> {
        let mut hatalar = Vec::new();
        if self.ders.is_none() {
            hatalar.push("Ders seçilmemiş!".to_string());
        }
        if self.ogretmenler.is_empty() {
            hatalar.push("Öğretmen seçilmemiş!".to_string());
        }
        if self.sinif_gruplar.is_empty() {
            hatalar.push("Sınıf seçilmemiş!".to_string());
        }
        let bolumler = match TanimliDers::bolumleri_coz(&self.sekil) {
            Ok(b) => Some(b),
            Err(e) => {
                hatalar.push(e);
                None
            }
        };
        if let Some(b) = &bolumler {
            let toplam: u32 = b.iter().map(|&x| x as u32).sum();
            match self.toplam.trim().parse::<u32>() {
                Ok(t) if t == toplam => {}
                Ok(_) => hatalar.push("Tanımlanan toplam saat ile bölünme uyuşmuyor!".into()),
                Err(_) => hatalar.push("Toplam saat hatalı. (Örnek: Toplam Saat: 4, Yerleşim Şekli: 2+2)".into()),
            }
        }
        if !hatalar.is_empty() {
            return Err(hatalar.join("\n"));
        }
        Ok(TanimliDers {
            id: self.duzeltilen.unwrap_or(0),
            ders: self.ders.unwrap(),
            sinif_gruplar: self.sinif_gruplar.clone(),
            ogretmenler: self.ogretmenler.clone(),
            derslikler: self.derslikler.clone(),
            bolumler: bolumler.unwrap(),
            yerlesim: None,
        })
    }
}

fn id_secici(ui: &mut egui::Ui, kimlik: &str, liste: &[Bilesen], secili: &mut Option<Id>, genislik: f32) {
    let metin = secili.and_then(|id| liste.iter().find(|b| b.id == id)).map(|b| b.adi.clone()).unwrap_or_default();
    egui::ComboBox::from_id_salt(kimlik).width(genislik).selected_text(metin).show_ui(ui, |ui| {
        for b in liste {
            ui.selectable_value(secili, Some(b.id), &b.adi);
        }
    });
}

impl Uygulama {
    pub(super) fn tanimlama_penceresi(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tanimlama.take() else { return };
        d.on_secimi_uygula();
        let mut acik = true;
        let mut kapat = false;
        let baslik = if d.duzeltilen.is_some() { "Tanımlı Dersi Düzelt" } else { "Yeni Ders Tanımlama" };
        pencere(self.alan, baslik)
            .id(egui::Id::unique("tanimlama"))
            .open(&mut acik)
            .resizable(false)
            .show(ctx, |ui| kapat = self.tanimlama_ui(ui, &mut d));
        if acik && !kapat {
            self.tanimlama = Some(d);
        }
    }

    /// Pencerenin kapanması gerekiyorsa true döner.
    fn tanimlama_ui(&mut self, ui: &mut egui::Ui, d: &mut TanimlamaDurumu) -> bool {
        let p = self.program.as_ref().unwrap();
        let mut kapat = false;

        egui::Grid::new("tanim_grid").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
            ui.label("Ders:");
            id_secici(ui, "td_ders", &p.dersler, &mut d.ders, 300.0);
            ui.end_row();

            ui.label("Öğretmenler:");
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    id_secici(ui, "td_ogr", &p.ogretmenler, &mut d.sec_ogretmen, 240.0);
                    if ui.button("Ekle").clicked() {
                        if let Some(o) = d.sec_ogretmen {
                            if !d.ogretmenler.contains(&o) {
                                d.ogretmenler.push(o);
                            }
                        }
                    }
                });
                let mut sil = None;
                for (i, o) in d.ogretmenler.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.small_button("Çıkar").clicked() {
                            sil = Some(i);
                        }
                        ui.label(p.bilesen_adi(Tur::Ogretmen, *o));
                    });
                }
                if let Some(i) = sil {
                    d.ogretmenler.remove(i);
                }
            });
            ui.end_row();

            ui.label("Sınıf / Grup:");
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let metin = d.sec_sinif.and_then(|id| p.sinif(id)).map(|s| s.adi.clone()).unwrap_or_default();
                    egui::ComboBox::from_id_salt("td_sinif").width(140.0).selected_text(metin).show_ui(ui, |ui| {
                        for s in &p.siniflar {
                            if ui.selectable_value(&mut d.sec_sinif, Some(s.id), &s.adi).clicked() {
                                d.sec_grup = TUM_SINIF;
                            }
                        }
                    });
                    let sinif = d.sec_sinif.and_then(|id| p.sinif(id));
                    let grup_metni = sinif.and_then(|s| s.grup(d.sec_grup)).map(|g| g.adi.clone()).unwrap_or_default();
                    egui::ComboBox::from_id_salt("td_grup").width(92.0).selected_text(grup_metni).show_ui(ui, |ui| {
                        if let Some(s) = sinif {
                            for g in &s.gruplar {
                                ui.selectable_value(&mut d.sec_grup, g.id, &g.adi);
                            }
                        }
                    });
                    if ui.button("Ekle").clicked() {
                        if let Some(s) = d.sec_sinif {
                            let sg = SinifGrup { sinif: s, grup: d.sec_grup };
                            if !d.sinif_gruplar.contains(&sg) {
                                d.sinif_gruplar.push(sg);
                            }
                        }
                    }
                });
                let mut sil = None;
                for (i, sg) in d.sinif_gruplar.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.small_button("Çıkar").clicked() {
                            sil = Some(i);
                        }
                        ui.label(p.sinif_grup_metni(sg, true));
                    });
                }
                if let Some(i) = sil {
                    d.sinif_gruplar.remove(i);
                }
            });
            ui.end_row();

            ui.label("Derslikler:");
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    id_secici(ui, "td_derslik", &p.derslikler, &mut d.sec_derslik, 240.0);
                    if ui.button("Ekle").clicked() {
                        if let Some(o) = d.sec_derslik {
                            if d.derslikler.len() >= d.ogretmenler.len() {
                                d.hata = "Derslik sayısı öğretmen sayısını geçemez. Öğretmenin kullanacağı derslik \
                                          ekleme sırasına göre belirlenir (1. öğretmen 1. dersliği kullanır)."
                                    .into();
                            } else if !d.derslikler.contains(&o) {
                                d.derslikler.push(o);
                            }
                        }
                    }
                });
                let mut sil = None;
                for (i, o) in d.derslikler.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.small_button("Çıkar").clicked() {
                            sil = Some(i);
                        }
                        ui.label(p.bilesen_adi(Tur::Derslik, *o));
                    });
                }
                if let Some(i) = sil {
                    d.derslikler.remove(i);
                }
                if d.derslikler.is_empty() {
                    ui.weak("Derslik seçilmezse derslik çakışması denetlenmez.");
                }
            });
            ui.end_row();

            ui.label("Toplam Saat:");
            ui.add(egui::TextEdit::singleline(&mut d.toplam).desired_width(50.0));
            ui.end_row();
            ui.label("Yerleşim Şekli:");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut d.sekil).hint_text("2+2+1").desired_width(90.0));
                ui.weak("Her bölüm farklı güne, ardışık saatlerle yerleşir.");
            });
            ui.end_row();
        });

        if !d.hata.is_empty() {
            ui.colored_label(KIRMIZI, &d.hata);
        }
        ui.separator();
        ui.horizontal(|ui| {
            let duzeltme = d.duzeltilen.is_some();
            let ana = if duzeltme { "Düzelt" } else { "Ekle" };
            let mut kaydet = |devam: bool, u: &mut Uygulama, d: &mut TanimlamaDurumu| match d.tanimli_ders() {
                Err(e) => d.hata = e,
                Ok(td) => {
                    d.hata.clear();
                    let p = u.program.as_mut().unwrap();
                    if let Some(id) = d.duzeltilen {
                        if let Some(i) = p.tanimli_ders_indeks(id) {
                            let eski = p.tanimli_dersler[i].yerlesim.clone();
                            let mut yeni = td;
                            yeni.yerlesim = None;
                            p.tanimli_dersler[i] = yeni;
                            // Eski yerleşimine geri koymayı dene (özgün davranış)
                            if let Some(y) = eski {
                                if p.yerlesim_kontrol(i, &y).is_ok() {
                                    p.tanimli_dersler[i].yerlesim = Some(y);
                                } else {
                                    u.mesaj(
                                        "Bilgi",
                                        "Ders üzerinde yapılan değişiklik ile eski yerleşimine yerleşemedi; \
                                         yerleşimi kaldırıldı.",
                                    );
                                }
                            }
                        }
                        kapat = true;
                    } else {
                        p.tanimli_ders_ekle(td);
                        if devam {
                            d.sinif_gruplar.clear();
                        } else {
                            kapat = true;
                        }
                    }
                }
            };
            if ui.button(ana).clicked() {
                kaydet(false, self, d);
            }
            if !duzeltme && ui.button("Ekle ve Devam Et").on_hover_text("Ekler; sınıf listesini boşaltıp pencereyi açık tutar").clicked() {
                kaydet(true, self, d);
            }
            if ui.button("Kapat").clicked() {
                kapat = true;
            }
        });
        kapat
    }
}

// ----------------------------------------------------------------------
// Tanımlı ders listesi
// ----------------------------------------------------------------------

pub struct TanimliListeDurumu {
    filtre: Option<(Tur, Id)>,
    secili: Option<Id>,
    arama: String,
}

impl TanimliListeDurumu {
    pub fn yeni(filtre: Option<(Tur, Id)>) -> Self {
        TanimliListeDurumu { filtre, secili: None, arama: String::new() }
    }
}

impl Uygulama {
    pub(super) fn tanimli_liste_penceresi(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tanimli_liste.take() else { return };
        let p = self.program.as_ref().unwrap();
        let baslik = match d.filtre {
            None => "Tüm Tanımlı Dersler".to_string(),
            Some((tur, id)) => format!("Tanımlı Dersler — {} ({})", p.bilesen_adi(tur, id), tur.adi()),
        };
        let mut acik = true;
        pencere(self.alan, baslik)
            .id(egui::Id::unique("tanimli_liste"))
            .open(&mut acik)
            .default_size([900.0, 520.0])
            .show(ctx, |ui| self.tanimli_liste_ui(ui, &mut d));
        if acik {
            self.tanimli_liste = Some(d);
        }
    }

    fn tanimli_liste_ui(&mut self, ui: &mut egui::Ui, d: &mut TanimliListeDurumu) {
        ui.horizontal(|ui| {
            if ui.button("Yeni Ders Tanımla…").clicked() {
                self.tanimlama = Some(TanimlamaDurumu::yeni(d.filtre));
            }
            let secili = d.secili.and_then(|id| self.program.as_ref().unwrap().tanimli_ders(id).cloned());
            ui.add_enabled_ui(secili.is_some(), |ui| {
                if ui.button("Düzelt…").clicked() {
                    self.tanimlama = Some(TanimlamaDurumu::duzelt(secili.as_ref().unwrap()));
                }
                if ui.button("Sil").clicked() {
                    let p = self.program.as_ref().unwrap();
                    let metin = format!("'{}' tanımlı dersi silinecek. Emin misiniz?", p.aciklama(secili.as_ref().unwrap()));
                    self.onay_iste("Sil", metin, Eylem::TanimliDersSil(secili.as_ref().unwrap().id));
                }
                if ui.button("Analiz…").clicked() {
                    let p = self.program.as_ref().unwrap();
                    self.analiz = Some(AnalizDurumu::yeni(p, secili.as_ref().unwrap()));
                }
                if ui.button("Yerleşimi Kaldır").clicked() {
                    let p = self.program.as_mut().unwrap();
                    if let Some(i) = p.tanimli_ders_indeks(secili.as_ref().unwrap().id) {
                        p.tanimli_dersler[i].yerlesim = None;
                    }
                }
            });
            ui.add_space(16.0);
            ui.label("Ara:");
            ui.add(egui::TextEdit::singleline(&mut d.arama).hint_text("Ara").desired_width(160.0));
        });
        ui.separator();

        let p = self.program.as_ref().unwrap();
        let arama = d.arama.to_lowercase();
        let mut toplam_saat = 0;
        let mut sayi = 0;
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("tanimli_grid").striped(true).num_columns(8).spacing([14.0, 4.0]).show(ui, |ui| {
                for b in ["No", "Ders", "Öğretmenler", "Sınıf / Gruplar", "Derslikler", "Saat", "Şekil", "Durum"] {
                    ui.strong(b);
                }
                ui.end_row();
                for t in &p.tanimli_dersler {
                    let uygun = match d.filtre {
                        None => true,
                        Some((Tur::Ders, id)) => t.ders == id,
                        Some((Tur::Ogretmen, id)) => t.ogretmenler.contains(&id),
                        Some((Tur::Derslik, id)) => t.derslikler.contains(&id),
                        Some((Tur::Sinif, id)) => t.sinif_gruplar.iter().any(|sg| sg.sinif == id),
                    };
                    if !uygun {
                        continue;
                    }
                    let ders = p.ders(t.ders).map(|x| x.adi.clone()).unwrap_or_default();
                    let ogr = t.ogretmenler.iter().map(|o| p.bilesen_adi(Tur::Ogretmen, *o)).collect::<Vec<_>>().join(", ");
                    let sg = p.sinif_grup_metinleri(t, true);
                    let dl = p.derslik_kisa_adlari(t);
                    if !arama.is_empty() {
                        let hepsi = format!("{ders} {ogr} {sg} {dl}").to_lowercase();
                        if !hepsi.contains(&arama) {
                            continue;
                        }
                    }
                    sayi += 1;
                    toplam_saat += t.toplam_saat();
                    ui.label(t.id.to_string());
                    let y = ui.selectable_label(d.secili == Some(t.id), &ders);
                    if y.clicked() {
                        d.secili = Some(t.id);
                    }
                    if y.double_clicked() {
                        self.tanimlama = Some(TanimlamaDurumu::duzelt(t));
                    }
                    ui.label(ogr);
                    ui.label(sg);
                    ui.label(dl);
                    ui.label(t.toplam_saat().to_string());
                    ui.label(t.yerlesim_sekli());
                    if t.yerlesim.is_some() {
                        ui.colored_label(YESIL, "yerleşti");
                    } else {
                        ui.colored_label(KIRMIZI, "yerleşmedi");
                    }
                    ui.end_row();
                }
            });
        });
        ui.separator();
        ui.label(format!("{sayi} tanımlı ders, toplam {toplam_saat} saat"));
    }
}

// ----------------------------------------------------------------------
// Analiz
// ----------------------------------------------------------------------

pub struct AnalizDurumu {
    baslik: String,
    kosul: Kosul,
    olasilik: u64,
    gunler: Vec<String>,
}

const OLASILIK_SINIRI: u64 = 10_000_000;

impl AnalizDurumu {
    pub fn yeni(p: &DersProgrami, t: &TanimliDers) -> Self {
        AnalizDurumu {
            baslik: p.aciklama(t),
            kosul: p.birlesik_kosul(t),
            olasilik: kontrol::olasilik_sayisi(p, t, OLASILIK_SINIRI),
            gunler: p.gunler.clone(),
        }
    }
}

impl Uygulama {
    pub(super) fn analiz_penceresi(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.analiz.take() else { return };
        let mut acik = true;
        pencere(self.alan, "Tanımlı Ders Analizi")
            .id(egui::Id::unique("analiz"))
            .open(&mut acik)
            .resizable(false)
            .show(ctx, |ui| {
                ui.strong(&d.baslik);
                ui.label("Okul, ders, sınıf, öğretmen ve derslik koşullarının birleşimi:");
                kosul_tablosu(ui, &d.gunler, &mut d.kosul, false);
                kosul_aciklamasi(ui);
                let o = if d.olasilik >= OLASILIK_SINIRI {
                    format!("{}+", OLASILIK_SINIRI)
                } else {
                    d.olasilik.to_string()
                };
                ui.label(format!("Olası yerleşim sayısı (diğer dersler hesaba katılmadan): {o}"));
                if d.olasilik == 0 {
                    ui.colored_label(KIRMIZI, "Bu ders mevcut koşullarla yerleştirilemez!");
                }
            });
        if acik {
            self.analiz = Some(d);
        }
    }
}
