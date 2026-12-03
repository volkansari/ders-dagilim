//! Yerel tarayıcı köprüsü.
//!
//! Yalnızca 127.0.0.1 üzerinde dinler. Tarayıcıyla senkronizasyon varsayılan
//! olarak kapalıdır ve masaüstü arayüzünden açıkça izin verilmelidir.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, RwLock};

use axum::{
    extract::State,
    http::StatusCode,
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use tokio::runtime::Runtime;

const PORT: u16 = 41731;

#[derive(Clone, Default)]
struct BridgeInner {
    durak: Arc<RwLock<BridgeData>>,
}

#[derive(Default)]
struct BridgeData {
    pairing_code: String,
    paired: bool,
    sync_enabled: bool,
    program_bytes: Option<Vec<u8>>,
    import_bytes: Option<Vec<u8>>,
    import_error: Option<String>,
    revision: u64,
}

#[derive(Serialize)]
struct StatusResponse {
    paired: bool,
    sync_enabled: bool,
    has_program: bool,
    revision: u64,
}

#[derive(Deserialize)]
struct PairRequest {
    code: String,
}

#[derive(Serialize)]
struct PairResponse {
    ok: bool,
}

#[derive(Deserialize)]
struct ImportRequest {
    dprg_base64: String,
}

#[derive(Serialize)]
struct ImportResponse {
    ok: bool,
    error: Option<String>,
}

pub struct WebBridge {
    runtime: Option<Runtime>,
    data: Arc<RwLock<BridgeData>>,
}

impl WebBridge {
    pub fn baslat() -> Result<Self, String> {
        let code = format!("{:06}", fastrand_code() % 1_000_000);
        let data = Arc::new(RwLock::new(BridgeData {
            pairing_code: code,
            ..Default::default()
        }));
        let state = BridgeInner {
            durak: data.clone(),
        };

        let app = Router::new()
            .route("/", get(web_page))
            .route("/api/status", get(status))
            .route("/api/pair", post(pair))
            .route("/api/program", get(get_program).post(import_program))
            .with_state(state);

        let runtime = Runtime::new().map_err(|e| format!("Web köprüsü çalıştırılamadı: {e}"))?;
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), PORT);
        let runtime_state = runtime.handle().clone();
        runtime_state.spawn(async move {
            let listener = match tokio::net::TcpListener::bind(addr).await {
                Ok(listener) => listener,
                Err(_) => return,
            };
            let _ = axum::serve(listener, app).await;
        });
        Ok(Self {
            runtime: Some(runtime),
            data,
        })
    }

    pub fn durdur(&mut self) {
        self.runtime.take();
    }

    pub fn calisiyor(&self) -> bool {
        self.runtime.is_some()
    }

    pub fn eslestirme_kodu(&self) -> String {
        self.data
            .read()
            .map(|d| d.pairing_code.clone())
            .unwrap_or_default()
    }

    pub fn eslestirildi_mi(&self) -> bool {
        self.data.read().map(|d| d.paired).unwrap_or(false)
    }

    pub fn senkronizasyon(&self) -> bool {
        self.data.read().map(|d| d.sync_enabled).unwrap_or(false)
    }

    pub fn senkronizasyonu_ayarla(&mut self, enabled: bool) {
        if let Ok(mut d) = self.data.write() {
            d.sync_enabled = enabled;
        }
    }

    pub fn program_guncelle(&mut self, bytes: Vec<u8>) {
        if let Ok(mut d) = self.data.write() {
            let changed = d.program_bytes.as_ref() != Some(&bytes);
            d.program_bytes = Some(bytes);
            if changed {
                d.revision = d.revision.wrapping_add(1);
            }
        }
    }

    pub fn bekleyen_import(&self) -> Option<Vec<u8>> {
        self.data.read().ok().and_then(|d| d.import_bytes.clone())
    }

    pub fn bekleyen_importi_tamamla(&mut self) {
        if let Ok(mut d) = self.data.write() {
            d.import_bytes = None;
            d.import_error = None;
        }
    }

    pub fn bekleyen_importi_reddet(&mut self) {
        if let Ok(mut d) = self.data.write() {
            d.import_bytes = None;
        }
    }

    pub fn import_hatasi_bildir(&mut self, hata: String) {
        if let Ok(mut d) = self.data.write() {
            d.import_error = Some(hata);
        }
    }
}

fn fastrand_code() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    ((nanos as u64).wrapping_mul(6364136223846793005) >> 16) as u32
}

async fn web_page() -> Html<&'static str> {
    Html(include_str!("web_bridge.html"))
}

async fn status(State(state): State<BridgeInner>) -> impl IntoResponse {
    let d = state.durak.read().unwrap();
    Json(StatusResponse {
        paired: d.paired,
        sync_enabled: d.sync_enabled,
        has_program: d.program_bytes.is_some(),
        revision: d.revision,
    })
}

async fn pair(State(state): State<BridgeInner>, Json(req): Json<PairRequest>) -> impl IntoResponse {
    let mut d = state.durak.write().unwrap();
    if req.code.trim() == d.pairing_code {
        d.paired = true;
        (StatusCode::OK, Json(PairResponse { ok: true }))
    } else {
        (StatusCode::FORBIDDEN, Json(PairResponse { ok: false }))
    }
}

async fn get_program(State(state): State<BridgeInner>) -> impl IntoResponse {
    let d = state.durak.read().unwrap();
    if !d.paired || !d.sync_enabled {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"error":"Sync is not allowed"})),
        );
    }
    match &d.program_bytes {
        Some(bytes) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "dprg_base64": BASE64.encode(bytes),
                "revision": d.revision
            })),
        ),
        None => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error":"No program is open"})),
        ),
    }
}

async fn import_program(
    State(state): State<BridgeInner>,
    Json(req): Json<ImportRequest>,
) -> impl IntoResponse {
    let bytes = match BASE64.decode(req.dprg_base64) {
        Ok(bytes) => bytes,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ImportResponse {
                    ok: false,
                    error: Some("Base64 dosya içeriği geçersiz.".into()),
                }),
            );
        }
    };
    let mut d = state.durak.write().unwrap();
    if !d.paired || !d.sync_enabled {
        return (
            StatusCode::FORBIDDEN,
            Json(ImportResponse {
                ok: false,
                error: Some("Senkronizasyon masaüstü uygulamasında açık değil.".into()),
            }),
        );
    }
    d.import_bytes = Some(bytes);
    d.import_error = None;
    (
        StatusCode::ACCEPTED,
        Json(ImportResponse {
            ok: true,
            error: None,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::WebBridge;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::{Duration, Instant};

    #[test]
    fn yerel_web_sayfasi_servis_edilir() {
        let mut bridge = WebBridge::baslat().expect("köprü başlatılmalı");
        assert!(bridge.calisiyor());
        assert_eq!(bridge.eslestirme_kodu().len(), 6);

        let timeout = Instant::now() + Duration::from_secs(3);
        loop {
            match TcpStream::connect(("127.0.0.1", 41731)) {
                Ok(mut stream) => {
                    stream
                        .write_all(
                            b"GET /api/status HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
                        )
                        .unwrap();
                    let mut response = String::new();
                    stream.read_to_string(&mut response).unwrap();
                    assert!(response.contains("200 OK"));
                    assert!(response.contains("\"paired\":false"));
                    break;
                }
                Err(_) if Instant::now() < timeout => std::thread::sleep(Duration::from_millis(20)),
                Err(hata) => panic!("köprüye bağlanılamadı: {hata}"),
            }
        }
        bridge.durdur();
    }
}
