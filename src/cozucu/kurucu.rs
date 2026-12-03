//! CP-SAT modelini (CpModelProto) kurmak için küçük bir yardımcı.
//! Yalnızca bu programın ihtiyaç duyduğu kısıt türlerini içerir.

use super::proto::{self, constraint_proto::Constraint as K};

/// Mantıksal değişken (literal). Negatif değer, değişkenin değilini gösterir
/// (CP-SAT gösterimi: ¬x = -x-1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Bool(i32);

impl Bool {
    pub fn degil(self) -> Bool {
        Bool(-self.0 - 1)
    }
    pub fn indeks(self) -> i32 {
        self.0
    }
}

/// Doğrusal ifade: Σ katsayı·değişken + sabit. Değişkenler daima pozitif
/// (değilsiz) tutulur.
#[derive(Clone, Debug, Default)]
pub struct Ifade {
    degiskenler: Vec<i32>,
    katsayilar: Vec<i64>,
    sabit: i64,
}

impl Ifade {
    pub fn yeni() -> Self {
        Self::default()
    }

    pub fn terim(mut self, katsayi: i64, b: Bool) -> Self {
        self.ekle(katsayi, b);
        self
    }

    pub fn ekle(&mut self, katsayi: i64, b: Bool) {
        if katsayi == 0 {
            return;
        }
        if b.0 >= 0 {
            self.degiskenler.push(b.0);
            self.katsayilar.push(katsayi);
        } else {
            // k·¬x = k − k·x
            self.sabit += katsayi;
            self.degiskenler.push(b.degil().0);
            self.katsayilar.push(-katsayi);
        }
    }

    pub fn ekle_ifade(&mut self, katsayi: i64, diger: &Ifade) {
        for (v, k) in diger.degiskenler.iter().zip(&diger.katsayilar) {
            self.degiskenler.push(*v);
            self.katsayilar.push(k * katsayi);
        }
        self.sabit += diger.sabit * katsayi;
    }

    pub fn bos_mu(&self) -> bool {
        self.degiskenler.is_empty()
    }

    pub fn terim_sayisi(&self) -> usize {
        self.degiskenler.len()
    }
}

#[derive(Default)]
pub struct ModelKurucu {
    pub(crate) proto: proto::CpModelProto,
}

impl ModelKurucu {
    pub fn yeni() -> Self {
        Self::default()
    }

    pub fn degisken_sayisi(&self) -> usize {
        self.proto.variables.len()
    }

    pub fn kisit_sayisi(&self) -> usize {
        self.proto.constraints.len()
    }

    pub fn yeni_bool(&mut self, ad: impl Into<String>) -> Bool {
        let i = self.proto.variables.len() as i32;
        self.proto.variables.push(proto::IntegerVariableProto { name: ad.into(), domain: vec![0, 1] });
        Bool(i)
    }

    fn kisit_ekle(&mut self, k: K) -> usize {
        self.proto.constraints.push(proto::ConstraintProto {
            name: String::new(),
            enforcement_literal: Vec::new(),
            constraint: Some(k),
        });
        self.proto.constraints.len() - 1
    }

    /// alt ≤ ifade ≤ ust
    pub fn dogrusal(&mut self, ifade: &Ifade, alt: i64, ust: i64) -> usize {
        let kaydir = |x: i64| {
            if x == i64::MIN || x == i64::MAX {
                x
            } else {
                x - ifade.sabit
            }
        };
        self.kisit_ekle(K::Linear(proto::LinearConstraintProto {
            vars: ifade.degiskenler.clone(),
            coeffs: ifade.katsayilar.clone(),
            domain: vec![kaydir(alt), kaydir(ust)],
        }))
    }

    /// Kısıt yalnızca verilen literallerin tümü doğruysa geçerli olur.
    pub fn sadece_eger(&mut self, kisit: usize, literaller: &[Bool]) {
        self.proto.constraints[kisit].enforcement_literal.extend(literaller.iter().map(|b| b.0));
    }

    pub fn en_fazla_bir(&mut self, literaller: &[Bool]) -> usize {
        self.kisit_ekle(K::AtMostOne(proto::BoolArgumentProto { literals: literaller.iter().map(|b| b.0).collect() }))
    }

    pub fn tam_bir(&mut self, literaller: &[Bool]) -> usize {
        self.kisit_ekle(K::ExactlyOne(proto::BoolArgumentProto { literals: literaller.iter().map(|b| b.0).collect() }))
    }

    /// a → b
    pub fn ima(&mut self, a: Bool, b: Bool) -> usize {
        self.kisit_ekle(K::BoolOr(proto::BoolArgumentProto { literals: vec![a.degil().0, b.0] }))
    }

    /// Literali sabit bir değere bağlar.
    pub fn sabitle(&mut self, b: Bool, deger: bool) -> usize {
        let l = if deger { b } else { b.degil() };
        self.kisit_ekle(K::BoolAnd(proto::BoolArgumentProto { literals: vec![l.0] }))
    }

    /// İfadeyi en büyükler.
    pub fn enbuyukle(&mut self, ifade: &Ifade) {
        self.proto.objective = Some(proto::CpObjectiveProto {
            vars: ifade.degiskenler.clone(),
            coeffs: ifade.katsayilar.iter().map(|k| -k).collect(),
            offset: -(ifade.sabit as f64),
            scaling_factor: -1.0,
            ..Default::default()
        });
    }

    pub fn ipucu(&mut self, b: Bool, deger: bool) {
        let ip = self.proto.solution_hint.get_or_insert_with(Default::default);
        let (v, d) = if b.0 >= 0 { (b.0, deger) } else { (b.degil().0, !deger) };
        ip.vars.push(v);
        ip.values.push(d as i64);
    }
}

pub fn deger(yanit: &proto::CpSolverResponse, b: Bool) -> bool {
    if b.0 >= 0 {
        yanit.solution.get(b.0 as usize).copied().unwrap_or(0) != 0
    } else {
        !deger(yanit, b.degil())
    }
}
