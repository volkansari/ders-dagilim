//! Öğretmen / sınıf / derslik ders programı çizelgeleri ve yazdırılabilir
//! "El Programları" (özgün `araclar.dersProgramiCizelgesi` + `ElProgramiFrm`).

use crate::model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Varlik {
    Ogretmen(Id),
    Sinif(Id),
    Derslik(Id),
}

impl Varlik {
    pub fn tur(self) -> Tur {
        match self {
            Varlik::Ogretmen(_) => Tur::Ogretmen,
            Varlik::Sinif(_) => Tur::Sinif,
            Varlik::Derslik(_) => Tur::Derslik,
        }
    }
    pub fn id(self) -> Id {
        match self {
            Varlik::Ogretmen(i) | Varlik::Sinif(i) | Varlik::Derslik(i) => i,
        }
    }
    pub fn adi(self, p: &DersProgrami) -> String {
        p.bilesen_adi(self.tur(), self.id())
    }
}

/// Çizelgedeki bir hücreye yazılacak kayıt (dört köşe düzeni).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HucreKaydi {
    pub sol_ust: String,
    pub orta: String,
    pub sol_alt: String,
    pub sag_alt: String,
}

/// `[gün][saat]` → o hücredeki kayıtlar.
pub type Cizelge = Vec<Vec<Vec<HucreKaydi>>>;

pub fn cizelge(p: &DersProgrami, v: Varlik) -> Cizelge {
    let mut c: Cizelge = vec![vec![Vec::new(); p.saat_sayisi()]; p.gun_sayisi()];
    for t in &p.tanimli_dersler {
        if t.yerlesim.is_none() {
            continue;
        }
        let ders = p.ders(t.ders);
        let ders_adi = ders.map(|d| d.adi.clone()).unwrap_or_default();
        let ders_kisa = ders.map(|d| d.kisa_adi.clone()).unwrap_or_default();
        let mut kayitlar = Vec::new();
        match v {
            Varlik::Ogretmen(id) if t.ogretmenler.contains(&id) => kayitlar.push(HucreKaydi {
                sol_ust: ders_adi.clone(),
                orta: p.sinif_grup_metinleri(t, false),
                sol_alt: String::new(),
                sag_alt: p.derslik_kisa_adlari(t),
            }),
            Varlik::Derslik(id) if t.derslikler.contains(&id) => kayitlar.push(HucreKaydi {
                sol_ust: p.sinif_grup_metinleri(t, false),
                orta: ders_adi.clone(),
                sol_alt: p.ogretmen_kisa_adlari(t),
                sag_alt: String::new(),
            }),
            Varlik::Sinif(id) => {
                for sg in t.sinif_gruplar.iter().filter(|sg| sg.sinif == id) {
                    let grup = p.sinif(id).and_then(|s| s.grup(sg.grup)).map(|g| g.kisa_adi.clone()).unwrap_or_default();
                    kayitlar.push(if sg.grup == TUM_SINIF {
                        HucreKaydi {
                            sol_ust: String::new(),
                            orta: ders_adi.clone(),
                            sol_alt: p.ogretmen_kisa_adlari(t),
                            sag_alt: p.derslik_kisa_adlari(t),
                        }
                    } else {
                        HucreKaydi {
                            sol_ust: grup,
                            orta: ders_kisa.clone(),
                            sol_alt: p.ogretmen_kisa_adlari(t),
                            sag_alt: p.derslik_kisa_adlari(t),
                        }
                    });
                }
            }
            _ => {}
        }
        if kayitlar.is_empty() {
            continue;
        }
        for (g, s) in t.dolu_hucreler() {
            if g < c.len() && s < c[g].len() {
                c[g][s].extend(kayitlar.iter().cloned());
            }
        }
    }
    c
}

/// Yerleşmemiş tanımlı derslerin açıklamaları.
pub fn yerlesmeyenler(p: &DersProgrami) -> Vec<String> {
    p.tanimli_dersler.iter().filter(|t| t.yerlesim.is_none()).map(|t| p.aciklama(t)).collect()
}

/// Varlığın haftalık toplam ders saati (programda yerleşmiş olan).
pub fn yerlesmis_saat(c: &Cizelge) -> usize {
    c.iter().flatten().filter(|h| !h.is_empty()).count()
}

// ----------------------------------------------------------------------
// HTML el programı
// ----------------------------------------------------------------------

fn h(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

const STIL: &str = r#"
:root { color-scheme: light; }
* { box-sizing: border-box; }
body { font-family: "Times New Roman", "Liberation Serif", Georgia, serif; margin: 0; background: #e8e8e8; color: #000; }
.sayfa { width: 210mm; min-height: 297mm; margin: 10mm auto; padding: 14mm 14mm; background: #fff; box-shadow: 0 0 6px rgba(0,0,0,.25); page-break-after: always; break-after: page; }
.sayfa:last-child { page-break-after: auto; break-after: auto; }
.baslik { text-align: center; font-weight: bold; font-size: 11.5pt; line-height: 1.5; }
.kimlik { margin: 6mm 0 4mm; font-size: 10.5pt; }
.kimlik td { padding: 1px 10px 1px 0; }
.buyuk { text-align: center; font-size: 15pt; font-weight: bold; margin: 5mm 0 4mm; }
table.program { width: 100%; border-collapse: collapse; table-layout: fixed; }
table.program th, table.program td { border: 1px solid #000; }
table.program th { font-size: 10.5pt; padding: 4px 2px; background: #f2f2f2; }
table.program th.saat { width: 15mm; font-size: 8.5pt; }
table.program td { height: 19mm; padding: 0; vertical-align: top; }
.kayit { position: relative; height: 100%; min-height: 9mm; border-bottom: 1px dashed #999; padding: 1px 3px; font-size: 7.5pt; }
.kayit:last-child { border-bottom: none; }
.kayit .su { position: absolute; left: 3px; top: 1px; }
.kayit .or { display: flex; align-items: center; justify-content: center; height: 100%; min-height: inherit; font-weight: bold; font-size: 9.5pt; text-align: center; padding: 8px 0; }
.kayit .sa { position: absolute; left: 3px; bottom: 1px; }
.kayit .sg { position: absolute; right: 3px; bottom: 1px; }
.kayit.coklu .or { font-size: 8pt; padding: 7px 0; }
.not { margin-top: 6mm; font-size: 10.5pt; line-height: 1.6; }
.imza { margin-top: 12mm; margin-left: auto; width: 60mm; text-align: center; font-size: 10.5pt; }
.ozet { font-size: 9pt; margin-top: 2mm; text-align: right; }
@media print {
  body { background: #fff; }
  .sayfa { margin: 0; box-shadow: none; width: auto; min-height: auto; padding: 8mm; }
  @page { size: A4 portrait; margin: 8mm; }
}
"#;

pub fn cizelge_tablosu_html(p: &DersProgrami, c: &Cizelge) -> String {
    let mut x = String::from("<table class=\"program\"><thead><tr><th class=\"saat\"></th>");
    for g in &p.gunler {
        x.push_str(&format!("<th>{}</th>", h(g)));
    }
    x.push_str("</tr></thead><tbody>");
    for s in 0..p.saat_sayisi() {
        x.push_str(&format!("<tr><th class=\"saat\">{}<br>{}</th>", s + 1, h(&p.ders_saatleri[s])));
        for g in 0..p.gun_sayisi() {
            x.push_str("<td>");
            let kayitlar = &c[g][s];
            let sinif = if kayitlar.len() > 1 { "kayit coklu" } else { "kayit" };
            for k in kayitlar {
                x.push_str(&format!(
                    "<div class=\"{sinif}\"><span class=\"su\">{}</span><div class=\"or\">{}</div><span class=\"sa\">{}</span><span class=\"sg\">{}</span></div>",
                    h(&k.sol_ust),
                    h(&k.orta),
                    h(&k.sol_alt),
                    h(&k.sag_alt)
                ));
            }
            x.push_str("</td>");
        }
        x.push_str("</tr>");
    }
    x.push_str("</tbody></table>");
    x
}

/// Seçilen her varlık için bir A4 sayfası içeren yazdırılabilir HTML üretir.
pub fn el_programi_html(p: &DersProgrami, varliklar: &[Varlik], tarih: &str) -> String {
    let mut x = String::from("<!DOCTYPE html><html lang=\"tr\"><head><meta charset=\"utf-8\">");
    x.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">");
    x.push_str(&format!("<title>{} Ders Programı</title><style>{STIL}</style></head><body>", h(&p.okul_adi)));
    for &v in varliklar {
        let c = cizelge(p, v);
        x.push_str("<section class=\"sayfa\">");
        x.push_str(&format!(
            "<div class=\"baslik\">{} MÜDÜRLÜĞÜ<br>{} EĞİTİM ÖĞRETİM YILI DERS PROGRAMI BİLGİSİ</div>",
            h(&p.okul_adi),
            h(&p.ogretim_yili)
        ));
        match v {
            Varlik::Ogretmen(_) => x.push_str(&format!(
                "<table class=\"kimlik\"><tr><td>Sayı</td><td>: ........................................</td></tr>\
                 <tr><td>Adı Soyadı</td><td>: {}</td></tr></table>",
                h(&v.adi(p))
            )),
            Varlik::Sinif(_) => x.push_str(&format!("<div class=\"buyuk\">{} SINIFI DERS PROGRAMI</div>", h(&v.adi(p)))),
            Varlik::Derslik(_) => {
                x.push_str(&format!("<div class=\"buyuk\">{} DERSLİĞİ DERS PROGRAMI</div>", h(&v.adi(p))))
            }
        }
        x.push_str(&cizelge_tablosu_html(p, &c));
        x.push_str(&format!("<div class=\"ozet\">Haftalık ders saati: {}</div>", yerlesmis_saat(&c)));
        if let Varlik::Ogretmen(_) = v {
            x.push_str(&format!(
                "<div class=\"not\">Yukarıdaki dersler {} tarihinde şahsınıza verilmiştir. Bilgilerinizi rica ederim.\
                 <br><br>...../...../.........<br>Aslını Aldım.</div>",
                h(tarih)
            ));
        }
        x.push_str(&format!("<div class=\"imza\">{}<br>Okul Müdürü</div>", h(&p.okul_muduru)));
        x.push_str("</section>");
    }
    x.push_str("</body></html>");
    x
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn sinif_cizelgesi_grup_kayitlari() {
        let mut p = DersProgrami::yeni();
        let d = p.bilesen_ekle(Tur::Ders, "Beden Eğitimi", "BED");
        let o = p.bilesen_ekle(Tur::Ogretmen, "Ali", "AL");
        let s = p.bilesen_ekle(Tur::Sinif, "9-A", "9A");
        let k = p.grup_ekle(s, "Kız", "K").unwrap();
        p.tanimli_ders_ekle(TanimliDers {
            id: 0,
            ders: d,
            sinif_gruplar: vec![SinifGrup { sinif: s, grup: k }],
            ogretmenler: vec![o],
            derslikler: vec![],
            bolumler: vec![2],
            yerlesim: None,
        });
        p.tanimli_dersler[0].yerlesim = Some(vec![Blok { gun: 1, saat: 3 }]);
        let c = cizelge(&p, Varlik::Sinif(s));
        assert_eq!(c[1][3][0].orta, "BED");
        assert_eq!(c[1][4][0].sol_ust, "K");
        assert!(c[1][5].is_empty());
        let oc = cizelge(&p, Varlik::Ogretmen(o));
        assert_eq!(oc[1][3][0].orta, "9A-K");
        let html = el_programi_html(&p, &[Varlik::Ogretmen(o), Varlik::Sinif(s)], "01.12.2026");
        assert!(html.contains("Aslını Aldım"));
        assert!(html.contains("SINIFI DERS PROGRAMI"));
    }
}
