// SQLite snapshots never replace the running database. The HTTP client supplies
// a UUID from the inventory, never a path or SQL. Backups stay on this computer.
use super::*;
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::fs;
use std::io::Write;

fn storage_error<T>(_: T) -> Problem {
    Problem(
        StatusCode::INTERNAL_SERVER_ERROR,
        "No se ha podido verificar o guardar la copia local.",
    )
}
pub(super) async fn instance(c: &mut AnyConnection) -> Result<String> {
    let id: String = sqlx::query_scalar("SELECT instance FROM installation WHERE singleton=1")
        .fetch_one(c)
        .await?;
    Ok(Uuid::parse_str(&id).map_err(storage_error)?.to_string())
}
fn directory(r: &Runtime, instance: &str) -> Result<PathBuf> {
    let mut path = r.data.clone();
    for part in ["copias", instance] {
        path.push(part);
        if !path.exists() {
            fs::create_dir(&path).map_err(storage_error)?
        }
        require(path.symlink_metadata().map_err(storage_error)?.is_dir())?;
    }
    Ok(path)
}
#[derive(Serialize)]
pub(super) struct Snapshot {
    id: String,
    instant: i64,
    size: u64,
}
pub(super) fn inventory(r: &Runtime, instance: &str) -> Result<Vec<Snapshot>> {
    let mut items = vec![];
    for file in fs::read_dir(directory(r, instance)?).map_err(storage_error)? {
        let file = file.map_err(storage_error)?;
        let p = file.path();
        if p.extension().and_then(|s| s.to_str()) != Some("fila")
            || !file.file_type().map_err(storage_error)?.is_file()
        {
            continue;
        }
        let Some(id) = p
            .file_stem()
            .and_then(|n| n.to_str())
            .and_then(|s| Uuid::parse_str(s).ok())
        else {
            continue;
        };
        let m = file.metadata().map_err(storage_error)?;
        let instant = m
            .modified()
            .map_err(storage_error)?
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(storage_error)?
            .as_secs() as i64;
        items.push(Snapshot {
            id: id.to_string(),
            instant,
            size: m.len(),
        });
    }
    items.sort_by_key(|s| std::cmp::Reverse(s.instant));
    Ok(items)
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn save(path: &FilePath, bytes: &[u8]) -> Result<()> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path).map_err(storage_error)?;
    file.write_all(bytes).map_err(storage_error)?;
    file.sync_all().map_err(storage_error)
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(in crate::auth) enum Backup {
    Create,
    Verify { id: Uuid },
    Restore { id: Uuid, password: String },
}
// Avoid unbounded in-memory encryption of a large installation in this demo.
const LIMIT: u64 = 128 * 1024 * 1024;
async fn validate(p: &FilePath, instance: &str, restore: bool) -> Result<()> {
    let opts = SqliteConnectOptions::new()
        .filename(p)
        .read_only(!restore)
        .foreign_keys(true);
    let mut conn = SqliteConnection::connect_with(&opts)
        .await
        .map_err(storage_error)?;
    let check: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&mut conn)
        .await
        .map_err(storage_error)?;
    let errors = sqlx::query("PRAGMA foreign_key_check")
        .fetch_optional(&mut conn)
        .await
        .map_err(storage_error)?;
    let original: String =
        sqlx::query_scalar("SELECT instance FROM installation WHERE singleton=1")
            .fetch_one(&mut conn)
            .await
            .map_err(storage_error)?;
    if check != "ok" || errors.is_some() || original != instance {
        return Err(invalid("Copia dañada o de otra instalación."));
    }
    if restore {
        let mut tx = conn.begin().await?;
        for q in [
            "DELETE FROM access_session",
            "DELETE FROM auth_flow",
            "DELETE FROM invitation",
            "DELETE FROM support_request",
            "DELETE FROM recovery_code",
        ] {
            sqlx::query(q)
                .execute(&mut *tx)
                .await
                .map_err(storage_error)?;
        }
        // Older snapshots are migrated only on their first startup.
        let has_club: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='club'",
        )
        .fetch_one(&mut *tx)
        .await?;
        if has_club == 1 {
            sqlx::query("UPDATE club SET join_code=NULL")
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("UPDATE installation SET instance=$1")
            .bind(Uuid::new_v4().to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    conn.close().await.map_err(storage_error)
}
pub(in crate::auth) async fn operate(
    State(db): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    Extension(runtime): Extension<Runtime>,
    h: HeaderMap,
    Json(input): Json<Backup>,
) -> Output {
    let u = root(&db, &h).await?;
    let _slot = runtime
        .writer
        .try_acquire()
        .map_err(|_| invalid("Ya hay una copia en curso."))?;
    let mut c = db.acquire().await?;
    require(c.backend_name() == "SQLite" && !runtime.data.as_os_str().is_empty())?;
    let instance = instance(&mut c).await?;
    drop(c);
    let dir = directory(&runtime, &instance)?;
    let tmp = Temp(dir.join(format!(".{}.tmp", Uuid::new_v4())));
    let mut result = json!({"ok":true});
    let detail = match input {
        Backup::Create => {
            let id = Uuid::new_v4();
            let size: i64 = sqlx::query_scalar(
                "SELECT page_count * page_size FROM pragma_page_count,pragma_page_size",
            )
            .fetch_one(&db)
            .await?;
            if size as u64 > LIMIT {
                return Err(invalid("El límite de la copia integrada es de 128 MiB."));
            }
            sqlx::query("VACUUM INTO $1")
                .bind(tmp.0.to_string_lossy().to_string())
                .execute(&db)
                .await
                .map_err(storage_error)?;
            validate(&tmp.0, &instance, false).await?;
            let bytes = fs::read(&tmp.0).map_err(storage_error)?;
            let encoded = tokio::task::spawn_blocking(move || vault.seal(&bytes))
                .await
                .map_err(storage_error)??;
            let file = Temp(dir.join(format!(".{id}.partial")));
            save(&file.0, encoded.as_bytes())?;
            fs::rename(&file.0, dir.join(format!("{id}.fila"))).map_err(storage_error)?;
            result["id"] = json!(id);
            format!("Copia cifrada creada · {id}")
        }
        Backup::Verify { id } | Backup::Restore { id, .. } => {
            let restore = if let Backup::Restore { password, .. } = input {
                accounts::confirm(&db, &u, password).await?;
                true
            } else {
                false
            };
            let path = dir.join(format!("{id}.fila"));
            let m = path
                .symlink_metadata()
                .map_err(|_| invalid("No se encuentra la copia."))?;
            require(m.is_file() && m.len() <= LIMIT * 2)?;
            let raw = fs::read_to_string(path).map_err(storage_error)?;
            let bytes = tokio::task::spawn_blocking(move || vault.open(&raw))
                .await
                .map_err(storage_error)?
                .map_err(|_| invalid("La copia no se pudo autenticar con la clave local."))?;
            save(&tmp.0, &bytes)?;
            validate(&tmp.0, &instance, restore).await?;
            if restore {
                let target = format!("restaurada-{}.sqlite", Uuid::new_v4());
                fs::rename(&tmp.0, runtime.data.join(&target)).map_err(storage_error)?;
                result["file"] = json!(target);
                format!("Restauración en archivo independiente · {id}")
            } else {
                format!("Copia verificada · {id}")
            }
        }
    };
    log(&mut *db.acquire().await?, &u.uid, "", &detail).await?;
    Ok(Json(result))
}
