use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rcgen::generate_simple_self_signed;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, Error as TlsError, ServerConfig,
    ServerConnection, SignatureScheme, StreamOwned,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use socket2::{Domain, Protocol, Socket, Type};

pub const LOCALSEND_PORT: u16 = 53317;
pub const DISKPULSE_FALLBACK_PORT: u16 = 39481;
const MULTICAST_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 167);
const HEADER_LIMIT: usize = 32 * 1024;
const JSON_BODY_LIMIT: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanPeer {
    pub alias: String,
    pub ip: String,
    pub port: u16,
    pub protocol: String,
    pub device_model: String,
    pub device_type: String,
    pub fingerprint: String,
    pub last_seen_ms: u64,
}

#[derive(Debug, Clone)]
pub struct TransferProgress {
    pub done_files: usize,
    pub total_files: usize,
    pub current_name: String,
    pub sent_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone)]
pub enum LanEvent {
    ListeningPort(u16),
    ReceivedFile { name: String, bytes: u64, path: PathBuf },
    Info(String),
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub alias: String,
    pub version: String,
    #[serde(default)]
    pub device_model: Option<String>,
    #[serde(default)]
    pub device_type: Option<String>,
    pub fingerprint: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_protocol")]
    pub protocol: String,
    #[serde(default)]
    pub download: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub announce: Option<bool>,
}

fn default_port() -> u16 {
    LOCALSEND_PORT
}

fn default_protocol() -> String {
    "https".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrepareFileMeta {
    id: String,
    file_name: String,
    size: u64,
    #[serde(default)]
    file_type: Option<String>,
    #[serde(default)]
    sha256: Option<String>,
    #[serde(default)]
    preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrepareUploadRequest {
    info: DeviceInfo,
    files: BTreeMap<String, PrepareFileMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrepareUploadResponse {
    session_id: String,
    files: HashMap<String, String>,
}

struct TlsIdentity {
    server_config: Arc<ServerConfig>,
    client_config: Arc<ClientConfig>,
    fingerprint: String,
}

#[allow(deprecated)]
fn ring_provider() -> CryptoProvider {
    rustls::crypto::ring::default_provider()
}

#[derive(Debug)]
struct AcceptAnyLanCert(Arc<CryptoProvider>);

impl ServerCertVerifier for AcceptAnyLanCert {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        if end_entity.as_ref().is_empty() {
            return Err(TlsError::InvalidCertificate(rustls::CertificateError::BadEncoding));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

fn tls_identity() -> Result<Arc<TlsIdentity>, String> {
    static TLS: OnceLock<Result<Arc<TlsIdentity>, String>> = OnceLock::new();
    TLS.get_or_init(|| {
        let provider = Arc::new(ring_provider());
        let ck = generate_simple_self_signed(vec![
            "localhost".to_string(),
            "diskpulse.local".to_string(),
        ])
        .map_err(|e| format!("TLS cert gen: {e}"))?;

        let cert_der = CertificateDer::from(ck.cert.der().to_vec());
        let key_der = PrivatePkcs8KeyDer::from(ck.signing_key.serialize_der());

        let mut hasher = Sha256::new();
        hasher.update(cert_der.as_ref());
        let fingerprint: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect();

        let server_cfg = ServerConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_no_client_auth()
            .with_single_cert(vec![cert_der], PrivateKeyDer::Pkcs8(key_der))
            .map_err(|e| format!("TLS server config: {e}"))?;

        let verifier = Arc::new(AcceptAnyLanCert(provider.clone()));
        let client_cfg = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .dangerous()
            .with_custom_certificate_verifier(verifier)
            .with_no_client_auth();

        Ok(Arc::new(TlsIdentity {
            server_config: Arc::new(server_cfg),
            client_config: Arc::new(client_cfg),
            fingerprint,
        }))
    })
    .clone()
}

pub fn local_lan_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("192.0.2.1:80")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string())
}

pub fn desktop_device_model() -> String {
    let os_tag = if cfg!(target_os = "windows") { "Windows" } else { "Linux" };
    let host = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok().map(|s| s.trim().to_string()))
        .unwrap_or_else(|| os_tag.to_string());
    if host.eq_ignore_ascii_case(os_tag) {
        os_tag.to_string()
    } else {
        format!("{host} · {os_tag}")
    }
}

pub fn desktop_downloads_dir() -> PathBuf {
    if let Some(u) = directories::UserDirs::new()
        && let Some(dl) = u.download_dir()
    {
        return dl.to_path_buf();
    }
    directories::UserDirs::new()
        .map(|u| u.home_dir().join("Downloads"))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn local_device_alias(device_model: &str) -> String {
    let clean = device_model.trim();
    if clean.is_empty() {
        "DiskPulse".to_string()
    } else if clean.to_ascii_lowercase().contains("diskpulse") {
        clean.to_string()
    } else {
        format!("DiskPulse ({clean})")
    }
}

fn local_device_info(alias: &str, device_model: &str, port: u16, announce: Option<bool>) -> DeviceInfo {
    let fp = tls_identity()
        .map(|t| t.fingerprint.clone())
        .unwrap_or_else(|_| "DISKPULSE-LOCAL".to_string());
    DeviceInfo {
        alias: alias.to_string(),
        version: "2.1".to_string(),
        device_model: Some(device_model.to_string()),
        device_type: Some("desktop".to_string()),
        fingerprint: fp,
        port,
        protocol: "https".to_string(),
        download: false,
        announce,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn gen_token() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{:016x}-{:08x}", now_ms(), n)
}

struct ActiveSession {
    files: HashMap<String, (String, String, u64)>,
}

pub struct LanNode {
    pub peers: Arc<Mutex<Vec<LanPeer>>>,
    pub receive_enabled: Arc<AtomicBool>,
    pub save_dir: Arc<Mutex<PathBuf>>,
    pub listening_port: Arc<AtomicU16>,
    pub cancel: Arc<AtomicBool>,
    rescan_flag: Arc<AtomicBool>,
}

impl LanNode {
    pub fn trigger_scan(&self) {
        self.rescan_flag.store(true, Ordering::Relaxed);
    }

    pub fn set_receive_enabled(&self, enabled: bool, dir: Option<PathBuf>) {
        if let Some(d) = dir
            && let Ok(mut g) = self.save_dir.lock()
        {
            *g = d;
        }
        self.receive_enabled.store(enabled, Ordering::Relaxed);
        self.trigger_scan();
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Starts the combined DiskPulse + LocalSend v2 HTTP/HTTPS/DPTR1 listener and UDP multicast discovery worker.
pub fn start_lan_node(
    device_model: String,
    initial_save_dir: PathBuf,
    on_event: impl Fn(LanEvent) + Send + Sync + 'static,
) -> Arc<LanNode> {
    let alias = local_device_alias(&device_model);
    let peers = Arc::new(Mutex::new(Vec::<LanPeer>::new()));
    let receive_enabled = Arc::new(AtomicBool::new(false));
    let save_dir = Arc::new(Mutex::new(initial_save_dir));
    let listening_port = Arc::new(AtomicU16::new(LOCALSEND_PORT));
    let cancel = Arc::new(AtomicBool::new(false));
    let rescan_flag = Arc::new(AtomicBool::new(true));
    let sessions: Arc<Mutex<HashMap<String, ActiveSession>>> = Arc::new(Mutex::new(HashMap::new()));
    let on_event = Arc::new(on_event);

    let node = Arc::new(LanNode {
        peers: peers.clone(),
        receive_enabled: receive_enabled.clone(),
        save_dir: save_dir.clone(),
        listening_port: listening_port.clone(),
        cancel: cancel.clone(),
        rescan_flag: rescan_flag.clone(),
    });

    let listener = TcpListener::bind(("0.0.0.0", LOCALSEND_PORT))
        .or_else(|_| TcpListener::bind(("0.0.0.0", DISKPULSE_FALLBACK_PORT)))
        .or_else(|_| TcpListener::bind(("0.0.0.0", 0)));

    let actual_port = match listener {
        Ok(l) => {
            let port = l.local_addr().map(|a| a.port()).unwrap_or(LOCALSEND_PORT);
            listening_port.store(port, Ordering::Relaxed);
            on_event(LanEvent::ListeningPort(port));
            let _ = l.set_nonblocking(true);

            let cancel_t = cancel.clone();
            let peers_t = peers.clone();
            let recv_t = receive_enabled.clone();
            let save_t = save_dir.clone();
            let sess_t = sessions.clone();
            let ev_t = on_event.clone();
            let alias_t = alias.clone();
            let model_t = device_model.clone();

            std::thread::spawn(move || {
                while !cancel_t.load(Ordering::Relaxed) {
                    match l.accept() {
                        Ok((stream, addr)) => {
                            let peers_c = peers_t.clone();
                            let recv_c = recv_t.clone();
                            let save_c = save_t.clone();
                            let sess_c = sess_t.clone();
                            let ev_c = ev_t.clone();
                            let alias_c = alias_t.clone();
                            let model_c = model_t.clone();
                            std::thread::spawn(move || {
                                handle_incoming_tcp(
                                    stream,
                                    addr,
                                    port,
                                    &alias_c,
                                    &model_c,
                                    &peers_c,
                                    &recv_c,
                                    &save_c,
                                    &sess_c,
                                    &*ev_c,
                                );
                            });
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(60));
                        }
                        Err(e) => {
                            ev_t(LanEvent::Error(e.to_string()));
                            break;
                        }
                    }
                }
            });
            port
        }
        Err(e) => {
            on_event(LanEvent::Error(format!("No se pudo abrir puerto LAN: {e}")));
            0
        }
    };

    let cancel_d = cancel;
    let peers_d = peers;
    let rescan_d = rescan_flag;
    let alias_d = alias;
    let model_d = device_model;
    std::thread::spawn(move || {
        run_discovery_loop(actual_port, &alias_d, &model_d, &peers_d, &rescan_d, &cancel_d);
    });

    node
}

fn bind_multicast_socket() -> Option<UdpSocket> {
    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)).ok()?;
    let _ = sock.set_reuse_address(true);
    let addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, LOCALSEND_PORT);
    if sock.bind(&addr.into()).is_err() {
        let ephem = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0);
        sock.bind(&ephem.into()).ok()?;
    }
    let _ = sock.join_multicast_v4(&MULTICAST_GROUP, &Ipv4Addr::UNSPECIFIED);
    let _ = sock.set_broadcast(true);
    let _ = sock.set_multicast_ttl_v4(255);
    let _ = sock.set_read_timeout(Some(Duration::from_millis(180)));
    Some(sock.into())
}

fn upsert_peer(peers: &Mutex<Vec<LanPeer>>, peer: LanPeer, my_fp: &str) {
    if peer.fingerprint == my_fp || peer.ip.is_empty() {
        return;
    }
    if let Ok(mut list) = peers.lock() {
        if let Some(existing) = list
            .iter_mut()
            .find(|p| (!peer.fingerprint.is_empty() && p.fingerprint == peer.fingerprint) || (p.ip == peer.ip && p.port == peer.port))
        {
            *existing = peer;
        } else {
            list.push(peer);
        }
        let cutoff = now_ms().saturating_sub(25_000);
        list.retain(|p| p.last_seen_ms >= cutoff);
        list.sort_by(|a, b| a.alias.to_lowercase().cmp(&b.alias.to_lowercase()));
    }
}

fn run_discovery_loop(
    port: u16,
    alias: &str,
    model: &str,
    peers: &Mutex<Vec<LanPeer>>,
    rescan_flag: &AtomicBool,
    cancel: &AtomicBool,
) {
    let Some(sock) = bind_multicast_socket() else {
        return;
    };
    let my_info = local_device_info(alias, model, port.max(1), Some(true));
    let my_fp = my_info.fingerprint.clone();
    let announce_bytes = serde_json::to_vec(&my_info).unwrap_or_default();
    let mcast_target = SocketAddr::new(IpAddr::V4(MULTICAST_GROUP), LOCALSEND_PORT);
    let bcast_target = SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), LOCALSEND_PORT);

    let mut last_announce = 0u64;
    let mut last_prune = 0u64;
    let mut buf = [0u8; 8192];

    while !cancel.load(Ordering::Relaxed) {
        let now = now_ms();
        if rescan_flag.swap(false, Ordering::Relaxed) || now.saturating_sub(last_announce) >= 4_000 {
            if port > 0 && !announce_bytes.is_empty() {
                let _ = sock.send_to(&announce_bytes, mcast_target);
                let _ = sock.send_to(&announce_bytes, bcast_target);
            }
            last_announce = now;
        }
        if now.saturating_sub(last_prune) >= 5_000 {
            if let Ok(mut list) = peers.lock() {
                let cutoff = now.saturating_sub(25_000);
                list.retain(|p| p.last_seen_ms >= cutoff);
            }
            last_prune = now;
        }

        if let Ok((n, src)) = sock.recv_from(&mut buf)
            && let Ok(info) = serde_json::from_slice::<DeviceInfo>(&buf[..n])
            && info.fingerprint != my_fp
        {
            let peer = LanPeer {
                alias: info.alias.clone(),
                ip: src.ip().to_string(),
                port: info.port,
                protocol: if info.protocol.is_empty() { "https".into() } else { info.protocol.to_ascii_lowercase() },
                device_model: info.device_model.unwrap_or_default(),
                device_type: info.device_type.unwrap_or_else(|| "desktop".into()),
                fingerprint: info.fingerprint,
                last_seen_ms: now_ms(),
            };
            let peer_clone = peer.clone();
            upsert_peer(peers, peer, &my_fp);
            if info.announce.unwrap_or(false) && port > 0 {
                let reg_info = local_device_info(alias, model, port, None);
                std::thread::spawn(move || {
                    let _ = register_with_peer(&peer_clone, &reg_info);
                });
            }
        }
    }
}

fn register_with_peer(peer: &LanPeer, local: &DeviceInfo) -> Result<(), String> {
    let body = serde_json::to_vec(local).map_err(|e| e.to_string())?;
    let addr: SocketAddr = format!("{}:{}", peer.ip, peer.port)
        .parse()
        .map_err(|e: std::net::AddrParseError| e.to_string())?;
    let use_tls = peer.protocol != "http";
    let (status, _, _) = send_http_request(
        addr,
        use_tls,
        "POST",
        "/api/localsend/v2/register",
        &body,
        "application/json",
        Duration::from_secs(3),
    )?;
    if status == 200 || status == 204 {
        Ok(())
    } else {
        Err(format!("HTTP {status}"))
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_incoming_tcp(
    stream: TcpStream,
    addr: SocketAddr,
    port: u16,
    alias: &str,
    model: &str,
    peers: &Mutex<Vec<LanPeer>>,
    receive_enabled: &AtomicBool,
    save_dir: &Mutex<PathBuf>,
    sessions: &Mutex<HashMap<String, ActiveSession>>,
    on_event: &dyn Fn(LanEvent),
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_nodelay(true);

    let mut peek = [0u8; 6];
    let n = match stream.peek(&mut peek) {
        Ok(n) if n > 0 => n,
        _ => return,
    };

    if n >= 5 && &peek[..5] == b"DPTR1" {
        if !receive_enabled.load(Ordering::Relaxed) {
            return;
        }
        let dir = save_dir.lock().map(|g| g.clone()).unwrap_or_else(|_| PathBuf::from("."));
        let _ = handle_dptr1_stream(stream, &dir, on_event);
        return;
    }

    if peek[0] == 0x16 {
        let Ok(id) = tls_identity() else {
            return;
        };
        let Ok(conn) = ServerConnection::new(id.server_config.clone()) else {
            return;
        };
        let mut tls_stream = StreamOwned::new(conn, stream);
        serve_http_connection(
            &mut tls_stream,
            addr,
            port,
            alias,
            model,
            peers,
            receive_enabled,
            save_dir,
            sessions,
            on_event,
        );
    } else {
        let mut tcp_stream = stream;
        serve_http_connection(
            &mut tcp_stream,
            addr,
            port,
            alias,
            model,
            peers,
            receive_enabled,
            save_dir,
            sessions,
            on_event,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn serve_http_connection<S: Read + Write>(
    stream: &mut S,
    addr: SocketAddr,
    port: u16,
    alias: &str,
    model: &str,
    peers: &Mutex<Vec<LanPeer>>,
    receive_enabled: &AtomicBool,
    save_dir: &Mutex<PathBuf>,
    sessions: &Mutex<HashMap<String, ActiveSession>>,
    on_event: &dyn Fn(LanEvent),
) {
    let mut reader = BufReader::new(stream);
    loop {
        let Some((method, target, headers)) = read_http_head(&mut reader) else {
            break;
        };
        let (path, query) = target.split_once('?').unwrap_or((&target, ""));
        let close_after = headers
            .get("connection")
            .is_some_and(|v| v.eq_ignore_ascii_case("close"));
        let content_len = headers
            .get("content-length")
            .and_then(|v| v.parse::<u64>().ok());
        let is_chunked = headers
            .get("transfer-encoding")
            .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));

        match (method.as_str(), path) {
            ("GET", "/api/localsend/v2/info") | ("GET", "/api/localsend/v1/info") => {
                drain_http_body(&mut reader, content_len, is_chunked);
                let info = local_device_info(alias, model, port, None);
                let json = serde_json::to_vec(&info).unwrap_or_default();
                let _ = write_http_response(reader.get_mut(), 200, "application/json", &json, close_after);
            }
            ("POST", "/api/localsend/v2/register") | ("POST", "/api/localsend/v1/register") => {
                let body = read_http_body_vec(&mut reader, content_len, is_chunked, JSON_BODY_LIMIT);
                if let Ok(info) = serde_json::from_slice::<DeviceInfo>(&body) {
                    let my_fp = tls_identity().map(|t| t.fingerprint.clone()).unwrap_or_default();
                    let peer = LanPeer {
                        alias: info.alias,
                        ip: addr.ip().to_string(),
                        port: info.port,
                        protocol: if info.protocol.is_empty() { "https".into() } else { info.protocol.to_ascii_lowercase() },
                        device_model: info.device_model.unwrap_or_default(),
                        device_type: info.device_type.unwrap_or_else(|| "desktop".into()),
                        fingerprint: info.fingerprint,
                        last_seen_ms: now_ms(),
                    };
                    upsert_peer(peers, peer, &my_fp);
                }
                let info = local_device_info(alias, model, port, None);
                let json = serde_json::to_vec(&info).unwrap_or_default();
                let _ = write_http_response(reader.get_mut(), 200, "application/json", &json, close_after);
            }
            ("POST", "/api/localsend/v2/prepare-upload") | ("POST", "/api/localsend/v1/prepare-upload") => {
                let body = read_http_body_vec(&mut reader, content_len, is_chunked, JSON_BODY_LIMIT);
                if !receive_enabled.load(Ordering::Relaxed) {
                    let _ = write_http_response(reader.get_mut(), 403, "application/json", b"{\"message\":\"Receive mode inactive\"}", close_after);
                    if close_after { break; }
                    continue;
                }
                let Ok(req) = serde_json::from_slice::<PrepareUploadRequest>(&body) else {
                    let _ = write_http_response(reader.get_mut(), 400, "application/json", b"{\"message\":\"Invalid request\"}", close_after);
                    if close_after { break; }
                    continue;
                };
                if req.files.is_empty() {
                    let _ = write_http_response(reader.get_mut(), 204, "application/json", b"", close_after);
                    if close_after { break; }
                    continue;
                }
                let my_fp = tls_identity().map(|t| t.fingerprint.clone()).unwrap_or_default();
                let peer = LanPeer {
                    alias: req.info.alias,
                    ip: addr.ip().to_string(),
                    port: req.info.port,
                    protocol: if req.info.protocol.is_empty() { "https".into() } else { req.info.protocol.to_ascii_lowercase() },
                    device_model: req.info.device_model.unwrap_or_default(),
                    device_type: req.info.device_type.unwrap_or_else(|| "desktop".into()),
                    fingerprint: req.info.fingerprint,
                    last_seen_ms: now_ms(),
                };
                upsert_peer(peers, peer, &my_fp);

                let sid = gen_token();
                let mut token_map = HashMap::new();
                let mut file_map = HashMap::new();
                for (fid, meta) in req.files {
                    let tok = gen_token();
                    let safe_name = sanitize_file_name(&meta.file_name);
                    token_map.insert(fid.clone(), tok.clone());
                    file_map.insert(fid, (tok, safe_name, meta.size));
                }
                if let Ok(mut guard) = sessions.lock() {
                    guard.insert(sid.clone(), ActiveSession { files: file_map });
                }
                let resp = PrepareUploadResponse {
                    session_id: sid,
                    files: token_map,
                };
                let json = serde_json::to_vec(&resp).unwrap_or_default();
                let _ = write_http_response(reader.get_mut(), 200, "application/json", &json, close_after);
            }
            ("POST", "/api/localsend/v2/upload") | ("POST", "/api/localsend/v1/upload") => {
                if !receive_enabled.load(Ordering::Relaxed) {
                    drain_http_body(&mut reader, content_len, is_chunked);
                    let _ = write_http_response(reader.get_mut(), 403, "application/json", b"{\"message\":\"Forbidden\"}", true);
                    break;
                }
                let sid = query_param(query, "sessionId");
                let fid = query_param(query, "fileId");
                let tok = query_param(query, "token");
                let meta_entry = sessions.lock().ok().and_then(|g| {
                    let s = g.get(&sid)?;
                    let (expected_tok, fname, expected_sz) = s.files.get(&fid)?;
                    if *expected_tok == tok {
                        Some((fname.clone(), *expected_sz))
                    } else {
                        None
                    }
                });
                let Some((safe_name, _expected_sz)) = meta_entry else {
                    drain_http_body(&mut reader, content_len, is_chunked);
                    let _ = write_http_response(reader.get_mut(), 403, "application/json", b"{\"message\":\"Invalid token\"}", close_after);
                    if close_after { break; }
                    continue;
                };
                let dir = save_dir.lock().map(|g| g.clone()).unwrap_or_else(|_| PathBuf::from("."));
                match save_incoming_http_file(&mut reader, &dir, &safe_name, content_len, is_chunked) {
                    Ok((dest, bytes)) => {
                        on_event(LanEvent::ReceivedFile {
                            name: safe_name,
                            bytes,
                            path: dest,
                        });
                        let _ = write_http_response(reader.get_mut(), 200, "application/json", b"{}", close_after);
                    }
                    Err(e) => {
                        on_event(LanEvent::Error(e));
                        let _ = write_http_response(reader.get_mut(), 500, "application/json", b"{}", true);
                        break;
                    }
                }
            }
            ("POST", "/api/localsend/v2/cancel") | ("POST", "/api/localsend/v1/cancel") => {
                drain_http_body(&mut reader, content_len, is_chunked);
                let sid = query_param(query, "sessionId");
                if let Ok(mut g) = sessions.lock() {
                    g.remove(&sid);
                }
                let _ = write_http_response(reader.get_mut(), 200, "application/json", b"{}", close_after);
            }
            _ => {
                drain_http_body(&mut reader, content_len, is_chunked);
                let _ = write_http_response(reader.get_mut(), 404, "text/plain", b"Not found", close_after);
            }
        }
        if close_after {
            break;
        }
    }
}

fn sanitize_file_name(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let cleaned: String = base
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | '\0'))
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "archivo".to_string()
    } else {
        cleaned
    }
}

fn unique_dest_in(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("archivo");
    let ext = p.extension().and_then(|e| e.to_str());
    for i in 1..10000 {
        let alt = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({i}).{e}"),
            _ => format!("{stem} ({i})"),
        };
        let c = dir.join(alt);
        if !c.exists() {
            return c;
        }
    }
    dir.join(format!("{}_{}", now_ms(), name))
}

fn save_incoming_http_file<R: BufRead>(
    reader: &mut R,
    save_dir: &Path,
    safe_name: &str,
    content_len: Option<u64>,
    is_chunked: bool,
) -> Result<(PathBuf, u64), String> {
    fs::create_dir_all(save_dir).map_err(|e| e.to_string())?;
    let dest = unique_dest_in(save_dir, safe_name);
    let tmp = save_dir.join(format!(".part_{}", gen_token()));
    let write_res = (|| -> Result<u64, String> {
        let mut out = File::create(&tmp).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 65_536];
        let mut total = 0u64;
        if is_chunked {
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).map_err(|e| e.to_string())?;
                let hex_part = line.trim().split(';').next().unwrap_or("");
                let sz = usize::from_str_radix(hex_part, 16).map_err(|e| e.to_string())?;
                if sz == 0 {
                    let mut trailer = String::new();
                    loop {
                        trailer.clear();
                        reader.read_line(&mut trailer).map_err(|e| e.to_string())?;
                        if trailer.trim().is_empty() {
                            break;
                        }
                    }
                    break;
                }
                let mut rem = sz;
                while rem > 0 {
                    let want = rem.min(buf.len());
                    reader.read_exact(&mut buf[..want]).map_err(|e| e.to_string())?;
                    out.write_all(&buf[..want]).map_err(|e| e.to_string())?;
                    rem -= want;
                    total += want as u64;
                }
                let mut crlf = [0u8; 2];
                reader.read_exact(&mut crlf).map_err(|e| e.to_string())?;
            }
        } else if let Some(mut rem) = content_len {
            while rem > 0 {
                let want = (rem as usize).min(buf.len());
                reader.read_exact(&mut buf[..want]).map_err(|e| e.to_string())?;
                out.write_all(&buf[..want]).map_err(|e| e.to_string())?;
                rem -= want as u64;
                total += want as u64;
            }
        } else {
            return Err("Missing Content-Length".to_string());
        }
        out.flush().map_err(|e| e.to_string())?;
        Ok(total)
    })();

    match write_res {
        Ok(bytes) => {
            fs::rename(&tmp, &dest).map_err(|e| {
                let _ = fs::remove_file(&tmp);
                e.to_string()
            })?;
            Ok((dest, bytes))
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

fn read_http_head<R: BufRead>(reader: &mut R) -> Option<(String, String, HashMap<String, String>)> {
    let mut first = String::new();
    let n = reader.read_line(&mut first).ok()?;
    if n == 0 {
        return None;
    }
    let mut parts = first.trim_end().split_whitespace();
    let method = parts.next()?.to_ascii_uppercase();
    let target = parts.next()?.to_string();

    let mut headers = HashMap::new();
    let mut bytes_read = first.len();
    loop {
        if bytes_read > HEADER_LIMIT {
            return None;
        }
        let mut line = String::new();
        let l = reader.read_line(&mut line).ok()?;
        if l == 0 || line.trim().is_empty() {
            break;
        }
        bytes_read += l;
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    Some((method, target, headers))
}

fn drain_http_body<R: BufRead>(reader: &mut R, content_len: Option<u64>, is_chunked: bool) {
    let _ = read_http_body_vec(reader, content_len, is_chunked, JSON_BODY_LIMIT);
}

fn read_http_body_vec<R: BufRead>(
    reader: &mut R,
    content_len: Option<u64>,
    is_chunked: bool,
    cap: usize,
) -> Vec<u8> {
    let mut out = Vec::new();
    if is_chunked {
        let mut line = String::new();
        loop {
            line.clear();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            let Ok(sz) = usize::from_str_radix(line.trim().split(';').next().unwrap_or(""), 16) else {
                break;
            };
            if sz == 0 {
                loop {
                    line.clear();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                        break;
                    }
                }
                break;
            }
            let mut chunk = vec![0u8; sz.min(cap)];
            if reader.read_exact(&mut chunk).is_err() {
                break;
            }
            if out.len() + chunk.len() <= cap {
                out.extend_from_slice(&chunk);
            }
            let mut crlf = [0u8; 2];
            let _ = reader.read_exact(&mut crlf);
        }
    } else if let Some(len) = content_len {
        let want = (len as usize).min(cap);
        out.resize(want, 0);
        if reader.read_exact(&mut out).is_err() {
            out.clear();
        }
    }
    out
}

fn write_http_response<W: Write>(
    w: &mut W,
    status: u16,
    content_type: &str,
    body: &[u8],
    close: bool,
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        _ => "Internal Server Error",
    };
    let conn_hdr = if close { "close" } else { "keep-alive" };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\n\r\n",
        body.len()
    );
    w.write_all(head.as_bytes())?;
    if !body.is_empty() && status != 204 {
        w.write_all(body)?;
    }
    w.flush()
}

fn url_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn url_decode_component(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(val) = u8::from_str_radix(&String::from_utf8_lossy(&bytes[i + 1..i + 3]), 16)
        {
            out.push(val);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn query_param(query: &str, key: &str) -> String {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k == key
        {
            return url_decode_component(v);
        }
    }
    String::new()
}

fn guess_mime(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "mp4" => "video/mp4",
        "mkv" => "video/x-matroska",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "txt" | "md" => "text/plain",
        "apk" => "application/vnd.android.package-archive",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

enum ClientStream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Read for ClientStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
        }
    }
}

impl Write for ClientStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(s) => s.write(buf),
            Self::Tls(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Plain(s) => s.flush(),
            Self::Tls(s) => s.flush(),
        }
    }
}

fn open_client_stream(addr: SocketAddr, use_tls: bool, read_timeout: Duration) -> Result<ClientStream, String> {
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(4)).map_err(|e| e.to_string())?;
    let _ = tcp.set_read_timeout(Some(read_timeout));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(30)));
    let _ = tcp.set_nodelay(true);
    if !use_tls {
        return Ok(ClientStream::Plain(tcp));
    }
    let id = tls_identity()?;
    let server_name = ServerName::IpAddress(addr.ip().into());
    let conn = ClientConnection::new(id.client_config.clone(), server_name).map_err(|e| e.to_string())?;
    Ok(ClientStream::Tls(Box::new(StreamOwned::new(conn, tcp))))
}

fn send_http_request(
    addr: SocketAddr,
    use_tls: bool,
    method: &str,
    path_and_query: &str,
    body: &[u8],
    content_type: &str,
    read_timeout: Duration,
) -> Result<(u16, HashMap<String, String>, Vec<u8>), String> {
    let mut stream = open_client_stream(addr, use_tls, read_timeout)?;
    let host = addr.ip().to_string();
    let head = format!(
        "{method} {path_and_query} HTTP/1.1\r\nHost: {host}:{}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        addr.port(),
        body.len()
    );
    stream.write_all(head.as_bytes()).map_err(|e| e.to_string())?;
    if !body.is_empty() {
        stream.write_all(body).map_err(|e| e.to_string())?;
    }
    stream.flush().map_err(|e| e.to_string())?;

    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    reader.read_line(&mut status_line).map_err(|e| e.to_string())?;
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| format!("Invalid HTTP response: {status_line}"))?;

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let content_len = headers
        .get("content-length")
        .and_then(|v| v.parse::<u64>().ok());
    let is_chunked = headers
        .get("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
    let resp_body = read_http_body_vec(&mut reader, content_len, is_chunked, JSON_BODY_LIMIT);
    Ok((status, headers, resp_body))
}

/// Sends files to a LocalSend v2 (HTTPS/HTTP) peer OR falls back cleanly to legacy `DPTR1`.
pub fn send_files_smart(
    target_ip_or_addr: &str,
    preferred_protocol: Option<&str>,
    sender_model: &str,
    local_port: u16,
    files: &[PathBuf],
    mut progress_cb: impl FnMut(TransferProgress),
) -> Result<usize, String> {
    if files.is_empty() {
        return Err("No hay archivos seleccionados".to_string());
    }
    let trimmed = target_ip_or_addr.trim();
    let addr_str = if trimmed.contains(':') {
        trimmed.to_string()
    } else {
        format!("{trimmed}:{LOCALSEND_PORT}")
    };
    let addr: SocketAddr = addr_str
        .parse()
        .map_err(|_| format!("Dirección inválida: {addr_str}"))?;

    let total_bytes: u64 = files
        .iter()
        .filter_map(|p| fs::metadata(p).ok().map(|m| m.len()))
        .sum();
    let alias = local_device_alias(sender_model);
    let my_info = local_device_info(&alias, sender_model, local_port.max(1), None);

    let mut meta_map = BTreeMap::new();
    let mut id_to_path: Vec<(String, PathBuf, String, u64)> = Vec::with_capacity(files.len());
    for (idx, p) in files.iter().enumerate() {
        let fid = format!("f{idx}");
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "archivo".to_string());
        let size = fs::metadata(p).map_err(|e| e.to_string())?.len();
        meta_map.insert(
            fid.clone(),
            PrepareFileMeta {
                id: fid.clone(),
                file_name: name.clone(),
                size,
                file_type: Some(guess_mime(&name).to_string()),
                sha256: None,
                preview: None,
            },
        );
        id_to_path.push((fid, p.clone(), name, size));
    }
    let prep_req = PrepareUploadRequest {
        info: my_info,
        files: meta_map,
    };
    let prep_json = serde_json::to_vec(&prep_req).map_err(|e| e.to_string())?;

    let try_tls_order = match preferred_protocol {
        Some("http") => vec![false, true],
        _ => vec![true, false],
    };

    let mut chosen_tls = None;
    let mut prep_resp: Option<PrepareUploadResponse> = None;
    let mut last_err = String::new();

    for use_tls in try_tls_order {
        match send_http_request(
            addr,
            use_tls,
            "POST",
            "/api/localsend/v2/prepare-upload",
            &prep_json,
            "application/json",
            Duration::from_secs(45),
        ) {
            Ok((200, _, body)) => {
                if let Ok(parsed) = serde_json::from_slice::<PrepareUploadResponse>(&body) {
                    chosen_tls = Some(use_tls);
                    prep_resp = Some(parsed);
                    break;
                }
            }
            Ok((401, _, _)) => return Err("El equipo receptor exige un PIN en LocalSend".to_string()),
            Ok((403, _, _)) => return Err("El equipo receptor rechazó o no tiene activado Recibir".to_string()),
            Ok((409, _, _)) => return Err("El receptor ya tiene otra transferencia activa".to_string()),
            Ok((204, _, _)) => return Ok(0),
            Ok((code, _, _)) => last_err = format!("HTTP {code}"),
            Err(e) => last_err = e,
        }
    }

    if let (Some(use_tls), Some(prep)) = (chosen_tls, prep_resp) {
        let mut sent_files = 0usize;
        let mut sent_bytes_global = 0u64;
        let mut buf = vec![0u8; 65_536];
        let total_files = id_to_path.len();

        for (fid, path, name, size) in &id_to_path {
            let Some(token) = prep.files.get(fid) else {
                continue;
            };
            let q = format!(
                "/api/localsend/v2/upload?sessionId={}&fileId={}&token={}",
                url_encode_component(&prep.session_id),
                url_encode_component(fid),
                url_encode_component(token),
            );
            let mut stream = open_client_stream(addr, use_tls, Duration::from_secs(60))?;
            let head = format!(
                "POST {q} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: application/octet-stream\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n",
                addr.ip(),
                addr.port()
            );
            stream.write_all(head.as_bytes()).map_err(|e| e.to_string())?;

            let mut f = File::open(path).map_err(|e| e.to_string())?;
            loop {
                let n = f.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                stream.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                sent_bytes_global += n as u64;
                progress_cb(TransferProgress {
                    done_files: sent_files,
                    total_files,
                    current_name: name.clone(),
                    sent_bytes: sent_bytes_global,
                    total_bytes,
                });
            }
            stream.flush().map_err(|e| e.to_string())?;

            let mut reader = BufReader::new(stream);
            let mut status_line = String::new();
            reader.read_line(&mut status_line).map_err(|e| e.to_string())?;
            let code = status_line
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            if code != 200 {
                return Err(format!("Error al subir {name}: HTTP {code}"));
            }
            sent_files += 1;
            progress_cb(TransferProgress {
                done_files: sent_files,
                total_files,
                current_name: name.clone(),
                sent_bytes: sent_bytes_global,
                total_bytes,
            });
        }
        return Ok(sent_files);
    }

    if preferred_protocol.is_none() {
        return send_files_lan(&addr_str, files, |done, tot, name| {
            progress_cb(TransferProgress {
                done_files: done,
                total_files: tot,
                current_name: name.to_string(),
                sent_bytes: total_bytes,
                total_bytes,
            });
        });
    }

    Err(if last_err.is_empty() {
        "No se pudo conectar con el receptor".to_string()
    } else {
        last_err
    })
}

fn handle_dptr1_stream(mut reader: TcpStream, save_dir: &Path, on_event: &dyn Fn(LanEvent)) -> Result<usize, String> {
    fs::create_dir_all(save_dir).map_err(|e| e.to_string())?;
    let mut magic = [0u8; 5];
    reader.read_exact(&mut magic).map_err(|e| e.to_string())?;
    if &magic != b"DPTR1" {
        return Err("Código/protocolo inválido".to_string());
    }
    let mut count_b = [0u8; 4];
    reader.read_exact(&mut count_b).map_err(|e| e.to_string())?;
    let count = u32::from_be_bytes(count_b) as usize;
    let mut received = 0usize;
    let mut buf = vec![0u8; 65_536];
    for _ in 0..count {
        let mut nlen_b = [0u8; 2];
        reader.read_exact(&mut nlen_b).map_err(|e| e.to_string())?;
        let nlen = u16::from_be_bytes(nlen_b) as usize;
        let mut name_b = vec![0u8; nlen.min(512)];
        reader.read_exact(&mut name_b).map_err(|e| e.to_string())?;
        let safe_name = sanitize_file_name(&String::from_utf8_lossy(&name_b));
        let mut sz_b = [0u8; 8];
        reader.read_exact(&mut sz_b).map_err(|e| e.to_string())?;
        let total = u64::from_be_bytes(sz_b);
        let mut rem = total;
        let dest = unique_dest_in(save_dir, &safe_name);
        let mut out = File::create(&dest).map_err(|e| e.to_string())?;
        while rem > 0 {
            let chunk = (rem as usize).min(buf.len());
            reader.read_exact(&mut buf[..chunk]).map_err(|e| e.to_string())?;
            out.write_all(&buf[..chunk]).map_err(|e| e.to_string())?;
            rem -= chunk as u64;
        }
        received += 1;
        on_event(LanEvent::ReceivedFile {
            name: safe_name,
            bytes: total,
            path: dest,
        });
    }
    Ok(received)
}

/// Legacy DiskPulse v2 TCP sender kept for backward compatibility.
pub fn send_files_lan(
    target_addr: &str,
    files: &[PathBuf],
    mut progress_cb: impl FnMut(usize, usize, &str),
) -> Result<usize, String> {
    let mut stream = TcpStream::connect(target_addr.trim()).map_err(|e| e.to_string())?;
    let count = files.len() as u32;
    stream.write_all(b"DPTR1").map_err(|e| e.to_string())?;
    stream.write_all(&count.to_be_bytes()).map_err(|e| e.to_string())?;

    let mut sent = 0usize;
    let mut buf = vec![0u8; 65_536];
    for (idx, path) in files.iter().enumerate() {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "archivo".to_string());
        let name_bytes = name.as_bytes();
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        let size = meta.len();

        stream.write_all(&(name_bytes.len() as u16).to_be_bytes()).map_err(|e| e.to_string())?;
        stream.write_all(name_bytes).map_err(|e| e.to_string())?;
        stream.write_all(&size.to_be_bytes()).map_err(|e| e.to_string())?;

        let mut f = File::open(path).map_err(|e| e.to_string())?;
        loop {
            let n = f.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            stream.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        }
        sent += 1;
        progress_cb(idx + 1, files.len(), &name);
    }
    let _ = stream.flush();
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_localsend_v2_https_and_http_roundtrip() {
        let dir = std::env::temp_dir().join(format!("dp_win_xfer_{}", gen_token()));
        let src_dir = dir.join("src");
        let dst_dir = dir.join("dst");
        fs::create_dir_all(&src_dir).unwrap();
        let src_file = src_dir.join("archivo_win.bin");
        let payload = b"DiskPulse Windows LocalSend v2 payload 2026!".repeat(900);
        fs::write(&src_file, &payload).unwrap();

        let peers = Arc::new(Mutex::new(Vec::new()));
        let recv_en = Arc::new(AtomicBool::new(true));
        let save_dir = Arc::new(Mutex::new(dst_dir.clone()));
        let sessions = Arc::new(Mutex::new(HashMap::new()));
        let received_count = Arc::new(Mutex::new(0usize));

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();

        let srv_handle = std::thread::spawn({
            let peers = peers.clone();
            let recv_en = recv_en.clone();
            let save_dir = save_dir.clone();
            let sessions = sessions.clone();
            let received_count = received_count.clone();
            move || {
                for _ in 0..4 {
                    let (stream, addr) = listener.accept().unwrap();
                    handle_incoming_tcp(
                        stream,
                        addr,
                        port,
                        "DiskPulse-Win",
                        "Windows",
                        &peers,
                        &recv_en,
                        &save_dir,
                        &sessions,
                        &|ev| {
                            if let LanEvent::ReceivedFile { .. } = ev
                                && let Ok(mut c) = received_count.lock()
                            {
                                *c += 1;
                            }
                        },
                    );
                }
            }
        });

        let n1 = send_files_smart(&format!("127.0.0.1:{port}"), Some("https"), "PC", port, &[src_file.clone()], |_| {}).unwrap();
        let n2 = send_files_smart(&format!("127.0.0.1:{port}"), Some("http"), "PC", port, &[src_file], |_| {}).unwrap();
        assert_eq!(n1, 1);
        assert_eq!(n2, 1);
        srv_handle.join().unwrap();
        assert_eq!(*received_count.lock().unwrap(), 2);
        assert_eq!(fs::read(dst_dir.join("archivo_win.bin")).unwrap(), payload);
        let _ = fs::remove_dir_all(&dir);
    }
}
