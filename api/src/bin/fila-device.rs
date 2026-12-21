//! Local bridge. Hardware paths and drawer permission are never selected by a web job.
use serde::Deserialize;
use std::io::{self, Read, Write};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Job {
    kind: String,
    width: u16,
    lines: Vec<String>,
    #[serde(default)]
    qr: String,
    #[serde(default)]
    wallet_url: String,
}
fn encode(j: &Job, allow_drawer: bool) -> Result<Vec<u8>, &'static str> {
    if !matches!(j.width, 58 | 80)
        || j.lines.len() > 120
        || j.lines
            .iter()
            .any(|s| s.chars().any(char::is_control) || s.len() > 300)
    {
        return Err("Trabajo no válido.");
    }
    let cols = if j.width == 58 { 32 } else { 48 };
    if j.kind == "drawer" {
        return if allow_drawer {
            Ok(vec![27, 112, 0, 25, 220])
        } else {
            Err("Se necesita autorización local para el cajón.")
        };
    }
    if j.kind == "display" {
        return Ok(j
            .lines
            .iter()
            .take(2)
            .map(|s| s.chars().take(20).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
            .into_bytes());
    }
    if !matches!(j.kind.as_str(), "ticket" | "kitchen") {
        return Err("Dispositivo desconocido.");
    }
    let mut out = vec![27, 64];
    for s in &j.lines {
        let ascii = s
            .chars()
            .map(|ch| match ch {
                'á' | 'à' => 'a',
                'é' | 'è' => 'e',
                'í' => 'i',
                'ó' | 'ò' => 'o',
                'ú' | 'ü' => 'u',
                'ñ' => 'n',
                'ç' => 'c',
                v if v.is_ascii() => v,
                _ => '?',
            })
            .collect::<String>();
        for row in ascii.as_bytes().chunks(cols) {
            out.extend_from_slice(row);
            out.push(10)
        }
    }
    if !j.qr.is_empty() {
        append_qr(&mut out, &j.qr)?;
    }
    if !j.wallet_url.is_empty() {
        let url = url::Url::parse(&j.wallet_url).map_err(|_| "Enlace de monedero no válido.")?;
        if j.kind != "ticket"
            || !j.qr.starts_with("G-")
            || j.qr.len() != 45
            || url.scheme() != "https"
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.path() != "/invitado"
            || url.fragment() != Some(&j.qr)
            || !url.query().is_some_and(|q| {
                q.strip_prefix("cabila=").is_some_and(|v| {
                    (3..=40).contains(&v.len())
                        && v.bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                })
            })
        {
            return Err("El enlace de consulta no corresponde al monedero.");
        }
        out.extend_from_slice(b"\nConsulta y recarga\n");
        append_qr(&mut out, &j.wallet_url)?;
    }
    out.extend_from_slice(&[10, 10, 10, 29, 86, 1]);
    Ok(out)
}
fn append_qr(out: &mut Vec<u8>, code: &str) -> Result<(), &'static str> {
    if code.len() > 180 || !code.bytes().all(|v| v.is_ascii_graphic()) {
        return Err("QR no válido.");
    }
    out.extend_from_slice(&[
        27,
        97,
        1,
        29,
        40,
        107,
        4,
        0,
        49,
        65,
        50,
        0,
        29,
        40,
        107,
        3,
        0,
        49,
        67,
        4,
        29,
        40,
        107,
        3,
        0,
        49,
        69,
        49,
        29,
        40,
        107,
        (code.len() + 3) as u8,
        0,
        49,
        80,
        48,
    ]);
    out.extend_from_slice(code.as_bytes());
    out.extend_from_slice(&[29, 40, 107, 3, 0, 49, 81, 48, 27, 97, 0]);
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut raw = Vec::new();
    io::stdin().take(65537).read_to_end(&mut raw)?;
    if raw.len() > 65536 {
        return Err("Trabajo demasiado grande.".into());
    }
    let j: Job = serde_json::from_slice(&raw)?;
    let args: Vec<_> = std::env::args().skip(1).collect();
    let data = encode(&j, args.iter().any(|v| v == "--allow-drawer"))?;
    if args.iter().any(|v| v == "--send") {
        let output = std::env::var("FILA_DEVICE_OUTPUT")?;
        if let Some(addr) = output.strip_prefix("tcp:") {
            let a: std::net::SocketAddrV4 = addr.parse()?;
            if !(a.ip().is_loopback() || a.ip().is_private()) {
                return Err("Solo equipos de red local.".into());
            }
            let timeout = std::time::Duration::from_secs(3);
            let mut conn = std::net::TcpStream::connect_timeout(&a.into(), timeout)?;
            conn.set_write_timeout(Some(timeout))?;
            conn.write_all(&data)?;
        } else {
            #[cfg(unix)]
            {
                use std::os::unix::fs::FileTypeExt;
                if !std::fs::symlink_metadata(&output)?
                    .file_type()
                    .is_char_device()
                {
                    return Err("Selecciona un dispositivo de caracteres.".into());
                }
                std::fs::OpenOptions::new()
                    .write(true)
                    .open(output)?
                    .write_all(&data)?;
            }
            #[cfg(not(unix))]
            return Err("Utiliza una impresora de red.".into());
        }
    } else {
        use std::io::IsTerminal;
        if io::stdout().is_terminal() {
            println!("Vista previa · {} bytes para {}", data.len(), j.kind)
        } else {
            io::stdout().write_all(&data)?
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn peripheral_outputs_are_bounded() {
        let mut j = Job {
            kind: "ticket".into(),
            width: 58,
            lines: vec!["Café".into()],
            qr: "G-demo".into(),
            wallet_url: String::new(),
        };
        let bytes = encode(&j, false).unwrap();
        assert!(bytes.windows(4).any(|s| s == b"Cafe"));
        assert!(bytes.windows(6).any(|s| s == b"G-demo"));
        j.lines.push("\x1bp".into());
        assert!(encode(&j, false).is_err());
        j.lines.clear();
        j.kind = "drawer".into();
        assert!(encode(&j, false).is_err());
        assert_eq!(encode(&j, true).unwrap()[1], 112)
    }
}
