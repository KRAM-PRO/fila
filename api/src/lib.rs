pub mod auth;
mod brand;
pub mod peripheral;
pub mod seed;
mod write;
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{AnyPool, FromRow, any::AnyPoolOptions};

#[derive(Debug)]
pub struct Problem(StatusCode, &'static str);
impl From<sqlx::Error> for Problem {
    fn from(e: sqlx::Error) -> Self {
        if matches!(e, sqlx::Error::RowNotFound) {
            return Self(
                StatusCode::NOT_FOUND,
                "No se ha encontrado el registro en esta cábila.",
            );
        }
        eprintln!("database: {e}");
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "No se ha podido completar la operación.",
        )
    }
}
impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}
type Output = Result<Json<Value>, Problem>;

pub async fn init(url: &str) -> Result<AnyPool, Box<dyn std::error::Error>> {
    init_workspace(url, true).await
}
pub async fn init_workspace(url: &str, demo: bool) -> Result<AnyPool, Box<dyn std::error::Error>> {
    sqlx::any::install_default_drivers();
    let sqlite = url.starts_with("sqlite:");
    let pool = AnyPoolOptions::new()
        .max_connections(if sqlite { 1 } else { 5 })
        .after_connect(move |conn, _| {
            Box::pin(async move {
                if sqlite {
                    sqlx::query("PRAGMA foreign_keys=ON")
                        .execute(&mut *conn)
                        .await?;
                }
                Ok(())
            })
        })
        .connect(url)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    let mode = if demo { "demo" } else { "local" };
    sqlx::query("INSERT INTO workspace_mode VALUES(1,$1) ON CONFLICT DO NOTHING")
        .bind(mode)
        .execute(&pool)
        .await?;
    if sqlx::query_scalar::<_, String>("SELECT mode FROM workspace_mode WHERE singleton=1")
        .fetch_one(&pool)
        .await?
        != mode
    {
        return Err("La base seleccionada pertenece a otro entorno.".into());
    }
    if demo {
        seed::init(&pool).await?;
    }
    sqlx::query(
        "INSERT INTO org_policy(org,sample)
         SELECT org,CASE WHEN org IN ('lluna','alba','torres') THEN 1 ELSE 0 END
         FROM demo_org WHERE org NOT IN (SELECT org FROM org_policy) ON CONFLICT DO NOTHING",
    )
    .execute(&pool)
    .await?;
    sqlx::query("INSERT INTO installation(singleton,instance) VALUES(1,$1) ON CONFLICT DO NOTHING")
        .bind(uuid::Uuid::new_v4().to_string())
        .execute(&pool)
        .await?;
    auth::platform::handover_existing(&pool).await?;
    auth::club::init(&pool)
        .await
        .map_err(|e| format!("Inicialización de las temporadas: {}", e.1))?;
    Ok(pool)
}

pub fn app(pool: AnyPool) -> Router {
    app_with_vault(pool, auth::Vault::temporary())
}
pub fn app_with_vault(pool: AnyPool, vault: auth::Vault) -> Router {
    app_with_storage(pool, vault, std::path::PathBuf::new())
}
pub fn app_with_storage(pool: AnyPool, vault: auth::Vault, data: std::path::PathBuf) -> Router {
    app_with_runtime(pool, vault, auth::platform::Runtime::new(data))
}
pub fn app_with_runtime(
    pool: AnyPool,
    vault: auth::Vault,
    runtime: auth::platform::Runtime,
) -> Router {
    Router::new()
        .route(
            "/api/health",
            get(|State(db): State<AnyPool>| async move {
                let mode = sqlx::query_scalar::<_, String>(
                    "SELECT mode FROM workspace_mode WHERE singleton=1",
                )
                .fetch_one(&db)
                .await?;
                Ok::<_, Problem>(Json(json!({"status":"ok","mode":mode})))
            }),
        )
        .route(
            "/api/club/{org}/{yr}",
            axum::routing::post(auth::club::change),
        )
        .route(
            "/api/billing/{org}/{yr}/stripe/{code}",
            axum::routing::post(auth::billing::gateway::stripe::launch),
        )
        .route(
            "/api/mandates/{org}/{yr}",
            axum::routing::post(auth::billing::mandates::change),
        )
        .route(
            "/api/billing/{org}/{yr}",
            axum::routing::post(auth::billing::change),
        )
        .route(
            "/api/wallet/{org}/{yr}",
            axum::routing::post(auth::wallet::change),
        )
        .route(
            "/api/wallet/{org}/{yr}/{member}",
            axum::routing::post(auth::wallet::temporary),
        )
        .route(
            "/api/pass/{org}/{yr}/{member}",
            axum::routing::post(auth::wallet::issue),
        )
        .route(
            "/api/pass/google/complete",
            axum::routing::post(auth::messages::google_pass::complete),
        )
        .route(
            "/api/inventory/{org}/{yr}",
            axum::routing::post(auth::inventory::change),
        )
        .route(
            "/api/inventory/{org}/{yr}/{id}",
            axum::routing::post(auth::inventory::document),
        )
        .route(
            "/api/pos/{org}/{yr}",
            axum::routing::post(auth::pos::change),
        )
        .route(
            "/api/pos/{org}/{yr}/history",
            axum::routing::post(auth::pos::kitchen::history),
        )
        .route(
            "/api/pos/{org}/{yr}/pickup",
            get(auth::pos::kitchen::pickup),
        )
        .route("/api/board/{org}", get(auth::pos::board))
        .route(
            "/api/shifts/{org}/{yr}",
            axum::routing::post(auth::shifts::change),
        )
        .route(
            "/api/finance/{org}/{yr}",
            axum::routing::post(auth::finance::change),
        )
        .route(
            "/api/finance/{org}/{yr}/{id}",
            axum::routing::post(auth::finance::document),
        )
        .route(
            "/api/privacy-cases",
            axum::routing::post(auth::privacy::cases::change)
                .layer(axum::extract::DefaultBodyLimit::max(32 * 1024)),
        )
        .route(
            "/api/privacy/{org}",
            axum::routing::post(auth::privacy::change),
        )
        .route(
            "/api/topups/{org}",
            axum::routing::post(auth::billing::gateway::topups::handle)
                .layer(axum::extract::DefaultBodyLimit::max(8 * 1024)),
        )
        .route(
            "/api/entrada",
            axum::routing::post(auth::billing::gateway::entries::handle)
                .layer(axum::extract::DefaultBodyLimit::max(4096)),
        )
        .route(
            "/api/pedido",
            axum::routing::post(auth::billing::gateway::sales::handle)
                .layer(axum::extract::DefaultBodyLimit::max(4096)),
        )
        .route("/api/relay", axum::routing::post(auth::messages::relay))
        .route(
            "/api/messages/{org}/{yr}",
            axum::routing::post(auth::messages::change).get(auth::messages::poll),
        )
        .route(
            "/api/devices/{org}/{yr}",
            axum::routing::post(auth::devices::change)
                .get(auth::devices::list)
                .layer(axum::extract::DefaultBodyLimit::max(4096)),
        )
        .route(
            "/api/offline/{org}/{yr}",
            axum::routing::post(auth::offline::change),
        )
        .route(
            "/api/visitors/{org}/{yr}",
            axum::routing::post(auth::visitors::change),
        )
        .route(
            "/api/visitor/{org}",
            axum::routing::post(auth::visitors::web),
        )
        .route(
            "/api/languages/{org}",
            get(auth::languages::read).post(auth::languages::change),
        )
        .route("/api/demo", get(auth::team::index))
        .route(
            "/api/demo/icon/preview",
            axum::routing::post(brand::preview),
        )
        .route("/api/demo/{org}/icon/{rev}/{side}", get(brand::icon))
        .route("/api/demo/{org}/manifest.webmanifest", get(brand::manifest))
        .route("/api/demo/{org}/{yr}", get(summary).post(write::change))
        .layer(axum::extract::DefaultBodyLimit::max(brand::MAX_UPLOAD))
        .merge(auth::routes())
        .layer(axum::middleware::from_fn(auth::guard))
        // Machine endpoints authenticate independently of browser cookies.
        .route(
            "/api/device",
            axum::routing::post(auth::devices::agent)
                .layer(axum::extract::DefaultBodyLimit::max(1024)),
        )
        .route(
            "/api/apple-wallet",
            axum::routing::post(auth::messages::apple::bridge)
                .layer(axum::extract::DefaultBodyLimit::max(4096)),
        )
        .route(
            "/api/payments/stripe/{terminal}",
            axum::routing::post(auth::billing::gateway::stripe::notify)
                .layer(axum::extract::DefaultBodyLimit::max(128 * 1024)),
        )
        .route(
            "/api/payments/redsys/{callback}",
            axum::routing::post(auth::billing::gateway::notify)
                .layer(axum::extract::DefaultBodyLimit::max(32 * 1024)),
        )
        .layer(axum::Extension(runtime))
        .layer(axum::Extension(vault))
        .with_state(pool)
}

#[derive(Serialize, FromRow)]
struct Org {
    org: String,
    label: String,
    accent: String,
    emblem: String,
    revision: String,
}
#[derive(Serialize, FromRow)]
struct Member {
    id: i64,
    household: i64,
    fullname: String,
    minor: i64,
    pass: String,
    enabled: i64,
}
#[derive(Serialize, FromRow)]
struct Fee {
    household: i64,
    due: i64,
    paid: i64,
    award: i64,
    balance: i64,
}
#[derive(Serialize, FromRow)]
struct Item {
    id: String,
    label: String,
    category: String,
    cost: i64,
    stock: i64,
}
#[derive(Serialize, FromRow)]
struct Entry {
    request_id: String,
    member_id: i64,
    instant: i64,
    cents: i64,
    points: i64,
    method: String,
    detail: String,
}
#[derive(Serialize, FromRow)]
struct Season {
    yr: i64,
    starts: String,
    ends: String,
    methods: String,
}

const ORG_SELECT: &str = "SELECT o.org, o.label, o.accent, o.emblem, COALESCE(i.revision,'') AS revision FROM demo_org o JOIN org_policy pol ON pol.org=o.org AND pol.paused=0 LEFT JOIN demo_icon i ON i.org=o.org";
async fn summary(
    axum::Extension(vault): axum::Extension<auth::Vault>,
    State(pool): State<AnyPool>,
    h: axum::http::HeaderMap,
    Path((org, yr)): Path<(String, i64)>,
) -> Output {
    let u = auth::user(&pool, &h).await?;
    let mut tx = pool.begin().await?;
    if tx.backend_name() == "PostgreSQL" {
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *tx)
            .await?;
    }
    let r = auth::team::scope(&mut tx, &u, &org).await?;
    let mut season =
        sqlx::query_as::<_, Season>("SELECT * FROM demo_season WHERE org=$1 AND yr=$2")
            .bind(&org)
            .bind(yr)
            .fetch_one(&mut *tx)
            .await?;
    season.methods = season
        .methods
        .split(',')
        .filter(|m| r.allows_fee(m))
        .collect::<Vec<_>>()
        .join(",");
    let pilot = auth::local(&mut tx).await?;
    let general = r.admin || r.cash;
    let mut members = vec![];
    let mut fees = vec![];
    let mut entries = vec![];
    let mut items = vec![];
    if general || r.member > 0 {
        let own = if general { 0 } else { r.member };
        members=sqlx::query_as::<_,Member>("SELECT m.*,d.pass FROM roster m JOIN demo_member d ON m.org=d.org AND m.id=d.id WHERE m.org=$1 AND m.yr=$2 AND ($3=0 OR m.household=(SELECT household FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND enabled=1)) ORDER BY m.id").bind(&org).bind(yr).bind(own).fetch_all(&mut *tx).await?;
        let holder = members
            .iter()
            .any(|m| m.id == r.member && m.household == m.id && m.enabled == 1 && m.minor == 0);
        for m in &mut members {
            let mine = m.id == r.member || (holder && r.member == m.household && m.minor != 0);
            if m.enabled == 0 || !r.wallet || !(mine || r.admin && !pilot) {
                m.pass.clear();
            }
        }
        if general || r.wallet {
            fees=sqlx::query_as::<_,Fee>("SELECT * FROM demo_fee WHERE org=$1 AND yr=$2 AND ($3=0 OR household=(SELECT household FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND enabled=1)) ORDER BY household").bind(&org).bind(yr).bind(own).fetch_all(&mut *tx).await?;
            entries=sqlx::query_as::<_,Entry>("SELECT e.* FROM demo_entry e JOIN roster m ON m.org=e.org AND m.yr=e.yr AND m.id=e.member_id WHERE e.org=$1 AND e.yr=$2 AND ($3=0 OR m.household=(SELECT household FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND enabled=1)) AND ($4=1 OR e.cents>0 OR m.household=(SELECT household FROM roster WHERE org=$1 AND yr=$2 AND id=$5 AND enabled=1)) ORDER BY instant DESC,request_id").bind(&org).bind(yr).bind(own).bind(i64::from(r.admin||!r.cash)).bind(r.member).fetch_all(&mut *tx).await?;
        }
    }
    if r.supervised {
        entries.retain(|e| e.member_id == r.member);
    }
    let club = auth::club::read(&mut tx, &org, yr, &r, &members, &u).await?;
    let shifts = auth::shifts::overview(&mut tx, &org, yr, &r, &u).await?;
    let finance = auth::finance::overview(&mut tx, &org, yr, &r, &u, &vault).await?;
    let messages = auth::messages::overview(&mut tx, &org, yr, &r, &u, &vault).await?;
    let offline = auth::offline::overview(&mut tx, &org, yr, &r, &u).await?;
    let visitors = auth::visitors::overview(&mut tx, &org, yr, &r, &u, &vault).await?;
    let pos = auth::pos::overview(&mut tx, &org, yr, &r, &u, &vault).await?;
    let mut inventory = Value::Null;
    if r.catalog || r.bar || r.kitchen || r.guest || r.wallet || r.cash {
        items = sqlx::query_as::<_, Item>(
            "SELECT * FROM demo_item WHERE org=$1 AND yr=$2 ORDER BY label",
        )
        .bind(&org)
        .bind(yr)
        .fetch_all(&mut *tx)
        .await?;
        inventory = auth::inventory::overview(&mut tx, &org, yr, &r, &mut items).await?;
        if (r.guest || r.wallet) && !r.catalog && !r.bar && !r.kitchen {
            for i in &mut items {
                i.stock = i64::from(i.stock > 0)
            }
        }
    }
    let purse = auth::wallet::overview(&mut tx, &org, yr, &r, &u, &members, &fees, &vault).await?;
    let billing = auth::billing::Ledger {
        c: &mut tx,
        org: &org,
        yr,
    }
    .overview(&fees, &season, &r, &vault, &u.uid)
    .await?;
    let revision: i64 = sqlx::query_scalar("SELECT data_rev FROM org_policy WHERE org=$1")
        .bind(&org)
        .fetch_one(&mut *tx)
        .await?;
    let support_pending = r.admin
        && auth::platform::request(&mut tx, &org)
            .await?
            .is_some_and(|s| s.approved == 0);
    let notices = auth::platform::notices(&mut tx, &org).await?;
    tx.commit().await?;
    Ok(Json(
        json!({"shifts":shifts,"finance":finance,"messages":messages,"offline":offline,"local":pilot,"visitors":visitors,"pos":pos,"inventory":inventory,"purse":purse,"billing":billing,"club":club,"revision":revision,"supportPending":support_pending,"notices":notices,"season":season,"members":members,"fees":fees,"items":items,"entries":entries,"rights":r}),
    ))
}
