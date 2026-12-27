//! Öğretmen / sınıf / derslik ders programı çizelgeleri ve PDF, Excel, Word
//! "El Programları" (özgün `araclar.dersProgramiCizelgesi` + `ElProgramiFrm`).

mod excel;
mod olcu;
mod pdf;
mod word;

use std::path::Path;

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
// El programı belgeleri
// ----------------------------------------------------------------------

/// El programlarının kaydedilebileceği belge türleri.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bicim {
    #[default]
    Pdf,
    Excel,
    Word,
}

impl Bicim {
    pub const TUMU: [Bicim; 3] = [Bicim::Pdf, Bicim::Excel, Bicim::Word];

    pub fn adi(self) -> &'static str {
        match self {
            Bicim::Pdf => "PDF",
            Bicim::Excel => "Excel",
            Bicim::Word => "Word",
        }
    }

    pub fn uzanti(self) -> &'static str {
        match self {
            Bicim::Pdf => "pdf",
            Bicim::Excel => "xlsx",
            Bicim::Word => "docx",
        }
    }

    /// Dosya adının uzantısına göre biçim (büyük/küçük harf ayrımı olmadan).
    pub fn yoldan(yol: &Path) -> Option<Bicim> {
        let uzanti = yol.extension()?.to_str()?;
        Bicim::TUMU.into_iter().find(|b| b.uzanti().eq_ignore_ascii_case(uzanti))
    }
}

/// Bir öğretmen, sınıf ya da dersliğin tek sayfalık programı. Bütün belge
/// türleri aynı sayfalardan üretilir.
struct Sayfa {
    ad: String,
    ust_baslik: [String; 2],
    /// Öğretmen sayfalarında "Adı Soyadı", diğerlerinde büyük başlık.
    kimlik: Kimlik,
    cizelge: Cizelge,
    ozet: String,
    /// Öğretmene tebliğ metni.
    teblig: Option<String>,
    mudur: String,
}

enum Kimlik {
    Ogretmen(String),
    Baslik(String),
}

/// Sayfaların ortak sütun ve satır başlıkları.
struct Eksen<'a> {
    gunler: &'a [String],
    saatler: &'a [String],
}

const SAYI_NOKTALARI: &str = "........................................";
const TARIH_NOKTALARI: &str = "...../...../.........";
const ASLINI_ALDIM: &str = "Aslını Aldım.";
const OKUL_MUDURU: &str = "Okul Müdürü";

fn sayfa(p: &DersProgrami, v: Varlik, tarih: &str) -> Sayfa {
    let ad = v.adi(p);
    let cizelge = cizelge(p, v);
    Sayfa {
        ust_baslik: [
            format!("{} MÜDÜRLÜĞÜ", p.okul_adi),
            format!("{} EĞİTİM ÖĞRETİM YILI DERS PROGRAMI BİLGİSİ", p.ogretim_yili),
        ],
        kimlik: match v {
            Varlik::Ogretmen(_) => Kimlik::Ogretmen(ad.clone()),
            Varlik::Sinif(_) => Kimlik::Baslik(format!("{ad} SINIFI DERS PROGRAMI")),
            Varlik::Derslik(_) => Kimlik::Baslik(format!("{ad} DERSLİĞİ DERS PROGRAMI")),
        },
        ozet: format!("Haftalık ders saati: {}", yerlesmis_saat(&cizelge)),
        cizelge,
        teblig: matches!(v, Varlik::Ogretmen(_)).then(|| {
            format!("Yukarıdaki dersler {tarih} tarihinde şahsınıza verilmiştir. Bilgilerinizi rica ederim.")
        }),
        mudur: p.okul_muduru.clone(),
        ad,
    }
}

/// Seçilen her varlık için bir A4 sayfası (Excel'de bir çalışma sayfası)
/// içeren belgeyi üretir ve dosya içeriğini döndürür.
pub fn el_programi(p: &DersProgrami, varliklar: &[Varlik], tarih: &str, bicim: Bicim) -> Result<Vec<u8>, String> {
    if varliklar.is_empty() {
        return Err("Çıktı için en az bir öğretmen, sınıf ya da derslik seçin.".into());
    }
    if p.gun_sayisi() == 0 || p.saat_sayisi() == 0 {
        return Err("Programda gün ya da ders saati tanımlı değil.".into());
    }
    let sayfalar: Vec<Sayfa> = varliklar.iter().map(|&v| sayfa(p, v, tarih)).collect();
    let eksen = Eksen { gunler: &p.gunler, saatler: &p.ders_saatleri };
    match bicim {
        Bicim::Pdf => pdf::uret(&sayfalar, &eksen, &format!("{} Ders Programı", p.okul_adi)),
        Bicim::Excel => excel::uret(&sayfalar, &eksen),
        Bicim::Word => word::uret(&sayfalar, &eksen),
    }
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
        assert!(matches!(&sayfa(&p, Varlik::Sinif(s), "").kimlik, Kimlik::Baslik(b) if b == "9-A SINIFI DERS PROGRAMI"));
        assert!(sayfa(&p, Varlik::Ogretmen(o), "01.12.2026").teblig.unwrap().contains("01.12.2026"));
    }

    fn tum_varliklar(p: &DersProgrami) -> Vec<Varlik> {
        let mut v: Vec<Varlik> = p.ogretmenler.iter().map(|o| Varlik::Ogretmen(o.id)).collect();
        v.extend(p.siniflar.iter().map(|s| Varlik::Sinif(s.id)));
        v
    }

    fn zip_metni(veri: &[u8], ad: &str) -> String {
        use std::io::Read;
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(veri)).unwrap();
        let mut metin = String::new();
        z.by_name(ad).unwrap().read_to_string(&mut metin).unwrap();
        metin
    }

    #[test]
    fn bicim_uzantidan_bulunur() {
        assert_eq!(Bicim::yoldan(Path::new("a/b.PDF")), Some(Bicim::Pdf));
        assert_eq!(Bicim::yoldan(Path::new("b.xlsx")), Some(Bicim::Excel));
        assert_eq!(Bicim::yoldan(Path::new("b.docx")), Some(Bicim::Word));
        assert_eq!(Bicim::yoldan(Path::new("b.html")), None);
        assert_eq!(Bicim::yoldan(Path::new("b")), None);
    }

    #[test]
    fn pdf_her_varliga_bir_sayfa_uretir() {
        let p = crate::ornek::ornek_program(4, 1);
        let v = tum_varliklar(&p);
        let pdf = el_programi(&p, &v, "01.12.2026", Bicim::Pdf).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(pdf.windows(5).any(|w| w == b"%%EOF"));
    }

    #[test]
    fn word_gecerli_xml_ve_ozel_karakterler() {
        let mut p = crate::ornek::ornek_program(4, 1);
        p.okul_adi = "A & B <Şehit Öğretmen> \"Ğ\" \u{1}LİSESİ".into();
        let v = tum_varliklar(&p);
        let veri = el_programi(&p, &v, "01.12.2026", Bicim::Word).unwrap();
        for ad in ["[Content_Types].xml", "_rels/.rels", "word/_rels/document.xml.rels", "word/styles.xml"] {
            roxmltree::Document::parse(&zip_metni(&veri, ad)).unwrap();
        }
        let xml = zip_metni(&veri, "word/document.xml");
        let belge = roxmltree::Document::parse(&xml).unwrap();
        assert_eq!(belge.descendants().filter(|n| n.has_tag_name((word::W, "tbl"))).count(), v.len());
        assert_eq!(belge.descendants().filter(|n| n.has_tag_name((word::W, "pageBreakBefore"))).count(), v.len() - 1);
        assert!(belge.descendants().any(|n| n.text() == Some("A & B <Şehit Öğretmen> \"Ğ\" LİSESİ MÜDÜRLÜĞÜ")));
    }

    #[test]
    fn excel_ayni_ya_da_gecersiz_adlarda_da_uretilir() {
        let mut p = crate::ornek::ornek_program(4, 1);
        p.siniflar[0].adi = "9/A [Fen]: çok uzun bir sınıf adı, otuz bir karakterden fazla".into();
        p.siniflar[1].adi = p.siniflar[0].adi.to_uppercase();
        p.siniflar[2].adi = "'".into();
        p.siniflar[3].adi = String::new();
        let v = tum_varliklar(&p);
        let veri = el_programi(&p, &v, "01.12.2026", Bicim::Excel).unwrap();
        let kitap = zip_metni(&veri, "xl/workbook.xml");
        assert_eq!(kitap.matches("<sheet ").count(), v.len());
    }

    #[test]
    fn bos_secim_hata_doner() {
        let p = crate::ornek::ornek_program(4, 1);
        assert!(el_programi(&p, &[], "", Bicim::Pdf).is_err());
    }
}
