//! Ders dağıtımı — Google OR-Tools CP-SAT modeli.
//!
//! Özgün programdaki "Kör Dağıtım", "Akıllı (iyileştirmeli) Dağıtım" ve
//! "Havuzlu Tarama" algoritmalarının yerini alır.
//!
//! # Model
//!
//! * `x[t,b,g,s]` — t dersinin b. bölümü g günü s. saatte başlar (yalnızca
//!   tüm saatleri uygun olan başlangıçlar için değişken üretilir).
//! * `y[t]` — t dersi yerleşti.
//! * Her bölüm için: Σ x = y[t]  (ders ya tamamen yerleşir ya hiç)
//! * Her ders, her gün en fazla bir bölüm (bölümler farklı günlere).
//! * Eşit uzunluktaki bölümler gün sırasına dizilir (simetri kırma).
//! * Her öğretmen, derslik ve sınıf/grup için her saatte en fazla bir ders.
//!   "Tüm sınıf" dersi sınıfın bütün gruplarıyla çakışır; farklı gruplar
//!   aynı saatte paralel ders yapabilir.
//! * Amaç (iki aşamalı, sözlük sırası):
//!   1. aşama — önce tüm derslerin yerleşmesi zorunlu tutularak hızlı bir
//!      uygunluk araması yapılır; olmazsa yerleşen toplam ders saati en büyüklenir,
//!   2. aşama — bu saat sayısını koruyarak (isteğe bağlı) öğretmen ve sınıf
//!      programlarındaki bölünmeleri (boş saatleri) azaltmak.

pub mod kurucu;
mod ffi;
pub mod ortools;

#[allow(clippy::all, missing_docs, rustdoc::all)]
pub mod proto {
    include!("ortools_proto.rs");
}

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use crate::model::*;
use kurucu::{Bool, Ifade, ModelKurucu};

#[derive(Clone, Debug)]
pub struct CozucuAyarlari {
    /// En uzun çözüm süresi (saniye).
    pub sure_siniri_sn: f64,
    /// Paralel arama iş parçacığı sayısı (0 = otomatik: çekirdek sayısı, en az 8).
    pub is_parcacigi: i32,
    /// Öğretmen programlarındaki her bölünmenin cezası (0 = kapalı).
    /// Öğretmenin derslerini daha az güne ve boşluksuz toplar.
    pub ogretmen_bolunme_cezasi: i64,
    /// Sınıf programlarındaki her bölünmenin cezası (0 = kapalı).
    pub sinif_bolunme_cezasi: i64,
    /// Mevcut yerleşimi çözücüye başlangıç ipucu olarak ver.
    pub mevcut_yerlesimi_ipucu_yap: bool,
    /// Yerleşmiş dersleri yerinden oynatma; yalnızca boştakileri yerleştir.
    pub yerlesmisleri_sabitle: bool,
    pub tohum: i32,
}

impl Default for CozucuAyarlari {
    fn default() -> Self {
        CozucuAyarlari {
            sure_siniri_sn: 60.0,
            is_parcacigi: 0,
            ogretmen_bolunme_cezasi: 1,
            sinif_bolunme_cezasi: 2,
            mevcut_yerlesimi_ipucu_yap: true,
            yerlesmisleri_sabitle: false,
            tohum: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Ilerleme {
    /// 1 = dersleri yerleştirme, 2 = programı düzeltme (boş saatleri azaltma)
    pub asama: u8,
    pub cozum_sayisi: u32,
    pub yerlesen_ders: usize,
    pub toplam_ders: usize,
    pub yerlesen_saat: u32,
    pub toplam_saat: u32,
    pub bolunme: i64,
    pub gecen_sure_sn: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Durum {
    /// Kanıtlanmış en iyi çözüm.
    EnIyi,
    /// Geçerli çözüm bulundu (süre doldu veya durduruldu).
    Uygun,
    /// Hiç çözüm yok (yalnızca sabitlenmiş yerleşimler çelişirse olur).
    Imkansiz,
    /// Süre içinde çözüm bulunamadı.
    Bilinmiyor,
    ModelGecersiz,
}

impl Durum {
    pub fn aciklama(self) -> &'static str {
        match self {
            Durum::EnIyi => "En iyi çözüm bulundu",
            Durum::Uygun => "Geçerli çözüm bulundu (süre doldu / durduruldu)",
            Durum::Imkansiz => "Çözüm yok (sabitlenmiş yerleşimler çelişiyor)",
            Durum::Bilinmiyor => "Süre içinde çözüm bulunamadı",
            Durum::ModelGecersiz => "Model geçersiz",
        }
    }
    pub fn cozum_var(self) -> bool {
        matches!(self, Durum::EnIyi | Durum::Uygun)
    }
}

#[derive(Clone, Debug)]
pub struct CozumSonucu {
    pub durum: Durum,
    /// Tanımlı ders sırasıyla yerleşimler.
    pub yerlesimler: Vec<Option<Vec<Blok>>>,
    pub yerlesen_ders: usize,
    pub toplam_ders: usize,
    pub yerlesen_saat: u32,
    pub toplam_saat: u32,
    pub bolunme: i64,
    pub sure_sn: f64,
    pub degisken_sayisi: usize,
    pub kisit_sayisi: usize,
    /// Hiçbir uygun başlangıcı olmadığı için baştan yerleşemeyecek dersler.
    pub imkansiz_dersler: Vec<usize>,
}

impl CozumSonucu {
    /// Çözümü programa uygular. Çözüm yoksa hiçbir şey değiştirmez.
    pub fn uygula(&self, p: &mut DersProgrami) -> bool {
        if !self.durum.cozum_var() || self.yerlesimler.len() != p.tanimli_dersler.len() {
            return false;
        }
        for (t, y) in p.tanimli_dersler.iter_mut().zip(&self.yerlesimler) {
            t.yerlesim = y.clone();
        }
        true
    }
}

/// Kurulmuş model ve çözümü geri okumak için gereken eşlemeler.
struct KurulmusModel {
    kurucu: ModelKurucu,
    y: Vec<Bool>,
    /// adaylar[t][b] = [(başlangıç, değişken)]
    adaylar: Vec<Vec<Vec<(Blok, Bool)>>>,
    saatler: Vec<u32>,
    bolunme_degiskenleri: Vec<(i64, Bool)>,
    imkansiz: Vec<usize>,
}

impl KurulmusModel {
    fn yerlesimleri_oku(&self, yanit: &proto::CpSolverResponse) -> Vec<Option<Vec<Blok>>> {
        self.adaylar
            .iter()
            .zip(&self.y)
            .map(|(bloklar, &y)| {
                if !kurucu::deger(yanit, y) {
                    return None;
                }
                bloklar
                    .iter()
                    .map(|adaylar| adaylar.iter().find(|(_, v)| kurucu::deger(yanit, *v)).map(|(b, _)| *b))
                    .collect::<Option<Vec<Blok>>>()
            })
            .collect()
    }

    fn ozet(&self, yanit: &proto::CpSolverResponse) -> (usize, u32, i64) {
        let mut ders = 0;
        let mut saat = 0;
        for (y, s) in self.y.iter().zip(&self.saatler) {
            if kurucu::deger(yanit, *y) {
                ders += 1;
                saat += s;
            }
        }
        let bolunme = self.bolunme_degiskenleri.iter().filter(|(_, v)| kurucu::deger(yanit, *v)).count() as i64;
        (ders, saat, bolunme)
    }
}

/// Bir kaynağın (öğretmen, derslik, sınıf/grup) kullandığı ders kümesi.
type Kume = BTreeSet<usize>;

/// `cezali` = bölünme cezaları amaca eklensin mi; `en_az_saat` = yerleşmesi
/// zorunlu en az toplam ders saati (2. aşama).
fn model_kur(
    p: &DersProgrami,
    ayar: &CozucuAyarlari,
    hepsi_zorunlu: bool,
    cezali: bool,
    en_az_saat: Option<i64>,
) -> KurulmusModel {
    let gun = p.gun_sayisi();
    let saat = p.saat_sayisi();
    let mut m = ModelKurucu::yeni();
    let n = p.tanimli_dersler.len();

    let mut y = Vec::with_capacity(n);
    let mut adaylar: Vec<Vec<Vec<(Blok, Bool)>>> = Vec::with_capacity(n);
    // kaplama[t][g*saat+s] = o hücreyi kaplayan x değişkenleri
    let mut kaplama: Vec<Vec<Vec<Bool>>> = Vec::with_capacity(n);
    let mut imkansiz = Vec::new();

    for (ti, t) in p.tanimli_dersler.iter().enumerate() {
        let kosul = p.birlesik_kosul(t);
        let yt = m.yeni_bool(format!("y_{}", t.id));
        y.push(yt);
        let mut kap = vec![Vec::new(); gun * saat];
        let mut bloklar = Vec::new();
        for (b, &uz) in t.bolumler.iter().enumerate() {
            let mut liste = Vec::new();
            for g in 0..gun {
                for s in 0..saat {
                    if kosul.blok_uygun_mu(g, s, uz as usize) {
                        let x = m.yeni_bool(format!("x_{}_{}_{}_{}", t.id, b, g, s));
                        for i in 0..uz as usize {
                            kap[g * saat + s + i].push(x);
                        }
                        liste.push((Blok { gun: g as u8, saat: s as u8 }, x));
                    }
                }
            }
            bloklar.push(liste);
        }

        if t.bolumler.len() > gun || bloklar.iter().any(|l| l.is_empty()) {
            imkansiz.push(ti);
            m.sabitle(yt, false);
        } else if hepsi_zorunlu {
            m.sabitle(yt, true);
        }

        // Her bölüm: Σx = y
        for liste in &bloklar {
            let mut e = Ifade::yeni().terim(-1, yt);
            for (_, x) in liste {
                e.ekle(1, *x);
            }
            m.dogrusal(&e, 0, 0);
        }
        // Her gün en fazla bir bölüm
        if bloklar.len() > 1 {
            for g in 0..gun {
                let gunun: Vec<Bool> = bloklar
                    .iter()
                    .flat_map(|l| l.iter().filter(|(bl, _)| bl.gun as usize == g).map(|(_, x)| *x))
                    .collect();
                if gunun.len() > 1 {
                    m.en_fazla_bir(&gunun);
                }
            }
        }
        // Simetri kırma: eşit uzunluktaki ardışık bölümler artan gün sırasında
        for b2 in 1..t.bolumler.len() {
            if let Some(b1) = (0..b2).rev().find(|&b1| t.bolumler[b1] == t.bolumler[b2]) {
                let mut e = Ifade::yeni();
                for (bl, x) in &bloklar[b2] {
                    e.ekle(bl.gun as i64, *x);
                }
                for (bl, x) in &bloklar[b1] {
                    e.ekle(-(bl.gun as i64), *x);
                }
                let k = m.dogrusal(&e, 1, i64::MAX);
                m.sadece_eger(k, &[yt]);
            }
        }

        // Mevcut yerleşim: ipucu ya da sabitleme
        if let Some(mevcut) = &t.yerlesim {
            if mevcut.len() == t.bolumler.len() && !imkansiz.contains(&ti) {
                let norm = TanimliDers::yerlesimi_normallestir(&t.bolumler, mevcut);
                let secilenler: Option<Vec<Bool>> = norm
                    .iter()
                    .zip(&bloklar)
                    .map(|(blok, liste)| liste.iter().find(|(b, _)| b == blok).map(|(_, x)| *x))
                    .collect();
                if let Some(secilenler) = secilenler {
                    if ayar.yerlesmisleri_sabitle {
                        m.sabitle(yt, true);
                        for x in &secilenler {
                            m.sabitle(*x, true);
                        }
                    } else if ayar.mevcut_yerlesimi_ipucu_yap {
                        m.ipucu(yt, true);
                        for liste in &bloklar {
                            for (_, x) in liste {
                                m.ipucu(*x, secilenler.contains(x));
                            }
                        }
                    }
                }
            }
        }

        adaylar.push(bloklar);
        kaplama.push(kap);
    }

    // --- Kaynak kümeleri --------------------------------------------------
    let mut ogretmen_kumeleri: BTreeMap<Id, Kume> = BTreeMap::new();
    let mut derslik_kumeleri: BTreeMap<Id, Kume> = BTreeMap::new();
    // sınıf -> grup -> dersler
    let mut sinif_gruplari: BTreeMap<Id, BTreeMap<Id, Kume>> = BTreeMap::new();
    for (ti, t) in p.tanimli_dersler.iter().enumerate() {
        for o in &t.ogretmenler {
            ogretmen_kumeleri.entry(*o).or_default().insert(ti);
        }
        for d in &t.derslikler {
            derslik_kumeleri.entry(*d).or_default().insert(ti);
        }
        for sg in &t.sinif_gruplari_benzersiz() {
            sinif_gruplari.entry(sg.sinif).or_default().entry(sg.grup).or_default().insert(ti);
        }
    }

    let mut cakisma_kumeleri: Vec<Kume> = Vec::new();
    cakisma_kumeleri.extend(ogretmen_kumeleri.values().cloned());
    cakisma_kumeleri.extend(derslik_kumeleri.values().cloned());
    let mut sinif_tum_dersleri: Vec<Kume> = Vec::new();
    let mut sinif_grup_var: Vec<bool> = Vec::new();
    for gruplar in sinif_gruplari.values() {
        let tum: Kume = gruplar.get(&TUM_SINIF).cloned().unwrap_or_default();
        cakisma_kumeleri.push(tum.clone());
        let mut hepsi = tum.clone();
        for (g, k) in gruplar {
            if *g != TUM_SINIF {
                cakisma_kumeleri.push(tum.union(k).copied().collect());
                hepsi.extend(k);
            }
        }
        sinif_grup_var.push(gruplar.keys().any(|g| *g != TUM_SINIF));
        sinif_tum_dersleri.push(hepsi);
    }

    // Her hücrede en fazla bir ders
    for kume in &cakisma_kumeleri {
        if kume.len() < 2 {
            continue;
        }
        for h in 0..gun * saat {
            let v: Vec<Bool> = kume.iter().flat_map(|&t| kaplama[t][h].iter().copied()).collect();
            if v.len() > 1 {
                m.en_fazla_bir(&v);
            }
        }
    }

    // --- Amaç ------------------------------------------------------------
    let mut bolunme_degiskenleri: Vec<(i64, Bool)> = Vec::new();

    // Bir günlük doluluk dizisi için "blok başlangıcı" değişkenleri üretir.
    let mut bolunme_ekle = |m: &mut ModelKurucu, dolu: Vec<Option<Ifade>>, ceza: i64| {
        for s in 0..saat {
            let Some(simdi) = &dolu[s] else { continue };
            let bv = m.yeni_bool("");
            let mut e = simdi.clone();
            if s > 0 {
                if let Some(onceki) = &dolu[s - 1] {
                    e.ekle_ifade(-1, onceki);
                }
            }
            e.ekle(-1, bv);
            m.dogrusal(&e, i64::MIN, 0);
            bolunme_degiskenleri.push((ceza, bv));
        }
    };

    if cezali && ayar.ogretmen_bolunme_cezasi > 0 {
        for kume in ogretmen_kumeleri.values() {
            for g in 0..gun {
                let dolu: Vec<Option<Ifade>> = (0..saat)
                    .map(|s| {
                        let mut e = Ifade::yeni();
                        for &t in kume {
                            for x in &kaplama[t][g * saat + s] {
                                e.ekle(1, *x);
                            }
                        }
                        (!e.bos_mu()).then_some(e)
                    })
                    .collect();
                bolunme_ekle(&mut m, dolu, ayar.ogretmen_bolunme_cezasi);
            }
        }
    }
    if cezali && ayar.sinif_bolunme_cezasi > 0 {
        for (kume, grup_var) in sinif_tum_dersleri.iter().zip(&sinif_grup_var) {
            for g in 0..gun {
                let dolu: Vec<Option<Ifade>> = (0..saat)
                    .map(|s| {
                        let v: Vec<Bool> =
                            kume.iter().flat_map(|&t| kaplama[t][g * saat + s].iter().copied()).collect();
                        if v.is_empty() {
                            return None;
                        }
                        if !grup_var || v.len() == 1 {
                            // Toplam zaten 0/1
                            let mut e = Ifade::yeni();
                            for x in &v {
                                e.ekle(1, *x);
                            }
                            return Some(e);
                        }
                        // Paralel grup dersleri olabilir: z = VEYA(v)
                        let z = m.yeni_bool("");
                        for x in &v {
                            m.ima(*x, z);
                        }
                        let mut e = Ifade::yeni().terim(-1, z);
                        for x in &v {
                            e.ekle(1, *x);
                        }
                        m.dogrusal(&e, 0, i64::MAX);
                        Some(Ifade::yeni().terim(1, z))
                    })
                    .collect();
                bolunme_ekle(&mut m, dolu, ayar.sinif_bolunme_cezasi);
            }
        }
    }

    let saatler: Vec<u32> = p.tanimli_dersler.iter().map(|t| t.toplam_saat()).collect();
    // Bir saatlik dersin değeri, tüm cezaların toplamından büyük olmalı:
    // böylece önce olabildiğince çok ders yerleşir, sonra program düzeltilir.
    let en_buyuk_ceza: i64 = bolunme_degiskenleri.iter().map(|(c, _)| *c).sum();
    let agirlik = en_buyuk_ceza + 1;
    let mut amac = Ifade::yeni();
    let mut saat_ifadesi = Ifade::yeni();
    for (yt, s) in y.iter().zip(&saatler) {
        amac.ekle(*s as i64 * agirlik, *yt);
        saat_ifadesi.ekle(*s as i64, *yt);
    }
    if let Some(alt) = en_az_saat {
        m.dogrusal(&saat_ifadesi, alt, i64::MAX);
    }
    for (c, v) in &bolunme_degiskenleri {
        amac.ekle(-c, *v);
    }
    m.enbuyukle(&amac);

    KurulmusModel { kurucu: m, y, adaylar, saatler, bolunme_degiskenleri, imkansiz }
}

impl TanimliDers {
    /// Aynı sınıf/grup iki kez yazılmışsa bir kez sayılsın.
    fn sinif_gruplari_benzersiz(&self) -> BTreeSet<SinifGrup> {
        self.sinif_gruplar.iter().copied().collect()
    }
}

/// Ders programını OR-Tools CP-SAT ile dağıtır.
///
/// Bu fonksiyon çözüm bitene (süre dolana, en iyi çözüm kanıtlanana ya da
/// `durdur` true yapılana) kadar bekler; arayüzde ayrı bir iş parçacığında
/// çağrılmalıdır. `ilerleme` her yeni çözümde çağrılır.
pub fn coz(
    p: &DersProgrami,
    ayar: &CozucuAyarlari,
    durdur: &AtomicBool,
    mut ilerleme: impl FnMut(&Ilerleme) + Send,
) -> Result<CozumSonucu, String> {
    let baslangic = Instant::now();
    let toplam_sure = ayar.sure_siniri_sn.max(0.5);
    let cezali = ayar.ogretmen_bolunme_cezasi > 0 || ayar.sinif_bolunme_cezasi > 0;

    // 1. aşama (a): önce tüm derslerin birlikte yerleşmesi zorunlu tutulur. Saf
    // uygunluk problemi olduğu için CP-SAT bunu çok hızlı çözer.
    let model_a = model_kur(p, ayar, true, false, None);
    let sure_a = toplam_sure * 0.5;
    let (durum_a, yanit_a) = asama_coz(&model_a, ayar, sure_a, durdur, 1, baslangic, &mut ilerleme)?;
    let (model1, durum1, yanit1) = if durum_a.cozum_var() || durdur.load(std::sync::atomic::Ordering::Relaxed) {
        (model_a, durum_a, yanit_a)
    } else {
        // 1. aşama (b): hepsi sığmıyorsa (ya da süre yetmediyse) olabildiğince
        // çok ders saati yerleştir.
        let kalan = (toplam_sure - baslangic.elapsed().as_secs_f64()).max(0.5);
        let sure_b = if cezali { kalan * 0.85 } else { kalan };
        let model_b = model_kur(p, ayar, false, false, None);
        let (d, y) = asama_coz(&model_b, ayar, sure_b, durdur, 1, baslangic, &mut ilerleme)?;
        (model_b, d, y)
    };
    let mut sonuc = sonuc_olustur(&model1, durum1, &yanit1, p.tanimli_dersler.len(), baslangic);
    if !durum1.cozum_var() || !cezali || durdur.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(sonuc);
    }

    // 2. aşama: aynı saat sayısını koruyarak boş saatleri azalt.
    let kalan = toplam_sure - baslangic.elapsed().as_secs_f64();
    if kalan < 0.5 {
        return Ok(sonuc);
    }
    let mut p2 = p.clone();
    for (t, y) in p2.tanimli_dersler.iter_mut().zip(&sonuc.yerlesimler) {
        t.yerlesim = y.clone();
    }
    let ayar2 = CozucuAyarlari { mevcut_yerlesimi_ipucu_yap: true, ..ayar.clone() };
    let model2 = model_kur(&p2, &ayar2, false, true, Some(sonuc.yerlesen_saat as i64));
    let (durum2, yanit2) = asama_coz(&model2, &ayar2, kalan, durdur, 2, baslangic, &mut ilerleme)?;
    if durum2.cozum_var() {
        let mut s2 = sonuc_olustur(&model2, durum2, &yanit2, p.tanimli_dersler.len(), baslangic);
        // 1. aşama en iyiyi kanıtlamadıysa genel sonuç "Uygun" sayılır.
        if durum1 != Durum::EnIyi && s2.durum == Durum::EnIyi {
            s2.durum = Durum::Uygun;
        }
        s2.degisken_sayisi = s2.degisken_sayisi.max(model1.kurucu.degisken_sayisi());
        sonuc = s2;
    } else {
        sonuc.durum = Durum::Uygun.min_durum(durum1);
    }
    Ok(sonuc)
}

impl Durum {
    fn min_durum(self, diger: Durum) -> Durum {
        if diger == Durum::EnIyi { self } else { diger }
    }
}

/// CP-SAT'ın paralel portföy araması (farklı stratejiler + LNS) en az 8 işçiyle
/// en iyi sonucu verir; tek çekirdekli makinede bile 8 işçi tek işçiden çok
/// daha hızlı sonuç bulur.
pub fn is_parcacigi_sayisi(ayar: &CozucuAyarlari) -> i32 {
    if ayar.is_parcacigi > 0 {
        ayar.is_parcacigi
    } else {
        let cekirdek = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as i32;
        cekirdek.max(8)
    }
}

fn asama_coz(
    model: &KurulmusModel,
    ayar: &CozucuAyarlari,
    sure: f64,
    durdur: &AtomicBool,
    asama: u8,
    baslangic: Instant,
    ilerleme: &mut (impl FnMut(&Ilerleme) + Send),
) -> Result<(Durum, proto::CpSolverResponse), String> {
    let toplam_ders = model.y.len();
    let toplam_saat: u32 = model.saatler.iter().sum();
    let parametreler = proto::SatParameters {
        max_time_in_seconds: Some(sure.max(0.1)),
        num_workers: Some(is_parcacigi_sayisi(ayar)),
        random_seed: Some(ayar.tohum),
        log_search_progress: Some(false),
        ..Default::default()
    };
    let mut sayac = 0u32;
    let yanit = ffi::coz(&model.kurucu.proto, &parametreler, durdur, |yanit| {
        sayac += 1;
        let (ders, saat, bolunme) = model.ozet(&yanit);
        ilerleme(&Ilerleme {
            asama,
            cozum_sayisi: sayac,
            yerlesen_ders: ders,
            toplam_ders,
            yerlesen_saat: saat,
            toplam_saat,
            bolunme,
            gecen_sure_sn: baslangic.elapsed().as_secs_f64(),
        });
    })?;
    let durum = match proto::CpSolverStatus::try_from(yanit.status).unwrap_or(proto::CpSolverStatus::Unknown) {
        proto::CpSolverStatus::Optimal => Durum::EnIyi,
        proto::CpSolverStatus::Feasible => Durum::Uygun,
        proto::CpSolverStatus::Infeasible => Durum::Imkansiz,
        proto::CpSolverStatus::ModelInvalid => Durum::ModelGecersiz,
        proto::CpSolverStatus::Unknown => Durum::Bilinmiyor,
    };
    Ok((durum, yanit))
}

fn sonuc_olustur(
    model: &KurulmusModel,
    durum: Durum,
    yanit: &proto::CpSolverResponse,
    toplam_ders: usize,
    baslangic: Instant,
) -> CozumSonucu {
    let (yerlesimler, yerlesen_ders, yerlesen_saat, bolunme) = if durum.cozum_var() {
        let (d, s, b) = model.ozet(yanit);
        (model.yerlesimleri_oku(yanit), d, s, b)
    } else {
        (vec![None; toplam_ders], 0, 0, 0)
    };
    CozumSonucu {
        durum,
        yerlesimler,
        yerlesen_ders,
        toplam_ders,
        yerlesen_saat,
        toplam_saat: model.saatler.iter().sum(),
        bolunme,
        sure_sn: baslangic.elapsed().as_secs_f64(),
        degisken_sayisi: model.kurucu.degisken_sayisi(),
        kisit_sayisi: model.kurucu.kisit_sayisi(),
        imkansiz_dersler: model.imkansiz.clone(),
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::ornek;

    fn hizli() -> CozucuAyarlari {
        CozucuAyarlari { sure_siniri_sn: 60.0, ..Default::default() }
    }

    #[test]
    fn ornek_okul_tamamen_yerlesir_ve_gecerlidir() {
        let mut p = ornek::ornek_program(8, 1);
        let durdur = AtomicBool::new(false);
        let s = coz(&p, &hizli(), &durdur, |_| {}).unwrap();
        assert!(s.durum.cozum_var(), "{:?}", s.durum);
        assert_eq!(s.yerlesen_ders, s.toplam_ders);
        assert!(s.uygula(&mut p));
        // Bağımsız doğrulama: modeldeki denetim tüm yerleşimleri kabul etmeli
        let once = p.yerlesen_sayisi();
        assert_eq!(p.yerlesimleri_dogrula(), 0);
        assert_eq!(p.yerlesen_sayisi(), once);
    }

    #[test]
    fn sigmayan_ders_yerlesmeyen_olarak_kalir() {
        let mut p = DersProgrami::yeni();
        p.genel_ayarlari_uygula(vec!["Pzt".into()], vec!["1".into(), "2".into()]);
        let d = p.bilesen_ekle(Tur::Ders, "D", "D");
        let o = p.bilesen_ekle(Tur::Ogretmen, "O", "O");
        let s = p.bilesen_ekle(Tur::Sinif, "S", "S");
        for _ in 0..3 {
            p.tanimli_ders_ekle(TanimliDers {
                id: 0,
                ders: d,
                sinif_gruplar: vec![SinifGrup { sinif: s, grup: TUM_SINIF }],
                ogretmenler: vec![o],
                derslikler: vec![],
                bolumler: vec![1],
                yerlesim: None,
            });
        }
        let s = coz(&p, &hizli(), &AtomicBool::new(false), |_| {}).unwrap();
        assert_eq!(s.durum, Durum::EnIyi);
        assert_eq!(s.yerlesen_ders, 2);
    }

    #[test]
    fn farkli_gruplar_paralel_olabilir() {
        let mut p = DersProgrami::yeni();
        p.genel_ayarlari_uygula(vec!["Pzt".into()], vec!["1".into()]);
        let d = p.bilesen_ekle(Tur::Ders, "BED", "BED");
        let o1 = p.bilesen_ekle(Tur::Ogretmen, "O1", "O1");
        let o2 = p.bilesen_ekle(Tur::Ogretmen, "O2", "O2");
        let s = p.bilesen_ekle(Tur::Sinif, "S", "S");
        let k = p.grup_ekle(s, "Kız", "K").unwrap();
        let e = p.grup_ekle(s, "Erkek", "E").unwrap();
        for (g, o) in [(k, o1), (e, o2)] {
            p.tanimli_ders_ekle(TanimliDers {
                id: 0,
                ders: d,
                sinif_gruplar: vec![SinifGrup { sinif: s, grup: g }],
                ogretmenler: vec![o],
                derslikler: vec![],
                bolumler: vec![1],
                yerlesim: None,
            });
        }
        let r = coz(&p, &hizli(), &AtomicBool::new(false), |_| {}).unwrap();
        assert_eq!(r.yerlesen_ders, 2);
        // Tüm sınıf dersi eklenince tek saate yalnızca biri sığar
        let o3 = p.bilesen_ekle(Tur::Ogretmen, "O3", "O3");
        p.tanimli_ders_ekle(TanimliDers {
            id: 0,
            ders: d,
            sinif_gruplar: vec![SinifGrup { sinif: s, grup: TUM_SINIF }],
            ogretmenler: vec![o3],
            derslikler: vec![],
            bolumler: vec![1],
            yerlesim: None,
        });
        let r = coz(&p, &hizli(), &AtomicBool::new(false), |_| {}).unwrap();
        assert_eq!(r.yerlesen_saat, 2);
    }

    #[test]
    fn sabitlenen_yerlesim_korunur() {
        let mut p = ornek::ornek_program(4, 3);
        let durdur = AtomicBool::new(false);
        let s = coz(&p, &hizli(), &durdur, |_| {}).unwrap();
        s.uygula(&mut p);
        let ilk: Vec<_> = p.tanimli_dersler.iter().map(|t| t.yerlesim.clone()).collect();
        // Birkaç dersi kaldır, gerisini sabitle
        for t in p.tanimli_dersler.iter_mut().step_by(5) {
            t.yerlesim = None;
        }
        let ayar = CozucuAyarlari { yerlesmisleri_sabitle: true, ..hizli() };
        let s2 = coz(&p, &ayar, &durdur, |_| {}).unwrap();
        assert!(s2.durum.cozum_var());
        for (i, (t, y)) in p.tanimli_dersler.iter().zip(&s2.yerlesimler).enumerate() {
            if let Some(eski) = &t.yerlesim {
                let a = TanimliDers::yerlesimi_normallestir(&t.bolumler, eski);
                let b = TanimliDers::yerlesimi_normallestir(&t.bolumler, y.as_ref().unwrap());
                assert_eq!(a, b, "ders {i} yer değiştirdi");
                assert_eq!(Some(eski.clone()), ilk[i].clone().map(|v| v));
            }
        }
    }

    #[test]
    fn durdur_bayragi_aramayi_keser() {
        let p = ornek::ornek_program(12, 5);
        let durdur = std::sync::Arc::new(AtomicBool::new(false));
        let d2 = durdur.clone();
        let zamanlayici = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            d2.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        let ayar = CozucuAyarlari { sure_siniri_sn: 600.0, ..Default::default() };
        let s = coz(&p, &ayar, &durdur, |_| {}).unwrap();
        zamanlayici.join().unwrap();
        assert!(s.sure_sn < 30.0, "durdurma çalışmadı: {} sn", s.sure_sn);
        // Kullanıcının bayrağı köprü tarafından değiştirilmemeli
        assert!(durdur.load(std::sync::atomic::Ordering::Relaxed));
    }
}
