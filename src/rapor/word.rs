//! Word (.docx) çıktısı: her varlık bir A4 sayfası, düzenlenebilir tablo.
//!
//! Belge, zip içindeki birkaç XML dosyasından oluşur ve doğrudan yazılır.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use super::olcu::{self, SATIR};
use super::*;

pub(super) const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// Uzunluklar "twip" birimindedir (1/20 punto).
const MM: f32 = 1440.0 / 25.4;
const KENAR: f32 = 13.0 * MM;
const TABLO_EN: f32 = 210.0 * MM - 2.0 * KENAR;
const SAAT_EN: f32 = 16.0 * MM;
const HUCRE_PAYI: f32 = 40.0;
const EN_YUKSEK_SATIR: f32 = 20.0 * MM;

const TURLER: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#;

const ILISKILER: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

const BELGE_ILISKILERI: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;

fn stiller() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial"/><w:sz w:val="21"/><w:szCs w:val="21"/><w:lang w:val="tr-TR"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style></w:styles>"#
    )
}

fn kacis(s: &str) -> String {
    let mut x = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => x.push_str("&amp;"),
            '<' => x.push_str("&lt;"),
            '>' => x.push_str("&gt;"),
            // XML 1.0'da yer alamayan denetim karakterleri
            c if c.is_control() && c != '\t' && c != '\n' => {}
            '\u{FFFE}' | '\u{FFFF}' => {}
            c => x.push(c),
        }
    }
    x
}

fn metin(m: &str, pt: f32, kalin: bool) -> String {
    // Yarım puntoluk birim; yukarı yuvarlanırsa hücreden taşabilir.
    let yarim = (pt * 2.0 + 0.01).floor() as u32;
    let b = if kalin { "<w:b/>" } else { "" };
    format!(
        "<w:r><w:rPr>{b}<w:sz w:val=\"{yarim}\"/><w:szCs w:val=\"{yarim}\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
        kacis(m)
    )
}

/// `ozellik`: şemadaki sırayla `w:pPr` içeriği (hizadan önce gelenler).
fn paragraf(ozellik: &str, hiza: &str, icerik: &str) -> String {
    format!("<w:p><w:pPr>{ozellik}<w:jc w:val=\"{hiza}\"/></w:pPr>{icerik}</w:p>")
}

fn aralik(once: f32, sonra: f32) -> String {
    format!("<w:spacing w:before=\"{}\" w:after=\"{}\"/>", (once * MM) as u32, (sonra * MM) as u32)
}

fn hucre(en: f32, gri: bool, icerik: &str) -> String {
    let dolgu = if gri { "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F2F2F2\"/>" } else { "" };
    format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/>{dolgu}<w:vAlign w:val=\"center\"/></w:tcPr>{icerik}</w:tc>",
        en as u32
    )
}

/// Satır yüksekliği kesindir; içeriğe göre büyüyüp sayfayı taşırmaz.
fn satir(boy: f32, hucreler: &str) -> String {
    format!(
        "<w:tr><w:trPr><w:cantSplit/><w:trHeight w:val=\"{}\" w:hRule=\"exact\"/></w:trPr>{hucreler}</w:tr>",
        boy as u32
    )
}

fn cizelge(x: &mut String, s: &Sayfa, eksen: &Eksen, boylar: &[f32]) {
    let gun_en = ((TABLO_EN - SAAT_EN) / eksen.gunler.len() as f32).floor();
    x.push_str(&format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"{}\" w:type=\"dxa\"/><w:jc w:val=\"center\"/><w:tblBorders>",
        (SAAT_EN.floor() + gun_en * eksen.gunler.len() as f32) as u32
    ));
    for k in ["top", "left", "bottom", "right", "insideH", "insideV"] {
        x.push_str(&format!("<w:{k} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>"));
    }
    x.push_str(&format!(
        "</w:tblBorders><w:tblLayout w:type=\"fixed\"/><w:tblCellMar><w:left w:w=\"{HUCRE_PAYI}\" w:type=\"dxa\"/><w:right w:w=\"{HUCRE_PAYI}\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w=\"{}\"/>",
        SAAT_EN as u32
    ));
    for _ in eksen.gunler {
        x.push_str(&format!("<w:gridCol w:w=\"{}\"/>", gun_en as u32));
    }
    x.push_str("</w:tblGrid>");

    // Arial ölçüm yazı tipinden biraz geniş olduğu için %8 pay bırakılır.
    let ic_en = (gun_en - 2.0 * HUCRE_PAYI) / 20.0 / 1.08;
    let mut h = hucre(SAAT_EN, true, "<w:p/>");
    for gun in eksen.gunler {
        let (pt, _) = olcu::sigdir(gun, true, ic_en, 13.0, 10.5, 5.0);
        h.push_str(&hucre(gun_en, true, &paragraf("", "center", &metin(gun, pt, true))));
    }
    x.push_str(&satir(7.0 * MM, &h));

    for (i, (saat, &satir_boy)) in eksen.saatler.iter().zip(boylar).enumerate() {
        let (pt, _) =
            olcu::sigdir(saat, false, (SAAT_EN - 2.0 * HUCRE_PAYI) / 20.0 / 1.08, satir_boy / 20.0 - 14.0, 8.0, 4.5);
        let mut saat_ic = paragraf("", "center", &metin(&(i + 1).to_string(), 10.0, true));
        if !saat.is_empty() {
            saat_ic.push_str(&paragraf("", "center", &metin(saat, pt, false)));
        }
        let mut h = hucre(SAAT_EN, true, &saat_ic);
        for g in 0..eksen.gunler.len() {
            let kayitlar = &s.cizelge[g][i];
            let boy = satir_boy / 20.0 / kayitlar.len().max(1) as f32 - 3.0;
            let mut ic = String::new();
            for (n, k) in kayitlar.iter().enumerate() {
                kayit(&mut ic, k, ic_en, boy, kayitlar.len() > 1, n > 0, gun_en - 2.0 * HUCRE_PAYI);
            }
            h.push_str(&hucre(gun_en, false, if ic.is_empty() { "<w:p/>" } else { &ic }));
        }
        x.push_str(&satir(satir_boy, &h));
    }
    x.push_str("</w:tbl>");
}

fn kayit(x: &mut String, k: &HucreKaydi, en: f32, boy: f32, coklu: bool, ayrac: bool, sag_sekme: f32) {
    // Word satırları ölçülenden biraz yüksektir.
    let d = olcu::kayit_duzeni(k, en, boy * 0.94, coklu);
    let mut cizgi = if ayrac {
        "<w:pBdr><w:top w:val=\"dashed\" w:sz=\"4\" w:space=\"0\" w:color=\"808080\"/></w:pBdr>"
    } else {
        ""
    };
    if !d.ust.is_empty() {
        x.push_str(&paragraf(std::mem::take(&mut cizgi), "left", &metin(&d.ust, d.kucuk, false)));
    }
    for satir in &d.orta {
        x.push_str(&paragraf(std::mem::take(&mut cizgi), "center", &metin(satir, d.orta_pt, true)));
    }
    if !d.alt_sol.is_empty() || !d.alt_sag.is_empty() {
        let sekme = format!("{cizgi}<w:tabs><w:tab w:val=\"right\" w:pos=\"{}\"/></w:tabs>", sag_sekme as u32);
        let mut ic = metin(&d.alt_sol, d.kucuk, false);
        if !d.alt_sag.is_empty() {
            ic.push_str("<w:r><w:tab/></w:r>");
            ic.push_str(&metin(&d.alt_sag, d.kucuk, false));
        }
        x.push_str(&paragraf(&sekme, "left", &ic));
    }
}

fn sayfa_yaz(x: &mut String, s: &Sayfa, eksen: &Eksen, ilk: bool) {
    let yeni_sayfa = if ilk { "" } else { "<w:pageBreakBefore/>" };
    x.push_str(&paragraf(yeni_sayfa, "center", &metin(&s.ust_baslik[0], 11.5, true)));
    x.push_str(&paragraf(&aralik(0.5, 4.0), "center", &metin(&s.ust_baslik[1], 11.5, true)));
    match &s.kimlik {
        Kimlik::Ogretmen(ad) => {
            for (etiket, deger, sonra) in [("Sayı", SAYI_NOKTALARI, 0.5), ("Adı Soyadı", ad.as_str(), 4.0)] {
                let ozellik = format!("<w:tabs><w:tab w:val=\"left\" w:pos=\"1360\"/></w:tabs>{}", aralik(0.0, sonra));
                let ic = format!("{}<w:r><w:tab/></w:r>{}", metin(etiket, 10.5, false), metin(&format!(": {deger}"), 10.5, false));
                x.push_str(&paragraf(&ozellik, "left", &ic));
            }
        }
        Kimlik::Baslik(b) => x.push_str(&paragraf(&aralik(1.0, 4.0), "center", &metin(b, 15.0, true))),
    }

    // Başlıkların, özetin, tebliğ metninin ve imzanın kapladığı yükseklik.
    // Uzun okul adları birden çok satıra bölünebilir.
    let en = TABLO_EN / 20.0 / 1.08;
    let ek = |m: &str, pt: f32| (olcu::satirlara_bol(m, pt, true, en).len().max(1) - 1) as f32 * pt * SATIR * 20.0;
    let mut diger = if s.teblig.is_some() { 92.0 } else { 62.0 } * MM;
    diger += s.ust_baslik.iter().map(|b| ek(b, 11.5)).sum::<f32>();
    if let Kimlik::Baslik(b) = &s.kimlik {
        diger += ek(b, 15.0);
    }
    let kalan = 297.0 * MM - 2.0 * KENAR - diger - 7.0 * MM;
    let mut boylar = olcu::satir_boylari(&s.cizelge, eksen.saatler.len(), kalan / 20.0, EN_YUKSEK_SATIR / 20.0);
    boylar.iter_mut().for_each(|b| *b = (*b * 20.0).floor());
    cizelge(x, s, eksen, &boylar);

    x.push_str(&paragraf(&aralik(1.0, 3.0), "right", &metin(&s.ozet, 9.0, false)));
    if let Some(t) = &s.teblig {
        x.push_str(&paragraf(&aralik(0.0, 4.0), "left", &metin(t, 10.5, false)));
        x.push_str(&paragraf(&aralik(0.0, 1.0), "left", &metin(TARIH_NOKTALARI, 10.5, false)));
        x.push_str(&paragraf("", "left", &metin(ASLINI_ALDIM, 10.5, false)));
    }
    let sag_blok = format!("<w:ind w:left=\"{}\"/>", (TABLO_EN - 60.0 * MM) as u32);
    x.push_str(&paragraf(&format!("{}{sag_blok}", aralik(5.0, 0.0)), "center", &metin(&s.mudur, 10.5, false)));
    x.push_str(&paragraf(&sag_blok, "center", &metin(OKUL_MUDURU, 10.5, false)));
}

pub(super) fn uret(sayfalar: &[Sayfa], eksen: &Eksen) -> Result<Vec<u8>, String> {
    let mut x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"{W}\"><w:body>");
    for (i, s) in sayfalar.iter().enumerate() {
        sayfa_yaz(&mut x, s, eksen, i == 0);
    }
    let k = KENAR as u32;
    x.push_str(&format!(
        "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"{k}\" w:right=\"{k}\" w:bottom=\"{k}\" w:left=\"{k}\" w:header=\"0\" w:footer=\"0\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    ));

    let stiller = stiller();
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    for (ad, icerik) in [
        ("[Content_Types].xml", TURLER),
        ("_rels/.rels", ILISKILER),
        ("word/document.xml", &x),
        ("word/_rels/document.xml.rels", BELGE_ILISKILERI),
        ("word/styles.xml", &stiller),
    ] {
        z.start_file(ad, SimpleFileOptions::default())
            .map_err(|e| e.to_string())
            .and_then(|_| z.write_all(icerik.as_bytes()).map_err(|e| e.to_string()))
            .map_err(|e| format!("Word dosyası oluşturulamadı: {e}"))?;
    }
    z.finish().map(Cursor::into_inner).map_err(|e| format!("Word dosyası oluşturulamadı: {e}"))
}
