//! `.dprg` dosyası okuma / yazma.
//!
//! Özgün C# sürümüyle birebir uyumludur: XML metni UTF-16LE olarak
//! kodlanıp gzip ile sıkıştırılır. Okurken düz (sıkıştırılmamış) XML ve
//! UTF-8 kodlama da kabul edilir.

use std::io::{Read, Write};
use std::path::Path;

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;

use crate::kosul::Kosul;
use crate::model::*;

// ----------------------------------------------------------------------
// Okuma
// ----------------------------------------------------------------------

pub fn oku(yol: &Path) -> Result<DersProgrami, String> {
    let ham = std::fs::read(yol).map_err(|e| format!("Dosya okunamadı: {e}"))?;
    bayttan_oku(&ham)
}

pub fn bayttan_oku(ham: &[u8]) -> Result<DersProgrami, String> {
    let acik = if ham.starts_with(&[0x1f, 0x8b]) {
        let mut v = Vec::new();
        GzDecoder::new(ham).read_to_end(&mut v).map_err(|e| format!("Dosya açılamadı (gzip): {e}"))?;
        v
    } else {
        ham.to_vec()
    };
    let metin = metne_cevir(&acik)?;
    xml_oku(&metin)
}

fn metne_cevir(b: &[u8]) -> Result<String, String> {
    // UTF-16LE (C# char dizisinin ham baytları): ikinci bayt 0 olur.
    let utf16 = b.len() >= 2 && (b[1] == 0 || (b[0] == 0xFF && b[1] == 0xFE));
    if utf16 {
        let baslangic = if b.starts_with(&[0xFF, 0xFE]) { 2 } else { 0 };
        let birimler: Vec<u16> =
            b[baslangic..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16(&birimler).map_err(|_| "Dosya kodlaması çözülemedi (UTF-16)".to_string())
    } else {
        let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
        String::from_utf8(b.to_vec()).map_err(|_| "Dosya kodlaması çözülemedi (UTF-8)".to_string())
    }
}

fn cocuk<'a, 'i>(n: roxmltree::Node<'a, 'i>, ad: &str) -> Option<roxmltree::Node<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.has_tag_name(ad))
}

fn cocuklar<'a, 'i>(n: roxmltree::Node<'a, 'i>, ad: &'a str) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> + 'a {
    n.children().filter(move |c| c.is_element() && c.has_tag_name(ad))
}

fn metin(n: Option<roxmltree::Node>) -> String {
    n.map(|n| n.text().unwrap_or("").to_string()).unwrap_or_default()
}

fn nitelik_id(n: roxmltree::Node, ad: &str) -> Result<Id, String> {
    n.attribute(ad)
        .unwrap_or("0")
        .trim()
        .parse::<Id>()
        .map_err(|_| format!("'{}' niteliği hatalı: {:?}", ad, n.attribute(ad)))
}

fn id_listesi(s: &str) -> Result<Vec<Id>, String> {
    s.split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| p.parse::<Id>().map_err(|_| format!("Kimlik listesi hatalı: '{s}'")))
        .collect()
}

pub fn xml_oku(xml: &str) -> Result<DersProgrami, String> {
    let belge = roxmltree::Document::parse(xml).map_err(|e| format!("XML hatası: {e}"))?;
    let kok = belge.root_element();
    if !kok.has_tag_name("DersProgrami") {
        return Err("Bu bir ders programı dosyası değil.".into());
    }
    let ayar = cocuk(kok, "GenelAyarlar").ok_or("GenelAyarlar bölümü yok")?;

    let mut p = DersProgrami::yeni();
    p.okul_adi = metin(cocuk(ayar, "OkulAdi"));
    p.okul_muduru = metin(cocuk(ayar, "OkulMuduru"));
    let yrd = cocuk(ayar, "OkulMudurYrd");
    p.okul_mudur_yrd = metin(yrd);
    p.mudur_yrd_bas = yrd.and_then(|n| n.attribute("Bas")) == Some("1");
    p.ogretim_yili = metin(cocuk(ayar, "OgretimYili"));

    let gun_say: usize = metin(cocuk(ayar, "HaftalikGunSayisi")).trim().parse().map_err(|_| "Haftalık gün sayısı hatalı")?;
    let saat_say: usize =
        metin(cocuk(ayar, "GunlukDersSaatiSayisi")).trim().parse().map_err(|_| "Günlük ders saati sayısı hatalı")?;
    p.gunler = cocuk(ayar, "Gunler").map(|g| cocuklar(g, "Gun").map(|n| metin(Some(n))).collect()).unwrap_or_default();
    p.ders_saatleri =
        cocuk(ayar, "Saatler").map(|g| cocuklar(g, "Saat").map(|n| metin(Some(n))).collect()).unwrap_or_default();
    if p.gunler.len() != gun_say {
        return Err("Gün sayısı ile gün listesi uyuşmuyor".into());
    }
    if p.ders_saatleri.len() != saat_say {
        return Err("Ders saati sayısı ile saat listesi uyuşmuyor".into());
    }
    let kc = |s: &str| Kosul::kod_coz(s.trim(), gun_say, saat_say);
    p.kosullar = kc(&metin(cocuk(ayar, "Kosullar")));

    // Ders / öğretmen / derslik
    let bilesen_oku = |kap: &str, oge: &str, son: &str| -> Result<(Id, Vec<Bilesen>), String> {
        let Some(k) = cocuk(kok, kap) else { return Ok((0, Vec::new())) };
        let son_id = nitelik_id(k, son)?;
        let mut v = Vec::new();
        for n in cocuklar(k, oge) {
            v.push(Bilesen {
                id: nitelik_id(n, "Id")?,
                adi: metin(cocuk(n, "Adi")),
                kisa_adi: metin(cocuk(n, "KisaAdi")),
                kosul: kc(&metin(cocuk(n, "Kosul"))),
            });
        }
        let son_id = son_id.max(v.iter().map(|b| b.id).max().unwrap_or(0));
        Ok((son_id, v))
    };
    (p.id_ders_son, p.dersler) = bilesen_oku("Dersler", "Ders", "DerslerIdSon")?;
    (p.id_ogretmen_son, p.ogretmenler) = bilesen_oku("Ogretmenler", "Ogretmen", "OgretmenlerIdSon")?;
    (p.id_derslik_son, p.derslikler) = bilesen_oku("Derslikler", "Derslik", "DersliklerIdSon")?;

    // Sınıflar
    if let Some(k) = cocuk(kok, "Siniflar") {
        p.id_sinif_son = nitelik_id(k, "SiniflarIdSon")?;
        for n in cocuklar(k, "Sinif") {
            let mut gruplar = Vec::new();
            if let Some(gk) = cocuk(n, "Gruplar") {
                for g in cocuklar(gk, "Grup") {
                    gruplar.push(Grup {
                        id: nitelik_id(g, "Id")?,
                        adi: metin(cocuk(g, "Adi")),
                        kisa_adi: metin(cocuk(g, "KisaAdi")),
                    });
                }
            }
            let grup_son = nitelik_id(n, "GruplarIdSon")?.max(gruplar.iter().map(|g| g.id).max().unwrap_or(0));
            p.siniflar.push(Sinif::yeni(
                nitelik_id(n, "Id")?,
                &metin(cocuk(n, "Adi")),
                &metin(cocuk(n, "KisaAdi")),
                kc(&metin(cocuk(n, "Kosul"))),
                gruplar,
                grup_son,
            ));
        }
        p.id_sinif_son = p.id_sinif_son.max(p.siniflar.iter().map(|s| s.id).max().unwrap_or(0));
    }

    // Tanımlı dersler
    if let Some(k) = cocuk(kok, "TanimliDersler") {
        p.id_tanimli_ders_son = nitelik_id(k, "TanimliDersIdSon")?;
        for n in cocuklar(k, "TanimliDers") {
            let bolumler = TanimliDers::bolumleri_coz(n.attribute("Yerlesim").unwrap_or(""))?;
            let mut sinif_gruplar = Vec::new();
            for parca in n.attribute("SinifGruplar").unwrap_or("").split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let (s, g) = parca.split_once(':').ok_or_else(|| format!("SinifGruplar hatalı: '{parca}'"))?;
                sinif_gruplar.push(SinifGrup {
                    sinif: s.trim().parse().map_err(|_| "Sınıf kimliği hatalı")?,
                    grup: g.trim().parse().map_err(|_| "Grup kimliği hatalı")?,
                });
            }
            let yerlesim =
                n.attribute("YerlesimStr").and_then(|s| TanimliDers::yerlesim_kod_coz(s, bolumler.len()));
            p.tanimli_dersler.push(TanimliDers {
                id: nitelik_id(n, "Id")?,
                ders: nitelik_id(n, "DersId")?,
                sinif_gruplar,
                ogretmenler: id_listesi(n.attribute("Ogretmenler").unwrap_or(""))?,
                derslikler: id_listesi(n.attribute("Derslikler").unwrap_or(""))?,
                bolumler,
                yerlesim,
            });
        }
        p.id_tanimli_ders_son = p.id_tanimli_ders_son.max(p.tanimli_dersler.iter().map(|t| t.id).max().unwrap_or(0));
    }

    p.temizle();
    p.yerlesimleri_dogrula();
    Ok(p)
}

// ----------------------------------------------------------------------
// Yazma
// ----------------------------------------------------------------------

fn kacis(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            _ => o.push(c),
        }
    }
    o
}

fn oge(x: &mut String, ad: &str, deger: &str) {
    x.push_str(&format!("<{ad}>{}</{ad}>", kacis(deger)));
}

pub fn xml_yaz(p: &DersProgrami) -> String {
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?><DersProgrami><GenelAyarlar>");
    oge(&mut x, "OkulAdi", &p.okul_adi);
    oge(&mut x, "OkulMuduru", &p.okul_muduru);
    x.push_str(&format!(
        "<OkulMudurYrd Bas=\"{}\">{}</OkulMudurYrd>",
        if p.mudur_yrd_bas { 1 } else { 0 },
        kacis(&p.okul_mudur_yrd)
    ));
    oge(&mut x, "OgretimYili", &p.ogretim_yili);
    oge(&mut x, "GunlukDersSaatiSayisi", &p.saat_sayisi().to_string());
    oge(&mut x, "HaftalikGunSayisi", &p.gun_sayisi().to_string());
    x.push_str("<Gunler>");
    for (i, g) in p.gunler.iter().enumerate() {
        x.push_str(&format!("<Gun Sira=\"{i}\">{}</Gun>", kacis(g)));
    }
    x.push_str("</Gunler><Saatler>");
    for (i, s) in p.ders_saatleri.iter().enumerate() {
        x.push_str(&format!("<Saat Sira=\"{i}\">{}</Saat>", kacis(s)));
    }
    x.push_str("</Saatler>");
    oge(&mut x, "Kosullar", &p.kosullar.kodla());
    x.push_str("</GenelAyarlar>");

    let bilesen_yaz = |x: &mut String, kap: &str, oge_ad: &str, son_ad: &str, son: Id, liste: &[Bilesen]| {
        x.push_str(&format!("<{kap} {son_ad}=\"{son}\">"));
        for b in liste {
            x.push_str(&format!("<{oge_ad} Id=\"{}\">", b.id));
            oge(x, "Adi", &b.adi);
            oge(x, "KisaAdi", &b.kisa_adi);
            oge(x, "Kosul", &b.kosul.kodla());
            x.push_str(&format!("</{oge_ad}>"));
        }
        x.push_str(&format!("</{kap}>"));
    };
    bilesen_yaz(&mut x, "Dersler", "Ders", "DerslerIdSon", p.id_ders_son, &p.dersler);
    bilesen_yaz(&mut x, "Ogretmenler", "Ogretmen", "OgretmenlerIdSon", p.id_ogretmen_son, &p.ogretmenler);
    bilesen_yaz(&mut x, "Derslikler", "Derslik", "DersliklerIdSon", p.id_derslik_son, &p.derslikler);

    x.push_str(&format!("<Siniflar SiniflarIdSon=\"{}\">", p.id_sinif_son));
    for s in &p.siniflar {
        x.push_str(&format!("<Sinif Id=\"{}\" GruplarIdSon=\"{}\">", s.id, s.grup_id_son));
        oge(&mut x, "Adi", &s.adi);
        oge(&mut x, "KisaAdi", &s.kisa_adi);
        oge(&mut x, "Kosul", &s.kosul.kodla());
        x.push_str("<Gruplar>");
        for g in &s.gruplar {
            x.push_str(&format!("<Grup Id=\"{}\">", g.id));
            oge(&mut x, "Adi", &g.adi);
            oge(&mut x, "KisaAdi", &g.kisa_adi);
            x.push_str("</Grup>");
        }
        x.push_str("</Gruplar></Sinif>");
    }
    x.push_str("</Siniflar>");

    x.push_str(&format!("<TanimliDersler TanimliDersIdSon=\"{}\">", p.id_tanimli_ders_son));
    for t in &p.tanimli_dersler {
        let liste = |v: &[Id]| v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        let sg = t.sinif_gruplar.iter().map(|s| format!("{}:{}", s.sinif, s.grup)).collect::<Vec<_>>().join(",");
        x.push_str(&format!(
            "<TanimliDers Id=\"{}\" DersId=\"{}\" Yerlesim=\"{}\" Ogretmenler=\"{}\" Derslikler=\"{}\" SinifGruplar=\"{}\"",
            t.id,
            t.ders,
            t.yerlesim_sekli(),
            liste(&t.ogretmenler),
            liste(&t.derslikler),
            sg
        ));
        if let Some(y) = &t.yerlesim {
            x.push_str(&format!(" YerlesimStr=\"{}\"", kacis(&TanimliDers::yerlesim_kodla(y))));
        }
        x.push_str(" />");
    }
    x.push_str("</TanimliDersler></DersProgrami>");
    x
}

pub fn bayta_yaz(p: &DersProgrami) -> Result<Vec<u8>, String> {
    let xml = xml_yaz(p);
    let mut ham = Vec::with_capacity(xml.len() * 2);
    for birim in xml.encode_utf16() {
        ham.extend_from_slice(&birim.to_le_bytes());
    }
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&ham).map_err(|e| e.to_string())?;
    gz.finish().map_err(|e| e.to_string())
}

pub fn yaz(p: &DersProgrami, yol: &Path) -> Result<(), String> {
    let veri = bayta_yaz(p)?;
    std::fs::write(yol, veri).map_err(|e| format!("Dosya yazılamadı: {e}"))
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::ornek;

    #[test]
    fn yaz_oku_ayni() {
        let mut p = ornek::ornek_program(4, 7);
        // Bir dersi elle yerleştir
        p.tanimli_dersler[0].yerlesim = None;
        let veri = bayta_yaz(&p).unwrap();
        let q = bayttan_oku(&veri).unwrap();
        assert_eq!(p.dersler, q.dersler);
        assert_eq!(p.siniflar, q.siniflar);
        assert_eq!(p.tanimli_dersler, q.tanimli_dersler);
        assert_eq!(p.kosullar, q.kosullar);
        p.okul_adi = "A&B <Lisesi> \"Test\"".into();
        let q = bayttan_oku(&bayta_yaz(&p).unwrap()).unwrap();
        assert_eq!(q.okul_adi, p.okul_adi);
    }

    #[test]
    fn ozgun_bicim_okunur() {
        // Özgün programın ürettiği yapıya örnek (UTF-16LE + gzip)
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?><DersProgrami><GenelAyarlar><OkulAdi>MERYEM ALBAYRAK TİCARET MESLEK LİSESİ</OkulAdi><OkulMuduru /><OkulMudurYrd Bas="0" /><OgretimYili>2013-2014</OgretimYili><GunlukDersSaatiSayisi>2</GunlukDersSaatiSayisi><HaftalikGunSayisi>2</HaftalikGunSayisi><Gunler><Gun Sira="0">Pazartesi</Gun><Gun Sira="1">Salı</Gun></Gunler><Saatler><Saat Sira="0">08:30-09:10</Saat><Saat Sira="1">09:20-10:00</Saat></Saatler><Kosullar>1111</Kosullar></GenelAyarlar><Dersler DerslerIdSon="1"><Ders Id="1"><Adi>Matematik</Adi><KisaAdi>MAT</KisaAdi><Kosul>1111</Kosul></Ders></Dersler><Ogretmenler OgretmenlerIdSon="1"><Ogretmen Id="1"><Adi>Ali Veli</Adi><KisaAdi>AV</KisaAdi><Kosul>1110</Kosul></Ogretmen></Ogretmenler><Derslikler DersliklerIdSon="0" /><Siniflar SiniflarIdSon="1"><Sinif Id="1" GruplarIdSon="1"><Adi>9-A</Adi><KisaAdi>9A</KisaAdi><Kosul>1111</Kosul><Gruplar><Grup Id="0"><Adi>Tüm Sınıf</Adi><KisaAdi>Tümü</KisaAdi></Grup></Gruplar></Sinif></Siniflar><TanimliDersler TanimliDersIdSon="1"><TanimliDers Id="1" DersId="1" Yerlesim="2" Ogretmenler="1" Derslikler="" SinifGruplar="1:0" YerlesimStr="AAA" /></TanimliDersler></DersProgrami>"#;
        let mut ham = Vec::new();
        for b in xml.encode_utf16() {
            ham.extend_from_slice(&b.to_le_bytes());
        }
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(&ham).unwrap();
        let p = bayttan_oku(&gz.finish().unwrap()).unwrap();
        assert_eq!(p.okul_adi, "MERYEM ALBAYRAK TİCARET MESLEK LİSESİ");
        assert_eq!(p.gunler, vec!["Pazartesi", "Salı"]);
        assert_eq!(p.tanimli_dersler.len(), 1);
        assert_eq!(p.tanimli_dersler[0].yerlesim, Some(vec![Blok { gun: 0, saat: 0 }]));
        assert!(!p.ogretmen(1).unwrap().kosul.al(1, 1));
    }
}
