use super::*;
use std::{
    env,
    io::{Read, Write},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

static SLOTS: Semaphore = Semaphore::const_new(2);
const BAD: &str = "No se pudo leer el documento.";
const PAGE: &str = "Elige una página válida del documento.";
const BIG: &str = "La página supera los límites de lectura. Reduce la resolución del documento.";
const TIME: &str = "La lectura ha tardado demasiado. Prueba con una imagen más pequeña.";

pub(super) fn driver() -> &'static str {
    if env::var_os("FILA_OCR").is_none_or(|v| v.is_empty()) {
        "none"
    } else if env::var("FILA_OCR_PAGES").as_deref() == Ok("1") {
        "pages"
    } else {
        "plain"
    }
}

fn options(q: &Value, pdf: bool, pages: bool) -> Result<(u32, &str)> {
    let n = match q.get("page") {
        Some(n) => n
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(invalid(PAGE))?,
        None => 1,
    };
    let mode = match q.get("mode") {
        Some(s) => s.as_str().ok_or(invalid(PAGE))?,
        None => "auto",
    };
    ensure(
        n > 0
            && matches!(mode, "auto" | "scan" | "preview")
            && ((pdf && pages) || (n == 1 && mode == "auto")),
        PAGE,
    )?;
    Ok((n, mode))
}

fn stop(p: &mut Child) {
    // All the commands started by the packaged helper inherit its group.
    #[cfg(unix)]
    {
        use rustix::process::{Pid, Signal, kill_process_group};
        if let Some(pid) = Pid::from_raw(p.id() as i32) {
            let _ = kill_process_group(pid, Signal::KILL);
        }
    }
    let _ = p.kill();
    let _ = p.wait();
}

fn run(mut cmd: Command, bytes: Vec<u8>, pages: bool, preview: bool) -> Result<Vec<u8>> {
    let deadline = Instant::now() + Duration::from_secs(if pages { 24 } else { 92 });
    let max = if preview { 4_000_000 } else { 128_000 };
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut p = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| invalid("No se pudo iniciar el lector de documentos."))?;
    let mut stdin = p.stdin.take().ok_or_else(|| fail(()))?;
    let stdout = p.stdout.take().ok_or_else(|| fail(()))?;
    // The limit also covers a stalled reader that never consumes its input.
    let (tx, rx) = std::sync::mpsc::channel();
    let writer = tx.clone();
    std::thread::spawn(move || {
        let written = stdin.write_all(&bytes);
        drop(stdin);
        let _ = writer.send(written.map(|()| None));
    });
    std::thread::spawn(move || {
        let mut out = vec![];
        let read = stdout.take(max + 1).read_to_end(&mut out);
        let _ = tx.send(read.map(|_| Some(out)));
    });
    let mut output = vec![];
    let mut broken = false;
    for _ in 0..2 {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(Ok(Some(v))) if v.len() as u64 > max => {
                stop(&mut p);
                return Err(invalid(BIG));
            }
            Ok(Ok(Some(v))) => output = v,
            Ok(Ok(None)) => (),
            Ok(Err(_)) => broken = true,
            Err(_) => {
                stop(&mut p);
                return Err(invalid(TIME));
            }
        }
    }
    let status = loop {
        match p.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                stop(&mut p);
                return Err(invalid(TIME));
            }
            Err(_) => {
                stop(&mut p);
                return Err(invalid(BAD));
            }
        }
    };
    if pages && !status.success() {
        return Err(invalid(match status.code() {
            Some(3) => "Faltan las herramientas de PDF de Poppler en el servidor.",
            Some(4) => "Revisa Tesseract y los idiomas instalados en el servidor.",
            Some(5) => PAGE,
            Some(6) => "El idioma del lector de documentos no es válido.",
            Some(7) => BIG,
            _ => BAD,
        }));
    }
    ensure(!broken && status.success(), BAD)?;
    Ok(output)
}

pub(super) async fn read(
    pool: &AnyPool,
    uid: &str,
    q: &Value,
    mime: &str,
    bytes: Vec<u8>,
) -> Output {
    let backend = driver();
    let pages = backend == "pages";
    let (n, mode) = options(q, mime == "application/pdf", pages)?;
    ensure(
        backend != "none",
        "El reconocimiento local de texto no está configurado.",
    )?;
    let permit = SLOTS.try_acquire().map_err(|_| {
        Problem(
            StatusCode::TOO_MANY_REQUESTS,
            "El lector está ocupado. Espera unos segundos.",
        )
    })?;
    limit(pool, &format!("ocr:{uid}"), 80).await?;
    let mut cmd = Command::new(env::var_os("FILA_OCR").ok_or(invalid(BAD))?);
    cmd.env_clear().env("PATH", "/usr/local/bin:/usr/bin:/bin");
    if let Some(lang) = env::var_os("FILA_OCR_LANG") {
        cmd.env("FILA_OCR_LANG", lang);
    }
    if pages {
        cmd.arg(n.to_string()).arg(mode).current_dir("/");
    }
    let preview = mode == "preview";
    let data = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        run(cmd, bytes, pages, preview)
    })
    .await
    .map_err(fail)??;
    if preview {
        ensure(data.starts_with(b"\x89PNG\r\n\x1a\n"), BAD)?;
        return Ok(Json(
            json!({"page":n,"mime":"image/png","data":STANDARD.encode(data)}),
        ));
    }
    if pages {
        let report: Value = serde_json::from_slice(&data).map_err(|_| invalid(BAD))?;
        ensure(
            report["page"] == n
                && report["pages"].as_u64().is_some_and(|p| p >= u64::from(n))
                && report["text"].is_string()
                && matches!(report["method"].as_str(), Some("pdf" | "scan" | "image")),
            BAD,
        )?;
        return Ok(Json(report));
    }
    let raw = String::from_utf8_lossy(&data);
    let mut chars = raw.trim().chars();
    let text: String = chars.by_ref().take(10000).collect();
    Ok(Json(
        json!({"text":text,"method":"plain","page":1,"pages":1,"truncated":chars.next().is_some()}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_paged_pdf_driver_accepts_page_navigation_or_rendering() {
        for (pdf, pages) in [(true, false), (false, true), (false, false)] {
            assert_eq!(options(&json!({}), pdf, pages).unwrap(), (1, "auto"));
            assert!(options(&json!({"page":2}), pdf, pages).is_err());
            assert!(options(&json!({"mode":"preview"}), pdf, pages).is_err());
        }
        for q in [
            json!({"page":-1}),
            json!({"page":0}),
            json!({"page":4294967296u64}),
            json!({"page":"-h"}),
            json!({"mode":null}),
            json!({"mode":"text"}),
        ] {
            assert!(options(&q, true, true).is_err());
        }
        assert_eq!(
            options(&json!({"page":3,"mode":"preview"}), true, true).unwrap(),
            (3, "preview")
        );
        assert_eq!(
            options(&json!({"mode":"scan"}), true, true).unwrap(),
            (1, "scan")
        );
    }
}
