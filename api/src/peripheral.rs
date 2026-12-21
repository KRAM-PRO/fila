use serde::{Deserialize, Serialize};

// A job carries printable content only. USB paths and TCP destinations are
// chosen locally and are deliberately absent from the wire format.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub kind: String,
    pub width: u16,
    pub lines: Vec<String>,
    #[serde(default)]
    pub qr: String,
    #[serde(default)]
    pub wallet_url: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceConfig {
    pub origin: String,
    pub device: String,
    pub kind: String,
    pub width: u16,
    pub key: String,
}
