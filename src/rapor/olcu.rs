//! Metin ölçümü ve hücreye sığdırma. PDF'te doğrudan, Word ve Excel'de yazı
//! boyutunu seçmek için kullanılır. Birim: punto (1/72 inç).

use std::sync::OnceLock;

pub(super) const NORMAL: &[u8] = include_bytes!("../../yazitipi/Roboto-Regular.ttf");
pub(super) const KALIN: &[u8] = include_bytes!("../../yazitipi/Roboto-Bold.ttf");

/// Satır yüksekliğinin yazı boyutuna oranı.
pub(super) const SATIR: f32 = 1.17;

fn yuz(kalin: bool) -> &'static ttf_parser::Face<'static> {
    static YUZLER: OnceLock<[ttf_parser::Face<'static>; 2]> = OnceLock::new();
    let y = YUZLER.get_or_init(|| [NORMAL, KALIN].map(|b| ttf_parser::Face::parse(b, 0).expect("gömülü yazı tipi")));
    &y[kalin as usize]
}

/// Metnin tek satırdaki genişliği.
pub(super) fn genislik(metin: &str, pt: f32, kalin: bool) -> f32 {
    let y = yuz(kalin);
    let toplam: u32 = metin
        .chars()
        .map(|c| y.glyph_index(c).and_then(|g| y.glyph_hor_advance(g)).unwrap_or(y.units_per_em() / 2) as u32)
        .sum();
    toplam as f32 * pt / y.units_per_em() as f32
}

/// Metni sözcüklerden böler; tek başına sığmayan sözcük harften bölünür.
pub(super) fn satirlara_bol(metin: &str, pt: f32, kalin: bool, en: f32) -> Vec<String> {
    let mut satirlar: Vec<String> = Vec::new();
    let mut satir = String::new();
    for sozcuk in metin.split_whitespace() {
        let aday = if satir.is_empty() { sozcuk.to_string() } else { format!("{satir} {sozcuk}") };
        if genislik(&aday, pt, kalin) <= en {
            satir = aday;
            continue;
        }
        if !satir.is_empty() {
            satirlar.push(std::mem::take(&mut satir));
        }
        for c in sozcuk.chars() {
            satir.push(c);
            if satir.chars().count() > 1 && genislik(&satir, pt, kalin) > en {
                satir.pop();
                satirlar.push(std::mem::replace(&mut satir, c.to_string()));
            }
        }
    }
    if !satir.is_empty() {
        satirlar.push(satir);
    }
    satirlar
}

/// Metnin `en × boy` alana sığdığı en büyük yazı boyutu ve satırları.
/// En küçük boyutta da sığmazsa fazla satırlar "…" ile kesilir.
pub(super) fn sigdir(metin: &str, kalin: bool, en: f32, boy: f32, en_buyuk: f32, en_kucuk: f32) -> (f32, Vec<String>) {
    let mut pt = en_buyuk;
    loop {
        let mut satirlar = satirlara_bol(metin, pt, kalin, en);
        // Sözcük ortadan bölünmesin diye önce yazı küçültülür.
        let sozcukler_sigar = metin.split_whitespace().all(|s| genislik(s, pt, kalin) <= en);
        let yukseklik = satirlar.len() as f32 * pt * SATIR;
        if sozcukler_sigar && yukseklik <= boy {
            return (pt, satirlar);
        }
        if pt <= en_kucuk {
            let sigan = ((boy / (pt * SATIR)) as usize).max(1);
            if satirlar.len() > sigan {
                satirlar.truncate(sigan);
                let son = satirlar.pop().unwrap_or_default();
                satirlar.push(kisalt(&format!("{son}…"), pt, kalin, en));
            }
            return (pt, satirlar);
        }
        pt = (pt - 0.5).max(en_kucuk);
    }
}

/// Tek satırı `en` genişliğine sığana kadar sondan kısaltır.
pub(super) fn kisalt(metin: &str, pt: f32, kalin: bool, en: f32) -> String {
    if genislik(metin, pt, kalin) <= en {
        return metin.to_string();
    }
    let mut govde: String = metin.trim_end_matches('…').to_string();
    while govde.pop().is_some() {
        let aday = format!("{}…", govde.trim_end());
        if genislik(&aday, pt, kalin) <= en {
            return aday;
        }
    }
    String::new()
}

/// Çizelge satırlarının yükseklikleri. Toplam `kalan` yüksekliği aşmaz; aynı
/// saatte birden çok kaydı (grup dersleri) olan satırlar daha yüksek olur.
pub(super) fn satir_boylari(c: &super::Cizelge, saat_sayisi: usize, kalan: f32, en_yuksek: f32) -> Vec<f32> {
    /// Bir kaydın üç satırının rahat okunduğu yükseklik.
    const RAHAT: f32 = 26.0;
    let kayit = |s: usize| c.iter().map(|g| g[s].len()).max().unwrap_or(0).max(1) as f32;
    let esit = (kalan / saat_sayisi as f32).min(en_yuksek);
    let boylar: Vec<f32> = (0..saat_sayisi).map(|s| esit.max(kayit(s) * RAHAT)).collect();
    if boylar.iter().sum::<f32>() <= kalan {
        return boylar;
    }
    let agirlik = |s: usize| 1.0 + 0.8 * (kayit(s) - 1.0);
    let toplam: f32 = (0..saat_sayisi).map(agirlik).sum();
    (0..saat_sayisi).map(|s| kalan * agirlik(s) / toplam).collect()
}

/// Bir çizelge kaydının hücredeki yazı boyutları ve hazır satırları.
pub(super) struct KayitDuzeni {
    pub kucuk: f32,
    pub ust: String,
    pub orta_pt: f32,
    pub orta: Vec<String>,
    pub alt_sol: String,
    pub alt_sag: String,
}

/// Kaydı `en × boy` alana yerleştirir: üstte ve altta küçük, ortada kalın yazı.
pub(super) fn kayit_duzeni(k: &super::HucreKaydi, en: f32, boy: f32, coklu: bool) -> KayitDuzeni {
    let kucuk_en_buyuk = if coklu { 6.5 } else { 7.5 };
    let ust_var = !k.sol_ust.is_empty();
    let alt_var = !k.sol_alt.is_empty() || !k.sag_alt.is_empty();
    // Üç satıra yer yoksa bilgiler üst üste binmesin diye tek metinde toplanır.
    if (1 + ust_var as u8 + alt_var as u8) as f32 * 4.5 * SATIR > boy + 0.01 {
        let hepsi: Vec<&str> =
            [&k.sol_ust, &k.orta, &k.sol_alt, &k.sag_alt].into_iter().map(String::as_str).filter(|m| !m.is_empty()).collect();
        let (orta_pt, orta) = sigdir(&hepsi.join(" · "), true, en, boy, 7.0, 4.0);
        let bos = String::new;
        return KayitDuzeni { kucuk: 4.5, ust: bos(), orta_pt, orta, alt_sol: bos(), alt_sag: bos() };
    }
    let bosluk = if k.sol_alt.is_empty() || k.sag_alt.is_empty() { 0.0 } else { 4.0 };

    // Küçük yazılar tek satırdır: önce küçülür, yetmezse kısaltılır.
    let mut kucuk = f32::min(kucuk_en_buyuk, boy / (4.0 * SATIR)).max(4.5);
    let alt_en = |pt: f32| genislik(&k.sol_alt, pt, false) + genislik(&k.sag_alt, pt, false) + bosluk;
    while kucuk > 5.0 && (genislik(&k.sol_ust, kucuk, false) > en || alt_en(kucuk) > en) {
        kucuk -= 0.25;
    }
    let (mut alt_sol, mut alt_sag) = (k.sol_alt.clone(), k.sag_alt.clone());
    if alt_en(kucuk) > en {
        let sag_en = genislik(&alt_sag, kucuk, false).min((en - bosluk) / 2.0);
        alt_sag = kisalt(&alt_sag, kucuk, false, sag_en + 0.01);
        alt_sol = kisalt(&alt_sol, kucuk, false, en - bosluk - genislik(&alt_sag, kucuk, false));
    }
    let kenar = (ust_var as u8 + alt_var as u8) as f32 * kucuk * SATIR;
    let (orta_pt, orta) = sigdir(&k.orta, true, en, (boy - kenar).max(4.5 * SATIR), if coklu { 8.5 } else { 10.0 }, 4.5);
    KayitDuzeni { kucuk, ust: kisalt(&k.sol_ust, kucuk, false, en), orta_pt, orta, alt_sol, alt_sag }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn turkce_harfler_yazi_tipinde_var() {
        for kalin in [false, true] {
            for c in "çğıöşüÇĞİÖŞÜâîûÂÎÛ…–—’".chars() {
                assert!(yuz(kalin).glyph_index(c).is_some(), "{c}");
            }
        }
    }

    #[test]
    fn kalabalik_hucrelerde_yazilar_alana_sigar() {
        let k = super::super::HucreKaydi {
            sol_ust: "Seçmeli".into(),
            orta: "Elektrik-Elektronik Teknolojisi".into(),
            sol_alt: "MAGEY ACELIK".into(),
            sag_alt: "BİLLAB1".into(),
        };
        for boy in [6.0, 10.0, 15.7, 16.0, 20.0, 40.0] {
            let d = kayit_duzeni(&k, 60.0, boy, true);
            let kenar = (!d.ust.is_empty() as u8 + !d.alt_sol.is_empty() as u8) as f32 * d.kucuk * SATIR;
            assert!(kenar + d.orta.len() as f32 * d.orta_pt * SATIR <= boy + 0.05, "{boy}");
        }
        let kayitlar = |n: usize| vec![k.clone(); n];
        let c = vec![(0..12).map(|s| kayitlar(1 + s % 4)).collect::<Vec<_>>(); 5];
        let b = satir_boylari(&c, 12, 480.0, 60.0);
        assert!(b.iter().sum::<f32>() <= 480.1);
        assert!(b[3] / 4.0 >= 3.0 * 4.5 * SATIR * 0.9 && b[3] > b[0]);
    }

    #[test]
    fn sigdirilan_metin_alani_asmaz() {
        for metin in ["Matematik", "T.C. İnkılap Tarihi ve Atatürkçülük", "Afyonkarahisarlılaştıramadıklarımızdanmışsınızcasına", ""] {
            for (en, boy) in [(80.0, 30.0), (40.0, 14.0), (25.0, 8.0)] {
                let (pt, satirlar) = sigdir(metin, true, en, boy, 10.0, 4.5);
                assert!(satirlar.len() as f32 * pt * SATIR <= boy + 0.01, "{metin} {en}x{boy}");
                assert!(satirlar.iter().all(|s| genislik(s, pt, true) <= en + 0.01), "{metin} {en}x{boy}");
            }
        }
    }
}
