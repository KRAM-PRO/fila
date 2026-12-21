//! Read-only metadata from the Linux supervisor. No access to backup contents.
use super::*;

pub(super) fn overview(data: &FilePath, engine: &str) -> Value {
    #[cfg(target_os = "linux")]
    if data == FilePath::new("/var/lib/fila/local") {
        return report(engine).unwrap_or_else(|| json!({"state":"invalid"}));
    }
    let _ = (data, engine);
    Value::Null
}

#[cfg(target_os = "linux")]
fn report(engine: &str) -> Option<Value> {
    use std::{fs, io::ErrorKind, os::unix::fs::MetadataExt};
    let root = FilePath::new("/var/lib/fila-respaldo");
    let trusted = |m: &fs::Metadata| m.uid() == 0 && m.mode() & 0o027 == 0;
    let read = |name| -> Option<Option<Vec<u8>>> {
        let path = root.join(name);
        match path.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => Some(None),
            Ok(m)
                if trusted(&m)
                    && m.is_file()
                    && m.nlink() == 1
                    && (1..=2048).contains(&m.len()) =>
            {
                fs::read(path).ok().map(Some)
            }
            _ => None,
        }
    };
    match root.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => Some(json!({"state":"missing"})),
        Ok(m) if trusted(&m) && m.is_dir() => {
            let attempt = read("intento.json")??;
            let latest = read("ultima.json")?;
            let time = now();
            let mut value = parse(&attempt, latest.as_deref(), engine, time)?;
            if let Some(pin) = value["latest"]["fingerprint"].as_str() {
                let external = match read("externa.json") {
                    Some(None) => Value::Null,
                    Some(Some(data)) => {
                        transfer(&data, pin, time).unwrap_or_else(|| json!({"state":"invalid"}))
                    }
                    None => json!({"state":"invalid"}),
                };
                value["external"] = external;
            }
            Some(value)
        }
        _ => None,
    }
}

#[cfg(any(test, target_os = "linux"))]
fn parse(attempt: &[u8], latest: Option<&[u8]>, engine: &str, time: i64) -> Option<Value> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Attempt {
        at: i64,
        state: String,
    }
    #[derive(Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    struct Summary {
        at: i64,
        bytes: u64,
        version: String,
        engine: String,
        fingerprint: String,
    }
    let a: Attempt = serde_json::from_slice(attempt).ok()?;
    let valid_time = |t| (1..=time + 300).contains(&t);
    if !valid_time(a.at) || !matches!(a.state.as_str(), "running" | "failed" | "complete") {
        return None;
    }
    let mut value = json!({"state":a.state, "attempt":a.at});
    if let Some(raw) = latest {
        let s: Summary = serde_json::from_slice(raw).ok()?;
        if !valid_time(s.at)
            || (a.state == "complete" && s.at < a.at)
            || s.bytes == 0
            || !matches!(s.engine.as_str(), "SQLite" | "PostgreSQL")
            || s.fingerprint.len() != 64
            || !s
                .fingerprint
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            || s.version.split('.').count() != 3
            || !s.version.split('.').all(|part| {
                (1..=6).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit())
            })
        {
            return None;
        }
        value["engineMatches"] = json!(engine == s.engine);
        value["latest"] = json!(s);
    } else if a.state == "complete" {
        return None;
    }
    Some(value)
}

#[cfg(any(test, target_os = "linux"))]
fn transfer(raw: &[u8], current: &str, time: i64) -> Option<Value> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Transfer {
        fingerprint: String,
        state: String,
        at: i64,
    }
    let report: Transfer = serde_json::from_slice(raw).ok()?;
    if !(1..=time + 300).contains(&report.at)
        || !matches!(report.state.as_str(), "running" | "failed" | "complete")
    {
        return None;
    }
    // A previous receipt never confirms transfer of the latest local archive.
    if report.fingerprint != current {
        return Some(Value::Null);
    }
    Some(json!({"state":report.state,"at":report.at}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_report_only_applies_to_the_same_fingerprint() {
        let pin = "b".repeat(64);
        let mut row = json!({"at":50,"state":"complete","fingerprint":pin});
        let read = |row: &Value, id: &str| transfer(&serde_json::to_vec(row).unwrap(), id, 100);
        assert!(read(&row, &"a".repeat(64)).unwrap().is_null());
        assert_eq!(
            read(&row, &pin).unwrap(),
            json!({"at":50,"state":"complete"})
        );
        row["path"] = json!("private");
        assert!(read(&row, &pin).is_none());
    }
    #[test]
    fn report_keeps_last_success_separate_from_last_attempt() {
        let a = br#"{"at":80,"state":"failed"}"#;
        let mut previous = json!({"at":50,"bytes":42,"version":"0.15.33","engine":"SQLite","fingerprint":"a".repeat(64)});
        let parse_report = |summary: &Value| {
            parse(
                a,
                Some(&serde_json::to_vec(summary).unwrap()),
                "PostgreSQL",
                100,
            )
        };
        let value = parse_report(&previous).unwrap();
        assert_eq!(value["engineMatches"], false);
        assert_eq!(value["state"], "failed");
        assert_eq!(value["latest"]["at"], 50);
        previous["secret"] = json!("redact");
        assert!(parse_report(&previous).is_none());
    }
    #[test]
    fn no_success_without_summary() {
        assert!(parse(br#"{"at":80,"state":"complete"}"#, None, "SQLite", 100).is_none());
        assert!(parse(br#"{"at":80,"state":"failed"}"#, None, "SQLite", 100).is_some());
        assert!(parse(br#"{"at":999,"state":"running"}"#, None, "SQLite", 100).is_none());
    }
}
