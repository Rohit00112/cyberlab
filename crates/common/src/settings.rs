//! Settings come only from the environment. Names and defaults match the Python service they replace.
use std::fmt;
use std::str::FromStr;

/// A value that must not reach a log line.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
    pub fn expose(&self) -> &str {
        &self.0
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_empty() { "Secret(empty)" } else { "Secret(set)" })
    }
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub environment: String,
    pub log_level: String,
    pub port: u16,
    pub database_url: Secret,
    pub database_pool_size: usize,
    pub redis_url: Secret,
    pub oidc_issuer_url: String,
    pub oidc_well_known_url: String,
    pub app_secret: Secret,
    pub cors_origins: Vec<String>,
    /// Take the client address from the last `X-Forwarded-For` entry. Only safe behind our own proxy.
    pub trust_proxy_headers: bool,
    pub labs: LabSettings,
    pub wireguard: WireguardSettings,
    pub research_data_dir: String,
    pub research_dataset_expiry_days: i64,
    pub recommendation_backend: String,
}

#[derive(Debug, Clone)]
pub struct LabSettings {
    pub provider: String,
    pub image: String,
    pub default_expiry_minutes: i64,
    pub max_expiry_minutes: i64,
    pub max_instances_per_user: i64,
    pub provisioning_timeout_minutes: i64,
    pub gc_after_hours: i64,
    pub docker_socket: String,
    pub cpu_limit: f64,
    pub memory_limit_mb: i64,
    pub pids_limit: i64,
    pub proxmox: ProxmoxSettings,
    pub libvirt_uri: String,
}

#[derive(Debug, Clone)]
pub struct ProxmoxSettings {
    pub endpoint: String,
    pub user: String,
    pub token_uuid: Secret,
    pub node: String,
    pub storage: String,
    pub bridge: String,
    pub sdn_vnet: String,
    pub sdn_vnet_pool: String,
    pub verify_ssl: bool,
    pub force_ipv6: bool,
    pub agent_wait_seconds: u64,
}

#[derive(Debug, Clone)]
pub struct WireguardSettings {
    pub endpoint: String,
    pub server_public_key: String,
    pub control_socket: String,
    pub control_token: Secret,
}

impl Settings {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let text =
            |name: &str, default: &str| get(name).map(|v| v.trim().to_owned()).unwrap_or_else(|| default.to_owned());
        let issuer = text("OIDC_ISSUER_URL", "http://localhost:8080/realms/cyberlab");
        let well_known = match text("OIDC_WELL_KNOWN_URL", "") {
            url if url.is_empty() => {
                format!("{}/.well-known/openid-configuration", issuer.trim_end_matches('/'))
            }
            url => url,
        };
        Ok(Self {
            environment: text("ENVIRONMENT", "development").to_lowercase(),
            log_level: text("LOG_LEVEL", "INFO"),
            port: number(&get, "PORT", 8000)?,
            database_url: Secret::new(postgres_url(&text(
                "DATABASE_URL",
                "postgresql://cyberlab:cyberlab@localhost:5432/cyberlab",
            ))),
            database_pool_size: number(&get, "DATABASE_POOL_SIZE", 16)?,
            redis_url: Secret::new(text("REDIS_URL", "redis://localhost:6379/0")),
            oidc_issuer_url: issuer,
            oidc_well_known_url: well_known,
            app_secret: Secret::new(text("APP_SECRET", "change-me")),
            cors_origins: text("CORS_ORIGINS", "http://localhost:3000")
                .split(',')
                .map(|origin| origin.trim().to_owned())
                .filter(|origin| !origin.is_empty())
                .collect(),
            trust_proxy_headers: flag(&get, "TRUST_PROXY_HEADERS", false)?,
            labs: LabSettings {
                provider: text("LAB_PROVIDER", "docker").to_lowercase(),
                image: text("LAB_IMAGE", "alpine:3.20"),
                default_expiry_minutes: number(&get, "LAB_DEFAULT_EXPIRY_MINUTES", 60)?,
                max_expiry_minutes: number(&get, "LAB_MAX_EXPIRY_MINUTES", 240)?,
                max_instances_per_user: number(&get, "LAB_MAX_INSTANCES_PER_USER", 2)?,
                provisioning_timeout_minutes: number(&get, "LAB_PROVISIONING_TIMEOUT_MINUTES", 10)?,
                gc_after_hours: number(&get, "LAB_GC_AFTER_HOURS", 24)?,
                docker_socket: text("LAB_DOCKER_SOCKET", "/var/run/docker.sock")
                    .trim_start_matches("unix://")
                    .to_owned(),
                cpu_limit: number(&get, "LAB_CPU_LIMIT", 1.0)?,
                memory_limit_mb: number(&get, "LAB_MEMORY_LIMIT_MB", 512)?,
                pids_limit: number(&get, "LAB_PIDS_LIMIT", 256)?,
                proxmox: ProxmoxSettings {
                    endpoint: text("PROXMOX_ENDPOINT", "https://localhost:8006"),
                    user: text("PROXMOX_USER", ""),
                    token_uuid: Secret::new(text("PROXMOX_TOKEN_UUID", "")),
                    node: text("PROXMOX_NODE", "pve"),
                    storage: text("PROXMOX_STORAGE", "local-lvm"),
                    bridge: text("PROXMOX_BRIDGE", "vmbr0"),
                    sdn_vnet: text("PROXMOX_SDN_VNET", ""),
                    sdn_vnet_pool: text("PROXMOX_SDN_VNET_POOL", ""),
                    verify_ssl: flag(&get, "PROXMOX_VERIFY_SSL", true)?,
                    force_ipv6: flag(&get, "PROXMOX_FORCE_IPV6", false)?,
                    agent_wait_seconds: number(&get, "PROXMOX_AGENT_WAIT_SECONDS", 300)?,
                },
                libvirt_uri: text("LIBVIRT_URI", "qemu:///system"),
            },
            wireguard: WireguardSettings {
                endpoint: text("WIREGUARD_ENDPOINT", ""),
                server_public_key: text("WIREGUARD_SERVER_PUBLIC_KEY", ""),
                control_socket: text("WIREGUARD_CONTROL_SOCKET", ""),
                control_token: Secret::new(text("WIREGUARD_CONTROL_TOKEN", "")),
            },
            research_data_dir: text("RESEARCH_DATA_DIR", "data/research"),
            research_dataset_expiry_days: number(&get, "RESEARCH_DATASET_EXPIRY_DAYS", 30)?,
            recommendation_backend: text("RECOMMENDATION_BACKEND", "rule").to_lowercase(),
        })
    }

    pub fn is_production(&self) -> bool {
        self.environment == "production"
    }
}

fn number<T: FromStr>(get: &impl Fn(&str) -> Option<String>, name: &str, default: T) -> Result<T, String> {
    match get(name).as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(default),
        Some(value) => value.parse().map_err(|_| format!("{name} is not a valid number")),
    }
}

fn flag(get: &impl Fn(&str) -> Option<String>, name: &str, default: bool) -> Result<bool, String> {
    match get(name).as_deref().map(str::trim).map(str::to_lowercase).as_deref() {
        None | Some("") => Ok(default),
        Some("true" | "1" | "yes" | "on") => Ok(true),
        Some("false" | "0" | "no" | "off") => Ok(false),
        Some(_) => Err(format!("{name} must be true or false")),
    }
}

/// Existing deployments use the SQLAlchemy form `postgresql+asyncpg://`.
fn postgres_url(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) if scheme.starts_with("postgres") => format!("postgresql://{rest}"),
        _ => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(values: &[(&str, &str)]) -> Result<Settings, String> {
        Settings::from_lookup(|name| values.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned()))
    }

    #[test]
    fn existing_environment_files_keep_working() {
        let s = settings(&[
            ("DATABASE_URL", "postgresql+asyncpg://u:p@db:5432/cyberlab"),
            ("LAB_DOCKER_SOCKET", "unix:///var/run/docker.sock"),
            ("ENVIRONMENT", "Production"),
            ("CORS_ORIGINS", "https://a.test, https://b.test,"),
        ])
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(s.database_url.expose(), "postgresql://u:p@db:5432/cyberlab");
        assert_eq!(s.labs.docker_socket, "/var/run/docker.sock");
        assert!(s.is_production());
        assert_eq!(s.cors_origins, ["https://a.test", "https://b.test"]);
        assert_eq!(s.oidc_well_known_url, "http://localhost:8080/realms/cyberlab/.well-known/openid-configuration");
    }

    #[test]
    fn bad_values_stop_the_start_and_secrets_stay_out_of_logs() {
        assert!(settings(&[("LAB_MAX_EXPIRY_MINUTES", "soon")]).is_err());
        assert!(settings(&[("PROXMOX_VERIFY_SSL", "maybe")]).is_err());
        let s = settings(&[("APP_SECRET", "hunter2")]).unwrap_or_else(|e| panic!("{e}"));
        assert!(!format!("{s:?}").contains("hunter2"));
        assert_eq!(s.labs.gc_after_hours, 24);
        let custom = settings(&[("LAB_GC_AFTER_HOURS", "0")]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(custom.labs.gc_after_hours, 0);
    }
}
