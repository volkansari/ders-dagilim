//! Dağıtım öncesi tutarlılık kontrolleri (özgün `KontrolForm`) ve tanımlı
//! ders analizi (özgün `TanimliDersAnaliz`).

use crate::model::*;

#[derive(Clone, Debug, Default)]
pub struct KontrolSonucu {
    pub mesajlar: Vec<String>,
    pub hatalar: Vec<String>,
}

impl KontrolSonucu {
    pub fn hata_var(&self) -> bool {
        !self.hatalar.is_empty()
    }
}

/// Bir tanımlı dersin olası yerleşim sayısını sayar (her bölüm ayrı gün,
/// eşit uzunluktaki bölümler gün sırasıyla). `sinir`e ulaşınca durur.
pub fn olasilik_sayisi(p: &DersProgrami, t: &TanimliDers, sinir: u64) -> u64 {
    let kosul = p.birlesik_kosul(t);
    let adaylar: Vec<Vec<Blok>> = t
        .bolumler
        .iter()
        .map(|&uz| {
            let mut v = Vec::new();
            for g in 0..kosul.gun_sayisi() {
                for s in 0..kosul.saat_sayisi() {
                    if kosul.blok_uygun_mu(g, s, uz as usize) {
                        v.push(Blok { gun: g as u8, saat: s as u8 });
                    }
                }
            }
            v
        })
        .collect();

    fn tara(t: &TanimliDers, adaylar: &[Vec<Blok>], secilen: &mut Vec<Blok>, sayac: &mut u64, sinir: u64) {
        if *sayac >= sinir {
            return;
        }
        let b = secilen.len();
        if b == adaylar.len() {
            *sayac += 1;
            return;
        }
        for aday in &adaylar[b] {
            let uygun = secilen.iter().enumerate().all(|(i, s)| {
                s.gun != aday.gun && !(t.bolumler[i] == t.bolumler[b] && s.gun > aday.gun)
            });
            if uygun {
                secilen.push(*aday);
                tara(t, adaylar, secilen, sayac, sinir);
                secilen.pop();
            }
        }
    }

    let mut sayac = 0;
    tara(t, &adaylar, &mut Vec::new(), &mut sayac, sinir);
    sayac
}

pub fn dagitim_oncesi_kontrol(p: &DersProgrami) -> KontrolSonucu {
    let mut k = KontrolSonucu::default();

    if p.tanimli_dersler.is_empty() {
        k.hatalar.push("Tanımlı ders yok.".into());
        return k;
    }

    k.mesajlar.push("Toplam saat ile uygun saat kontrol ediliyor...".into());
    for tur in [Tur::Ogretmen, Tur::Derslik] {
        for b in p.bilesenler(tur) {
            let gerekli = p.ders_saati_toplami(tur, b.id) as usize;
            let uygun = p.uygun_ders_saati(&b.kosul);
            if uygun < gerekli {
                k.hatalar.push(format!(
                    "{} ({}): uygun olduğu saat yetersiz ({} saat ders, {} uygun saat)",
                    b.adi,
                    tur.adi(),
                    gerekli,
                    uygun
                ));
            }
        }
    }
    for s in &p.siniflar {
        let uygun = p.uygun_ders_saati(&s.kosul);
        let tum = p.grup_ders_saati(s.id, TUM_SINIF) as usize;
        for g in &s.gruplar {
            let gerekli = if g.id == TUM_SINIF { tum } else { tum + p.grup_ders_saati(s.id, g.id) as usize };
            if uygun < gerekli {
                k.hatalar.push(format!(
                    "{} {} (Sınıf): uygun olduğu saat yetersiz ({} saat ders, {} uygun saat)",
                    s.adi, g.adi, gerekli, uygun
                ));
            }
        }
    }

    k.mesajlar.push("Tanımlı derslerin yerleşim olasılıkları kontrol ediliyor...".into());
    for t in &p.tanimli_dersler {
        if t.bolumler.len() > p.gun_sayisi() {
            k.hatalar.push(format!(
                "{}: bölüm sayısı ({}) haftalık gün sayısından fazla",
                p.aciklama(t),
                t.bolumler.len()
            ));
        } else if olasilik_sayisi(p, t, 1) == 0 {
            k.hatalar.push(format!("{}: tanımlı dersin yerleştirilmesi imkânsız", p.aciklama(t)));
        }
    }

    if k.hata_var() {
        k.mesajlar.push("Hatalar var! Dağıtım yapılamaz!".into());
    } else {
        k.mesajlar.push("Hata yok. Ders dağıtımı yapılabilir.".into());
    }
    k
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::kosul::Kosul;

    #[test]
    fn olasilik_sayimi() {
        let mut p = DersProgrami::yeni();
        p.genel_ayarlari_uygula(vec!["A".into(), "B".into()], vec!["1".into(), "2".into(), "3".into()]);
        let d = p.bilesen_ekle(Tur::Ders, "D", "D");
        let o = p.bilesen_ekle(Tur::Ogretmen, "O", "O");
        let s = p.bilesen_ekle(Tur::Sinif, "S", "S");
        let mut t = TanimliDers {
            id: 0,
            ders: d,
            sinif_gruplar: vec![SinifGrup { sinif: s, grup: TUM_SINIF }],
            ogretmenler: vec![o],
            derslikler: vec![],
            bolumler: vec![2],
            yerlesim: None,
        };
        // 2 gün × 2 başlangıç
        assert_eq!(olasilik_sayisi(&p, &t, 1000), 4);
        // 1+1: simetri kırma ile gün sırası sabit → 3 × 3
        t.bolumler = vec![1, 1];
        assert_eq!(olasilik_sayisi(&p, &t, 1000), 9);
        // 3 bölüm 2 güne sığmaz
        t.bolumler = vec![1, 1, 1];
        assert_eq!(olasilik_sayisi(&p, &t, 1000), 0);
        let _ = Kosul::tumu_uygun(1, 1);
    }
}
