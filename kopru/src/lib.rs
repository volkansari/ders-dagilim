//! OR-Tools'a bağlanan tek parça: `cpp/dd_cpsat.cc` köprüsünü paylaşımlı
//! kitaplık olarak dışa açar.
//!
//! Ana uygulama OR-Tools'a bağlı değildir; bu kitaplığı dağıtım başlatılınca
//! yükler (bkz. ana paketteki `cozucu/ortools.rs`). Böylece uygulama OR-Tools
//! kurulu olmadan da açılır.

use std::ffi::c_void;

type GeriCagri = unsafe extern "C" fn(*mut c_void, *const u8, usize);

extern "C" {
    fn dd_cpsat_coz(
        model: *const u8,
        model_uzunluk: usize,
        parametre: *const u8,
        parametre_uzunluk: usize,
        durdur: *const c_void,
        geri_cagri: Option<GeriCagri>,
        kullanici: *mut c_void,
        cikti_uzunluk: *mut usize,
    ) -> *mut u8;
    fn dd_cpsat_birak(tampon: *mut u8);
}

/// # Safety
/// Koşullar `cpp/dd_cpsat.cc` içindeki `dd_cpsat_coz` ile aynıdır.
#[no_mangle]
pub unsafe extern "C" fn dd_kopru_coz(
    model: *const u8,
    model_uzunluk: usize,
    parametre: *const u8,
    parametre_uzunluk: usize,
    durdur: *const c_void,
    geri_cagri: Option<GeriCagri>,
    kullanici: *mut c_void,
    cikti_uzunluk: *mut usize,
) -> *mut u8 {
    dd_cpsat_coz(
        model,
        model_uzunluk,
        parametre,
        parametre_uzunluk,
        durdur,
        geri_cagri,
        kullanici,
        cikti_uzunluk,
    )
}

/// # Safety
/// `tampon`, `dd_kopru_coz` tarafından döndürülmüş olmalı ve bir kez bırakılmalıdır.
#[no_mangle]
pub unsafe extern "C" fn dd_kopru_birak(tampon: *mut u8) {
    dd_cpsat_birak(tampon)
}
