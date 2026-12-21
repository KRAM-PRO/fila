use super::Job;
use fila_api::peripheral::DeviceConfig;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::sleep;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    device: String,
    job: Option<Task>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Task {
    id: String,
    data: Job,
}

fn config(path: &str) -> Result<DeviceConfig, &'static str> {
    #[cfg(unix)]
    {
        use std::{
            io::Read,
            os::unix::fs::{OpenOptionsExt, PermissionsExt},
        };
        let file = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(
                (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32,
            )
            .open(path)
            .map_err(|_| "No se pudo abrir la credencial.")?;
        let meta = file.metadata().map_err(|_| "Credencial no disponible.")?;
        if !meta.is_file() || meta.permissions().mode() & 0o077 != 0 || meta.len() > 4096 {
            return Err("Usa una credencial privada con permisos 0600.");
        }
        let cfg: DeviceConfig =
            serde_json::from_reader(file.take(4097)).map_err(|_| "Credencial no válida.")?;
        let url = url::Url::parse(&cfg.origin).map_err(|_| "Origen no válido.")?;
        if url.scheme() != "https"
            || url.domain().is_none()
            || url.origin().ascii_serialization() != cfg.origin
            || uuid::Uuid::parse_str(&cfg.device).is_err()
            || !matches!(
                cfg.kind.as_str(),
                "private" | "ticket" | "display" | "kitchen"
            )
            || !matches!(cfg.width, 58 | 80)
            || cfg.key.len() != 43
            || !cfg
                .key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err("Revisa la credencial de Filà.");
        }
        Ok(cfg)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err("Las colas requieren Linux o macOS.")
    }
}

fn output_valid(output: &str) -> bool {
    if let Some(addr) = output.strip_prefix("tcp:") {
        return addr
            .parse::<std::net::SocketAddrV4>()
            .is_ok_and(|a| a.port() != 0 && (a.ip().is_loopback() || a.ip().is_private()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        output.starts_with("/dev/")
            && std::fs::symlink_metadata(output).is_ok_and(|m| m.file_type().is_char_device())
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn accepts(cfg: &DeviceConfig, j: &Job) -> bool {
    if cfg.width != j.width {
        return false;
    }
    match cfg.kind.as_str() {
        "private" => {
            j.kind == "ticket"
                && j.qr.len() == 45
                && (j.qr.starts_with("G-") || j.qr.starts_with("E-"))
                && (j.wallet_url.is_empty()
                    || j.wallet_url
                        .starts_with(&format!("{}/invitado?", cfg.origin)))
        }
        "kitchen" | "ticket" | "display" => {
            cfg.kind == j.kind && j.qr.is_empty() && j.wallet_url.is_empty()
        }
        _ => false,
    }
}

enum Issue {
    Retry,
    Stop,
}
async fn call(
    client: &reqwest::Client,
    cfg: &DeviceConfig,
    body: &Value,
) -> Result<Envelope, Issue> {
    let mut res = client
        .post(format!("{}/api/device", cfg.origin))
        .bearer_auth(&cfg.key)
        .json(body)
        .send()
        .await
        .map_err(|_| Issue::Retry)?;
    if res.status().is_server_error() || res.status().as_u16() == 429 {
        return Err(Issue::Retry);
    }
    if res.status() != reqwest::StatusCode::OK {
        return Err(Issue::Stop);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| Issue::Retry)? {
        if bytes.len() + chunk.len() > 65536 {
            return Err(Issue::Stop);
        }
        bytes.extend_from_slice(&chunk);
    }
    let reply: Envelope = serde_json::from_slice(&bytes).map_err(|_| Issue::Stop)?;
    if reply.device != cfg.device {
        return Err(Issue::Stop);
    }
    Ok(reply)
}

pub(super) async fn run(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let cfg = config(path)?;
    let output = std::env::var("FILA_DEVICE_OUTPUT")
        .map_err(|_| "Configura FILA_DEVICE_OUTPUT en el equipo local.")?;
    if !output_valid(&output) {
        return Err("Revisa la salida local del dispositivo.".into());
    }
    let client = reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .build()?;
    let mut pending = None;
    let mut pause = 2;
    eprintln!("Filà · Agente de equipos activo");
    loop {
        // Retry only the acknowledgement. Never retain or resend a document.
        let request = pending.clone().unwrap_or_else(|| json!({"action":"next"}));
        let reply=match call(&client,&cfg,&request).await {
            Err(Issue::Retry)=>{
                if pause==2 {eprintln!("Filà no está disponible. Se reintentará la conexión.");}
                sleep(Duration::from_secs(pause)).await;
                pause=(pause*2).min(60);
                continue;
            }
            Err(Issue::Stop)=>return Err("Acceso rechazado o respuesta no válida. Revisa la cábila, la temporada y la credencial.".into()),
            Ok(v)=>v,
        };
        pause = 2;
        if pending.take().is_some() {
            continue;
        }
        let Some(task) = reply.job else {
            sleep(Duration::from_secs(2)).await;
            continue;
        };
        if uuid::Uuid::parse_str(&task.id).is_err() {
            return Err("Trabajo desconocido.".into());
        }
        let written = accepts(&cfg, &task.data)
            && output_valid(&output)
            && super::encode(&task.data, false)
                .is_ok_and(|data| super::send(&output, &data).is_ok());
        pending = Some(json!({"action":"finish","id":task.id,"written":written}));
        if !written {
            eprintln!(
                "No se ha podido confirmar la escritura. Revisa el papel y la conexión local."
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_output_and_capabilities_are_fixed() {
        assert!(!output_valid("tcp:8.8.8.8:9100"));
        assert!(!output_valid("tcp:localhost:9100"));
        assert!(output_valid("tcp:192.168.1.40:9100"));
        let mut cfg = DeviceConfig {
            origin: "https://fila.example".into(),
            key: String::new(),
            kind: "ticket".into(),
            device: String::new(),
            width: 58,
        };
        let mut j = Job {
            width: 58,
            lines: vec![],
            kind: "drawer".into(),
            qr: String::new(),
            wallet_url: String::new(),
        };
        assert!(!accepts(&cfg, &j));
        j.kind = "ticket".into();
        assert!(accepts(&cfg, &j));
        j.qr = format!("G-{}", "A".repeat(43));
        assert!(!accepts(&cfg, &j));
        cfg.kind = "private".into();
        assert!(accepts(&cfg, &j));
        j.wallet_url = "https://otro.example/invitado?cabila=otro".into();
        assert!(!accepts(&cfg, &j));
    }
}
