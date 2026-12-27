//! Ders programı önizleme ve El Programları (PDF, Excel, Word) pencereleri.

use std::collections::BTreeSet;

use eframe::egui::{self, Align2, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};

use super::*;
use dersdagilim::rapor::{self, Bicim, Varlik};

// ----------------------------------------------------------------------
// Önizleme
// ----------------------------------------------------------------------

pub struct OnizlemeDurumu {
    varlik: Option<Varlik>,
}

impl OnizlemeDurumu {
    pub fn yeni(varlik: Option<Varlik>) -> Self {
        OnizlemeDurumu { varlik }
    }
}

/// Çizelgeyi özgün programdaki dört köşe düzeniyle çizer.
fn cizelge_ciz(ui: &mut egui::Ui, p: &DersProgrami, c: &rapor::Cizelge) {
    let sol = 74.0;
    let ust = 28.0;
    let hucre = Vec2::new(150.0, 62.0);
    let (g, s) = (p.gun_sayisi(), p.saat_sayisi());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(sol + hucre.x * g as f32 + 1.0, ust + hucre.y * s as f32 + 1.0), egui::Sense::hover());
    let painter = ui.painter_at(rect.expand(1.0));
    let yazi = ui.visuals().text_color();
    let soluk = ui.visuals().weak_text_color();
    let cizgi = Stroke::new(1.0, yazi);
    let kesik = Stroke::new(0.5, soluk);
    let zemin = ui.visuals().extreme_bg_color;
    painter.rect_filled(rect, CornerRadius::ZERO, zemin);

    for gi in 0..g {
        let r = Rect::from_min_size(Pos2::new(rect.left() + sol + gi as f32 * hucre.x, rect.top()), Vec2::new(hucre.x, ust));
        painter.rect_stroke(r, CornerRadius::ZERO, cizgi, StrokeKind::Inside);
        painter.text(r.center(), Align2::CENTER_CENTER, &p.gunler[gi], FontId::proportional(14.0), yazi);
    }
    for si in 0..s {
        let r = Rect::from_min_size(Pos2::new(rect.left(), rect.top() + ust + si as f32 * hucre.y), Vec2::new(sol, hucre.y));
        painter.rect_stroke(r, CornerRadius::ZERO, cizgi, StrokeKind::Inside);
        painter.text(r.center() - Vec2::new(0.0, 9.0), Align2::CENTER_CENTER, format!("{}", si + 1), FontId::proportional(15.0), yazi);
        painter.text(r.center() + Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, &p.ders_saatleri[si], FontId::proportional(10.0), soluk);
    }
    for gi in 0..g {
        for si in 0..s {
            let r = Rect::from_min_size(
                Pos2::new(rect.left() + sol + gi as f32 * hucre.x, rect.top() + ust + si as f32 * hucre.y),
                hucre,
            );
            let kayitlar = &c[gi][si];
            let n = kayitlar.len().max(1) as f32;
            let kucuk = FontId::proportional(if n > 1.0 { 9.0 } else { 10.5 });
            let buyuk = FontId::proportional(if n > 1.0 { 11.0 } else { 13.5 });
            for (k, kayit) in kayitlar.iter().enumerate() {
                let alt = Rect::from_min_size(Pos2::new(r.left(), r.top() + k as f32 * r.height() / n), Vec2::new(r.width(), r.height() / n));
                let alt_p = painter.with_clip_rect(alt.shrink(1.0));
                if k > 0 {
                    alt_p.line_segment([alt.left_top(), alt.right_top()], kesik);
                }
                let ic = alt.shrink2(Vec2::new(4.0, 2.0));
                alt_p.text(ic.left_top(), Align2::LEFT_TOP, &kayit.sol_ust, kucuk.clone(), yazi);
                ortali_metin(&alt_p, ic.shrink2(Vec2::new(0.0, 9.0)), &kayit.orta, buyuk.clone(), yazi);
                alt_p.text(ic.left_bottom(), Align2::LEFT_BOTTOM, &kayit.sol_alt, kucuk.clone(), soluk);
                alt_p.text(ic.right_bottom(), Align2::RIGHT_BOTTOM, &kayit.sag_alt, kucuk.clone(), soluk);
            }
            painter.rect_stroke(r, CornerRadius::ZERO, cizgi, StrokeKind::Inside);
        }
    }
}

/// Hücreye sığması için satır kaydırarak ortalanmış metin çizer.
pub(super) fn ortali_metin(painter: &egui::Painter, alan: Rect, metin: &str, font: FontId, renk: egui::Color32) {
    let mut is = egui::text::LayoutJob::simple(metin.to_string(), font, renk, alan.width());
    is.halign = egui::Align::Center;
    let galley = painter.layout_job(is);
    let konum = Pos2::new(alan.center().x, alan.center().y - galley.size().y / 2.0);
    painter.galley(konum, galley, renk);
}

fn varlik_secici(ui: &mut egui::Ui, p: &DersProgrami, secili: &mut Option<Varlik>) {
    let secenekler: [(&str, Tur, Vec<(Id, String)>); 3] = [
        ("Öğretmen", Tur::Ogretmen, p.ogretmenler.iter().map(|b| (b.id, b.adi.clone())).collect()),
        ("Sınıf", Tur::Sinif, p.siniflar.iter().map(|b| (b.id, b.adi.clone())).collect()),
        ("Derslik", Tur::Derslik, p.derslikler.iter().map(|b| (b.id, b.adi.clone())).collect()),
    ];
    ui.horizontal(|ui| {
        for (ad, tur, liste) in secenekler {
            ui.label(format!("{ad}:"));
            let metin = match secili {
                Some(v) if v.tur() == tur => p.bilesen_adi(tur, v.id()),
                _ => String::new(),
            };
            egui::ComboBox::from_id_salt(("onizleme", ad)).width(170.0).selected_text(metin).show_ui(ui, |ui| {
                for (id, isim) in liste {
                    let v = match tur {
                        Tur::Ogretmen => Varlik::Ogretmen(id),
                        Tur::Sinif => Varlik::Sinif(id),
                        _ => Varlik::Derslik(id),
                    };
                    ui.selectable_value(secili, Some(v), isim);
                }
            });
            ui.add_space(8.0);
        }
    });
}

impl Uygulama {
    pub(super) fn onizleme_penceresi(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.onizleme.take() else { return };
        let mut acik = true;
        let p = self.program.as_ref().unwrap();
        pencere(self.alan, "Ders Programı Önizleme")
            .id(egui::Id::unique("onizleme"))
            .open(&mut acik)
            .default_size([900.0, 680.0])
            .show(ctx, |ui| {
                varlik_secici(ui, p, &mut d.varlik);
                ui.separator();
                match d.varlik {
                    None => {
                        ui.label("Programını görmek için bir öğretmen, sınıf ya da derslik seçin.");
                    }
                    Some(v) => {
                        let c = rapor::cizelge(p, v);
                        ui.horizontal(|ui| {
                            ui.heading(format!("{}: {}", v.tur().adi(), v.adi(p)));
                            ui.label(format!("— haftalık {} saat", rapor::yerlesmis_saat(&c)));
                        });
                        egui::ScrollArea::both().auto_shrink([false, false]).max_height(ui.available_height() - 70.0).show(ui, |ui| {
                            cizelge_ciz(ui, p, &c);
                        });
                    }
                }
                let yerlesmeyen = rapor::yerlesmeyenler(p);
                if !yerlesmeyen.is_empty() {
                    ui.separator();
                    egui::CollapsingHeader::new(egui::RichText::new(format!("Yerleşmeyen dersler ({})", yerlesmeyen.len())).color(KIRMIZI))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                                for y in yerlesmeyen {
                                    ui.label(format!("• {y}"));
                                }
                            });
                        });
                }
            });
        if acik {
            self.onizleme = Some(d);
        }
    }
}

// ----------------------------------------------------------------------
// El programları
// ----------------------------------------------------------------------

pub struct ElProgramiDurumu {
    tur: Tur,
    secili: BTreeSet<Id>,
    bicim: Bicim,
}

impl Default for ElProgramiDurumu {
    fn default() -> Self {
        ElProgramiDurumu { tur: Tur::Ogretmen, secili: BTreeSet::new(), bicim: Bicim::default() }
    }
}

impl Uygulama {
    pub(super) fn el_programi_penceresi(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.el_programi.take() else { return };
        let mut acik = true;
        pencere(self.alan, "El Programları")
            .id(egui::Id::unique("el_programi"))
            .open(&mut acik)
            .default_size([420.0, 520.0])
            .show(ctx, |ui| self.el_programi_ui(ui, &mut d));
        if acik {
            self.el_programi = Some(d);
        }
    }

    fn el_programi_ui(&mut self, ui: &mut egui::Ui, d: &mut ElProgramiDurumu) {
        let p = self.program.as_ref().unwrap();
        ui.horizontal(|ui| {
            for (tur, ad) in [(Tur::Ogretmen, "Öğretmen"), (Tur::Sinif, "Sınıf"), (Tur::Derslik, "Derslik")] {
                if ui.radio(d.tur == tur, ad).clicked() && d.tur != tur {
                    d.tur = tur;
                    d.secili.clear();
                }
            }
        });
        let liste: Vec<(Id, String)> = match d.tur {
            Tur::Sinif => p.siniflar.iter().map(|s| (s.id, s.adi.clone())).collect(),
            tur => p.bilesenler(tur).iter().map(|b| (b.id, b.adi.clone())).collect(),
        };
        ui.horizontal(|ui| {
            if ui.button("Tümünü Seç").clicked() {
                d.secili = liste.iter().map(|(id, _)| *id).collect();
            }
            if ui.button("Hiçbiri").clicked() {
                d.secili.clear();
            }
            ui.label(format!("{} seçili", d.secili.len()));
        });
        egui::Frame::group(ui.style()).show(ui, |ui| {
            egui::ScrollArea::vertical().max_height(ui.available_height() - 110.0).auto_shrink([false, false]).show(ui, |ui| {
                for (id, ad) in &liste {
                    let mut isaretli = d.secili.contains(id);
                    if ui.checkbox(&mut isaretli, ad).changed() {
                        if isaretli {
                            d.secili.insert(*id);
                        } else {
                            d.secili.remove(id);
                        }
                    }
                }
            });
        });
        if !p.tumu_yerlesmis() {
            ui.colored_label(KIRMIZI, "Uyarı: yerleşmeyen dersler var; bunlar çıktıda görünmez.");
        }
        ui.horizontal(|ui| {
            ui.label("Belge türü:");
            for b in Bicim::TUMU {
                ui.radio_value(&mut d.bicim, b, b.adi());
            }
        });
        ui.weak(match d.bicim {
            Bicim::Pdf => "Yazdırmaya hazır belge; her program ayrı bir A4 sayfasıdır.",
            Bicim::Excel => "Her program ayrı bir çalışma sayfasıdır ve tek A4'e yazdırılır.",
            Bicim::Word => "Düzenlenebilir belge; her program ayrı bir A4 sayfasıdır.",
        });
        if ui.add_enabled(!d.secili.is_empty(), egui::Button::new(format!("{} Olarak Kaydet…", d.bicim.adi()))).clicked() {
            let varliklar: Vec<Varlik> = liste
                .iter()
                .filter(|(id, _)| d.secili.contains(id))
                .map(|(id, _)| match d.tur {
                    Tur::Ogretmen => Varlik::Ogretmen(*id),
                    Tur::Sinif => Varlik::Sinif(*id),
                    _ => Varlik::Derslik(*id),
                })
                .collect();
            let tarih = chrono::Local::now().format("%d.%m.%Y").to_string();
            let veri = match rapor::el_programi(p, &varliklar, &tarih, d.bicim) {
                Ok(v) => v,
                Err(e) => return self.mesaj("Hata", e),
            };
            let ad = match d.tur {
                Tur::Ogretmen => "ogretmen_el_programlari",
                Tur::Sinif => "sinif_programlari",
                _ => "derslik_programlari",
            };
            let uzanti = d.bicim.uzanti();
            let secilen = rfd::FileDialog::new()
                .add_filter(d.bicim.adi(), &[uzanti])
                .set_file_name(format!("{ad}.{uzanti}"))
                .save_file();
            if let Some(yol) = secilen {
                // Uzantı silinmiş ya da değiştirilmişse doğrusu eklenir.
                let yol = if Bicim::yoldan(&yol) == Some(d.bicim) {
                    yol
                } else {
                    let mut y = yol.into_os_string();
                    y.push(format!(".{uzanti}"));
                    PathBuf::from(y)
                };
                match std::fs::write(&yol, veri) {
                    Ok(()) => {
                        if let Err(e) = opener::open(&yol) {
                            self.mesaj("Bilgi", format!("Belge kaydedildi ancak açılamadı:\n{}\n{e}", yol.display()));
                        }
                    }
                    Err(e) => self.mesaj(
                        "Hata",
                        format!("Dosya yazılamadı: {e}\nDosya başka bir programda açıksa kapatıp yeniden deneyin."),
                    ),
                }
            }
        }
    }
}
