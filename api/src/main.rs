use fila_api::auth::platform::{Runtime, monitor::Task};
use std::env;

// The Linux updater can start the API to migrate and open the database while
// the proxy is closed. Keep scheduled writes idle until the cutover commits.
fn maintenance() -> bool {
    env::var_os("FILA_MAINTENANCE_FILE")
        .is_some_and(|path| std::path::Path::new(&path).try_exists().unwrap_or(true))
}

async fn wait_for_activation() {
    while maintenance() {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
}

async fn restrict_during_update(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    if request.uri().path() != "/api/health" && maintenance() {
        return (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            [(axum::http::header::CACHE_CONTROL, "no-store")],
            axum::Json(
                serde_json::json!({"error":"Filà está en mantenimiento. Vuelve en unos minutos."}),
            ),
        )
            .into_response();
    }
    next.run(request).await
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let demo = env::var("FILA_DEMO").as_deref() == Ok("1");
    let local = env::var("FILA_LOCAL").as_deref() == Ok("1");
    if demo == local {
        return Err("Selecciona FILA_DEMO=1 o FILA_LOCAL=1 de forma exclusiva.".into());
    }
    if let Some(raw) = env::var_os("FILA_PUBLIC_ORIGIN") {
        let value = raw.to_str().ok_or("El origen público no es válido.")?;
        let public = url::Url::parse(value)?;
        if demo
            || public.scheme() != "https"
            || public.domain().is_none()
            || public.origin().ascii_serialization() != value
        {
            return Err(
                "FILA_PUBLIC_ORIGIN requiere el origen HTTPS exacto de la instalación local."
                    .into(),
            );
        }
    }
    let data = std::path::PathBuf::from(env::var_os("FILA_DATA_DIR").unwrap_or_else(|| {
        if demo {
            "data".into()
        } else {
            "data/local".into()
        }
    }));
    #[cfg(unix)]
    let exists = data.exists();
    std::fs::create_dir_all(&data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // SQLite contains session records. Limit the whole directory, including journals.
        let dir = std::fs::symlink_metadata(&data)?;
        if !dir.is_dir() {
            return Err("La carpeta de datos debe ser un directorio local.".into());
        }
        if exists
            && env::var_os("FILA_DATA_DIR").is_some()
            && dir.permissions().mode() & 0o077 != 0
            && std::fs::read_dir(&data)?.next().is_some()
        {
            return Err("Usa una carpeta privada y dedicada a Filà en FILA_DATA_DIR.".into());
        }
        std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o700))?;
    }
    let data = data.canonicalize()?;
    let url = env::var(if demo {
        "FILA_DEMO_DATABASE_URL"
    } else {
        "FILA_DATABASE_URL"
    })
    .unwrap_or_else(|_| {
        format!(
            "sqlite://{}?mode=rwc",
            data.join(if demo {
                "fila-demo.sqlite"
            } else {
                "fila.sqlite"
            })
            .display()
        )
    });
    let vault = fila_api::auth::Vault::local(&data.join("fila.key"))?;
    let pool = fila_api::init_workspace(&url, demo).await?;
    if env::var_os("FILA_PUBLIC_ORIGIN").is_some() {
        let accounts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM account WHERE root=1")
            .fetch_one(&pool)
            .await?;
        if accounts == 0 {
            return Err("Crea la cuenta administradora desde localhost antes de activar el dominio público.".into());
        }
    }
    let runtime = Runtime::new(data);
    if local && env::var_os("FILA_N43_DIR").is_some() {
        let monitor = runtime.monitor.clone();
        let bank = pool.clone();
        let key = vault.clone();
        tokio::spawn(async move {
            loop {
                wait_for_activation().await;
                if monitor
                    .observe(
                        Task::Bank,
                        fila_api::auth::billing::inbox::poll(&bank, &key),
                    )
                    .await
                    .is_err()
                {
                    eprintln!("No se ha podido completar la recepción de extractos Norma 43.");
                }
                tokio::time::sleep(std::time::Duration::from_secs(Task::Bank.seconds())).await;
            }
        });
    }
    let monitor = runtime.monitor.clone();
    let messages = pool.clone();
    tokio::spawn(async move {
        loop {
            wait_for_activation().await;
            if let Err(e) = monitor
                .observe(Task::Campaigns, fila_api::auth::messages::tick(&messages))
                .await
            {
                eprintln!("Aviso pendiente de procesamiento: {e:?}");
            }
            tokio::time::sleep(std::time::Duration::from_secs(Task::Campaigns.seconds())).await;
        }
    });
    let monitor = runtime.monitor.clone();
    let cleanup = pool.clone();
    tokio::spawn(async move {
        loop {
            wait_for_activation().await;
            if let Err(e) = monitor
                .observe(Task::Retention, fila_api::auth::privacy::purge(&cleanup))
                .await
            {
                eprintln!("No se ha podido aplicar el plazo de conservación: {e:?}");
            }
            tokio::time::sleep(std::time::Duration::from_secs(Task::Retention.seconds())).await;
        }
    });
    let monitor = runtime.monitor.clone();
    let clock = pool.clone();
    tokio::spawn(async move {
        loop {
            wait_for_activation().await;
            if let Err(e) = monitor
                .observe(Task::Collections, fila_api::auth::billing::settle(&clock))
                .await
            {
                eprintln!("No se ha podido actualizar la espera de cobros: {e:?}");
            }
            tokio::time::sleep(std::time::Duration::from_secs(Task::Collections.seconds())).await;
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:4275").await?;
    println!("Filà · API en http://127.0.0.1:4275/api/health");
    let app = fila_api::app_with_runtime(pool, vault, runtime)
        .layer(axum::middleware::from_fn(restrict_during_update));
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
