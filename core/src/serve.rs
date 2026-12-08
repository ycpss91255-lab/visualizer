//! Rerun web server: gRPC data server (`serve_grpc`) + web viewer (`serve_web_viewer`) on two ports [暫定].
//! The browser loads the viewer from the web port and then connects to the gRPC URL given in `?url=`.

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

/// Server settings. No `Default` (D50): values come from parameters; README documents defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct ServeConfig {
    /// Address to listen on inside the container, e.g. `"0.0.0.0"`.
    pub bind_ip: String,
    /// Host name / IP the *browser* uses (another computer cannot use `localhost`).
    pub public_host: String,
    /// Web viewer HTTP port.
    pub web_port: u16,
    /// Rerun gRPC data port.
    pub grpc_port: u16,
    /// Server-side buffer for late-joining browsers, e.g. `"25%"` or `"1GB"`.
    pub memory_limit: String,
}

/// `rerun+http://{public_host}:{grpc_port}/proxy`
pub fn grpc_url(cfg: &ServeConfig) -> String {
    format!("rerun+http://{}:{}/proxy", cfg.public_host, cfg.grpc_port)
}

/// `http://{public_host}:{web_port}/?url={percent-encoded grpc_url}`
pub fn viewer_url(cfg: &ServeConfig) -> String {
    format!(
        "http://{}:{}/?url={}",
        cfg.public_host,
        cfg.web_port,
        percent_encode(&grpc_url(cfg))
    )
}

/// Percent-encodes every byte except ASCII alphanumerics and `-._~` (RFC 3986 unreserved).
fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            // Writing to a String cannot fail.
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// Starting the server failed.
#[derive(Debug)]
pub enum ServeError {
    /// `app_id` is not a valid Rerun application id.
    AppId(String),
    /// `memory_limit` is not a valid Rerun memory limit.
    MemoryLimit { value: String, reason: String },
    /// The gRPC port could not be bound (e.g. already in use).
    GrpcPort { port: u16, source: std::io::Error },
    /// The web viewer HTTP server could not start (e.g. port in use).
    WebViewer(String),
    /// Creating the gRPC recording stream failed.
    Grpc(RecordingStreamError),
    /// The `.rrd` recording file could not be created (already exists, or its directory does not exist).
    Record { path: PathBuf, reason: String },
    /// Flushing the logged data to the sinks failed.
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

/// Running servers. Dropping it stops serving.
pub struct Server {
    recording: RecordingStream,
    // rerun 0.45 does not export the `WebViewerServer` type by a public path; held only to be dropped.
    _web_viewer: Box<dyn Any + Send>,
}

impl Server {
    /// Stream to log into; data goes to the gRPC server.
    pub fn recording(&self) -> &RecordingStream {
        &self.recording
    }

    /// Blocks until everything logged so far has reached every sink (the `.rrd` file included),
    /// so a reader sees it without dropping the server.
    pub fn flush(&self) -> Result<(), ServeError> {
        self.recording
            .flush_blocking()
            .map_err(|e| ServeError::Flush(e.to_string()))
    }
}

/// Whether and where to record everything logged to an `.rrd` file. No `Default` (D50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordConfig {
    pub enabled: bool,
    /// Output file; its parent directory must already exist.
    pub path: PathBuf,
}

/// Starts the web viewer and the gRPC data server.
pub fn start(app_id: &str, cfg: &ServeConfig) -> Result<Server, ServeError> {
    start_inner(app_id, cfg, None)
}

/// Like `start`; when `record.enabled`, the same recording stream also writes to `record.path`
/// (gRPC and file at once). Dropping the `Server` flushes and closes the file.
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
    // Never overwrite a recording: fail before starting anything (re-checked atomically on create).
    if let Some(path) = record_path.filter(|p| p.exists()) {
        return Err(record_error(path, "file already exists"));
    }
    let memory_limit =
        MemoryLimit::parse(&cfg.memory_limit).map_err(|e| ServeError::MemoryLimit {
            value: cfg.memory_limit.clone(),
            reason: e.to_string(),
        })?;

    // rerun's gRPC sink binds in a background thread and only logs a bind failure, so probe the port here.
    // Small race: the port is released before rerun binds it; acceptable for a fixed, configured port.
    TcpListener::bind((cfg.bind_ip.as_str(), cfg.grpc_port)).map_err(|source| {
        ServeError::GrpcPort {
            port: cfg.grpc_port,
            source,
        }
    })?;

    // Binds synchronously: a taken web port is reported here.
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
        // The viewer page is loaded from the web port, so its origin must be allowed to call the gRPC server
        // (rerun only allows localhost / 127.0.0.1 / rerun.io by default).
        cors_allowed_origins: vec![format!("http://{}:{}", cfg.public_host, cfg.web_port)],
        ..ServerOptions::default()
    };
    let builder = RecordingStreamBuilder::new(app_id);
    let recording = match record_path {
        None => builder.serve_grpc_opts(cfg.bind_ip.clone(), cfg.grpc_port, server_options),
        Some(path) => {
            let grpc = GrpcServerSink::new(&cfg.bind_ip, cfg.grpc_port, server_options)
                .map_err(|e| ServeError::Grpc(e.into()))?;
            // File last, once both servers started, so a failed start leaves no file behind.
            // `create_new`: never overwrite, even if the file appeared since the check above.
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
