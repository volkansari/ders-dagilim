//! Deneme ve tanıtım amaçlı örnek okul verisi üretir.

use crate::model::*;

/// Basit, tekrarlanabilir rastgele sayı üreteci (harici bağımlılık gerektirmez).
struct Rastgele(u64);

impl Rastgele {
    fn sonraki(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn aralik(&mut self, n: usize) -> usize {
        (self.sonraki() % n as u64) as usize
    }
}

const ADLAR: &[&str] = &[
    "Volkan", "Mehmet", "Fatma", "Mustafa", "Emine", "Ahmet", "Hatice", "Ali", "Zeynep", "Hüseyin", "Elif", "Hasan",
    "Merve", "İbrahim", "Esra", "Murat", "Selin", "Burak", "Gül", "Kemal", "Derya", "Okan", "Şule", "Cem",
];
const SOYADLAR: &[&str] = &[
    "Sarı", "Kaya", "Demir", "Şahin", "Çelik", "Yıldız", "Yıldırım", "Öztürk", "Aydın", "Özdemir", "Arslan",
    "Doğan", "Kılıç", "Aslan", "Çetin", "Kara", "Koç", "Kurt", "Özkan", "Şimşek", "Polat", "Korkmaz", "Akar",
];

/// (ders adı, kısa ad, yerleşim şekli, derslik)
const MUFREDAT: &[(&str, &str, &str, Option<&str>)] = &[
    ("Türk Dili ve Edebiyatı", "TDE", "2+2+1", None),
    ("Matematik", "MAT", "2+2+2", None),
    ("Fizik", "FİZ", "2", Some("Fizik Lab.")),
    ("Kimya", "KİM", "2", Some("Kimya Lab.")),
    ("Biyoloji", "BİY", "2", Some("Biyoloji Lab.")),
    ("Tarih", "TAR", "2", None),
    ("Coğrafya", "COĞ", "2", None),
    ("İngilizce", "İNG", "2+2", None),
    ("Din Kültürü ve Ahlak Bilgisi", "DKAB", "1+1", None),
    ("Felsefe", "FEL", "2", None),
    ("Bilişim Teknolojileri", "BİT", "2", Some("BT Sınıfı")),
    ("Görsel Sanatlar", "GSN", "2", None),
];

/// `sinif_sayisi` sınıflık, haftada 35 saat dersi olan örnek bir lise üretir.
/// Beden Eğitimi kız / erkek gruplarına ayrı öğretmenlerle verilir.
pub fn ornek_program(sinif_sayisi: usize, tohum: u64) -> DersProgrami {
    let mut r = Rastgele(tohum.wrapping_add(0x9E3779B97F4A7C15));
    let mut p = DersProgrami::yeni();
    p.okul_adi = "ÖRNEK ANADOLU LİSESİ".into();
    p.okul_muduru = "Hasan YILMAZ".into();
    p.okul_mudur_yrd = "Ayşe KAYA".into();

    let gun = p.gun_sayisi();
    const KAPASITE: u32 = 22;

    // Dersler ve derslikler
    let mut ders_idleri = Vec::new();
    for (adi, kisa, _, _) in MUFREDAT {
        ders_idleri.push(p.bilesen_ekle(Tur::Ders, adi, kisa));
    }
    let beden = p.bilesen_ekle(Tur::Ders, "Beden Eğitimi", "BED");
    let mut derslik_id = std::collections::HashMap::new();
    for (_, _, _, d) in MUFREDAT {
        if let Some(d) = d {
            if !derslik_id.contains_key(d) {
                let kisa: String = d.chars().filter(|c| c.is_uppercase()).collect();
                derslik_id.insert(*d, p.bilesen_ekle(Tur::Derslik, d, &kisa));
            }
        }
    }

    // Öğretmen havuzu: ders anahtarı -> [(öğretmen id, yük)]
    let mut havuz: std::collections::HashMap<String, Vec<(Id, u32)>> = Default::default();
    let mut ogretmen_ver = |p: &mut DersProgrami, r: &mut Rastgele, anahtar: &str, saat: u32| -> Id {
        let liste = havuz.entry(anahtar.to_string()).or_default();
        if let Some(o) = liste.iter_mut().find(|(_, y)| *y + saat <= KAPASITE) {
            o.1 += saat;
            return o.0;
        }
        let ad = format!("{} {}", ADLAR[r.aralik(ADLAR.len())], SOYADLAR[r.aralik(SOYADLAR.len())].to_uppercase());
        let kisa: String = ad.split(' ').filter_map(|s| s.chars().next()).collect();
        let id = p.bilesen_ekle(Tur::Ogretmen, &ad, &format!("{kisa}{}", p.id_ogretmen_son + 1));
        // Öğretmenlerin yarısı bir gün izin (boş gün) istesin
        if r.aralik(2) == 0 {
            let izin = r.aralik(gun);
            let k = &mut p.ogretmenler.last_mut().unwrap().kosul;
            for s in 0..k.saat_sayisi() {
                k.ayarla(izin, s, false);
            }
        }
        liste.push((id, saat));
        id
    };

    for i in 0..sinif_sayisi {
        let seviye = 9 + (i / 4) % 4;
        let sube = (b'A' + (i % 4) as u8 + 4 * (i / 16) as u8) as char;
        let ad = format!("{seviye}-{sube}");
        let kisa = format!("{seviye}{sube}");
        let sid = p.bilesen_ekle(Tur::Sinif, &ad, &kisa);
        let kiz = p.grup_ekle(sid, "Kız", "K").unwrap();
        let erkek = p.grup_ekle(sid, "Erkek", "E").unwrap();

        for (j, (_, kisa_ders, sekil, derslik)) in MUFREDAT.iter().enumerate() {
            let bolumler = TanimliDers::bolumleri_coz(sekil).unwrap();
            let saat: u32 = bolumler.iter().map(|&b| b as u32).sum();
            let o = ogretmen_ver(&mut p, &mut r, kisa_ders, saat);
            p.tanimli_ders_ekle(TanimliDers {
                id: 0,
                ders: ders_idleri[j],
                sinif_gruplar: vec![SinifGrup { sinif: sid, grup: TUM_SINIF }],
                ogretmenler: vec![o],
                derslikler: derslik.map(|d| vec![derslik_id[d]]).unwrap_or_default(),
                bolumler,
                yerlesim: None,
            });
        }
        for (grup, anahtar) in [(kiz, "BED-K"), (erkek, "BED-E")] {
            let o = ogretmen_ver(&mut p, &mut r, anahtar, 2);
            p.tanimli_ders_ekle(TanimliDers {
                id: 0,
                ders: beden,
                sinif_gruplar: vec![SinifGrup { sinif: sid, grup }],
                ogretmenler: vec![o],
                derslikler: vec![],
                bolumler: vec![2],
                yerlesim: None,
            });
        }
    }
    p
}
