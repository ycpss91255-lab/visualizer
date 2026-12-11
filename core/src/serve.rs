use std::any::Any;
use std::fmt::{self, Write as _};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use rerun::grpc_server::GrpcServerSink;
use rerun::sink::FileSink;
use rerun::web_viewer::WebViewerConfig;
use rerun::{
    ApplicationId, MemoryLimit, RecordingStream, RecordingStreamBuilder, RecordingStreamError,
    ServerOptions,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ServeConfig {
    pub bind_ip: String,
    pub public_host: String,
    pub web_port: u16,
    pub grpc_port: u16,
    pub memory_limit: String,
}

pub fn grpc_url(cfg: &ServeConfig) -> String {
    format!("rerun+http://{}:{}/proxy", cfg.public_host, cfg.grpc_port)
}

pub fn viewer_url(cfg: &ServeConfig) -> String {
    format!(
        "http://{}:{}/?url={}",
        cfg.public_host,
        cfg.web_port,
        percent_encode(&grpc_url(cfg))
    )
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

#[derive(Debug)]
pub enum ServeError {
    AppId(String),
    MemoryLimit { value: String, reason: String },
    GrpcPort { port: u16, source: std::io::Error },
    WebViewer(String),
    Grpc(RecordingStreamError),
    Record { path: PathBuf, reason: String },
    Flush(String),
}

impl fmt::Display for ServeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServeError::AppId(reason) => write!(f, "invalid app_id: {reason}"),
            ServeError::MemoryLimit { value, reason } => {
                write!(f, "invalid memory_limit {value:?}: {reason}")
            }
            ServeError::GrpcPort { port, source } => {
                write!(f, "cannot bind gRPC port {port}: {source}")
            }
            ServeError::WebViewer(reason) => write!(f, "cannot start web viewer: {reason}"),
            ServeError::Grpc(source) => write!(f, "cannot start gRPC server: {source}"),
            ServeError::Record { path, reason } => {
                write!(f, "cannot record to {}: {reason}", path.display())
            }
            ServeError::Flush(reason) => write!(f, "cannot flush recording stream: {reason}"),
        }
    }
}

impl std::error::Error for ServeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ServeError::GrpcPort { source, .. } => Some(source),
            ServeError::Grpc(source) => Some(source),
            ServeError::AppId(_)
            | ServeError::MemoryLimit { .. }
            | ServeError::WebViewer(_)
            | ServeError::Record { .. }
            | ServeError::Flush(_) => None,
        }
    }
}

pub struct Server {
    recording: RecordingStream,
    _web_viewer: Box<dyn Any + Send>,
}

impl Server {
    pub fn recording(&self) -> &RecordingStream {
        &self.recording
    }

    pub fn flush(&self) -> Result<(), ServeError> {
        self.recording
            .flush_blocking()
            .map_err(|e| ServeError::Flush(e.to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordConfig {
    pub enabled: bool,
    pub path: PathBuf,
}

pub fn start(app_id: &str, cfg: &ServeConfig) -> Result<Server, ServeError> {
    start_inner(app_id, cfg, None)
}

pub fn start_with_recording(
    app_id: &str,
    cfg: &ServeConfig,
    record: &RecordConfig,
) -> Result<Server, ServeError> {
    start_inner(app_id, cfg, record.enabled.then_some(record.path.as_path()))
}

fn start_inner(
    app_id: &str,
    cfg: &ServeConfig,
    record_path: Option<&Path>,
) -> Result<Server, ServeError> {
    let app_id = ApplicationId::try_new(app_id).map_err(|e| ServeError::AppId(e.to_string()))?;
    if let Some(path) = record_path.filter(|p| p.exists()) {
        return Err(record_error(path, "file already exists"));
    }
    let memory_limit =
        MemoryLimit::parse(&cfg.memory_limit).map_err(|e| ServeError::MemoryLimit {
            value: cfg.memory_limit.clone(),
            reason: e.to_string(),
        })?;

    TcpListener::bind((cfg.bind_ip.as_str(), cfg.grpc_port)).map_err(|source| {
        ServeError::GrpcPort {
            port: cfg.grpc_port,
            source,
        }
    })?;

    let web_viewer = rerun::serve_web_viewer(WebViewerConfig {
        bind_ip: cfg.bind_ip.clone(),
        web_port: cfg.web_port.into(),
        connect_to: vec![grpc_url(cfg)],
        open_browser: false,
        ..WebViewerConfig::default()
    })
    .map_err(|e| ServeError::WebViewer(e.to_string()))?;

    let server_options = ServerOptions {
        memory_limit,
        cors_allowed_origins: vec![format!("http://{}:{}", cfg.public_host, cfg.web_port)],
        ..ServerOptions::default()
    };
    let builder = RecordingStreamBuilder::new(app_id);
    let recording = match record_path {
        None => builder.serve_grpc_opts(cfg.bind_ip.clone(), cfg.grpc_port, server_options),
        Some(path) => {
            let grpc = GrpcServerSink::new(&cfg.bind_ip, cfg.grpc_port, server_options)
                .map_err(|e| ServeError::Grpc(e.into()))?;
            let file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .map_err(|e| record_error(path, &e.to_string()))?;
            let file = FileSink::new_stream(file, path.display().to_string())
                .map_err(|e| record_error(path, &e.to_string()))?;
            builder.set_sinks((grpc, file))
        }
    }
    .map_err(ServeError::Grpc)?;

    Ok(Server {
        recording,
        _web_viewer: Box::new(web_viewer),
    })
}

fn record_error(path: &Path, reason: &str) -> ServeError {
    ServeError::Record {
        path: path.to_path_buf(),
        reason: reason.to_string(),
    }
}
