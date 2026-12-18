use axum::http::StatusCode;
use axum_test::TestServer;
use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, Mutex, RwLock};
use tunly::{
    create_app, token_store::TokenStore, AppState, AuthMode, ClientToServer, Metrics,
    ProxyResponse, ServerToClient, SessionState,
};

#[tokio::test]
async fn test_concurrent_proxy_flooding() {
    let state = Arc::new(AppState {
        started_at: Instant::now(),
        _token: String::new(),
        req_id: AtomicU64::new(1),
        auth_mode: AuthMode::Ephemeral,
        jwt_secret: vec![0u8; 32],
        issued_tokens: Mutex::new(HashMap::new()),
        sessions: RwLock::new(HashMap::new()),
        seen_sessions: Mutex::new(HashMap::new()),
        rl: Mutex::new(HashMap::new()),
        proxy_rl: Mutex::new(HashMap::new()),
        allow_token_query: false,
        internal_key: None,
        admin_key: None,
        token_store: Arc::new(Mutex::new(TokenStore::in_memory().unwrap())),
        metrics: Metrics::new(),
    });

    let (tx, mut rx) = mpsc::channel(100);
    let session = Arc::new(SessionState {
        outbound_tx: tx,
        permissions: ["tunnel:connect".to_string(), "tunnel:proxy".to_string()]
            .into_iter()
            .collect(),
        pending: Mutex::new(HashMap::new()),
        _created_at: Instant::now(),
        last_seen: Mutex::new(Instant::now()),
        access_log: Mutex::new(Vec::new()),
        request_count: AtomicU64::new(0),
        bytes_in: AtomicU64::new(0),
        bytes_out: AtomicU64::new(0),
    });

    let sid = "concurrent-test-session".to_string();
    state
        .sessions
        .write()
        .await
        .insert(sid.clone(), session.clone());

    // Background task to respond to all incoming proxy requests
    let session_clone = session.clone();
    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            match msg {
                ServerToClient::ProxyRequest(req) => {
                    let mut pending = session_clone.pending.lock().await;
                    if let Some(otx) = pending.remove(&req.id) {
                        let _ = otx.send(ClientToServer::ProxyResponse(ProxyResponse {
                            id: req.id,
                            status: 200,
                            headers: vec![],
                            body_b64: String::new(),
                            is_compressed: false,
                        }));
                    }
                }
            }
        }
    });

    let app =
        create_app(state.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let server = Arc::new(TestServer::new(app));

    let mut handles = vec![];
    for _ in 0..50 {
        let server = server.clone();
        let sid = sid.clone();
        handles.push(tokio::spawn(async move {
            let url = format!("/s/{}/", sid);
            let response = server.get(&url).await;
            assert_eq!(response.status_code(), StatusCode::OK);
        }));
    }

    for h in handles {
        h.await.unwrap();
    }
}

#[tokio::test]
async fn test_server_health_check() {
    let state = Arc::new(AppState {
        started_at: Instant::now() - Duration::from_secs(2),
        _token: String::new(),
        req_id: AtomicU64::new(1),
        auth_mode: AuthMode::Ephemeral,
        jwt_secret: vec![0u8; 32],
        issued_tokens: Mutex::new(HashMap::new()),
        sessions: RwLock::new(HashMap::new()),
        seen_sessions: Mutex::new(HashMap::new()),
        rl: Mutex::new(HashMap::new()),
        proxy_rl: Mutex::new(HashMap::new()),
        allow_token_query: false,
        internal_key: None,
        admin_key: None,
        token_store: Arc::new(Mutex::new(TokenStore::in_memory().unwrap())),
        metrics: Metrics::new(),
    });

    let app =
        create_app(state.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let server = TestServer::new(app);

    let response = server.get("/health").await;
    assert_eq!(response.status_code(), StatusCode::OK);
    let body: serde_json::Value = response.json();
    assert_eq!(body["status"], "ok");
    assert!(body["uptime_secs"].as_u64().unwrap() >= 2);

    let response = server.get("/ready").await;
    assert_eq!(response.status_code(), StatusCode::OK);
    let body: serde_json::Value = response.json();
    assert_eq!(body["status"], "ready");

    let response = server.get("/healthz").await;
    assert_eq!(response.status_code(), StatusCode::OK);
    assert_eq!(response.text(), "ok");

    let response = server.get("/admin/tokens").await;
    assert_eq!(response.status_code(), StatusCode::SERVICE_UNAVAILABLE);

    let response = server.get("/api/stats").await;
    let body: serde_json::Value = response.json();
    assert!(body["uptime_secs"].as_u64().unwrap() >= 2);

    let response = server.get("/metrics").await;
    assert_eq!(response.status_code(), StatusCode::OK);
    let body = response.text();
    for metric in [
        "tunly_tunnels_total",
        "tunly_tunnels_online",
        "tunly_connections_total",
        "tunly_active_connections",
        "tunly_requests_total",
        "tunly_request_errors_total",
        "tunly_request_latency",
        "tunly_bytes_in_total",
        "tunly_bytes_out_total",
        "tunly_reconnects_total",
        "tunly_auth_failures_total",
        "tunly_rate_limited_total",
    ] {
        assert!(body.contains(metric), "missing metric {metric}");
    }
}

#[tokio::test]
async fn test_tunnel_health_reports_recent_errors_and_disconnects() {
    let state = Arc::new(AppState {
        started_at: Instant::now(),
        _token: String::new(),
        req_id: AtomicU64::new(1),
        auth_mode: AuthMode::Ephemeral,
        jwt_secret: vec![0u8; 32],
        issued_tokens: Mutex::new(HashMap::new()),
        sessions: RwLock::new(HashMap::new()),
        seen_sessions: Mutex::new(HashMap::new()),
        rl: Mutex::new(HashMap::new()),
        proxy_rl: Mutex::new(HashMap::new()),
        allow_token_query: false,
        internal_key: None,
        admin_key: None,
        token_store: Arc::new(Mutex::new(TokenStore::in_memory().unwrap())),
        metrics: Metrics::new(),
    });

    let (tx, rx) = mpsc::channel(1);
    let session = Arc::new(SessionState {
        outbound_tx: tx,
        permissions: ["tunnel:connect".to_string(), "tunnel:proxy".to_string()]
            .into_iter()
            .collect(),
        pending: Mutex::new(HashMap::new()),
        _created_at: Instant::now() - Duration::from_secs(3),
        last_seen: Mutex::new(Instant::now() - Duration::from_secs(2)),
        access_log: Mutex::new(vec![
            tunly::AccessLogEntry {
                method: "GET".to_string(),
                uri: "/ok".to_string(),
                status: 200,
                dur_ms: 10,
                bytes_in: 0,
                bytes_out: 0,
            },
            tunly::AccessLogEntry {
                method: "GET".to_string(),
                uri: "/failed".to_string(),
                status: 502,
                dur_ms: 10,
                bytes_in: 0,
                bytes_out: 0,
            },
        ]),
        request_count: AtomicU64::new(2),
        bytes_in: AtomicU64::new(0),
        bytes_out: AtomicU64::new(0),
    });
    state
        .sessions
        .write()
        .await
        .insert("health-test".to_string(), session);

    let app =
        create_app(state.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let server = TestServer::new(app);

    let response = server.get("/api/tunnels/health-test/health").await;
    assert_eq!(response.status_code(), StatusCode::OK);
    let body: serde_json::Value = response.json();
    assert_eq!(body["healthy"], true);
    assert_eq!(body["connection_state"], "connected");
    assert_eq!(body["sampled_requests"], 2);
    assert_eq!(body["error_rate"], 0.5);
    assert!(body["last_seen_secs_ago"].as_u64().unwrap() >= 2);
    assert!(body["uptime_secs"].as_u64().unwrap() >= 3);

    drop(rx);
    let response = server.get("/api/tunnels/health-test/health").await;
    assert_eq!(response.status_code(), StatusCode::SERVICE_UNAVAILABLE);
    let body: serde_json::Value = response.json();
    assert_eq!(body["healthy"], false);
    assert_eq!(body["connection_state"], "disconnected");

    let response = server.get("/api/tunnels/missing/health").await;
    assert_eq!(response.status_code(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_managed_token_admin_api_hides_secrets_and_supports_rotation() {
    let state = Arc::new(AppState {
        started_at: Instant::now(),
        _token: String::new(),
        req_id: AtomicU64::new(1),
        auth_mode: AuthMode::Ephemeral,
        jwt_secret: vec![0u8; 32],
        issued_tokens: Mutex::new(HashMap::new()),
        sessions: RwLock::new(HashMap::new()),
        seen_sessions: Mutex::new(HashMap::new()),
        rl: Mutex::new(HashMap::new()),
        proxy_rl: Mutex::new(HashMap::new()),
        allow_token_query: false,
        internal_key: None,
        admin_key: Some("admin-test-key".to_string()),
        token_store: Arc::new(Mutex::new(TokenStore::in_memory().unwrap())),
        metrics: Metrics::new(),
    });
    let app =
        create_app(state.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let server = TestServer::new(app);

    let unauthorized = server.get("/admin/tokens").await;
    assert_eq!(unauthorized.status_code(), StatusCode::UNAUTHORIZED);

    let created = server
        .post("/admin/tokens")
        .add_header("x-admin-key", "admin-test-key")
        .json(&serde_json::json!({
            "created_by": "test",
            "expires_in_secs": 3600,
            "permissions": ["tunnel:connect", "tunnel:proxy"]
        }))
        .await;
    assert_eq!(created.status_code(), StatusCode::CREATED);
    assert_eq!(created.headers()["cache-control"], "no-store");
    let created: serde_json::Value = created.json();
    let secret = created["token"].as_str().unwrap().to_string();
    let id = created["metadata"]["id"].as_str().unwrap().to_string();

    let listed = server
        .get("/admin/tokens")
        .add_header("x-admin-key", "admin-test-key")
        .await;
    assert_eq!(listed.status_code(), StatusCode::OK);
    let listed: serde_json::Value = listed.json();
    assert_eq!(listed[0]["id"], id);
    assert!(listed[0].get("token").is_none());
    assert!(!listed.to_string().contains(&secret));

    let rotated = server
        .post("/admin/tokens/rotate")
        .add_header("x-admin-key", "admin-test-key")
        .json(&serde_json::json!({ "id": id }))
        .await;
    assert_eq!(rotated.status_code(), StatusCode::CREATED);
    let rotated: serde_json::Value = rotated.json();
    assert_ne!(rotated["token"].as_str().unwrap(), secret);
    assert_eq!(rotated["metadata"]["permissions"][0], "tunnel:connect");

    let revoked = server
        .post("/admin/tokens/revoke")
        .add_header("x-admin-key", "admin-test-key")
        .json(&serde_json::json!({ "id": rotated["metadata"]["id"] }))
        .await;
    assert_eq!(revoked.status_code(), StatusCode::OK);
}

#[tokio::test]
async fn test_proxy_rate_limiting() {
    let state = Arc::new(AppState {
        started_at: Instant::now(),
        _token: String::new(),
        req_id: AtomicU64::new(1),
        auth_mode: AuthMode::Ephemeral,
        jwt_secret: vec![0u8; 32],
        issued_tokens: Mutex::new(HashMap::new()),
        sessions: RwLock::new(HashMap::new()),
        seen_sessions: Mutex::new(HashMap::new()),
        rl: Mutex::new(HashMap::new()),
        proxy_rl: Mutex::new(HashMap::new()),
        internal_key: None,
        admin_key: None,
        token_store: Arc::new(Mutex::new(TokenStore::in_memory().unwrap())),
        allow_token_query: false,
        metrics: Metrics::new(),
    });

    let app =
        create_app(state.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let server = TestServer::new(app);

    // Send 120 requests to a proxy route.
    // They will fail with 503 "no tunnel client for session" but should still count towards rate limit.
    for _ in 0..120 {
        let response = server.get("/s/session123/").await;
        assert_eq!(response.status_code(), StatusCode::SERVICE_UNAVAILABLE);
    }

    // 121st request should be 429
    let response = server.get("/s/session123/").await;
    assert_eq!(response.status_code(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn test_body_size_limit() {
    let state = Arc::new(AppState {
        started_at: Instant::now(),
        _token: String::new(),
        req_id: AtomicU64::new(1),
        auth_mode: AuthMode::Ephemeral,
        jwt_secret: vec![0u8; 32],
        issued_tokens: Mutex::new(HashMap::new()),
        sessions: RwLock::new(HashMap::new()),
        seen_sessions: Mutex::new(HashMap::new()),
        rl: Mutex::new(HashMap::new()),
        proxy_rl: Mutex::new(HashMap::new()),
        allow_token_query: false,
        internal_key: None,
        admin_key: None,
        token_store: Arc::new(Mutex::new(TokenStore::in_memory().unwrap())),
        metrics: Metrics::new(),
    });

    // Mock a session to reach the body size limit check in proxy_logic
    let (tx, _rx) = mpsc::channel(1);
    let session = Arc::new(SessionState {
        outbound_tx: tx,
        permissions: ["tunnel:connect".to_string(), "tunnel:proxy".to_string()]
            .into_iter()
            .collect(),
        pending: Mutex::new(HashMap::new()),
        _created_at: Instant::now(),
        last_seen: Mutex::new(Instant::now()),
        access_log: Mutex::new(Vec::new()),
        request_count: AtomicU64::new(0),
        bytes_in: AtomicU64::new(0),
        bytes_out: AtomicU64::new(0),
    });

    state
        .sessions
        .write()
        .await
        .insert("test-session".to_string(), session);

    let app =
        create_app(state.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let server = TestServer::new(app);

    // Create a 2.1 MB body
    let large_body = vec![0u8; 2100 * 1024];

    let response = server
        .post("/s/test-session/")
        .add_header(axum::http::header::CONTENT_TYPE, "application/octet-stream")
        .bytes(large_body.into())
        .await;

    assert_eq!(response.status_code(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn test_jwt_auth_flow() {
    let state = Arc::new(AppState {
        started_at: Instant::now(),
        _token: String::new(),
        req_id: AtomicU64::new(1),
        auth_mode: AuthMode::Ephemeral,
        jwt_secret: vec![0u8; 32],
        issued_tokens: Mutex::new(HashMap::new()),
        sessions: RwLock::new(HashMap::new()),
        seen_sessions: Mutex::new(HashMap::new()),
        rl: Mutex::new(HashMap::new()),
        proxy_rl: Mutex::new(HashMap::new()),
        allow_token_query: true,
        internal_key: None,
        admin_key: None,
        token_store: Arc::new(Mutex::new(TokenStore::in_memory().unwrap())),
        metrics: Metrics::new(),
    });

    let app =
        create_app(state.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let server = TestServer::new(app);

    // 1. Get Token
    let token_resp = server.get("/token").await;
    assert_eq!(token_resp.status_code(), StatusCode::OK);
    let body: tunly::TokenResponse = token_resp.json();
    let token = body.token;
    let sid = body.session;

    // 2. Validate token in WS upgrade (using query param since we enabled it)
    // Note: TestServer doesn't easily support actual WS upgrades in this context,
    // but it triggers the route handler.
    // Handlers that return response (like ws_handler) will return UNAUTHORIZED if token fails.

    let ws_url = format!("/ws?sid={}&token={}", sid, token);
    let ws_resp = server
        .get(&ws_url)
        .add_header(axum::http::header::UPGRADE, "websocket")
        .add_header(axum::http::header::CONNECTION, "upgrade")
        .add_header(
            axum::http::header::SEC_WEBSOCKET_KEY,
            "dGhlIHNhbXBsZSBub25jZQ==",
        )
        .add_header(axum::http::header::SEC_WEBSOCKET_VERSION, "13")
        .await;
    // If it gets past auth, it will try to upgrade.
    // In TestServer, if it returns 200 or 101, it means it passed auth.
    // However, ws_handler returns `Response` which might be 101 Switching Protocols.
    assert!(
        ws_resp.status_code() == StatusCode::SWITCHING_PROTOCOLS
            || ws_resp.status_code() == StatusCode::OK
    );

    // 3. Try to reuse same token (should fail)
    let ws_resp_retry = server
        .get(&ws_url)
        .add_header(axum::http::header::UPGRADE, "websocket")
        .add_header(axum::http::header::CONNECTION, "upgrade")
        .add_header(
            axum::http::header::SEC_WEBSOCKET_KEY,
            "dGhlIHNhbXBsZSBub25jZQ==",
        )
        .add_header(axum::http::header::SEC_WEBSOCKET_VERSION, "13")
        .await;
    assert_eq!(ws_resp_retry.status_code(), StatusCode::UNAUTHORIZED);
}

#[test]
fn test_compression_utils() {
    let large_data = "Tunly compression test ".repeat(100);
    let (b64, compressed) = tunly::compress_body(large_data.as_bytes());
    assert!(compressed, "Data should be compressed");

    let decompressed = tunly::decompress_body(&b64, compressed);
    assert_eq!(large_data.as_bytes(), decompressed.as_slice());
}

#[test]
fn test_no_compression_for_small_data() {
    let small_data = b"small data";
    let (b64, compressed) = tunly::compress_body(small_data);
    assert!(!compressed, "Small data should not be compressed");

    let decompressed = tunly::decompress_body(&b64, compressed);
    assert_eq!(small_data, decompressed.as_slice());
}
