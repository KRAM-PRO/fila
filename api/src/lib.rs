mod brand;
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
    seed::init(&pool).await?;
    Ok(pool)
}

pub fn app(pool: AnyPool) -> Router {
    Router::new()
        .route(
            "/api/health",
            get(|| async { Json(json!({"status":"ok","mode":"demo"})) }),
        )
        .route("/api/demo", get(index))
        .route(
            "/api/demo/icon/preview",
            axum::routing::post(brand::preview),
        )
        .route("/api/demo/{org}/icon/{rev}/{side}", get(brand::icon))
        .route("/api/demo/{org}/manifest.webmanifest", get(brand::manifest))
        .route("/api/demo/{org}/{yr}", get(summary).post(write::change))
        .layer(axum::extract::DefaultBodyLimit::max(brand::MAX_UPLOAD))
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

const ORG_SELECT: &str = "SELECT o.org, o.label, o.accent, o.emblem, COALESCE(i.revision,'') AS revision FROM demo_org o LEFT JOIN demo_icon i ON i.org=o.org";
async fn index(State(pool): State<AnyPool>) -> Output {
    let orgs = sqlx::query_as::<_, Org>(&format!(
        "{ORG_SELECT} ORDER BY CASE o.org WHEN 'lluna' THEN 0 ELSE 1 END,o.label"
    ))
    .fetch_all(&pool)
    .await?;
    let years =
        sqlx::query_scalar::<_, i64>("SELECT DISTINCT yr FROM demo_season ORDER BY yr DESC")
            .fetch_all(&pool)
            .await?;
    Ok(Json(
        json!({"orgs":orgs,"years":years,"current":seed::current()}),
    ))
}

async fn summary(State(pool): State<AnyPool>, Path((org, yr)): Path<(String, i64)>) -> Output {
    let mut tx = pool.begin().await?;
    if tx.backend_name() == "PostgreSQL" {
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *tx)
            .await?;
    }
    let season = sqlx::query_as::<_, Season>("SELECT * FROM demo_season WHERE org=$1 AND yr=$2")
        .bind(&org)
        .bind(yr)
        .fetch_one(&mut *tx)
        .await?;
    let members=sqlx::query_as::<_,Member>("SELECT m.* FROM demo_member m JOIN demo_fee f ON f.org=m.org AND f.household=m.household WHERE m.org=$1 AND f.yr=$2 ORDER BY m.id").bind(&org).bind(yr).fetch_all(&mut *tx).await?;
    let fees = sqlx::query_as::<_, Fee>(
        "SELECT * FROM demo_fee WHERE org=$1 AND yr=$2 ORDER BY household",
    )
    .bind(&org)
    .bind(yr)
    .fetch_all(&mut *tx)
    .await?;
    let items =
        sqlx::query_as::<_, Item>("SELECT * FROM demo_item WHERE org=$1 AND yr=$2 ORDER BY label")
            .bind(&org)
            .bind(yr)
            .fetch_all(&mut *tx)
            .await?;
    let entries = sqlx::query_as::<_, Entry>(
        "SELECT * FROM demo_entry WHERE org=$1 AND yr=$2 ORDER BY instant DESC,request_id",
    )
    .bind(&org)
    .bind(yr)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(
        json!({"season":season,"members":members,"fees":fees,"items":items,"entries":entries}),
    ))
}
