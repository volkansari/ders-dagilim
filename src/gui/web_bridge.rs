//! Yerel tarayıcı köprüsü.
//!
//! Yalnızca 127.0.0.1 üzerinde dinler. Tarayıcıyla senkronizasyon varsayılan
//! olarak kapalıdır ve masaüstü arayüzünden açıkça izin verilmelidir.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, RwLock};

use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use tokio::runtime::Runtime;
use tower_http::cors::CorsLayer;
use uuid::Uuid;

const PORT: u16 = 41731;

#[derive(Clone, Default)]
struct BridgeInner {
    durak: Arc<RwLock<BridgeData>>,
}

#[derive(Default)]
struct BridgeData {
    pairing_code: String,
    paired: bool,
    api_token: Option<String>,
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
    import_error: Option<String>,
}

#[derive(Deserialize)]
struct PairRequest {
    code: String,
}

#[derive(Serialize)]
struct PairResponse {
    ok: bool,
    token: Option<String>,
    error: Option<String>,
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
        let code = format!(
            "{:06}",
            u32::from_be_bytes(Uuid::new_v4().as_bytes()[..4].try_into().unwrap()) % 1_000_000
        );
        let data = Arc::new(RwLock::new(BridgeData {
            pairing_code: code,
            ..Default::default()
        }));
        let state = BridgeInner {
            durak: data.clone(),
        };

        let app = Router::new()
            .route("/api/status", get(status))
            .route("/api/pair", post(pair))
            .route("/api/program", get(get_program).post(import_program))
            .layer(cors_layer()?)
            .with_state(state);

        let runtime = Runtime::new().map_err(|e| format!("Web köprüsü çalıştırılamadı: {e}"))?;
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), PORT);
        let listener = runtime
            .block_on(tokio::net::TcpListener::bind(addr))
            .map_err(|e| format!("Web köprüsü {addr} adresine bağlanamadı: {e}"))?;
        runtime.spawn(async move {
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

fn cors_layer() -> Result<CorsLayer, String> {
    let mut origins = vec![
        "http://localhost:5000".parse().unwrap(),
        "http://127.0.0.1:5000".parse().unwrap(),
    ];
    if let Ok(origin) = std::env::var("DERSDAGILIM_WEB_ORIGIN") {
        let parsed = origin
            .parse()
            .map_err(|e| format!("DERSDAGILIM_WEB_ORIGIN geçersiz: {e}"))?;
        origins.push(parsed);
    }
    Ok(CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([axum::http::Method::GET, axum::http::Method::POST])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]))
}

async fn status(State(state): State<BridgeInner>) -> impl IntoResponse {
    let d = state.durak.read().unwrap();
    Json(StatusResponse {
        paired: d.paired,
        sync_enabled: d.sync_enabled,
        has_program: d.program_bytes.is_some(),
        revision: d.revision,
        import_error: d.import_error.clone(),
    })
}

async fn pair(State(state): State<BridgeInner>, Json(req): Json<PairRequest>) -> impl IntoResponse {
    let mut d = state.durak.write().unwrap();
    if !d.paired && req.code.trim() == d.pairing_code {
        d.paired = true;
        d.pairing_code.clear();
        let token = Uuid::new_v4().simple().to_string();
        d.api_token = Some(token.clone());
        (
            StatusCode::OK,
            Json(PairResponse {
                ok: true,
                token: Some(token),
                error: None,
            }),
        )
    } else {
        (
            StatusCode::FORBIDDEN,
            Json(PairResponse {
                ok: false,
                token: None,
                error: Some("Eşleştirme kodu yanlış.".into()),
            }),
        )
    }
}

fn yetkili(headers: &HeaderMap, data: &BridgeData) -> bool {
    let Some(token) = &data.api_token else {
        return false;
    };
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        == Some(token.as_str())
}

async fn get_program(State(state): State<BridgeInner>, headers: HeaderMap) -> impl IntoResponse {
    let d = state.durak.read().unwrap();
    if !yetkili(&headers, &d) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error":"Pairing is required"})),
        );
    }
    if !d.sync_enabled {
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
    headers: HeaderMap,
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
    if !yetkili(&headers, &d) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(ImportResponse {
                ok: false,
                error: Some("Önce masaüstü uygulamasıyla eşleştirin.".into()),
            }),
        );
    }
    if !d.sync_enabled {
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

    fn request(path: &str, method: &str, body: &str, headers: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", 41731)).unwrap();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n{headers}Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    #[test]
    fn flutter_api_eslestirme_ve_yetkilendirmeyi_dogrular() {
        let mut bridge = WebBridge::baslat().expect("köprü başlatılmalı");
        assert!(bridge.calisiyor());
        assert_eq!(bridge.eslestirme_kodu().len(), 6);

        let timeout = Instant::now() + Duration::from_secs(3);
        loop {
            match TcpStream::connect(("127.0.0.1", 41731)) {
                Ok(_) => {
                    let response = request("/api/status", "GET", "", "");
                    assert!(response.contains("200 OK"));
                    assert!(response.contains("\"paired\":false"));
                    break;
                }
                Err(_) if Instant::now() < timeout => std::thread::sleep(Duration::from_millis(20)),
                Err(hata) => panic!("köprüye bağlanılamadı: {hata}"),
            }
        }

        let unauthorized = request("/api/program", "GET", "", "");
        assert!(unauthorized.contains("401 Unauthorized"));

        let preflight = request(
            "/api/program",
            "OPTIONS",
            "",
            "Origin: http://localhost:5000\r\nAccess-Control-Request-Method: POST\r\nAccess-Control-Request-Headers: authorization,content-type\r\n",
        );
        assert!(preflight.contains("200 OK"));
        assert!(preflight
            .to_ascii_lowercase()
            .contains("access-control-allow-origin: http://localhost:5000"));

        let code = bridge.eslestirme_kodu();
        let body = format!(r#"{{"code":"{code}"}}"#);
        let paired = request(
            "/api/pair",
            "POST",
            &body,
            "Content-Type: application/json\r\n",
        );
        assert!(paired.contains("200 OK"));
        assert!(paired.contains("\"token\":"));
        assert!(bridge.eslestirme_kodu().is_empty());
        let response_body = paired.split("\r\n\r\n").nth(1).unwrap();
        let pair_response = serde_json::from_str::<serde_json::Value>(response_body).unwrap();
        let token = pair_response["token"].as_str().unwrap();
        let authorized = request(
            "/api/program",
            "GET",
            "",
            &format!("Authorization: Bearer {token}\r\n"),
        );
        assert!(authorized.contains("403 Forbidden"));

        let replay = request(
            "/api/pair",
            "POST",
            &body,
            "Content-Type: application/json\r\n",
        );
        assert!(replay.contains("403 Forbidden"));
        bridge.durdur();
    }
}
