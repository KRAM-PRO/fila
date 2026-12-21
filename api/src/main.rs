use std::env;
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if env::var("FILA_DEMO").as_deref() != Ok("1") {
        return Err(
            "Esta versión requiere FILA_DEMO=1. Utiliza únicamente datos de prueba.".into(),
        );
    }
    std::fs::create_dir_all("data")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // SQLite contains session records. Limit the whole directory, including journals.
        let dir = std::fs::symlink_metadata("data")?;
        if !dir.is_dir() {
            return Err("La carpeta de datos debe ser un directorio local.".into());
        }
        std::fs::set_permissions("data", std::fs::Permissions::from_mode(0o700))?;
    }
    let url = env::var("FILA_DEMO_DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://data/fila-demo.sqlite?mode=rwc".into());
    let vault = fila_api::auth::Vault::local(std::path::Path::new("data/fila.key"))?;
    let pool = fila_api::init(&url).await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:4275").await?;
    println!("Filà · API de demostración en http://127.0.0.1:4275/api/health");
    axum::serve(listener, fila_api::app_with_vault(pool, vault))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
