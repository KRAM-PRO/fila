use std::env;
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if env::var("FILA_DEMO").as_deref() != Ok("1") {
        return Err(
            "Esta versión requiere FILA_DEMO=1. Utiliza únicamente datos de prueba.".into(),
        );
    }
    let data =
        std::path::PathBuf::from(env::var_os("FILA_DATA_DIR").unwrap_or_else(|| "data".into()));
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
    let url = env::var("FILA_DEMO_DATABASE_URL").unwrap_or_else(|_| {
        format!(
            "sqlite://{}?mode=rwc",
            data.join("fila-demo.sqlite").display()
        )
    });
    let vault = fila_api::auth::Vault::local(&data.join("fila.key"))?;
    let pool = fila_api::init(&url).await?;
    let messages = pool.clone();
    tokio::spawn(async move {
        loop {
            if let Err(e) = fila_api::auth::messages::tick(&messages).await {
                eprintln!("Aviso pendiente de procesamiento: {e:?}");
            }
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        }
    });
    let clock = pool.clone();
    tokio::spawn(async move {
        loop {
            if let Err(e) = fila_api::auth::billing::settle(&clock).await {
                eprintln!("No se ha podido actualizar la espera de cobros: {e:?}");
            }
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:4275").await?;
    println!("Filà · API de demostración en http://127.0.0.1:4275/api/health");
    axum::serve(listener, fila_api::app_with_storage(pool, vault, data))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
