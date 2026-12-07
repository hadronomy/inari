use std::collections::HashMap;
use std::env;
use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use config as config_rs;
use config_rs::{Config, Environment, File, FileFormat};
use serde::{Deserialize, Serialize};

use crate::coordination::{ChannelCapacity, ConcurrencyLimit};
use crate::error::ConfigError;

mod identity;
mod managed_gateway;
mod openbao;
mod platform;
mod router_policy;

pub use self::identity::{IdentityConfig, OidcConfig};
pub use self::managed_gateway::{
    ManagedGatewayCertificateConfig, ManagedGatewayCertificateMode, ManagedGatewayConfig,
    ManagedGatewayDataPlaneConfig, ManagedGatewayDispatchConfig, ManagedGatewayOnboardingConfig,
    ManagedGatewayPayloadProtectionConfig, StepCaSigningAlgorithm,
};
pub use self::openbao::OpenBaoConfig;
pub(crate) use self::openbao::valid_openbao_name;
pub use self::platform::{DatabaseConfig, OrganizationConfig};
pub use self::router_policy::{RouterManagementConfig, RouterPolicyConfig};

const CONFIG_PATH_ENV: &str = "INARI_SERVER_CONFIG";
pub const CONFIG_VERSION: u32 = 1;
const ENV_PREFIX: &str = "INARI_SERVER";
const ENV_SEPARATOR: &str = "__";
/// What `config`'s Environment source records as a value's origin.
const ENVIRONMENT_ORIGIN: &str = "the environment";
const DEFAULT_CONFIG_CANDIDATES: &[&str] = &["inari-server.toml", "config/inari-server.toml"];
const ENV_LIST_KEYS: &[&str] = &[
    "http.cors.allow_origins",
    "http.cors.allow_methods",
    "http.cors.allow_headers",
    "http.cors.expose_headers",
    "identity.oidc.scopes",
    "identity.oidc.additional_id_token_audiences",
    "managed_gateway.controller_actions",
    "managed_gateway.supported_protocol_versions",
    "managed_gateway.data_plane.connect_endpoints",
    "managed_gateway.router_policy.trusted_peer_common_names",
    "zenoh.access_control.managed_gateway_cert_common_names",
    "zenoh.connect_endpoints",
    "zenoh.listen_endpoints",
];
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_SHUTDOWN_GRACE_PERIOD: Duration = Duration::from_secs(30);
const DEFAULT_THREAD_KEEP_ALIVE: Duration = Duration::from_secs(10);
const DEFAULT_CORS_MAX_AGE: Duration = Duration::from_mins(10);
const DEFAULT_ZENOH_REST_QUERY_TIMEOUT: Duration = Duration::from_secs(15);
const DEFAULT_ZENOH_REST_SSE_KEEP_ALIVE: Duration = Duration::from_secs(15);
const DEFAULT_ZENOH_RETRY_INTERVAL: Duration = Duration::from_secs(5);
const DEFAULT_ZENOH_REST_SSE_BUFFER: usize = 64;
const DEFAULT_ZENOH_COMMAND_BUFFER: usize = 256;
const DEFAULT_ZENOH_EVENT_BUFFER: usize = 128;
const DEFAULT_ZENOH_REST_MAX_CONCURRENT_QUERIES: usize = 64;
const DEFAULT_INARI_API_MAX_CONCURRENT_REQUESTS: usize = 1024;

#[derive(Debug, Clone, Default)]
pub struct LoadedConfig {
    pub settings: AppConfig,
    pub origin: ConfigOrigin,
    /// The merged tree, kept so provenance can be read on demand.
    ///
    /// `config` records the layer behind every value here and `Config::get`
    /// drops it, so answering "where did this come from" means holding the
    /// tree. It is a few kilobytes, and cheaper than walking it into an owned
    /// list at load that the server never reads.
    raw: Config,
}

/// The layer that supplied a setting's effective value.
///
/// Borrows from the merged tree, so classifying a setting allocates nothing.
/// Prefer [`Origin::is_default`] and `Display` over matching: a new layer adds
/// a variant, and callers asking only those two questions do not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Origin<'a> {
    /// The serialized defaults, which `config` records with no origin at all.
    Default,
    /// A configuration file, at the path `config` resolved.
    File(&'a Path),
    /// An `INARI_SERVER_*` environment variable.
    Environment,
    /// An origin string this module does not recognize, kept verbatim.
    ///
    /// It exists so an unknown layer can never be reported as a built-in
    /// default, which would be a silent lie in the one command whose job is
    /// telling the truth about layers.
    Unknown(&'a str),
}

impl Origin<'_> {
    /// True for the built-in defaults. Filter on this rather than matching.
    pub fn is_default(&self) -> bool {
        matches!(self, Self::Default)
    }
}

impl std::fmt::Display for Origin<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Default => f.write_str("built-in default"),
            Self::File(path) => write!(f, "{}", path.display()),
            Self::Environment => f.write_str("environment"),
            Self::Unknown(origin) => write!(f, "unrecognized source ({origin})"),
        }
    }
}

/// A read-only view over the merged tree that reports where values came from.
///
/// `Copy`, because it holds one reference. Costs nothing to make, so build one
/// where the answer is needed rather than storing it.
#[derive(Debug, Clone, Copy)]
pub struct Provenance<'a> {
    config: &'a Config,
}

impl<'a> Provenance<'a> {
    /// The layer that supplied `key`, or `None` when no such setting exists.
    ///
    /// A misspelled key and a key naming a table both give `None`, so a typo in
    /// a test fails rather than quietly reading as a default. Costs the depth of
    /// the key, not the size of the tree.
    pub fn origin_of(&self, key: &str) -> Option<Origin<'a>> {
        let mut value: &'a config::Value = &self.config.cache;
        for segment in key.split('.') {
            let config::ValueKind::Table(table) = &value.kind else {
                return None;
            };
            value = table.get(segment)?;
        }
        if matches!(value.kind, config::ValueKind::Table(_)) {
            return None;
        }
        Some(classify(value.origin()))
    }

    /// Every setting a layer above the defaults supplied, sorted by key.
    ///
    /// Never yields [`Origin::Default`], so a caller cannot forget to filter. A
    /// file that restates a default value still appears: this reports the
    /// supplying layer, not a comparison against the default.
    pub fn overrides(self) -> Vec<(String, Origin<'a>)> {
        let mut found = self.all();
        found.retain(|(_, origin)| !origin.is_default());
        found
    }

    /// Every effective setting, defaults included, sorted by key.
    pub fn all(self) -> Vec<(String, Origin<'a>)> {
        let mut found = Vec::new();
        collect(&self.config.cache, &mut String::new(), &mut found);
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    }
}

/// Classify one leaf's recorded origin.
///
/// `config` 0.14 records exactly three things: nothing for values read from a
/// string, which is how the defaults are supplied; the literal below for the
/// environment; and the resolved path for a file. Anything else is reported as
/// unknown rather than guessed at. `origin_dialect_is_unchanged` pins this.
fn classify(origin: Option<&str>) -> Origin<'_> {
    match origin {
        None => Origin::Default,
        Some(ENVIRONMENT_ORIGIN) => Origin::Environment,
        Some(other) if other.contains(std::path::MAIN_SEPARATOR) => Origin::File(Path::new(other)),
        Some(other) => Origin::Unknown(other),
    }
}

/// Walk to every leaf, naming nested tables as `server.bind`.
///
/// A table is not a setting: its own origin misleads, because a later layer
/// writing one child does not own the table. An array is one leaf, because the
/// layers replace an array whole.
fn collect<'a>(value: &'a config::Value, prefix: &mut String, out: &mut Vec<(String, Origin<'a>)>) {
    if let config::ValueKind::Table(table) = &value.kind {
        for (name, child) in table {
            let restore = prefix.len();
            if !prefix.is_empty() {
                prefix.push('.');
            }
            prefix.push_str(name);
            collect(child, prefix, out);
            prefix.truncate(restore);
        }
        return;
    }
    out.push((prefix.clone(), classify(value.origin())));
}

/// Two loads are equal when they resolved to the same settings from the same
/// files. `config::Config` is not comparable, and the merged tree is derived
/// from those two anyway, so comparing it would add nothing.
impl PartialEq for LoadedConfig {
    fn eq(&self, other: &Self) -> bool {
        self.settings == other.settings && self.origin == other.origin
    }
}

impl Eq for LoadedConfig {}

impl LoadedConfig {
    /// A view over the layers that produced these settings.
    pub fn provenance(&self) -> Provenance<'_> {
        Provenance { config: &self.raw }
    }

    pub fn load() -> Result<Self, ConfigError> {
        let origin = ConfigOrigin::discover()?;
        let (settings, raw) = build_settings(&origin.files, environment_source())?;

        Ok(Self { settings, origin, raw })
    }

    #[doc(hidden)]
    pub fn load_from_environment_map(
        overrides: HashMap<String, String>,
    ) -> Result<Self, ConfigError> {
        let origin = ConfigOrigin {
            files: config_files(None)?,
            includes_environment: !overrides.is_empty(),
        };
        let (settings, raw) = build_settings(&origin.files, environment_source_with(overrides))?;

        Ok(Self { settings, origin, raw })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigOrigin {
    pub files: Vec<PathBuf>,
    pub includes_environment: bool,
}

impl ConfigOrigin {
    fn discover() -> Result<Self, ConfigError> {
        let explicit_path = env::var_os(CONFIG_PATH_ENV).map(PathBuf::from);

        Ok(Self {
            files: config_files(explicit_path)?,
            includes_environment: env::vars_os()
                .map(|(key, _)| key)
                .filter_map(|key| key.into_string().ok())
                .any(|key| is_environment_override_key(&key)),
        })
    }
}

impl std::fmt::Display for ConfigOrigin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.files.as_slice(), self.includes_environment) {
            ([], true) => f.write_str("defaults + environment"),
            ([], false) => f.write_str("defaults"),
            ([file], true) => write!(f, "{} + environment", file.display()),
            ([file], false) => write!(f, "{}", file.display()),
            (files, includes_environment) => {
                let files = files
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ");

                if includes_environment {
                    write!(f, "{files} + environment")
                } else {
                    f.write_str(&files)
                }
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppConfig {
    pub config_version: u32,
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub organization: OrganizationConfig,
    pub runtime: RuntimeConfig,
    pub observability: ObservabilityConfig,
    pub identity: IdentityConfig,
    pub http: HttpConfig,
    pub managed_gateway: ManagedGatewayConfig,
    pub openbao: OpenBaoConfig,
    pub zenoh: ZenohConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            server: ServerConfig::default(),
            database: DatabaseConfig::default(),
            organization: OrganizationConfig::default(),
            runtime: RuntimeConfig::default(),
            observability: ObservabilityConfig::default(),
            identity: IdentityConfig::default(),
            http: HttpConfig::default(),
            managed_gateway: ManagedGatewayConfig::default(),
            openbao: OpenBaoConfig::default(),
            zenoh: ZenohConfig::default(),
        }
    }
}

impl AppConfig {
    fn validate(self) -> Result<Self, ConfigError> {
        if self.config_version != CONFIG_VERSION {
            return Err(ConfigError::invalid(format!(
                "Unsupported config_version {}; expected {CONFIG_VERSION}.",
                self.config_version
            )));
        }
        self.managed_gateway.validate()?;
        self.openbao.validate(
            self.managed_gateway.enabled
                && self
                    .managed_gateway
                    .payload_protection
                    .enabled,
        )?;
        self.identity.validate(&self.server)?;
        self.database
            .validate(self.managed_gateway.enabled || self.identity.oidc.enabled)?;
        self.organization.validate()?;
        if self.server.environment.is_deployed()
            && self.managed_gateway.enabled
            && !self.identity.oidc.enabled
        {
            return Err(ConfigError::invalid(
                "identity.oidc.enabled must be true for a deployed managed controller.",
            ));
        }
        if self.managed_gateway.enabled && !self.zenoh.enabled {
            return Err(ConfigError::invalid(
                "zenoh.enabled must be true when the managed gateway is enabled.",
            ));
        }
        if self.http.zenoh_rest.enabled && !self.identity.oidc.enabled {
            return Err(ConfigError::invalid(
                "identity.oidc.enabled must be true when the direct Zenoh HTTP surface is enabled.",
            ));
        }
        if self.server.environment.is_deployed() && self.zenoh.mode != ZenohMode::Client {
            return Err(ConfigError::invalid(
                "preview and production controllers must connect to a separate Zenoh router in client mode.",
            ));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub bind: SocketAddr,
    pub public_url: Option<url::Url>,
    pub environment: DeploymentEnvironment,
    #[serde(with = "humantime_serde")]
    pub request_timeout: Duration,
    #[serde(with = "humantime_serde")]
    pub shutdown_grace_period: Duration,
    pub max_body_size_bytes: usize,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: (Ipv4Addr::LOCALHOST, 8080).into(),
            public_url: None,
            environment: DeploymentEnvironment::Development,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
            shutdown_grace_period: DEFAULT_SHUTDOWN_GRACE_PERIOD,
            max_body_size_bytes: 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeploymentEnvironment {
    #[default]
    Development,
    Preview,
    Production,
}

impl DeploymentEnvironment {
    pub const fn is_deployed(self) -> bool {
        matches!(self, Self::Preview | Self::Production)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuntimeConfig {
    pub worker_threads: Option<NonZeroUsize>,
    pub max_blocking_threads: usize,
    pub thread_stack_size_bytes: usize,
    pub event_interval: u32,
    pub global_queue_interval: u32,
    #[serde(with = "humantime_serde")]
    pub thread_keep_alive: Duration,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            worker_threads: None,
            max_blocking_threads: 512,
            thread_stack_size_bytes: 2 * 1024 * 1024,
            event_interval: 61,
            global_queue_interval: 31,
            thread_keep_alive: DEFAULT_THREAD_KEEP_ALIVE,
        }
    }
}

impl RuntimeConfig {
    #[must_use]
    pub fn worker_threads(&self) -> usize {
        self.worker_threads
            .map(NonZeroUsize::get)
            .or_else(|| {
                std::thread::available_parallelism()
                    .ok()
                    .map(NonZeroUsize::get)
            })
            .unwrap_or(4)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ObservabilityConfig {
    pub service_name: String,
    pub filter: String,
    pub format: LogFormat,
    pub include_targets: bool,
    pub include_thread_ids: bool,
    pub include_thread_names: bool,
}

impl Default for ObservabilityConfig {
    fn default() -> Self {
        Self {
            service_name: "inari-server".into(),
            filter: "inari_server=debug,tower_http=info,axum=info".into(),
            format: LogFormat::Pretty,
            include_targets: true,
            include_thread_ids: false,
            include_thread_names: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogFormat {
    #[default]
    Pretty,
    Json,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HttpConfig {
    pub cors: CorsConfig,
    pub inari_api: InariApiConfig,
    pub zenoh_rest: ZenohRestConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InariApiConfig {
    pub max_concurrent_requests: ConcurrencyLimit,
}

impl Default for InariApiConfig {
    fn default() -> Self {
        Self { max_concurrent_requests: default_inari_api_max_concurrent_requests() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CorsConfig {
    pub enabled: bool,
    pub allow_origins: Vec<String>,
    pub allow_methods: Vec<String>,
    pub allow_headers: Vec<String>,
    pub expose_headers: Vec<String>,
    pub allow_credentials: bool,
    #[serde(with = "humantime_serde")]
    pub max_age: Duration,
}

impl Default for CorsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            allow_origins: Vec::new(),
            allow_methods: ["GET", "HEAD", "POST", "OPTIONS"]
                .map(String::from)
                .to_vec(),
            allow_headers: ["authorization", "content-type", "x-request-id"]
                .map(String::from)
                .to_vec(),
            expose_headers: ["x-request-id"]
                .map(String::from)
                .to_vec(),
            allow_credentials: false,
            max_age: DEFAULT_CORS_MAX_AGE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZenohRestConfig {
    pub enabled: bool,
    pub allow_admin_space: bool,
    #[serde(with = "humantime_serde")]
    pub query_timeout: Duration,
    #[serde(with = "humantime_serde")]
    pub sse_keep_alive: Duration,
    pub sse_buffer: ChannelCapacity,
    pub max_concurrent_requests: ConcurrencyLimit,
}

impl Default for ZenohRestConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            allow_admin_space: false,
            query_timeout: DEFAULT_ZENOH_REST_QUERY_TIMEOUT,
            sse_keep_alive: DEFAULT_ZENOH_REST_SSE_KEEP_ALIVE,
            sse_buffer: default_zenoh_rest_sse_buffer(),
            max_concurrent_requests: default_zenoh_rest_max_concurrent_requests(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZenohConfig {
    pub enabled: bool,
    pub mode: ZenohMode,
    pub admin_space: ZenohAdminSpaceConfig,
    pub connect_endpoints: Vec<String>,
    pub listen_endpoints: Vec<String>,
    pub tls: ZenohTlsConfig,
    pub access_control: ZenohAccessControlConfig,
    #[serde(with = "humantime_serde")]
    pub open_retry_interval: Duration,
    pub command_buffer: ChannelCapacity,
    pub event_buffer: ChannelCapacity,
}

impl Default for ZenohConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: ZenohMode::Client,
            admin_space: ZenohAdminSpaceConfig::default(),
            connect_endpoints: Vec::new(),
            listen_endpoints: Vec::new(),
            tls: ZenohTlsConfig::default(),
            access_control: ZenohAccessControlConfig::default(),
            open_retry_interval: DEFAULT_ZENOH_RETRY_INTERVAL,
            command_buffer: default_zenoh_command_buffer(),
            event_buffer: default_zenoh_event_buffer(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZenohAdminSpaceConfig {
    pub enabled: bool,
    pub read: bool,
    pub write: bool,
}

impl Default for ZenohAdminSpaceConfig {
    fn default() -> Self {
        Self { enabled: false, read: true, write: false }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZenohMode {
    #[default]
    Client,
    Router,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZenohTlsConfig {
    pub root_ca_certificate: Option<PathBuf>,
    pub listen_certificate: Option<PathBuf>,
    pub listen_private_key: Option<PathBuf>,
    pub connect_certificate: Option<PathBuf>,
    pub connect_private_key: Option<PathBuf>,
    pub enable_mtls: bool,
    pub close_link_on_expiration: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZenohAccessControlConfig {
    pub enabled: bool,
    pub default_permission: ZenohAclPermission,
    pub managed_gateway_namespace_prefix: Option<String>,
    pub managed_gateway_cert_common_names: Vec<String>,
}

impl Default for ZenohAccessControlConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            default_permission: ZenohAclPermission::Deny,
            managed_gateway_namespace_prefix: None,
            managed_gateway_cert_common_names: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZenohAclPermission {
    Allow,
    #[default]
    Deny,
}

fn default_zenoh_rest_max_concurrent_requests() -> ConcurrencyLimit {
    DEFAULT_ZENOH_REST_MAX_CONCURRENT_QUERIES
        .try_into()
        .expect("default Zenoh REST concurrency limit must be valid")
}

fn default_zenoh_rest_sse_buffer() -> ChannelCapacity {
    DEFAULT_ZENOH_REST_SSE_BUFFER
        .try_into()
        .expect("default Zenoh REST SSE buffer must be valid")
}

fn default_zenoh_command_buffer() -> ChannelCapacity {
    DEFAULT_ZENOH_COMMAND_BUFFER
        .try_into()
        .expect("default Zenoh command buffer must be valid")
}

fn default_zenoh_event_buffer() -> ChannelCapacity {
    DEFAULT_ZENOH_EVENT_BUFFER
        .try_into()
        .expect("default Zenoh event buffer must be valid")
}

fn default_inari_api_max_concurrent_requests() -> ConcurrencyLimit {
    DEFAULT_INARI_API_MAX_CONCURRENT_REQUESTS
        .try_into()
        .expect("default protocol concurrency limit must be valid")
}

fn build_settings(
    files: &[PathBuf],
    environment: Environment,
) -> Result<(AppConfig, Config), ConfigError> {
    let defaults = toml::to_string(&AppConfig::default())
        .map_err(|source| ConfigError::SerializeDefaults { source })?;
    let mut builder = Config::builder().add_source(File::from_str(&defaults, FileFormat::Toml));

    for path in files {
        builder = builder.add_source(File::from(path.clone()));
    }

    let config = builder
        .add_source(environment)
        .build()
        .map_err(|source| ConfigError::Build { source })?;

    let settings: AppConfig = config
        .clone()
        .try_deserialize()
        .map_err(|source| ConfigError::Deserialize { source })
        .and_then(AppConfig::validate)?;
    Ok((settings, config))
}

fn config_files(explicit_path: Option<PathBuf>) -> Result<Vec<PathBuf>, ConfigError> {
    match explicit_path {
        Some(path) => {
            if !path.exists() {
                return Err(ConfigError::MissingExplicitPath { key: CONFIG_PATH_ENV, path });
            }

            Ok(vec![path])
        },
        None => Ok(DEFAULT_CONFIG_CANDIDATES
            .iter()
            .map(PathBuf::from)
            .filter(|path| path.exists())
            .collect()),
    }
}

fn environment_source() -> Environment {
    environment_source_with(env::vars().collect())
}

fn environment_source_with(source: HashMap<String, String>) -> Environment {
    build_environment_source().source(Some(
        source
            .into_iter()
            .filter(|(key, _)| is_environment_override_key(key))
            .collect(),
    ))
}

fn build_environment_source() -> Environment {
    ENV_LIST_KEYS.iter().fold(
        Environment::with_prefix(ENV_PREFIX)
            .prefix_separator("_")
            .separator(ENV_SEPARATOR)
            .ignore_empty(true)
            .list_separator(",")
            .try_parsing(true),
        |source, key| source.with_list_parse_key(key),
    )
}

fn is_environment_override_key(key: &str) -> bool {
    key.starts_with(&format!("{ENV_PREFIX}_")) && key != CONFIG_PATH_ENV
}

#[cfg(test)]
mod tests {
    use super::{ENVIRONMENT_ORIGIN, Origin};

    #[test]
    fn untouched_settings_report_the_built_in_default() {
        let loaded =
            LoadedConfig::load_from_environment_map(HashMap::new()).expect("defaults should load");
        assert_eq!(
            loaded
                .provenance()
                .origin_of("server.bind"),
            Some(Origin::Default)
        );
    }

    #[test]
    fn an_environment_override_is_reported_against_the_environment() {
        let loaded = LoadedConfig::load_from_environment_map(HashMap::from([(
            "INARI_SERVER_SERVER__BIND".to_owned(),
            "0.0.0.0:9999".to_owned(),
        )]))
        .expect("override should load");
        let provenance = loaded.provenance();

        assert_eq!(provenance.origin_of("server.bind"), Some(Origin::Environment));
        // Its neighbours stay untouched, which is what a per-setting report
        // buys over one line saying the environment was involved somewhere.
        assert_eq!(provenance.origin_of("server.environment"), Some(Origin::Default));
    }

    #[test]
    fn a_missing_key_is_not_a_default() {
        let loaded =
            LoadedConfig::load_from_environment_map(HashMap::new()).expect("defaults should load");
        let provenance = loaded.provenance();

        // A typo must fail rather than read as "at its default".
        assert_eq!(provenance.origin_of("server.bnid"), None);
        // Naming a table is as much a miss as a typo: a table's own origin
        // misleads, because a layer writing one child does not own the table.
        assert_eq!(provenance.origin_of("server"), None);
    }

    /// Pins the origin dialect this module decodes. `config` records the
    /// literal below for environment values and no origin at all for the
    /// serialized defaults. If an upgrade changes either, this fails before
    /// the CLI starts reporting environment values as defaults.
    #[test]
    fn origin_dialect_is_unchanged() {
        let loaded = LoadedConfig::load_from_environment_map(HashMap::from([(
            "INARI_SERVER_SERVER__BIND".to_owned(),
            "0.0.0.0:9999".to_owned(),
        )]))
        .expect("override should load");

        assert_eq!(ENVIRONMENT_ORIGIN, "the environment");
        assert_eq!(
            loaded
                .provenance()
                .origin_of("server.bind"),
            Some(Origin::Environment)
        );
        assert_eq!(
            loaded
                .provenance()
                .origin_of("server.environment"),
            Some(Origin::Default)
        );
    }

    #[test]
    fn provenance_covers_every_effective_setting() {
        let loaded =
            LoadedConfig::load_from_environment_map(HashMap::new()).expect("defaults should load");
        let all = loaded.provenance().all();

        assert!(all.len() > 50, "expected the whole tree, got {}", all.len());
        assert!(
            all.windows(2)
                .all(|pair| pair[0].0 <= pair[1].0),
            "keys should be sorted"
        );
    }

    use std::collections::HashMap;
    use std::time::Duration;

    use super::{AppConfig, CONFIG_PATH_ENV, LoadedConfig};
    use crate::{ChannelCapacity, ConcurrencyLimit};

    #[test]
    fn default_loaded_config_has_defaults_origin() {
        let loaded = LoadedConfig::default();

        assert_eq!(loaded.origin.to_string(), "defaults");
        assert_eq!(loaded.settings, AppConfig::default());
    }

    #[test]
    fn config_path_selector_is_not_parsed_as_a_configuration_field() {
        let loaded = LoadedConfig::load_from_environment_map(HashMap::from([(
            CONFIG_PATH_ENV.to_owned(),
            "/etc/inari/inari-server.toml".to_owned(),
        )]))
        .expect("the config path selector should be excluded from settings overrides");

        assert_eq!(loaded.settings, AppConfig::default());
    }

    #[test]
    fn config_accepts_human_readable_durations() {
        let config: AppConfig = toml::from_str(
            r#"
                [server]
                request_timeout = "45s"
                shutdown_grace_period = "1min"

                [runtime]
                thread_keep_alive = "15s"

                [http.cors]
                max_age = "10min"

                [http.zenoh_rest]
                query_timeout = "12s"
                sse_keep_alive = "20s"

                [zenoh]
                retry_interval = "5s"
            "#,
        )
        .expect("configuration should parse");

        assert_eq!(config.server.request_timeout, Duration::from_secs(45));
        assert_eq!(config.server.shutdown_grace_period, Duration::from_secs(60));
        assert_eq!(config.runtime.thread_keep_alive, Duration::from_secs(15));
        assert_eq!(config.http.cors.max_age, Duration::from_secs(600));
        assert_eq!(config.http.zenoh_rest.query_timeout, Duration::from_secs(12));
        assert_eq!(config.http.zenoh_rest.sse_keep_alive, Duration::from_secs(20));
        assert_eq!(config.zenoh.open_retry_interval, Duration::from_secs(5));
    }

    #[test]
    fn config_rejects_zero_concurrency_limits() {
        let result = toml::from_str::<AppConfig>(
            r#"
                [http.inari_api]
                max_concurrent_requests = 0
            "#,
        );

        assert!(result.is_err(), "zero concurrency limits should fail during config parsing");
    }

    #[test]
    fn config_rejects_concurrency_limits_above_the_semaphore_maximum() {
        let result = toml::from_str::<AppConfig>(&format!(
            r#"
                [http.inari_api]
                max_concurrent_requests = {}
            "#,
            ConcurrencyLimit::MAX + 1
        ));

        assert!(
            result.is_err(),
            "concurrency limits above the semaphore maximum should fail during config parsing"
        );
    }

    #[test]
    fn config_rejects_zero_channel_capacities() {
        let result = toml::from_str::<AppConfig>(
            r#"
                [http.zenoh_rest]
                sse_buffer = 0
            "#,
        );

        assert!(result.is_err(), "zero channel capacities should fail during config parsing");
    }

    #[test]
    fn config_accepts_typed_channel_capacities() {
        let config: AppConfig = toml::from_str(
            r#"
                [http.zenoh_rest]
                sse_buffer = 32

                [zenoh]
                command_buffer = 48
                event_buffer = 24
            "#,
        )
        .expect("configuration should parse");

        assert_eq!(usize::from(config.http.zenoh_rest.sse_buffer), 32);
        assert_eq!(usize::from(config.zenoh.command_buffer), 48);
        assert_eq!(usize::from(config.zenoh.event_buffer), 24);
        assert_eq!(
            ChannelCapacity::try_from(24).expect("non-zero capacity should be valid"),
            config.zenoh.event_buffer
        );
    }
}
