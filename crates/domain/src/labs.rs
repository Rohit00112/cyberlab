//! Lab rules: configuration, naming, the texts a student sees, and the Proxmox network pool.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::net::Ipv4Addr;
use uuid::Uuid;

pub const STATUSES: [&str; 11] = [
    "queued",
    "provisioning",
    "starting",
    "running",
    "resetting",
    "stopping",
    "stopped",
    "expired",
    "failed",
    "terminating",
    "terminated",
];
/// States that count toward the limit of labs per person.
pub const ACTIVE: [&str; 4] = ["queued", "provisioning", "starting", "running"];
/// Another process is changing the machine, so it cannot be ended now.
pub const BUSY: [&str; 5] = ["provisioning", "starting", "resetting", "stopping", "terminating"];
/// Nothing more happens in these states without a new request.
pub const SETTLED: [&str; 5] = ["running", "failed", "stopped", "expired", "terminated"];

#[derive(Debug, Clone, Copy)]
pub struct Limits<'a> {
    pub image: &'a str,
    pub default_minutes: i64,
    pub max_minutes: i64,
    pub max_instances: i64,
}

/// What one lab session runs with. Stored with a queued job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabConfig {
    pub image: String,
    pub expiry_minutes: i64,
    pub max_instances: i64,
    pub flag_path: String,
}

impl LabConfig {
    /// A machine template image wins over the challenge image, which wins over the default.
    pub fn resolve(config: &Map<String, Value>, template_image: Option<&str>, limits: &Limits<'_>) -> Self {
        // A Proxmox template is a number, and authors also store it as one.
        let text = |key: &str| match config.get(key) {
            Some(Value::String(text)) if !text.is_empty() => Some(text.clone()),
            Some(Value::Number(number)) => Some(number.to_string()),
            _ => None,
        };
        let number = |key: &str| {
            let value = config.get(key)?;
            value.as_i64().or_else(|| value.as_str()?.trim().parse().ok()).filter(|n| *n >= 1)
        };
        Self {
            image: template_image.map(str::to_owned).or_else(|| text("image")).unwrap_or_else(|| limits.image.into()),
            expiry_minutes: number("expiry_minutes")
                .unwrap_or(limits.default_minutes)
                .min(limits.max_minutes)
                .max(limits.default_minutes),
            max_instances: number("max_instances").unwrap_or(limits.max_instances),
            flag_path: text("flag_path").unwrap_or_else(|| "/flag.txt".into()),
        }
    }
}

fn short(id: Uuid) -> String {
    id.simple().to_string().chars().take(8).collect()
}

/// The Docker gate accepts only names of this form.
pub fn machine_name(user_id: Uuid, lab_id: Uuid) -> String {
    format!("lab-{}-{}", short(user_id), short(lab_id))
}

/// One isolated network for each person.
pub fn network_name(user_id: Uuid) -> String {
    format!("cyberlab-{}", short(user_id))
}

pub fn limit_reached(cap: i64) -> Error {
    Error::conflict(format!("Lab limit reached ({cap} active labs at a time). Stop or reset one first."))
}

/// How the machine is connected, which decides what the student is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach<'a> {
    Container,
    VirtualMachine,
    /// A Proxmox network reserved for this person.
    StagingOwn,
    /// One Proxmox network for everybody.
    StagingShared(&'a str),
}

pub struct Machine<'a> {
    pub name: &'a str,
    pub network: &'a str,
    pub ip: &'a str,
    pub flag_path: &'a str,
    pub minutes: i64,
}

pub fn connection_hint(reach: Reach<'_>, machine: &Machine<'_>) -> String {
    let Machine { name, network, ip, flag_path, minutes } = machine;
    let place = match reach {
        Reach::Container => format!("Container {name} is live at {ip} on isolated network {network}."),
        Reach::VirtualMachine => format!("Virtual machine {name} has IP {ip} on network {network}."),
        Reach::StagingOwn => format!(
            "Staging VM {name} has IP {ip} on dedicated VNet {network}. VPN and inter-VNet firewall policies must be \
             verified before student access."
        ),
        Reach::StagingShared(shared) => format!(
            "Staging VM {name} has IP {ip} on shared Proxmox network {shared}. This network is not approved for \
             multi-student access until per-user isolation and VPN rules are verified."
        ),
    };
    let flag = match reach {
        Reach::Container => format!("The flag for this session is written to {flag_path} inside the container."),
        _ => format!("The flag is written to {flag_path} inside the VM."),
    };
    format!("{place} {flag} Environment expires in {minutes} minutes.")
}

fn half_hour() -> i64 {
    30
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct LabExtendIn {
    /// Values outside 5 to 120 are moved to the nearest limit.
    #[serde(default = "half_hour")]
    #[schema(default = 30)]
    pub additional_minutes: i64,
}

impl crate::Validate for LabExtendIn {}

impl LabExtendIn {
    pub fn minutes(&self) -> i64 {
        self.additional_minutes.clamp(5, 120)
    }
}

/// The networks an operator prepared for Proxmox. CyberLab never creates one itself.
pub fn vnet_pool(raw: &str) -> Result<Vec<String>, String> {
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let names: Vec<String> = raw.split(',').map(|name| name.trim().to_owned()).collect();
    if !(2..=100).contains(&names.len()) {
        return Err("Proxmox SDN VNet pool must contain 2..100 VNets".into());
    }
    if !names.iter().all(|name| valid_vnet(name)) {
        return Err("Invalid Proxmox SDN VNet pool identifier".into());
    }
    if names.iter().collect::<std::collections::HashSet<_>>().len() != names.len() {
        return Err("Proxmox SDN VNet pool contains duplicate identifiers".into());
    }
    Ok(names)
}

pub fn valid_vnet(name: &str) -> bool {
    identifier(name, 8, "_-")
}

/// Letters, digits and `extra`, starting with a letter or digit.
pub fn identifier(text: &str, max: usize, extra: &str) -> bool {
    text.len() <= max
        && text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subnet {
    pub first: Ipv4Addr,
    pub last: Ipv4Addr,
}

impl Subnet {
    pub fn parse(cidr: &str) -> Option<Self> {
        let (address, prefix) = cidr.split_once('/')?;
        let address: Ipv4Addr = address.parse().ok()?;
        let prefix: u32 = prefix.parse().ok().filter(|p| *p <= 32)?;
        let hosts = u32::MAX.checked_shr(prefix).unwrap_or(0);
        (address.to_bits() & hosts == 0)
            .then(|| Self { first: address, last: Ipv4Addr::from_bits(address.to_bits() | hosts) })
    }
    pub fn contains(&self, ip: Ipv4Addr) -> bool {
        (self.first..=self.last).contains(&ip)
    }
    pub fn overlaps(&self, other: &Self) -> bool {
        self.first <= other.last && other.first <= self.last
    }
}

/// Requires exactly one private IPv4 subnet with a DHCP range and without public address translation.
pub fn pool_subnet(rows: &Value) -> Result<Subnet, String> {
    let row = match rows.as_array().map(Vec::as_slice) {
        Some([row]) if row.is_object() => row,
        _ => return Err("SDN pool VNet must have exactly one IPv4 subnet".into()),
    };
    let bad = || "SDN pool subnet/gateway/DHCP configuration is invalid".to_owned();
    let address = |value: &Value| value.as_str().and_then(|text| text.parse::<Ipv4Addr>().ok()).ok_or_else(bad);
    let subnet = row["cidr"].as_str().and_then(Subnet::parse).ok_or_else(bad)?;
    let gateway = address(&row["gateway"])?;
    if !(subnet.first.is_private() && subnet.last.is_private()) {
        return Err("SDN pool subnet must be RFC1918 private IPv4".into());
    }
    if !subnet.contains(gateway) || gateway == subnet.first || gateway == subnet.last {
        return Err("SDN pool gateway must be a usable subnet IP".into());
    }
    if !matches!(&row["snat"], Value::Null | Value::Bool(false)) && row["snat"] != 0 && row["snat"] != "0" {
        return Err("SDN pool SNAT must remain disabled".into());
    }
    let ranges = row["dhcp-range"].as_array().filter(|ranges| !ranges.is_empty());
    for range in ranges.ok_or("SDN pool subnet requires an IPAM DHCP range")? {
        let (start, end) = (address(&range["start-address"])?, address(&range["end-address"])?);
        if !subnet.contains(start) || !subnet.contains(end) || start > end {
            return Err("SDN pool DHCP range falls outside its subnet".into());
        }
        if (start..=end).contains(&gateway) {
            return Err("SDN pool DHCP range includes its gateway".into());
        }
    }
    Ok(subnet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const LIMITS: Limits<'_> = Limits { image: "alpine:3.20", default_minutes: 60, max_minutes: 240, max_instances: 2 };

    fn resolve(config: Value, template: Option<&str>) -> LabConfig {
        LabConfig::resolve(config.as_object().unwrap_or(&Map::new()), template, &LIMITS)
    }

    #[test]
    fn configuration_is_filled_and_limited() {
        assert_eq!(
            resolve(json!({}), None),
            LabConfig {
                image: "alpine:3.20".into(),
                expiry_minutes: 60,
                max_instances: 2,
                flag_path: "/flag.txt".into()
            }
        );
        let own = resolve(json!({"image": 9000, "expiry_minutes": 900, "max_instances": 5}), None);
        assert_eq!((own.image.as_str(), own.expiry_minutes, own.max_instances), ("9000", 240, 5));
        assert_eq!(resolve(json!({"image": "a", "expiry_minutes": 5}), Some("b")).image, "b");
        assert_eq!(resolve(json!({"expiry_minutes": 5, "max_instances": 0}), None).expiry_minutes, 60);
    }

    #[test]
    fn names_match_the_gate_allowlist() {
        let (user, lab) = (Uuid::from_u128(0x1234abcd << 96), Uuid::from_u128(0x5678abcd << 96));
        assert_eq!(machine_name(user, lab), "lab-1234abcd-5678abcd");
        assert_eq!(network_name(user), "cyberlab-1234abcd");
    }

    #[test]
    fn a_shared_network_is_never_called_isolated() {
        let machine = Machine { name: "lab-a", network: "cyberlab-a", ip: "10.0.0.2", flag_path: "/f", minutes: 60 };
        assert_eq!(
            connection_hint(Reach::Container, &machine),
            "Container lab-a is live at 10.0.0.2 on isolated network cyberlab-a. The flag for this session is written \
             to /f inside the container. Environment expires in 60 minutes."
        );
        let shared = connection_hint(Reach::StagingShared("vmbr0"), &machine);
        assert!(shared.contains("not approved for multi-student access") && !shared.contains("cyberlab-a"));
    }

    #[test]
    fn the_vnet_pool_is_strict() {
        assert_eq!(vnet_pool(" "), Ok(vec![]));
        assert_eq!(vnet_pool("stu1, stu2").map(|pool| pool.len()), Ok(2));
        for bad in ["one", "a,a", "a,toolongname", "a,-b", "a,"] {
            assert!(vnet_pool(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn pool_subnets_must_be_private_and_routed() {
        let good = json!([{
            "cidr": "10.50.1.0/24", "gateway": "10.50.1.1",
            "dhcp-range": [{"start-address": "10.50.1.10", "end-address": "10.50.1.200"}],
        }]);
        assert!(pool_subnet(&good).is_ok());
        for (field, value) in [
            ("cidr", json!("8.8.8.0/24")),
            ("cidr", json!("10.50.1.1/24")),
            ("gateway", json!("10.50.1.255")),
            ("gateway", json!("10.50.1.20")),
            ("snat", json!(1)),
            ("dhcp-range", json!([])),
            ("dhcp-range", json!([{"start-address": "10.50.2.1", "end-address": "10.50.2.9"}])),
        ] {
            let mut rows = good.clone();
            rows[0][field] = value;
            assert!(pool_subnet(&rows).is_err(), "{field} {rows}");
        }
        assert!(pool_subnet(&json!([])).is_err());
        let subnet = |cidr| Subnet::parse(cidr).unwrap_or_else(|| panic!("{cidr}"));
        assert!(subnet("10.0.0.0/8").overlaps(&subnet("10.50.1.0/24")));
        assert!(!subnet("10.50.0.0/24").overlaps(&subnet("10.50.1.0/24")));
        assert!(subnet("0.0.0.0/0").contains(Ipv4Addr::BROADCAST));
    }
}
