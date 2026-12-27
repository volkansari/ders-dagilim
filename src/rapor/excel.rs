//! Excel (.xlsx) çıktısı: her varlık ayrı bir çalışma sayfası; her biri tek A4'e yazdırılır.

use std::collections::HashSet;

use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, Worksheet, XlsxError};

use super::olcu::{self, SATIR};
use super::*;

const YAZI_TIPI: &str = "Arial";
/// Gün sütunlarının toplam genişliği (karakter; A4 dikeyde yaklaşık %100 ölçek).
const GUNLER_EN: f64 = 82.0;
const SAAT_EN: f64 = 9.0;
/// Bir karakter genişliğinin yaklaşık punto karşılığı.
const KARAKTER: f64 = 5.25;

pub(super) fn uret(sayfalar: &[Sayfa], eksen: &Eksen) -> Result<Vec<u8>, String> {
    let mut kitap = Workbook::new();
    let mut adlar = HashSet::new();
    for s in sayfalar {
        let ws = kitap.add_worksheet();
        ws.set_name(sayfa_adi(&s.ad, &mut adlar))
            .and_then(|ws| sayfa_yaz(ws, s, eksen))
            .map_err(|e| format!("Excel dosyası oluşturulamadı: {e}"))?;
    }
    kitap.save_to_buffer().map_err(|e| format!("Excel dosyası oluşturulamadı: {e}"))
}

/// Excel kurallarına uyan, kitapta tek olan sayfa adı (en çok 31 karakter).
fn sayfa_adi(ad: &str, adlar: &mut HashSet<String>) -> String {
    let temiz: String = ad
        .chars()
        .map(|c| if "[]:*?/\\".contains(c) || c.is_control() { '-' } else { c })
        .collect::<String>()
        .trim_matches(|c: char| c == '\'' || c.is_whitespace())
        .to_string();
    let temiz = if temiz.is_empty() { "Program".to_string() } else { temiz };
    let mut n = 1;
    loop {
        let ek = if n == 1 { String::new() } else { format!(" ({n})") };
        // Sınır UTF-16 birimiyledir.
        let mut govde = String::new();
        let mut uzunluk = ek.len();
        for c in temiz.chars() {
            uzunluk += c.len_utf16();
            if uzunluk > 31 {
                break;
            }
            govde.push(c);
        }
        let aday = format!("{}{ek}", govde.trim_end_matches(|c: char| c == '\'' || c.is_whitespace()));
        if adlar.insert(aday.to_lowercase()) {
            return aday;
        }
        n += 1;
    }
}

fn yazi(pt: f32) -> Format {
    Format::new().set_font_name(YAZI_TIPI).set_font_size(pt)
}

fn sayfa_yaz<'a>(ws: &'a mut Worksheet, s: &Sayfa, eksen: &Eksen) -> Result<&'a mut Worksheet, XlsxError> {
    let son = eksen.gunler.len() as u16;
    let gun_en = (GUNLER_EN / son as f64).clamp(9.0, 40.0);
    ws.set_column_width(0, SAAT_EN)?;
    for g in 1..=son {
        ws.set_column_width(g, gun_en)?;
    }
    ws.set_paper_size(9).set_portrait().set_print_fit_to_pages(1, 1).set_print_center_horizontally(true);
    ws.set_margins(0.5, 0.5, 0.5, 0.5, 0.2, 0.2);

    let sar = |f: Format| f.set_text_wrap().set_align(FormatAlign::VerticalCenter);
    let orta = |pt: f32| sar(yazi(pt)).set_align(FormatAlign::Center);
    let sol = |pt: f32| sar(yazi(pt)).set_align(FormatAlign::Left);
    // Birleştirilmiş hücrelerde Excel yüksekliği kendisi ayarlamaz.
    let tum_en = ((SAAT_EN + gun_en * son as f64) * KARAKTER) as f32;
    let boy = |m: &str, pt: f32, en: f32, en_az: f32| {
        (olcu::satirlara_bol(m, pt * 1.08, true, en).len() as f32 * pt * 1.3 + 3.0).max(en_az)
    };
    let mut r = 0u32;
    for b in &s.ust_baslik {
        ws.merge_range(r, 0, r, son, b, &orta(11.5).set_bold())?;
        ws.set_row_height(r, boy(b, 11.5, tum_en, 18.0))?;
        r += 1;
    }
    r += 1;
    match &s.kimlik {
        Kimlik::Ogretmen(ad) => {
            for satir in [format!("Sayı: {SAYI_NOKTALARI}"), format!("Adı Soyadı: {ad}")] {
                ws.merge_range(r, 0, r, son, &satir, &sol(10.5))?;
                ws.set_row_height(r, 16)?;
                r += 1;
            }
        }
        Kimlik::Baslik(b) => {
            ws.merge_range(r, 0, r, son, b, &orta(15.0).set_bold())?;
            ws.set_row_height(r, boy(b, 15.0, tum_en, 24.0))?;
            r += 1;
        }
    }
    r += 1;

    let kutu = |f: Format| f.set_border(FormatBorder::Thin);
    let gri = |f: Format| f.set_background_color(Color::RGB(0xF2F2F2));
    let baslik = gri(kutu(orta(10.5).set_bold()));
    ws.write_blank(r, 0, &baslik)?;
    for (g, gun) in eksen.gunler.iter().enumerate() {
        ws.write_string_with_format(r, g as u16 + 1, gun, &baslik)?;
    }
    ws.set_row_height(r, 20)?;
    r += 1;

    let hucre = kutu(orta(9.5));
    let saat_yazi = gri(kutu(orta(8.0)));
    for (i, saat) in eksen.saatler.iter().enumerate() {
        let no = (i + 1).to_string();
        if saat.is_empty() {
            ws.write_string_with_format(r, 0, &no, &saat_yazi.clone().set_bold().set_font_size(10))?;
        } else {
            let alt = format!("\n{saat}");
            ws.write_rich_string_with_format(r, 0, &[(&yazi(10.0).set_bold(), &no), (&yazi(8.0), &alt)], &saat_yazi)?;
        }
        let mut en_yuksek = 54.0f32;
        for g in 0..eksen.gunler.len() {
            let kayitlar = &s.cizelge[g][i];
            let sutun = g as u16 + 1;
            en_yuksek = en_yuksek.max(hucre_yaz(ws, r, sutun, kayitlar, (gun_en * KARAKTER) as f32, &hucre)?);
        }
        ws.set_row_height(r, en_yuksek.min(400.0))?;
        r += 1;
    }

    ws.merge_range(r, 0, r, son, &s.ozet, &sar(yazi(9.0)).set_align(FormatAlign::Right))?;
    r += 2;
    if let Some(t) = &s.teblig {
        ws.merge_range(r, 0, r, son, t, &sol(10.5))?;
        ws.set_row_height(r, boy(t, 10.5, tum_en, 18.0))?;
        ws.merge_range(r + 1, 0, r + 1, son, TARIH_NOKTALARI, &sol(10.5))?;
        ws.merge_range(r + 2, 0, r + 2, son, ASLINI_ALDIM, &sol(10.5))?;
        r += 4;
    }
    for satir in [s.mudur.as_str(), OKUL_MUDURU] {
        ws.merge_range(r, son - 1, r, son, satir, &orta(10.5))?;
        ws.set_row_height(r, boy(satir, 10.5, (gun_en * 2.0 * KARAKTER) as f32, 15.0))?;
        r += 1;
    }
    Ok(ws)
}

/// Hücredeki kayıtları alt alta yazar ve gereken satır yüksekliğini döndürür.
fn hucre_yaz(
    ws: &mut Worksheet,
    r: u32,
    c: u16,
    kayitlar: &[HucreKaydi],
    en: f32,
    bicim: &Format,
) -> Result<f32, XlsxError> {
    let (orta_pt, kucuk_pt) = if kayitlar.len() > 1 { (8.5, 7.0) } else { (9.5, 7.5) };
    let kalin = yazi(orta_pt).set_bold();
    let kucuk = yazi(kucuk_pt);
    let mut parcalar: Vec<(bool, String)> = Vec::new();
    let mut boy = 6.0;
    for (i, k) in kayitlar.iter().enumerate() {
        let alt: Vec<&str> = [k.sol_alt.as_str(), k.sag_alt.as_str()].into_iter().filter(|m| !m.is_empty()).collect();
        let satirlar = [(false, k.sol_ust.clone()), (true, k.orta.clone()), (false, alt.join("  ·  "))];
        if i > 0 {
            parcalar.push((false, "\n- - - - -".into()));
            boy += kucuk_pt * SATIR;
        }
        for (kalin_mi, metin) in satirlar.into_iter().filter(|(_, m)| !m.is_empty()) {
            let pt = if kalin_mi { orta_pt } else { kucuk_pt };
            // Arial, ölçüm yazı tipinden biraz geniştir.
            boy += olcu::satirlara_bol(&metin, pt * 1.08, kalin_mi, en).len() as f32 * pt * 1.25;
            let ek = if parcalar.is_empty() { "" } else { "\n" };
            parcalar.push((kalin_mi, format!("{ek}{metin}")));
        }
    }
    match parcalar.as_slice() {
        [] => {
            ws.write_blank(r, c, bicim)?;
        }
        [(kalin_mi, metin)] => {
            let f = bicim.clone().set_font_size(if *kalin_mi { orta_pt } else { kucuk_pt });
            ws.write_string_with_format(r, c, metin, &if *kalin_mi { f.set_bold() } else { f })?;
        }
        _ => {
            let zengin: Vec<(&Format, &str)> =
                parcalar.iter().map(|(k, m)| (if *k { &kalin } else { &kucuk }, m.as_str())).collect();
            ws.write_rich_string_with_format(r, c, &zengin, bicim)?;
        }
    }
    Ok(boy)
}
