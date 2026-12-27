//! `kopru/cpp/dd_cpsat.cc` köprüsünün güvenli Rust sarmalayıcısı.

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::AtomicBool;

use prost::Message;

use super::{ortools, proto};

unsafe extern "C" fn kopru_geri_cagri(kullanici: *mut c_void, veri: *const u8, uzunluk: usize) {
    // C++ tarafına panik sızmaması için yakalanır.
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let f = &mut *(kullanici as *mut &mut (dyn FnMut(proto::CpSolverResponse) + Send));
        let dilim = std::slice::from_raw_parts(veri, uzunluk);
        if let Ok(yanit) = proto::CpSolverResponse::decode(dilim) {
            f(yanit);
        }
    }));
}

/// Modeli OR-Tools CP-SAT ile çözer.
///
/// * `durdur` true yapıldığında arama durur ve en iyi çözüm döner.
/// * `her_cozumde` her yeni çözüm bulunduğunda (çözücünün iş parçacığında) çağrılır.
pub fn coz(
    model: &proto::CpModelProto,
    parametreler: &proto::SatParameters,
    durdur: &AtomicBool,
    mut her_cozumde: impl FnMut(proto::CpSolverResponse) + Send,
) -> Result<proto::CpSolverResponse, String> {
    let kopru = ortools::kopru()?;
    let model_bayt = model.encode_to_vec();
    let param_bayt = parametreler.encode_to_vec();
    let mut f: &mut (dyn FnMut(proto::CpSolverResponse) + Send) = &mut her_cozumde;
    let mut uzunluk: usize = 0;
    // SAFETY: tüm işaretçiler çağrı süresince geçerlidir; köprü çağrı
    // bitmeden geri çağrıyı kullanmayı bırakır.
    let tampon = unsafe {
        (kopru.coz)(
            model_bayt.as_ptr(),
            model_bayt.len(),
            param_bayt.as_ptr(),
            param_bayt.len(),
            durdur as *const AtomicBool,
            Some(kopru_geri_cagri),
            &mut f as *mut _ as *mut c_void,
            &mut uzunluk,
        )
    };
    if tampon.is_null() {
        return Err("OR-Tools modeli çözemedi (model veya parametreler okunamadı).".into());
    }
    let sonuc = {
        let dilim = unsafe { std::slice::from_raw_parts(tampon, uzunluk) };
        proto::CpSolverResponse::decode(dilim).map_err(|e| format!("Çözücü yanıtı çözülemedi: {e}"))
    };
    unsafe { (kopru.birak)(tampon) };
    sonuc
}
