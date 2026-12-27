//! PDF çıktısı: her varlık bir A4 sayfası, yazı tipi belgeye gömülür.

use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect};
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, TextDirection};
use krilla::Document;

use super::olcu::{self, SATIR};
use super::*;

const MM: f32 = 72.0 / 25.4;
const EN: f32 = 210.0 * MM;
const BOY: f32 = 297.0 * MM;
const KENAR: f32 = 14.0 * MM;
const SAAT_EN: f32 = 16.0 * MM;
const BASLIK_BOY: f32 = 7.0 * MM;
const EN_YUKSEK_SATIR: f32 = 21.0 * MM;

#[derive(Clone, Copy)]
enum Hiza {
    Sol,
    Orta,
    Sag,
}

struct Cizici<'a, 'b> {
    yuzey: &'a mut Surface<'b>,
    normal: Font,
    kalin: Font,
}

fn renk(gri: u8) -> rgb::Color {
    rgb::Color::new(gri, gri, gri)
}

impl Cizici<'_, '_> {
    /// `y` satırın üst kenarıdır.
    fn metin(&mut self, x: f32, y: f32, pt: f32, kalin: bool, hiza: Hiza, metin: &str) {
        if metin.is_empty() {
            return;
        }
        let en = olcu::genislik(metin, pt, kalin);
        let x = match hiza {
            Hiza::Sol => x,
            Hiza::Orta => x - en / 2.0,
            Hiza::Sag => x - en,
        };
        let font = if kalin { self.kalin.clone() } else { self.normal.clone() };
        self.yuzey.set_stroke(None);
        self.yuzey.set_fill(Some(Fill { paint: renk(0).into(), ..Default::default() }));
        self.yuzey.draw_text(Point::from_xy(x, y + pt * 0.95), font, pt, metin, false, TextDirection::LeftToRight);
    }

    /// Alanın genişliğine sığdırılmış, bölünmüş paragraf; bittiği `y` değerini döndürür.
    fn paragraf(&mut self, x: f32, y: f32, en: f32, pt: f32, kalin: bool, hiza: Hiza, metin: &str) -> f32 {
        let satirlar = olcu::satirlara_bol(metin, pt, kalin, en);
        let x = match hiza {
            Hiza::Sol => x,
            Hiza::Orta => x + en / 2.0,
            Hiza::Sag => x + en,
        };
        for (i, s) in satirlar.iter().enumerate() {
            self.metin(x, y + i as f32 * pt * SATIR, pt, kalin, hiza, s);
        }
        y + satirlar.len() as f32 * pt * SATIR
    }

    fn dikdortgen(&mut self, x: f32, y: f32, en: f32, boy: f32, dolgu: Option<u8>) {
        let Some(r) = Rect::from_xywh(x, y, en, boy) else { return };
        let mut yol = PathBuilder::new();
        yol.push_rect(r);
        let Some(yol) = yol.finish() else { return };
        self.yuzey.set_fill(dolgu.map(|g| Fill { paint: renk(g).into(), ..Default::default() }));
        self.yuzey.set_stroke(Some(Stroke { paint: renk(0).into(), width: 0.6, ..Default::default() }));
        self.yuzey.draw_path(&yol);
    }

    fn kesik_cizgi(&mut self, x1: f32, x2: f32, y: f32) {
        let mut yol = PathBuilder::new();
        yol.move_to(x1, y);
        yol.line_to(x2, y);
        let Some(yol) = yol.finish() else { return };
        self.yuzey.set_fill(None);
        self.yuzey.set_stroke(Some(Stroke {
            paint: renk(120).into(),
            width: 0.4,
            dash: Some(StrokeDash { array: vec![2.0, 2.0], offset: 0.0 }),
            ..Default::default()
        }));
        self.yuzey.draw_path(&yol);
    }

    fn sayfa(&mut self, s: &Sayfa, eksen: &Eksen) {
        let en = EN - 2.0 * KENAR;
        let mut y = KENAR;
        for satir in &s.ust_baslik {
            y = self.paragraf(KENAR, y, en, 11.5, true, Hiza::Orta, satir) + 2.0;
        }
        y += 4.0 * MM;
        match &s.kimlik {
            Kimlik::Ogretmen(ad) => {
                for (etiket, deger) in [("Sayı", SAYI_NOKTALARI), ("Adı Soyadı", ad)] {
                    self.metin(KENAR, y, 10.5, false, Hiza::Sol, etiket);
                    y = self.paragraf(KENAR + 24.0 * MM, y, en - 24.0 * MM, 10.5, false, Hiza::Sol, &format!(": {deger}")) + 2.0;
                }
            }
            Kimlik::Baslik(b) => y = self.paragraf(KENAR, y, en, 15.0, true, Hiza::Orta, b),
        }
        y += 4.0 * MM;

        // Çizelgenin altındaki özet, tebliğ metni ve imza için ayrılan yer
        let alt = if s.teblig.is_some() { 52.0 * MM } else { 28.0 * MM };
        let kalan = BOY - KENAR - alt - y - BASLIK_BOY;
        let boylar = olcu::satir_boylari(&s.cizelge, eksen.saatler.len(), kalan, EN_YUKSEK_SATIR);
        y = self.cizelge(s, eksen, y, &boylar);

        self.metin(EN - KENAR, y + 1.5 * MM, 9.0, false, Hiza::Sag, &s.ozet);
        y += 9.0 * MM;
        if let Some(t) = &s.teblig {
            y = self.paragraf(KENAR, y, en, 10.5, false, Hiza::Sol, t) + 5.0 * MM;
            self.metin(KENAR, y, 10.5, false, Hiza::Sol, TARIH_NOKTALARI);
            self.metin(KENAR, y + 5.5 * MM, 10.5, false, Hiza::Sol, ASLINI_ALDIM);
        }
        let imza_en = 60.0 * MM;
        let imza_y = y + if s.teblig.is_some() { 9.0 * MM } else { 5.0 * MM };
        let imza_y = self.paragraf(EN - KENAR - imza_en, imza_y, imza_en, 10.5, false, Hiza::Orta, &s.mudur);
        self.metin(EN - KENAR - imza_en / 2.0, imza_y + 1.0, 10.5, false, Hiza::Orta, OKUL_MUDURU);
    }

    fn cizelge(&mut self, s: &Sayfa, eksen: &Eksen, ust: f32, boylar: &[f32]) -> f32 {
        let gun_en = (EN - 2.0 * KENAR - SAAT_EN) / eksen.gunler.len() as f32;
        let pay = 2.5;
        self.dikdortgen(KENAR, ust, SAAT_EN, BASLIK_BOY, Some(242));
        for (g, gun) in eksen.gunler.iter().enumerate() {
            let x = KENAR + SAAT_EN + g as f32 * gun_en;
            self.dikdortgen(x, ust, gun_en, BASLIK_BOY, Some(242));
            let (pt, satirlar) = olcu::sigdir(gun, true, gun_en - 2.0 * pay, 12.5, 10.5, 5.0);
            let satir = satirlar.first().map(String::as_str).unwrap_or_default();
            self.metin(x + gun_en / 2.0, ust + (BASLIK_BOY - pt * SATIR) / 2.0, pt, true, Hiza::Orta, satir);
        }
        let mut y = ust + BASLIK_BOY;
        for (i, (saat, &satir_boy)) in eksen.saatler.iter().zip(boylar).enumerate() {
            self.dikdortgen(KENAR, y, SAAT_EN, satir_boy, Some(242));
            let (pt, satirlar) = olcu::sigdir(saat, false, SAAT_EN - 2.0 * pay, satir_boy - 13.0, 8.0, 4.5);
            let toplam = 10.0 * SATIR + satirlar.len() as f32 * pt * SATIR;
            let mut sy = y + (satir_boy - toplam) / 2.0;
            self.metin(KENAR + SAAT_EN / 2.0, sy, 10.0, true, Hiza::Orta, &(i + 1).to_string());
            sy += 10.0 * SATIR;
            for satir in &satirlar {
                self.metin(KENAR + SAAT_EN / 2.0, sy, pt, false, Hiza::Orta, satir);
                sy += pt * SATIR;
            }
            for g in 0..eksen.gunler.len() {
                let x = KENAR + SAAT_EN + g as f32 * gun_en;
                self.dikdortgen(x, y, gun_en, satir_boy, None);
                let kayitlar = &s.cizelge[g][i];
                let boy = satir_boy / kayitlar.len().max(1) as f32;
                for (n, k) in kayitlar.iter().enumerate() {
                    let ky = y + n as f32 * boy;
                    if n > 0 {
                        self.kesik_cizgi(x, x + gun_en, ky);
                    }
                    self.kayit(k, x + pay, ky + 1.5, gun_en - 2.0 * pay, boy - 3.0, kayitlar.len() > 1);
                }
            }
            y += satir_boy;
        }
        y
    }

    fn kayit(&mut self, k: &HucreKaydi, x: f32, y: f32, en: f32, boy: f32, coklu: bool) {
        let d = olcu::kayit_duzeni(k, en, boy, coklu);
        let kenar = d.kucuk * SATIR;
        self.metin(x, y, d.kucuk, false, Hiza::Sol, &d.ust);
        self.metin(x, y + boy - kenar, d.kucuk, false, Hiza::Sol, &d.alt_sol);
        self.metin(x + en, y + boy - kenar, d.kucuk, false, Hiza::Sag, &d.alt_sag);
        let ust = if d.ust.is_empty() { 0.0 } else { kenar };
        let alt = if d.alt_sol.is_empty() && d.alt_sag.is_empty() { 0.0 } else { kenar };
        let toplam = d.orta.len() as f32 * d.orta_pt * SATIR;
        // Sığıyorsa hücrenin tam ortasına, sığmıyorsa köşe yazılarının arasına
        let ortalanmis = (boy - toplam) / 2.0;
        let ilk = ortalanmis.min(boy - alt - toplam).max(ust);
        for (i, satir) in d.orta.iter().enumerate() {
            self.metin(x + en / 2.0, y + ilk + i as f32 * d.orta_pt * SATIR, d.orta_pt, true, Hiza::Orta, satir);
        }
    }
}

pub(super) fn uret(sayfalar: &[Sayfa], eksen: &Eksen, baslik: &str) -> Result<Vec<u8>, String> {
    let normal = Font::new(olcu::NORMAL.into(), 0).ok_or("Yazı tipi okunamadı.")?;
    let kalin = Font::new(olcu::KALIN.into(), 0).ok_or("Yazı tipi okunamadı.")?;
    let mut belge = Document::new();
    belge.set_metadata(Metadata::new().title(baslik.to_string()).language("tr".to_string()));
    for s in sayfalar {
        let mut sayfa = belge.start_page_with(PageSettings::from_wh(EN, BOY).ok_or("Sayfa boyutu geçersiz.")?);
        let mut yuzey = sayfa.surface();
        Cizici { yuzey: &mut yuzey, normal: normal.clone(), kalin: kalin.clone() }.sayfa(s, eksen);
        yuzey.finish();
        sayfa.finish();
    }
    belge.finish().map_err(|e| format!("PDF oluşturulamadı: {e:?}"))
}
