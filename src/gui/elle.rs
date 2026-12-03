//! Elle yerleştirme penceresi: dağıtımdan sonra yerleşen dersler çizelgede
//! görünür; yerleşmeyen dersler listeden seçilip bölüm bölüm uygun
//! saatlere tıklanarak yerleştirilir. Yerleşmiş bir derse tıklanarak
//! bölümleri taşınabilir ya da yerleşimi kaldırılabilir.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use super::raporlar::ortali_metin;
use super::*;
use dersdagilim::rapor::{self, Varlik};

const MAVI: Color32 = Color32::from_rgb(40, 110, 220);

pub struct ElleDurumu {
    varlik: Option<Varlik>,
    /// Üzerinde çalışılan tanımlı ders.
    secili: Option<Id>,
    /// Seçili dersin bölümlerinin (henüz kaydedilmemiş) başlangıçları.
    bekleyen: Vec<Option<Blok>>,
    /// Bir sonraki tıklamanın yerleştireceği bölüm.
    aktif: usize,
    /// Listede yalnızca seçili öğretmen/sınıf/dersliğin dersleri gösterilsin.
    sadece_ilgili: bool,
    /// (hata mı, metin)
    bildirim: Option<(bool, String)>,
}

impl ElleDurumu {
    pub fn yeni(p: &DersProgrami) -> Self {
        let mut d = ElleDurumu {
            varlik: None,
            secili: None,
            bekleyen: Vec::new(),
            aktif: 0,
            sadece_ilgili: false,
            bildirim: None,
        };
        // İlk yerleşmeyen dersi seç ve onun sınıfını göster.
        if let Some(t) = p.tanimli_dersler.iter().find(|t| t.yerlesim.is_none()) {
            d.sec(p, t.id);
        } else if let Some(s) = p.siniflar.first() {
            d.varlik = Some(Varlik::Sinif(s.id));
        }
        d
    }

    fn sec(&mut self, p: &DersProgrami, id: Id) {
        let Some(t) = p.tanimli_ders(id) else { return };
        self.secili = Some(id);
        self.bekleyen = match &t.yerlesim {
            Some(y) => y.iter().copied().map(Some).collect(),
            None => vec![None; t.bolumler.len()],
        };
        self.aktif = self.bekleyen.iter().position(|b| b.is_none()).unwrap_or(0);
        self.bildirim = None;
        // Seçili varlık bu dersle ilgili değilse dersin ilk sınıfına geç.
        let ilgili = self.varlik.map(|v| ilgili_kayit_sayisi(t, v) > 0).unwrap_or(false);
        if !ilgili {
            if let Some(sg) = t.sinif_gruplar.first() {
                self.varlik = Some(Varlik::Sinif(sg.sinif));
            } else if let Some(o) = t.ogretmenler.first() {
                self.varlik = Some(Varlik::Ogretmen(*o));
            } else if let Some(d) = t.derslikler.first() {
                self.varlik = Some(Varlik::Derslik(*d));
            }
        }
    }

    fn birak(&mut self) {
        self.secili = None;
        self.bekleyen.clear();
        self.aktif = 0;
    }

    /// Aktif bölüm (gün, saat) başlangıcına konursa geçerli mi?
    fn dene(&self, p: &DersProgrami, ti: usize, gun: usize, saat: usize) -> Result<(), String> {
        let mut deneme = self.bekleyen.clone();
        let Some(b) = deneme.get_mut(self.aktif) else { return Err("Bölüm seçili değil".into()) };
        *b = Some(Blok { gun: gun as u8, saat: saat as u8 });
        p.kismi_yerlesim_kontrol(ti, &deneme)
    }
}

/// Tanımlı ders, varlığın çizelgesinde kaç kayıt olarak görünür
/// (`rapor::cizelge` ile aynı sırada ve sayıda).
fn ilgili_kayit_sayisi(t: &TanimliDers, v: Varlik) -> usize {
    match v {
        Varlik::Ogretmen(id) => t.ogretmenler.contains(&id) as usize,
        Varlik::Derslik(id) => t.derslikler.contains(&id) as usize,
        Varlik::Sinif(id) => t.sinif_gruplar.iter().filter(|sg| sg.sinif == id).count(),
    }
}

/// `[gün][saat]` → hücredeki her kaydın ait olduğu tanımlı ders indeksi.
fn kayit_dersleri(p: &DersProgrami, v: Varlik) -> Vec<Vec<Vec<usize>>> {
    let mut c = vec![vec![Vec::new(); p.saat_sayisi()]; p.gun_sayisi()];
    for (i, t) in p.tanimli_dersler.iter().enumerate() {
        if t.yerlesim.is_none() {
            continue;
        }
        let n = ilgili_kayit_sayisi(t, v);
        for (g, s) in t.dolu_hucreler() {
            if g < c.len() && s < c[g].len() {
                c[g][s].extend(std::iter::repeat_n(i, n));
            }
        }
    }
    c
}

fn varlik_secici(ui: &mut egui::Ui, p: &DersProgrami, secili: &mut Option<Varlik>) {
    let secenekler: [(&str, Tur, Vec<(Id, String)>); 3] = [
        ("Sınıf", Tur::Sinif, p.siniflar.iter().map(|b| (b.id, b.adi.clone())).collect()),
        ("Öğretmen", Tur::Ogretmen, p.ogretmenler.iter().map(|b| (b.id, b.adi.clone())).collect()),
        ("Derslik", Tur::Derslik, p.derslikler.iter().map(|b| (b.id, b.adi.clone())).collect()),
    ];
    ui.horizontal_wrapped(|ui| {
        for (ad, tur, liste) in secenekler {
            ui.label(format!("{ad}:"));
            let metin = match secili {
                Some(v) if v.tur() == tur => p.bilesen_adi(tur, v.id()),
                _ => String::new(),
            };
            egui::ComboBox::from_id_salt(("elle_varlik", ad)).width(150.0).selected_text(metin).show_ui(ui, |ui| {
                for (id, isim) in liste {
                    let v = match tur {
                        Tur::Ogretmen => Varlik::Ogretmen(id),
                        Tur::Sinif => Varlik::Sinif(id),
                        _ => Varlik::Derslik(id),
                    };
                    ui.selectable_value(secili, Some(v), isim);
                }
            });
            ui.add_space(6.0);
        }
    });
}

impl Uygulama {
    pub(super) fn elle_penceresi(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.elle.take() else { return };
        let mut acik = true;
        pencere(self.alan, "Elle Yerleştirme")
            .id(egui::Id::unique("elle_yerlestirme"))
            .open(&mut acik)
            .default_size([1180.0, 700.0])
            .show(ctx, |ui| self.elle_ui(ui, &mut d));
        if acik {
            self.elle = Some(d);
        }
    }

    fn elle_ui(&mut self, ui: &mut egui::Ui, d: &mut ElleDurumu) {
        let calisiyor = self.dagitim.as_ref().map(|x| x.calisiyor()).unwrap_or(false);
        let p = self.program.as_mut().unwrap();

        // Seçili ders silinmiş olabilir.
        let mut ti = d.secili.and_then(|id| p.tanimli_ders_indeks(id));
        if d.secili.is_some() && ti.is_none() {
            d.birak();
        }
        if let Some(i) = ti {
            if d.bekleyen.len() != p.tanimli_dersler[i].bolumler.len() {
                let id = p.tanimli_dersler[i].id;
                d.sec(p, id);
            }
        }

        ui.horizontal(|ui| {
            ui.label(format!(
                "Yerleşim: {}/{} ders (%{:.0})",
                p.yerlesen_sayisi(),
                p.tanimli_dersler.len(),
                p.yerlesim_yuzde()
            ));
            if p.tumu_yerlesmis() {
                ui.colored_label(YESIL, "Tüm dersler yerleşti.");
            }
        });
        if calisiyor {
            ui.colored_label(KIRMIZI, "Dağıtım sürüyor; bitene kadar elle yerleştirme yapılamaz.");
        }
        ui.separator();

        ui.add_enabled_ui(!calisiyor, |ui| {
            ui.horizontal_top(|ui| {
                // ---------------- Sol: ders listesi ve seçili ders ----------------
                ui.vertical(|ui| {
                    ui.set_width(330.0);
                    let yerlesmeyen: Vec<usize> = p
                        .tanimli_dersler
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| t.yerlesim.is_none())
                        .filter(|(_, t)| !d.sadece_ilgili || d.varlik.map(|v| ilgili_kayit_sayisi(t, v) > 0).unwrap_or(true))
                        .map(|(i, _)| i)
                        .collect();
                    ui.strong(format!("Yerleşmeyen dersler ({})", p.tanimli_dersler.len() - p.yerlesen_sayisi()));
                    ui.checkbox(&mut d.sadece_ilgili, "Yalnızca görüntülenen çizelgenin dersleri");
                    let mut secilecek = None;
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        egui::ScrollArea::vertical().id_salt("elle_liste").max_height(230.0).auto_shrink([false, true]).show(ui, |ui| {
                            if yerlesmeyen.is_empty() {
                                ui.weak("Yerleşmeyen ders yok.");
                            }
                            for i in yerlesmeyen {
                                let t = &p.tanimli_dersler[i];
                                let metin = format!("{}  [{}]", p.aciklama(t), t.yerlesim_sekli());
                                if ui.selectable_label(d.secili == Some(t.id), metin).clicked() {
                                    secilecek = Some(t.id);
                                }
                            }
                        });
                    });
                    if let Some(id) = secilecek {
                        d.sec(p, id);
                        ti = p.tanimli_ders_indeks(id);
                    }

                    ui.add_space(6.0);
                    ui.separator();
                    match ti {
                        None => {
                            ui.weak("Listeden yerleşmeyen bir ders seçin ya da çizelgede yerleşmiş bir derse tıklayın.");
                        }
                        Some(i) => secili_ders_ui(ui, p, d, i),
                    }

                    if let Some((hata, m)) = &d.bildirim {
                        ui.add_space(4.0);
                        ui.colored_label(if *hata { KIRMIZI } else { YESIL }, m);
                    }

                    ui.add_space(8.0);
                    ui.separator();
                    ui.weak(
                        "Kullanım: listeden bir ders seçin; yerleştirilecek bölüm mavi işaretlidir. \
                         Çizelgede yeşil hücreler o bölümün başlayabileceği uygun saatlerdir; tıklayınca bölüm yerleşir. \
                         Tüm bölümler yerleşince ders programa kaydedilir. Yerleşmiş bir derse tıklayarak bölümlerini taşıyabilir \
                         ya da yerleşimini kaldırabilirsiniz.",
                    );
                });

                ui.separator();

                // ---------------- Sağ: çizelge ----------------
                ui.vertical(|ui| {
                    varlik_secici(ui, p, &mut d.varlik);
                    ui.separator();
                    match d.varlik {
                        None => {
                            ui.label("Çizelgeyi görmek için bir sınıf, öğretmen ya da derslik seçin.");
                        }
                        Some(v) => {
                            let c = rapor::cizelge(p, v);
                            ui.horizontal(|ui| {
                                ui.heading(format!("{}: {}", v.tur().adi(), v.adi(p)));
                                ui.label(format!("— haftalık {} saat", rapor::yerlesmis_saat(&c)));
                            });
                            egui::ScrollArea::both().id_salt("elle_cizelge").auto_shrink([false, false]).show(ui, |ui| {
                                elle_cizelge(ui, p, d, v, &c);
                            });
                        }
                    }
                });
            });
        });
    }
}

/// Seçili dersin bilgileri ve bölüm düğmeleri.
fn secili_ders_ui(ui: &mut egui::Ui, p: &mut DersProgrami, d: &mut ElleDurumu, i: usize) {
    let t = &p.tanimli_dersler[i];
    let yerlesmis = t.yerlesim.is_some();
    ui.strong("Seçili ders");
    ui.label(p.aciklama(t));
    ui.label(format!(
        "Yerleşim şekli: {} · {}",
        t.yerlesim_sekli(),
        if yerlesmis { "yerleşmiş" } else { "yerleşmemiş" }
    ));
    let uygun = p.birlesik_kosul(t).uygun_sayisi();
    ui.weak(format!("Koşullara göre uygun saat sayısı: {uygun}"));
    ui.add_space(4.0);
    let bolumler = t.bolumler.clone();
    for (b, uz) in bolumler.iter().enumerate() {
        let yer = match d.bekleyen.get(b).copied().flatten() {
            Some(bl) => format!(
                "{} {}. saat",
                p.gunler.get(bl.gun as usize).map(String::as_str).unwrap_or("?"),
                bl.saat + 1
            ),
            None => "—".into(),
        };
        let metin = egui::RichText::new(format!("{}. bölüm ({} saat): {yer}", b + 1, uz));
        let metin = if b == d.aktif { metin.color(MAVI).strong() } else { metin };
        if ui.selectable_label(b == d.aktif, metin).on_hover_text("Bu bölümü yerleştirmek / taşımak için seçin").clicked() {
            d.aktif = b;
        }
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if !yerlesmis && d.bekleyen.iter().any(|b| b.is_some()) && ui.button("Bölümleri Temizle").clicked() {
            d.bekleyen = vec![None; bolumler.len()];
            d.aktif = 0;
            d.bildirim = None;
        }
        if yerlesmis && ui.button("Yerleşimi Kaldır").on_hover_text("Ders yerleşmeyenler listesine taşınır").clicked() {
            p.tanimli_dersler[i].yerlesim = None;
            d.bekleyen = vec![None; bolumler.len()];
            d.aktif = 0;
            d.bildirim = Some((false, "Yerleşim kaldırıldı; ders yeniden yerleştirilebilir.".into()));
        }
        if ui.button("Seçimi Bırak").clicked() {
            d.birak();
            d.bildirim = None;
        }
    });
}

/// Etkileşimli çizelge: yerleşmiş dersler, seçili dersin bölümleri ve
/// aktif bölüm için uygun başlangıç hücreleri.
fn elle_cizelge(ui: &mut egui::Ui, p: &mut DersProgrami, d: &mut ElleDurumu, v: Varlik, c: &rapor::Cizelge) {
    let sol = 70.0;
    let ust = 28.0;
    let hucre = Vec2::new(128.0, 58.0);
    let (g, s) = (p.gun_sayisi(), p.saat_sayisi());
    let boyut = Vec2::new(sol + hucre.x * g as f32 + 1.0, ust + hucre.y * s as f32 + 1.0);
    let (rect, cevap) = ui.allocate_exact_size(boyut, Sense::click());
    let painter = ui.painter_at(rect.expand(1.0));
    let yazi = ui.visuals().text_color();
    let soluk = ui.visuals().weak_text_color();
    let cizgi = Stroke::new(1.0, yazi);
    let kesik = Stroke::new(0.5, soluk);
    painter.rect_filled(rect, CornerRadius::ZERO, ui.visuals().extreme_bg_color);

    let hucre_rect = |gi: usize, si: usize| {
        Rect::from_min_size(Pos2::new(rect.left() + sol + gi as f32 * hucre.x, rect.top() + ust + si as f32 * hucre.y), hucre)
    };
    let dersler = kayit_dersleri(p, v);
    let ti = d.secili.and_then(|id| p.tanimli_ders_indeks(id));

    // Aktif bölüm için her hücrenin uygunluğu
    let uygunluk: Option<Vec<Vec<Result<(), String>>>> =
        ti.map(|i| (0..g).map(|gi| (0..s).map(|si| d.dene(p, i, gi, si)).collect()).collect());
    let aktif_uz = ti.and_then(|i| p.tanimli_dersler[i].bolumler.get(d.aktif).copied()).unwrap_or(1) as usize;

    // Seçili dersin bekleyen bölümlerinin hücreleri: (gün, saat) → bölüm no
    let mut bekleyen_hucreler: Vec<(usize, usize, usize)> = Vec::new();
    if let Some(i) = ti {
        let t = &p.tanimli_dersler[i];
        for (b, bl) in d.bekleyen.iter().enumerate() {
            if let Some(bl) = bl {
                for k in 0..t.bolumler[b] as usize {
                    bekleyen_hucreler.push((bl.gun as usize, bl.saat as usize + k, b));
                }
            }
        }
    }

    // Fare altındaki hücre
    let fare = cevap.hover_pos();
    let fare_hucre = fare.and_then(|pos| {
        (0..g).flat_map(|gi| (0..s).map(move |si| (gi, si))).find(|&(gi, si)| hucre_rect(gi, si).contains(pos))
    });

    // Başlıklar
    for gi in 0..g {
        let r = Rect::from_min_size(Pos2::new(rect.left() + sol + gi as f32 * hucre.x, rect.top()), Vec2::new(hucre.x, ust));
        painter.rect_stroke(r, CornerRadius::ZERO, cizgi, StrokeKind::Inside);
        painter.text(r.center(), Align2::CENTER_CENTER, &p.gunler[gi], FontId::proportional(14.0), yazi);
    }
    for si in 0..s {
        let r = Rect::from_min_size(Pos2::new(rect.left(), rect.top() + ust + si as f32 * hucre.y), Vec2::new(sol, hucre.y));
        painter.rect_stroke(r, CornerRadius::ZERO, cizgi, StrokeKind::Inside);
        painter.text(r.center() - Vec2::new(0.0, 9.0), Align2::CENTER_CENTER, format!("{}", si + 1), FontId::proportional(15.0), yazi);
        if let Some(saat) = p.ders_saatleri.get(si) {
            painter.text(r.center() + Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, saat, FontId::proportional(10.0), soluk);
        }
    }

    // Hücreler
    for gi in 0..g {
        for si in 0..s {
            let r = hucre_rect(gi, si);
            if let Some(u) = &uygunluk {
                if u[gi][si].is_ok() {
                    painter.rect_filled(r.shrink(1.0), CornerRadius::ZERO, YESIL.gamma_multiply(0.22));
                }
            }
            // Seçili dersin yerleşmiş hücrelerini vurgula
            if let Some(i) = ti {
                if dersler[gi][si].contains(&i) {
                    painter.rect_filled(r.shrink(1.0), CornerRadius::ZERO, MAVI.gamma_multiply(0.15));
                }
            }
            let kayitlar = &c[gi][si];
            let n = kayitlar.len().max(1) as f32;
            let kucuk = FontId::proportional(if n > 1.0 { 9.0 } else { 10.0 });
            let buyuk = FontId::proportional(if n > 1.0 { 10.5 } else { 12.5 });
            for (k, kayit) in kayitlar.iter().enumerate() {
                let alt = Rect::from_min_size(
                    Pos2::new(r.left(), r.top() + k as f32 * r.height() / n),
                    Vec2::new(r.width(), r.height() / n),
                );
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
            // Henüz kaydedilmemiş bölümler
            let yerlesmis = ti.map(|i| p.tanimli_dersler[i].yerlesim.is_some()).unwrap_or(true);
            if !yerlesmis {
                if let Some(&(_, _, b)) = bekleyen_hucreler.iter().find(|&&(bg, bs, _)| bg == gi && bs == si) {
                    painter.rect_filled(r.shrink(2.0), CornerRadius::same(3), MAVI.gamma_multiply(0.35));
                    painter.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        format!("{}. bölüm", b + 1),
                        FontId::proportional(12.0),
                        yazi,
                    );
                }
            }
            painter.rect_stroke(r, CornerRadius::ZERO, cizgi, StrokeKind::Inside);
        }
    }

    // Fare altındaki olası yerleşimin önizlemesi
    if let (Some((gi, si)), Some(u)) = (fare_hucre, &uygunluk) {
        let renk = if u[gi][si].is_ok() { MAVI } else { KIRMIZI };
        for k in 0..aktif_uz {
            if si + k < s {
                painter.rect_stroke(hucre_rect(gi, si + k).shrink(1.5), CornerRadius::same(2), Stroke::new(2.5, renk), StrokeKind::Inside);
            }
        }
    }

    // İpucu
    if let Some((gi, si)) = fare_hucre {
        let mut ipucu = Vec::new();
        if let Some(u) = &uygunluk {
            match &u[gi][si] {
                Ok(()) => ipucu.push(format!("Tıklayın: {}. bölüm buraya yerleşir", d.aktif + 1)),
                Err(e) => ipucu.push(format!("Uygun değil: {e}")),
            }
        }
        let mut goruldu = Vec::new();
        for &j in &dersler[gi][si] {
            if !goruldu.contains(&j) {
                goruldu.push(j);
                ipucu.push(format!("• {}", p.aciklama(&p.tanimli_dersler[j])));
            }
        }
        if !ipucu.is_empty() {
            cevap.clone().on_hover_text_at_pointer(ipucu.join("\n"));
        }
    }

    // Tıklama
    if cevap.clicked() {
        let Some((gi, si)) = fare_hucre else { return };
        let gecerli = uygunluk.as_ref().map(|u| u[gi][si].is_ok()).unwrap_or(false);
        if let (true, Some(i)) = (gecerli, ti) {
            d.bekleyen[d.aktif] = Some(Blok { gun: gi as u8, saat: si as u8 });
            if d.bekleyen.iter().all(|b| b.is_some()) {
                let y: Vec<Blok> = d.bekleyen.iter().map(|b| b.unwrap()).collect();
                match p.yerlesim_kontrol(i, &y) {
                    Ok(()) => {
                        let onceden = p.tanimli_dersler[i].yerlesim.is_some();
                        p.tanimli_dersler[i].yerlesim = Some(y);
                        d.bildirim = Some((
                            false,
                            if onceden { "Bölüm taşındı.".into() } else { format!("Ders yerleştirildi: {}", p.aciklama(&p.tanimli_dersler[i])) },
                        ));
                        if !onceden {
                            // Sıradaki yerleşmeyen derse geç (görüntülenen çizelgeyle ilgili olan öncelikli).
                            let sonraki = p
                                .tanimli_dersler
                                .iter()
                                .find(|t| t.yerlesim.is_none() && ilgili_kayit_sayisi(t, v) > 0)
                                .or_else(|| if d.sadece_ilgili { None } else { p.tanimli_dersler.iter().find(|t| t.yerlesim.is_none()) })
                                .map(|t| t.id);
                            let bildirim = d.bildirim.take();
                            match sonraki {
                                Some(id) => d.sec(p, id),
                                None => d.birak(),
                            }
                            d.bildirim = bildirim;
                        }
                    }
                    Err(e) => d.bildirim = Some((true, e)),
                }
            } else {
                d.aktif = d.bekleyen.iter().position(|b| b.is_none()).unwrap_or(0);
                d.bildirim = None;
            }
        } else if let Some(&j) = dersler[gi][si].first() {
            // Çok kayıtlı hücrede tıklanan alt satırın dersi
            let n = dersler[gi][si].len();
            let r = hucre_rect(gi, si);
            let k = cevap
                .interact_pointer_pos()
                .map(|pos| (((pos.y - r.top()) / (r.height() / n as f32)) as usize).min(n - 1))
                .unwrap_or(0);
            let j = dersler[gi][si].get(k).copied().unwrap_or(j);
            if Some(j) != ti {
                let id = p.tanimli_dersler[j].id;
                d.sec(p, id);
                d.varlik = Some(v);
            } else if let Some(Err(e)) = uygunluk.as_ref().map(|u| u[gi][si].clone()) {
                d.bildirim = Some((true, e));
            }
        } else if let Some(Err(e)) = uygunluk.as_ref().map(|u| u[gi][si].clone()) {
            d.bildirim = Some((true, e));
        }
    }
}
