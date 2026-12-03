//! Gün × ders saati uygunluk tablosu (özgün koddaki `bool[,] kosul`).
//!
//! `true` = o gün/saatte ders konabilir, `false` = konamaz.

use std::fmt;

#[derive(Clone, PartialEq, Eq)]
pub struct Kosul {
    gun: usize,
    saat: usize,
    hucre: Vec<bool>,
}

impl fmt::Debug for Kosul {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Kosul({}x{} {})", self.gun, self.saat, self.kodla())
    }
}

impl Kosul {
    /// Tüm hücreleri `deger` olan yeni tablo.
    pub fn yeni(gun: usize, saat: usize, deger: bool) -> Self {
        Kosul { gun, saat, hucre: vec![deger; gun * saat] }
    }

    /// Tamamı uygun tablo.
    pub fn tumu_uygun(gun: usize, saat: usize) -> Self {
        Self::yeni(gun, saat, true)
    }

    pub fn gun_sayisi(&self) -> usize {
        self.gun
    }

    pub fn saat_sayisi(&self) -> usize {
        self.saat
    }

    #[inline]
    pub fn al(&self, gun: usize, saat: usize) -> bool {
        gun < self.gun && saat < self.saat && self.hucre[gun * self.saat + saat]
    }

    #[inline]
    pub fn ayarla(&mut self, gun: usize, saat: usize, deger: bool) {
        if gun < self.gun && saat < self.saat {
            self.hucre[gun * self.saat + saat] = deger;
        }
    }

    pub fn tersle(&mut self, gun: usize, saat: usize) {
        let d = self.al(gun, saat);
        self.ayarla(gun, saat, !d);
    }

    /// Bir günün tüm saatlerini, ilk hücrenin tersine çevirir
    /// (özgün arayüzde gün başlığına tıklama davranışı).
    pub fn gunu_tersle(&mut self, gun: usize) {
        let yeni = !self.al(gun, 0);
        for s in 0..self.saat {
            self.ayarla(gun, s, yeni);
        }
    }

    /// Bir saatin tüm günlerdeki değerini, ilk hücrenin tersine çevirir.
    pub fn saati_tersle(&mut self, saat: usize) {
        let yeni = !self.al(0, saat);
        for g in 0..self.gun {
            self.ayarla(g, saat, yeni);
        }
    }

    /// Mantıksal VE (özgün `diziBirlestir`). Boyut dışındaki hücreler uygun sayılır.
    pub fn ve(&self, diger: &Kosul) -> Kosul {
        let mut k = self.clone();
        for g in 0..self.gun {
            for s in 0..self.saat {
                let d = if g < diger.gun && s < diger.saat { diger.al(g, s) } else { true };
                k.ayarla(g, s, self.al(g, s) && d);
            }
        }
        k
    }

    /// Uygun hücre sayısı.
    pub fn uygun_sayisi(&self) -> usize {
        self.hucre.iter().filter(|&&b| b).count()
    }

    /// "1101..." biçiminde kodlar (gün öncelikli sıra; .dprg dosya biçimi).
    pub fn kodla(&self) -> String {
        self.hucre.iter().map(|&b| if b { '1' } else { '0' }).collect()
    }

    /// `kodla` çıktısını çözer. Uzunluk uyuşmazsa eksik hücreler uygun kabul edilir.
    pub fn kod_coz(kod: &str, gun: usize, saat: usize) -> Kosul {
        let mut k = Kosul::tumu_uygun(gun, saat);
        for (i, c) in kod.chars().take(gun * saat).enumerate() {
            k.hucre[i] = c == '1';
        }
        k
    }

    /// Boyut değiştirir; ortak bölge korunur, yeni hücreler uygun olur
    /// (özgün `GenelAyarlar.uygula` davranışı).
    pub fn yeniden_boyutlandir(&self, gun: usize, saat: usize) -> Kosul {
        let mut k = Kosul::tumu_uygun(gun, saat);
        for g in 0..gun.min(self.gun) {
            for s in 0..saat.min(self.saat) {
                k.ayarla(g, s, self.al(g, s));
            }
        }
        k
    }

    /// `[gun][saat]` sırasında `uzunluk` kadar ardışık hücrenin hepsi uygun mu?
    pub fn blok_uygun_mu(&self, gun: usize, saat: usize, uzunluk: usize) -> bool {
        saat + uzunluk <= self.saat && (0..uzunluk).all(|i| self.al(gun, saat + i))
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kodlama_gidis_donus() {
        let mut k = Kosul::tumu_uygun(5, 8);
        k.ayarla(0, 0, false);
        k.ayarla(4, 7, false);
        let kod = k.kodla();
        assert_eq!(kod.len(), 40);
        assert_eq!(Kosul::kod_coz(&kod, 5, 8), k);
    }

    #[test]
    fn boyutlandirma_ortak_bolgeyi_korur() {
        let mut k = Kosul::tumu_uygun(5, 8);
        k.ayarla(1, 1, false);
        let b = k.yeniden_boyutlandir(6, 10);
        assert!(!b.al(1, 1));
        assert!(b.al(5, 9));
        let c = k.yeniden_boyutlandir(2, 2);
        assert!(!c.al(1, 1));
        assert_eq!(c.uygun_sayisi(), 3);
    }

    #[test]
    fn blok_uygunlugu() {
        let mut k = Kosul::tumu_uygun(1, 4);
        k.ayarla(0, 2, false);
        assert!(k.blok_uygun_mu(0, 0, 2));
        assert!(!k.blok_uygun_mu(0, 1, 2));
        assert!(!k.blok_uygun_mu(0, 3, 2));
    }
}
