//! Ders programı veri modeli (özgün `tanimlar.cs` + `DersProgrami.cs`).
//!
//! Özgün sınıf hiyerarşisi (bilesenTaban → bilesenDers/Ogretmen/...) yerine
//! sade yapılar ve kimlik (id) ile başvuru kullanılır. Yerleşim algoritmasına
//! ait tüm alanlar (olasılık listeleri, yKosul, verim hesapları vb.) kaldırıldı;
//! dağıtımı artık `cozucu` modülündeki OR-Tools CP-SAT modeli yapar.

use crate::kosul::Kosul;

pub type Id = u16;

/// Her sınıfta bulunan ve "tüm sınıf" anlamına gelen grup kimliği.
pub const TUM_SINIF: Id = 0;

/// Yerleşim kodunda kullanılan karakter tablosu (özgün kodla birebir aynı).
pub const YERLESIM_KODLARI: &str = "ABCDEFGHIJKLMNOPRSTUVYZXWQ0123456789*+&$/-";

/// Ders, öğretmen ve derslik için ortak yapı.
#[derive(Clone, Debug, PartialEq)]
pub struct Bilesen {
    pub id: Id,
    pub adi: String,
    pub kisa_adi: String,
    pub kosul: Kosul,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grup {
    pub id: Id,
    pub adi: String,
    pub kisa_adi: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sinif {
    pub id: Id,
    pub adi: String,
    pub kisa_adi: String,
    pub kosul: Kosul,
    pub gruplar: Vec<Grup>,
    pub grup_id_son: Id,
}

impl Sinif {
    pub fn yeni(id: Id, adi: &str, kisa_adi: &str, kosul: Kosul, mut gruplar: Vec<Grup>, grup_id_son: Id) -> Self {
        if !gruplar.iter().any(|g| g.id == TUM_SINIF) {
            gruplar.insert(
                0,
                Grup { id: TUM_SINIF, adi: "Tüm Sınıf".into(), kisa_adi: "Tümü".into() },
            );
        }
        Sinif { id, adi: adi.into(), kisa_adi: kisa_adi.into(), kosul, gruplar, grup_id_son }
    }

    pub fn grup(&self, id: Id) -> Option<&Grup> {
        self.gruplar.iter().find(|g| g.id == id)
    }

    pub fn grup_mut(&mut self, id: Id) -> Option<&mut Grup> {
        self.gruplar.iter_mut().find(|g| g.id == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SinifGrup {
    pub sinif: Id,
    pub grup: Id,
}

/// Bir ders bloğunun başladığı gün ve saat (0 tabanlı).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Blok {
    pub gun: u8,
    pub saat: u8,
}

/// Sınıf(lar)a, öğretmen(ler)e ve derslik(ler)e bağlanmış ders tanımı.
#[derive(Clone, Debug, PartialEq)]
pub struct TanimliDers {
    pub id: Id,
    pub ders: Id,
    pub sinif_gruplar: Vec<SinifGrup>,
    pub ogretmenler: Vec<Id>,
    pub derslikler: Vec<Id>,
    /// Yerleşim şekli: "2+2+1" → [2, 2, 1]. Her bölüm farklı bir güne,
    /// ardışık saatler halinde yerleşir.
    pub bolumler: Vec<u8>,
    /// Dağıtım sonucu: her bölümün başlangıcı. `None` = yerleşmemiş.
    pub yerlesim: Option<Vec<Blok>>,
}

impl TanimliDers {
    pub fn toplam_saat(&self) -> u32 {
        self.bolumler.iter().map(|&b| b as u32).sum()
    }

    pub fn yerlesim_sekli(&self) -> String {
        self.bolumler.iter().map(|b| b.to_string()).collect::<Vec<_>>().join("+")
    }

    /// "2+2+1" biçimindeki yerleşim şeklini çözer.
    pub fn bolumleri_coz(metin: &str) -> Result<Vec<u8>, String> {
        let mut v = Vec::new();
        for parca in metin.split('+') {
            let p = parca.trim();
            let n: u8 = p
                .parse()
                .map_err(|_| format!("Yerleşim şekli hatalı: '{metin}' (Örnek: 2+2+1)"))?;
            if n == 0 {
                return Err("Yerleşim şeklinde 0 saatlik bölüm olamaz.".into());
            }
            v.push(n);
        }
        if v.is_empty() {
            return Err("Yerleşim şekli boş olamaz.".into());
        }
        Ok(v)
    }

    /// Yerleşimin kapladığı tüm (gün, saat) hücreleri.
    pub fn dolu_hucreler(&self) -> Vec<(usize, usize)> {
        let mut v = Vec::new();
        if let Some(y) = &self.yerlesim {
            for (b, blok) in y.iter().enumerate() {
                let uz = *self.bolumler.get(b).unwrap_or(&0) as usize;
                for i in 0..uz {
                    v.push((blok.gun as usize, blok.saat as usize + i));
                }
            }
        }
        v
    }

    /// Özgün `yerlesimStr` biçimi: her blok için (sıra, gün, saat) karakterleri.
    pub fn yerlesim_kodla(yerlesim: &[Blok]) -> String {
        let kod: Vec<char> = YERLESIM_KODLARI.chars().collect();
        let mut s = String::new();
        for (i, b) in yerlesim.iter().enumerate() {
            s.push(kod[i % kod.len()]);
            s.push(kod[b.gun as usize % kod.len()]);
            s.push(kod[b.saat as usize % kod.len()]);
        }
        s
    }

    pub fn yerlesim_kod_coz(metin: &str, blok_sayisi: usize) -> Option<Vec<Blok>> {
        let kod: Vec<char> = YERLESIM_KODLARI.chars().collect();
        let karakterler: Vec<char> = metin.chars().collect();
        if karakterler.len() != blok_sayisi * 3 || blok_sayisi == 0 {
            return None;
        }
        let sira = |c: char| kod.iter().position(|&k| k == c);
        let mut v = Vec::with_capacity(blok_sayisi);
        for (i, uclu) in karakterler.chunks(3).enumerate() {
            if sira(uclu[0])? != i {
                return None;
            }
            v.push(Blok { gun: sira(uclu[1])? as u8, saat: sira(uclu[2])? as u8 });
        }
        Some(v)
    }

    /// Aynı uzunluktaki bölümleri gün sırasına dizer. Çözücüdeki simetri
    /// kırma kısıtıyla uyumlu olması için ipucu/sabitleme öncesi kullanılır.
    pub fn yerlesimi_normallestir(bolumler: &[u8], yerlesim: &[Blok]) -> Vec<Blok> {
        let mut sonuc = yerlesim.to_vec();
        let mut uzunluklar: Vec<u8> = bolumler.to_vec();
        uzunluklar.sort_unstable();
        uzunluklar.dedup();
        for uz in uzunluklar {
            let indeksler: Vec<usize> = (0..bolumler.len()).filter(|&i| bolumler[i] == uz).collect();
            let mut bloklar: Vec<Blok> = indeksler.iter().map(|&i| yerlesim[i]).collect();
            bloklar.sort_by_key(|b| (b.gun, b.saat));
            for (i, b) in indeksler.into_iter().zip(bloklar) {
                sonuc[i] = b;
            }
        }
        sonuc
    }
}

/// Listelerde ve raporlarda kullanılan bileşen türü.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tur {
    Ders,
    Ogretmen,
    Derslik,
    Sinif,
}

impl Tur {
    pub fn adi(self) -> &'static str {
        match self {
            Tur::Ders => "Ders",
            Tur::Ogretmen => "Öğretmen",
            Tur::Derslik => "Derslik",
            Tur::Sinif => "Sınıf",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DersProgrami {
    // --- Genel bilgiler ---
    pub okul_adi: String,
    pub okul_muduru: String,
    pub okul_mudur_yrd: String,
    pub mudur_yrd_bas: bool,
    pub ogretim_yili: String,
    /// Gün adları; uzunluğu haftalık gün sayısıdır.
    pub gunler: Vec<String>,
    /// Ders saatleri ("08:30-09:10"); uzunluğu günlük ders saati sayısıdır.
    pub ders_saatleri: Vec<String>,
    /// Okul genel koşulları.
    pub kosullar: Kosul,

    // --- Bileşenler ---
    pub id_ders_son: Id,
    pub id_ogretmen_son: Id,
    pub id_derslik_son: Id,
    pub id_sinif_son: Id,
    pub id_tanimli_ders_son: Id,
    pub dersler: Vec<Bilesen>,
    pub ogretmenler: Vec<Bilesen>,
    pub derslikler: Vec<Bilesen>,
    pub siniflar: Vec<Sinif>,
    pub tanimli_dersler: Vec<TanimliDers>,
}

impl Default for DersProgrami {
    fn default() -> Self {
        Self::yeni()
    }
}

impl DersProgrami {
    /// Özgün programdaki varsayılan ayarlarla boş ders programı.
    pub fn yeni() -> Self {
        let yil = chrono::Local::now().format("%Y").to_string().parse::<i32>().unwrap_or(2026);
        let gunler: Vec<String> =
            ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma"].iter().map(|s| s.to_string()).collect();
        let ders_saatleri: Vec<String> = [
            "08:30-09:10",
            "09:20-10:00",
            "10:10-10:50",
            "11:00-11:40",
            "11:50-12:30",
            "13:30-14:10",
            "14:20-15:00",
            "15:10-15:50",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        DersProgrami {
            okul_adi: String::new(),
            okul_muduru: String::new(),
            okul_mudur_yrd: String::new(),
            mudur_yrd_bas: false,
            ogretim_yili: format!("{}-{}", yil, yil + 1),
            kosullar: Kosul::tumu_uygun(gunler.len(), ders_saatleri.len()),
            gunler,
            ders_saatleri,
            id_ders_son: 0,
            id_ogretmen_son: 0,
            id_derslik_son: 0,
            id_sinif_son: 0,
            id_tanimli_ders_son: 0,
            dersler: Vec::new(),
            ogretmenler: Vec::new(),
            derslikler: Vec::new(),
            siniflar: Vec::new(),
            tanimli_dersler: Vec::new(),
        }
    }

    pub fn gun_sayisi(&self) -> usize {
        self.gunler.len()
    }

    pub fn saat_sayisi(&self) -> usize {
        self.ders_saatleri.len()
    }

    pub fn bos_kosul(&self) -> Kosul {
        Kosul::tumu_uygun(self.gun_sayisi(), self.saat_sayisi())
    }

    // ------------------------------------------------------------------
    // Erişim
    // ------------------------------------------------------------------

    pub fn ders(&self, id: Id) -> Option<&Bilesen> {
        self.dersler.iter().find(|b| b.id == id)
    }
    pub fn ogretmen(&self, id: Id) -> Option<&Bilesen> {
        self.ogretmenler.iter().find(|b| b.id == id)
    }
    pub fn derslik(&self, id: Id) -> Option<&Bilesen> {
        self.derslikler.iter().find(|b| b.id == id)
    }
    pub fn sinif(&self, id: Id) -> Option<&Sinif> {
        self.siniflar.iter().find(|b| b.id == id)
    }
    pub fn sinif_mut(&mut self, id: Id) -> Option<&mut Sinif> {
        self.siniflar.iter_mut().find(|b| b.id == id)
    }
    pub fn tanimli_ders(&self, id: Id) -> Option<&TanimliDers> {
        self.tanimli_dersler.iter().find(|b| b.id == id)
    }
    pub fn tanimli_ders_indeks(&self, id: Id) -> Option<usize> {
        self.tanimli_dersler.iter().position(|b| b.id == id)
    }

    /// Ders / öğretmen / derslik listesine türüne göre erişim.
    pub fn bilesenler(&self, tur: Tur) -> &Vec<Bilesen> {
        match tur {
            Tur::Ders => &self.dersler,
            Tur::Ogretmen => &self.ogretmenler,
            Tur::Derslik => &self.derslikler,
            Tur::Sinif => panic!("Sınıflar için `siniflar` alanını kullanın"),
        }
    }

    pub fn bilesenler_mut(&mut self, tur: Tur) -> &mut Vec<Bilesen> {
        match tur {
            Tur::Ders => &mut self.dersler,
            Tur::Ogretmen => &mut self.ogretmenler,
            Tur::Derslik => &mut self.derslikler,
            Tur::Sinif => panic!("Sınıflar için `siniflar` alanını kullanın"),
        }
    }

    /// Türden bağımsız ad ve koşul erişimi (sınıflar dahil).
    pub fn bilesen_adi(&self, tur: Tur, id: Id) -> String {
        match tur {
            Tur::Sinif => self.sinif(id).map(|s| s.adi.clone()),
            _ => self.bilesenler(tur).iter().find(|b| b.id == id).map(|b| b.adi.clone()),
        }
        .unwrap_or_else(|| "?".into())
    }

    pub fn bilesen_kosulu(&self, tur: Tur, id: Id) -> Option<&Kosul> {
        match tur {
            Tur::Sinif => self.sinif(id).map(|s| &s.kosul),
            _ => self.bilesenler(tur).iter().find(|b| b.id == id).map(|b| &b.kosul),
        }
    }

    pub fn bilesen_kosulu_mut(&mut self, tur: Tur, id: Id) -> Option<&mut Kosul> {
        match tur {
            Tur::Sinif => self.sinif_mut(id).map(|s| &mut s.kosul),
            _ => self.bilesenler_mut(tur).iter_mut().find(|b| b.id == id).map(|b| &mut b.kosul),
        }
    }

    // ------------------------------------------------------------------
    // Ekleme / silme
    // ------------------------------------------------------------------

    pub fn bilesen_ekle(&mut self, tur: Tur, adi: &str, kisa_adi: &str) -> Id {
        let kosul = self.bos_kosul();
        match tur {
            Tur::Ders => {
                self.id_ders_son += 1;
                let id = self.id_ders_son;
                self.dersler.push(Bilesen { id, adi: adi.into(), kisa_adi: kisa_adi.into(), kosul });
                id
            }
            Tur::Ogretmen => {
                self.id_ogretmen_son += 1;
                let id = self.id_ogretmen_son;
                self.ogretmenler.push(Bilesen { id, adi: adi.into(), kisa_adi: kisa_adi.into(), kosul });
                id
            }
            Tur::Derslik => {
                self.id_derslik_son += 1;
                let id = self.id_derslik_son;
                self.derslikler.push(Bilesen { id, adi: adi.into(), kisa_adi: kisa_adi.into(), kosul });
                id
            }
            Tur::Sinif => {
                self.id_sinif_son += 1;
                let id = self.id_sinif_son;
                self.siniflar.push(Sinif::yeni(id, adi, kisa_adi, kosul, Vec::new(), 1));
                id
            }
        }
    }

    pub fn bilesen_sil(&mut self, tur: Tur, id: Id) {
        match tur {
            Tur::Sinif => self.siniflar.retain(|s| s.id != id),
            _ => self.bilesenler_mut(tur).retain(|b| b.id != id),
        }
        self.temizle();
    }

    pub fn grup_ekle(&mut self, sinif_id: Id, adi: &str, kisa_adi: &str) -> Option<Id> {
        let s = self.sinif_mut(sinif_id)?;
        s.grup_id_son += 1;
        let id = s.grup_id_son;
        s.gruplar.push(Grup { id, adi: adi.into(), kisa_adi: kisa_adi.into() });
        Some(id)
    }

    pub fn grup_sil(&mut self, sinif_id: Id, grup_id: Id) {
        if grup_id == TUM_SINIF {
            return;
        }
        if let Some(s) = self.sinif_mut(sinif_id) {
            s.gruplar.retain(|g| g.id != grup_id);
        }
        self.temizle();
    }

    pub fn tanimli_ders_ekle(&mut self, mut td: TanimliDers) -> Id {
        self.id_tanimli_ders_son += 1;
        td.id = self.id_tanimli_ders_son;
        td.yerlesim = None;
        let id = td.id;
        self.tanimli_dersler.push(td);
        id
    }

    pub fn tanimli_ders_sil(&mut self, id: Id) {
        self.tanimli_dersler.retain(|t| t.id != id);
    }

    /// Silinmiş bileşenlere yapılan başvuruları temizler; geçersiz kalan
    /// tanımlı dersleri siler (özgün `temizle`).
    pub fn temizle(&mut self) {
        let dersler: Vec<Id> = self.dersler.iter().map(|d| d.id).collect();
        let ogretmenler: Vec<Id> = self.ogretmenler.iter().map(|d| d.id).collect();
        let derslikler: Vec<Id> = self.derslikler.iter().map(|d| d.id).collect();
        let siniflar = self.siniflar.clone();
        self.tanimli_dersler.retain_mut(|t| {
            if !dersler.contains(&t.ders) {
                return false;
            }
            t.sinif_gruplar.retain(|sg| {
                siniflar.iter().find(|s| s.id == sg.sinif).map(|s| s.grup(sg.grup).is_some()).unwrap_or(false)
            });
            if t.sinif_gruplar.is_empty() {
                return false;
            }
            t.ogretmenler.retain(|o| ogretmenler.contains(o));
            if t.ogretmenler.is_empty() {
                return false;
            }
            t.derslikler.retain(|d| derslikler.contains(d));
            true
        });
    }

    // ------------------------------------------------------------------
    // Sayımlar
    // ------------------------------------------------------------------

    /// Bileşene tanımlanmış toplam ders saati (özgün `bilesenDersSayisi`).
    /// Sınıflar için: tüm sınıf dersleri + en kalabalık grubun dersleri.
    pub fn ders_saati_toplami(&self, tur: Tur, id: Id) -> u32 {
        match tur {
            Tur::Ders => self.tanimli_dersler.iter().filter(|t| t.ders == id).map(|t| t.toplam_saat()).sum(),
            Tur::Ogretmen => {
                self.tanimli_dersler.iter().filter(|t| t.ogretmenler.contains(&id)).map(|t| t.toplam_saat()).sum()
            }
            Tur::Derslik => {
                self.tanimli_dersler.iter().filter(|t| t.derslikler.contains(&id)).map(|t| t.toplam_saat()).sum()
            }
            Tur::Sinif => {
                let Some(s) = self.sinif(id) else { return 0 };
                let tum = self.grup_ders_saati(id, TUM_SINIF);
                let en_buyuk = s
                    .gruplar
                    .iter()
                    .filter(|g| g.id != TUM_SINIF)
                    .map(|g| self.grup_ders_saati(id, g.id))
                    .max()
                    .unwrap_or(0);
                tum + en_buyuk
            }
        }
    }

    /// Bir sınıfın belirli grubuna tanımlı ders saati.
    pub fn grup_ders_saati(&self, sinif: Id, grup: Id) -> u32 {
        self.tanimli_dersler
            .iter()
            .filter(|t| t.sinif_gruplar.iter().any(|sg| sg.sinif == sinif && sg.grup == grup))
            .map(|t| t.toplam_saat())
            .sum()
    }

    /// Okul genel koşulu ile bileşen koşulunun kesişimindeki uygun saat sayısı.
    pub fn uygun_ders_saati(&self, kosul: &Kosul) -> usize {
        self.kosullar.ve(kosul).uygun_sayisi()
    }

    // ------------------------------------------------------------------
    // Metinler
    // ------------------------------------------------------------------

    pub fn sinif_grup_metni(&self, sg: &SinifGrup, tum_sinif_icin_grup_yaz: bool) -> String {
        let Some(s) = self.sinif(sg.sinif) else { return "?".into() };
        if sg.grup == TUM_SINIF && !tum_sinif_icin_grup_yaz {
            return s.kisa_adi.clone();
        }
        let g = s.grup(sg.grup).map(|g| g.kisa_adi.as_str()).unwrap_or("?");
        format!("{}-{}", s.kisa_adi, g)
    }

    pub fn ogretmen_kisa_adlari(&self, t: &TanimliDers) -> String {
        t.ogretmenler.iter().filter_map(|&o| self.ogretmen(o)).map(|o| o.kisa_adi.clone()).collect::<Vec<_>>().join(" ")
    }

    pub fn derslik_kisa_adlari(&self, t: &TanimliDers) -> String {
        t.derslikler.iter().filter_map(|&o| self.derslik(o)).map(|o| o.kisa_adi.clone()).collect::<Vec<_>>().join(" ")
    }

    pub fn sinif_grup_metinleri(&self, t: &TanimliDers, tum_sinif_icin_grup_yaz: bool) -> String {
        t.sinif_gruplar.iter().map(|sg| self.sinif_grup_metni(sg, tum_sinif_icin_grup_yaz)).collect::<Vec<_>>().join(" ")
    }

    /// "Ders/Öğretmenler/Sınıf-Gruplar/Derslikler" (özgün `aciklama`).
    pub fn aciklama(&self, t: &TanimliDers) -> String {
        let ders = self.ders(t.ders).map(|d| d.adi.as_str()).unwrap_or("?");
        format!(
            "{}/{}/{}/{}",
            ders,
            self.ogretmen_kisa_adlari(t),
            self.sinif_grup_metinleri(t, true),
            self.derslik_kisa_adlari(t)
        )
    }

    // ------------------------------------------------------------------
    // Yerleşim yardımcıları
    // ------------------------------------------------------------------

    /// Tanımlı dersin konabileceği saatler: okul ∧ ders ∧ sınıflar ∧ öğretmenler ∧ derslikler.
    pub fn birlesik_kosul(&self, t: &TanimliDers) -> Kosul {
        let mut k = self.kosullar.clone();
        if let Some(d) = self.ders(t.ders) {
            k = k.ve(&d.kosul);
        }
        for sg in &t.sinif_gruplar {
            if let Some(s) = self.sinif(sg.sinif) {
                k = k.ve(&s.kosul);
            }
        }
        for o in &t.ogretmenler {
            if let Some(b) = self.ogretmen(*o) {
                k = k.ve(&b.kosul);
            }
        }
        for d in &t.derslikler {
            if let Some(b) = self.derslik(*d) {
                k = k.ve(&b.kosul);
            }
        }
        k
    }

    /// İki tanımlı ders aynı anda yapılamaz mı? (ortak öğretmen, ortak
    /// derslik, ya da aynı sınıfta "tüm sınıf"/aynı grup).
    pub fn cakisir(a: &TanimliDers, b: &TanimliDers) -> bool {
        if a.ogretmenler.iter().any(|o| b.ogretmenler.contains(o)) {
            return true;
        }
        if a.derslikler.iter().any(|d| b.derslikler.contains(d)) {
            return true;
        }
        a.sinif_gruplar.iter().any(|x| {
            b.sinif_gruplar
                .iter()
                .any(|y| x.sinif == y.sinif && (x.grup == TUM_SINIF || y.grup == TUM_SINIF || x.grup == y.grup))
        })
    }

    /// `ti` indeksli dersin verilen yerleşiminin geçerliliğini, diğer derslerin
    /// mevcut yerleşimlerine göre denetler.
    pub fn yerlesim_kontrol(&self, ti: usize, yerlesim: &[Blok]) -> Result<(), String> {
        let kismi: Vec<Option<Blok>> = yerlesim.iter().copied().map(Some).collect();
        self.kismi_yerlesim_kontrol(ti, &kismi)
    }

    /// Elle yerleştirmede kullanılır: bölümlerin yalnızca bir kısmı
    /// (`Some`) yerleştirilmiş olabilir; bunların geçerliliği denetlenir.
    pub fn kismi_yerlesim_kontrol(&self, ti: usize, yerlesim: &[Option<Blok>]) -> Result<(), String> {
        let t = &self.tanimli_dersler[ti];
        if yerlesim.len() != t.bolumler.len() {
            return Err("Bölüm sayısı uyuşmuyor".into());
        }
        let kosul = self.birlesik_kosul(t);
        let mut gunler = Vec::new();
        let mut hucreler = Vec::new();
        for (b, blok) in yerlesim.iter().enumerate() {
            let Some(blok) = blok else { continue };
            let uz = t.bolumler[b] as usize;
            if (blok.gun as usize) >= kosul.gun_sayisi() || blok.saat as usize + uz > kosul.saat_sayisi() {
                return Err(format!("{}. bölüm gün sonuna sığmıyor", b + 1));
            }
            if !kosul.blok_uygun_mu(blok.gun as usize, blok.saat as usize, uz) {
                return Err(format!("{}. bölüm uygun olmayan saate düşüyor", b + 1));
            }
            if gunler.contains(&blok.gun) {
                return Err("İki bölüm aynı güne düşüyor".into());
            }
            gunler.push(blok.gun);
            hucreler.extend((0..uz).map(|i| (blok.gun as usize, blok.saat as usize + i)));
        }
        for (j, diger) in self.tanimli_dersler.iter().enumerate() {
            if j == ti || diger.yerlesim.is_none() || !Self::cakisir(t, diger) {
                continue;
            }
            let dh = diger.dolu_hucreler();
            if hucreler.iter().any(|h| dh.contains(h)) {
                return Err(format!("Çakışma: {}", self.aciklama(diger)));
            }
        }
        Ok(())
    }

    /// Yerleşimleri sırayla denetler; geçersiz olanları kaldırır
    /// (dosya açılışında özgün programın yaptığı gibi). Kaldırılan sayısını döner.
    pub fn yerlesimleri_dogrula(&mut self) -> usize {
        let mut kaldirilan = 0;
        let yedek: Vec<Option<Vec<Blok>>> = self.tanimli_dersler.iter_mut().map(|t| t.yerlesim.take()).collect();
        for (i, y) in yedek.into_iter().enumerate() {
            if let Some(y) = y {
                if self.yerlesim_kontrol(i, &y).is_ok() {
                    self.tanimli_dersler[i].yerlesim = Some(y);
                } else {
                    kaldirilan += 1;
                }
            }
        }
        kaldirilan
    }

    pub fn tum_yerlesimleri_kaldir(&mut self) {
        for t in &mut self.tanimli_dersler {
            t.yerlesim = None;
        }
    }

    pub fn yerlesen_sayisi(&self) -> usize {
        self.tanimli_dersler.iter().filter(|t| t.yerlesim.is_some()).count()
    }

    pub fn tumu_yerlesmis(&self) -> bool {
        self.tanimli_dersler.iter().all(|t| t.yerlesim.is_some())
    }

    pub fn yerlesim_yuzde(&self) -> f64 {
        if self.tanimli_dersler.is_empty() {
            return 0.0;
        }
        100.0 * self.yerlesen_sayisi() as f64 / self.tanimli_dersler.len() as f64
    }

    /// Gün / saat ayarlarını uygular; tüm koşul tablolarını yeni boyuta taşır
    /// ve artık geçersiz olan yerleşimleri kaldırır.
    pub fn genel_ayarlari_uygula(&mut self, gunler: Vec<String>, ders_saatleri: Vec<String>) {
        let (g, s) = (gunler.len(), ders_saatleri.len());
        self.gunler = gunler;
        self.ders_saatleri = ders_saatleri;
        self.kosullar = self.kosullar.yeniden_boyutlandir(g, s);
        for b in self.dersler.iter_mut().chain(self.ogretmenler.iter_mut()).chain(self.derslikler.iter_mut()) {
            b.kosul = b.kosul.yeniden_boyutlandir(g, s);
        }
        for sn in self.siniflar.iter_mut() {
            sn.kosul = sn.kosul.yeniden_boyutlandir(g, s);
        }
        self.yerlesimleri_dogrula();
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn yerlesim_kodu_gidis_donus() {
        let y = vec![Blok { gun: 0, saat: 3 }, Blok { gun: 4, saat: 7 }];
        let kod = TanimliDers::yerlesim_kodla(&y);
        assert_eq!(kod, "AADBEH");
        assert_eq!(TanimliDers::yerlesim_kod_coz(&kod, 2), Some(y));
        assert_eq!(TanimliDers::yerlesim_kod_coz(&kod, 3), None);
    }

    #[test]
    fn bolum_cozumleme() {
        assert_eq!(TanimliDers::bolumleri_coz("2+2+1").unwrap(), vec![2, 2, 1]);
        assert!(TanimliDers::bolumleri_coz("2+a").is_err());
        assert!(TanimliDers::bolumleri_coz("0").is_err());
    }

    #[test]
    fn normallestirme() {
        let y = vec![Blok { gun: 3, saat: 0 }, Blok { gun: 1, saat: 2 }, Blok { gun: 0, saat: 0 }];
        let n = TanimliDers::yerlesimi_normallestir(&[2, 2, 1], &y);
        assert_eq!(n, vec![Blok { gun: 1, saat: 2 }, Blok { gun: 3, saat: 0 }, Blok { gun: 0, saat: 0 }]);
    }

    #[test]
    fn grup_cakismasi() {
        let td = |sg: Vec<SinifGrup>| TanimliDers {
            id: 0,
            ders: 1,
            sinif_gruplar: sg,
            ogretmenler: vec![],
            derslikler: vec![],
            bolumler: vec![1],
            yerlesim: None,
        };
        let tum = td(vec![SinifGrup { sinif: 1, grup: 0 }]);
        let g1 = td(vec![SinifGrup { sinif: 1, grup: 2 }]);
        let g2 = td(vec![SinifGrup { sinif: 1, grup: 3 }]);
        let baska = td(vec![SinifGrup { sinif: 2, grup: 0 }]);
        assert!(DersProgrami::cakisir(&tum, &g1));
        assert!(DersProgrami::cakisir(&g1, &g1.clone()));
        assert!(!DersProgrami::cakisir(&g1, &g2));
        assert!(!DersProgrami::cakisir(&tum, &baska));
    }
}
