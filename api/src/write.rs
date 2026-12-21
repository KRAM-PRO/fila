use super::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use time::{Date, OffsetDateTime, macros::format_description};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Action {
    Payment {
        key: String,
        member: i64,
        cents: i64,
        method: String,
    },
    Sale {
        key: String,
        pass: String,
        cart: BTreeMap<String, i64>,
    },
    Settings {
        accent: String,
        emblem: String,
        #[serde(default)]
        logo: Option<String>,
        starts: String,
        ends: String,
        methods: Vec<String>,
    },
    Product {
        id: String,
        label: String,
        category: String,
        cost: i64,
        stock: i64,
        original: i64,
    },
    Enrol {
        people: Vec<(String, bool)>,
        due: i64,
        award: i64,
    },
}

fn invalid(msg: &'static str) -> Problem {
    Problem(StatusCode::UNPROCESSABLE_ENTITY, msg)
}
fn ensure(value: bool, msg: &'static str) -> Result<(), Problem> {
    if value { Ok(()) } else { Err(invalid(msg)) }
}
fn date(s: &str) -> Result<Date, Problem> {
    Date::parse(s, format_description!("[year]-[month]-[day]"))
        .map_err(|_| invalid("Fecha no válida."))
}
fn method_ok(method: &str) -> bool {
    matches!(method, "Efectivo" | "Domiciliación" | "TPV")
}

pub(crate) async fn change(
    State(pool): State<AnyPool>,
    Path((org, yr)): Path<(String, i64)>,
    h: axum::http::HeaderMap,
    Json(mut action): Json<Action>,
) -> Output {
    let actor = auth::user(&pool, &h).await?;
    ensure(yr == seed::current(), "La temporada está cerrada.")?;
    if matches!(action, Action::Settings { .. }) {
        auth::require(
            auth::team::scope(&mut *pool.acquire().await?, &actor, &org)
                .await?
                .settings,
        )?;
    }
    // Rendering happens before the transaction so it never blocks the cash register.
    if let Action::Settings {
        logo: Some(value), ..
    } = &mut action
    {
        *value = crate::brand::prepare(std::mem::take(value)).await?;
    }
    let mut tx = pool.begin().await?;
    // Serialize changes to one season, even when running several Postgres workers.
    let n = sqlx::query("UPDATE demo_season SET yr=yr WHERE org=$1 AND yr=$2")
        .bind(&org)
        .bind(yr)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    ensure(n == 1, "Temporada desconocida.")?;
    let rights = auth::team::scope(&mut tx, &actor, &org).await?;
    let event = match &action {
        Action::Payment { member, method, .. } => {
            auth::require(rights.allows_payment(method))?;
            if !rights.cash {
                auth::require(rights.wallet && *member == rights.member && method == "TPV")?;
                let minor: i64 =
                    sqlx::query_scalar("SELECT minor FROM demo_member WHERE org=$1 AND id=$2")
                        .bind(&org)
                        .bind(*member)
                        .fetch_one(&mut *tx)
                        .await?;
                auth::require(minor == 0)?;
            }
            "Cobro de cuota"
        }
        Action::Sale { .. } => {
            auth::require(rights.bar)?;
            "Venta de barra"
        }
        Action::Enrol { .. } => {
            auth::require(rights.enrol)?;
            "Alta de cuota"
        }
        Action::Settings { .. } => {
            auth::require(rights.settings)?;
            "Cambio de configuración"
        }
        Action::Product { .. } => {
            auth::require(rights.catalog)?;
            "Actualización del catálogo"
        }
    };
    let season = sqlx::query_as::<_, Season>("SELECT * FROM demo_season WHERE org=$1 AND yr=$2")
        .bind(&org)
        .bind(yr)
        .fetch_one(&mut *tx)
        .await?;
    let now = OffsetDateTime::now_utc();
    let mut payload = String::new();
    if let Action::Payment { key, .. } | Action::Sale { key, .. } = &action {
        payload = serde_json::to_string(&action).unwrap();
        ensure(
            Uuid::parse_str(key).is_ok(),
            "Identificador de operación no válido.",
        )?;
        let previous = sqlx::query_scalar::<_, String>(
            "SELECT payload FROM demo_entry WHERE org=$1 AND yr=$2 AND request_id=$3",
        )
        .bind(&org)
        .bind(yr)
        .bind(key)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(previous) = previous {
            ensure(
                previous == payload,
                "La operación ya existe con datos diferentes.",
            )?;
            return Ok(Json(json!({"ok":true,"repeated":true})));
        }
    }
    let entry = match action {
        Action::Payment {
            key,
            member,
            cents,
            method,
        } => {
            ensure(
                season.methods.split(',').any(|v| v == method),
                "Método de pago desactivado.",
            )?;
            ensure(
                date(&season.starts)? <= now.date() && now.date() <= date(&season.ends)?,
                "La fecha está fuera del periodo de pago.",
            )?;
            let f=sqlx::query_as::<_,Fee>("SELECT f.* FROM demo_fee f JOIN demo_member m ON f.org=m.org AND f.household=m.household WHERE m.org=$1 AND m.id=$2 AND f.yr=$3").bind(&org).bind(member).bind(yr).fetch_one(&mut *tx).await?;
            ensure(
                cents > 0 && cents <= f.due - f.paid,
                "El importe supera la deuda o no es positivo.",
            )?;
            let grant = if f.paid + cents == f.due { f.award } else { 0 };
            sqlx::query("UPDATE demo_fee SET paid=paid+$1,balance=balance+$2 WHERE org=$3 AND yr=$4 AND household=$5").bind(cents).bind(grant).bind(&org).bind(yr).bind(f.household).execute(&mut *tx).await?;
            Some((
                key,
                member,
                cents,
                grant,
                method,
                if f.paid + cents == f.due {
                    "Cuota completada"
                } else {
                    "Pago parcial"
                }
                .to_owned(),
            ))
        }
        Action::Sale { key, pass, cart } => {
            ensure(
                !cart.is_empty() && cart.len() <= 80,
                "La cesta debe contener entre 1 y 80 referencias.",
            )?;
            let m =
                sqlx::query_as::<_, Member>("SELECT * FROM demo_member WHERE org=$1 AND pass=$2")
                    .bind(&org)
                    .bind(&pass)
                    .fetch_optional(&mut *tx)
                    .await?
                    .ok_or(invalid("QR no válido para esta cábila."))?;
            let mut total = 0;
            let mut details = vec![];
            for (id, qty) in cart {
                ensure((1..=999).contains(&qty), "Cantidad no válida.")?;
                let item = sqlx::query_as::<_, Item>(
                    "SELECT * FROM demo_item WHERE org=$1 AND yr=$2 AND id=$3",
                )
                .bind(&org)
                .bind(yr)
                .bind(&id)
                .fetch_one(&mut *tx)
                .await?;
                ensure(
                    m.minor == 0 || item.category != "Alcohol",
                    "No se puede vender alcohol a menores.",
                )?;
                ensure(
                    qty <= item.stock,
                    "Stock insuficiente. Actualiza el catálogo.",
                )?;
                sqlx::query("UPDATE demo_item SET stock=stock-$1 WHERE org=$2 AND yr=$3 AND id=$4")
                    .bind(qty)
                    .bind(&org)
                    .bind(yr)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                total += item.cost * qty;
                details.push(format!("{qty} × {}", item.label));
            }
            let affected=sqlx::query("UPDATE demo_fee SET balance=balance-$1 WHERE org=$2 AND yr=$3 AND household=$4 AND balance>=$1 AND paid=due").bind(total).bind(&org).bind(yr).bind(m.household).execute(&mut *tx).await?.rows_affected();
            ensure(affected == 1, "Saldo insuficiente o cuota pendiente.")?;
            Some((
                key,
                m.id,
                0,
                -total,
                "Puntos".to_string(),
                details.join(", "),
            ))
        }
        Action::Settings {
            accent,
            emblem,
            logo,
            starts,
            ends,
            mut methods,
        } => {
            ensure(
                accent.starts_with('#')
                    && accent.len() == 7
                    && accent[1..].bytes().all(|b| b.is_ascii_hexdigit())
                    && matches!(emblem.as_str(), "luna" | "sol" | "torre" | "bandera"),
                "Identidad no válida.",
            )?;
            ensure(
                date(&starts)? <= date(&ends)?,
                "Revisa el orden de las fechas.",
            )?;
            ensure(
                !methods.is_empty()
                    && methods
                        .iter()
                        .all(|v| method_ok(v) && rights.allows_payment(v)),
                "Activa algún método de pago.",
            )?;
            // Preserve a cábila's configured preferences while a platform
            // integration is temporarily unavailable.
            methods.extend(
                season
                    .methods
                    .split(',')
                    .filter(|m| !rights.allows_payment(m))
                    .map(str::to_owned),
            );
            if let Some(png) = logo {
                if png.is_empty() {
                    sqlx::query("DELETE FROM demo_icon WHERE org=$1")
                        .bind(&org)
                        .execute(&mut *tx)
                        .await?;
                } else {
                    sqlx::query("INSERT INTO demo_icon (org,revision,png_base64) VALUES ($1,$2,$3) ON CONFLICT(org) DO UPDATE SET revision=excluded.revision,png_base64=excluded.png_base64")
                        .bind(&org).bind(Uuid::new_v4().simple().to_string()).bind(png).execute(&mut *tx).await?;
                }
            }
            sqlx::query("UPDATE demo_org SET accent=$1,emblem=$2 WHERE org=$3")
                .bind(accent)
                .bind(emblem)
                .bind(&org)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "UPDATE demo_season SET starts=$1,ends=$2,methods=$3 WHERE org=$4 AND yr=$5",
            )
            .bind(starts)
            .bind(ends)
            .bind(methods.join(","))
            .bind(&org)
            .bind(yr)
            .execute(&mut *tx)
            .await?;
            None
        }
        Action::Product {
            id,
            label,
            category,
            cost,
            stock,
            original,
        } => {
            ensure(
                !label.trim().is_empty()
                    && label.len() <= 100
                    && matches!(category.as_str(), "Bebida" | "Alcohol" | "Comida")
                    && (1..=100000).contains(&cost)
                    && (0..=1000000).contains(&stock),
                "Revisa los datos del producto.",
            )?;
            if id.is_empty() {
                sqlx::query("INSERT INTO demo_item VALUES ($1,$2,$3,$4,$5,$6,$7)")
                    .bind(&org)
                    .bind(yr)
                    .bind(Uuid::new_v4().simple().to_string())
                    .bind(label.trim())
                    .bind(category)
                    .bind(cost)
                    .bind(stock)
                    .execute(&mut *tx)
                    .await?;
            } else {
                let n=sqlx::query("UPDATE demo_item SET label=$1,category=$2,cost=$3,stock=$4 WHERE org=$5 AND yr=$6 AND id=$7 AND stock=$8").bind(label.trim()).bind(category).bind(cost).bind(stock).bind(&org).bind(yr).bind(id).bind(original).execute(&mut *tx).await?.rows_affected();
                ensure(n == 1, "Ha cambiado el stock. Actualiza antes de editar.")?;
            }
            None
        }
        Action::Enrol { people, due, award } => {
            ensure(
                (1..=12).contains(&people.len())
                    && (1..=100000000).contains(&due)
                    && (0..=1000000).contains(&award),
                "Revisa la cuota y sus integrantes.",
            )?;
            let last: i64 =
                sqlx::query_scalar("SELECT COALESCE(MAX(id),0) FROM demo_member WHERE org=$1")
                    .bind(&org)
                    .fetch_one(&mut *tx)
                    .await?;
            for (index, (name, minor)) in people.iter().enumerate() {
                ensure(
                    !name.trim().is_empty() && name.len() <= 140,
                    "Falta el nombre de un integrante.",
                )?;
                sqlx::query("INSERT INTO demo_member VALUES ($1,$2,$3,$4,$5,$6)")
                    .bind(&org)
                    .bind(last + 1 + index as i64)
                    .bind(last + 1)
                    .bind(name.trim())
                    .bind(i64::from(*minor))
                    .bind(Uuid::new_v4().simple().to_string())
                    .execute(&mut *tx)
                    .await?;
            }
            sqlx::query("INSERT INTO demo_fee VALUES ($1,$2,$3,$4,0,$5,0)")
                .bind(&org)
                .bind(yr)
                .bind(last + 1)
                .bind(due)
                .bind(award)
                .execute(&mut *tx)
                .await?;
            None
        }
    };
    if let Some((key, member, cents, points, method, detail)) = entry {
        sqlx::query("INSERT INTO demo_entry VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
            .bind(&org)
            .bind(yr)
            .bind(key)
            .bind(member)
            .bind(now.unix_timestamp())
            .bind(cents)
            .bind(points)
            .bind(method)
            .bind(detail)
            .bind(payload)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1")
        .bind(&org)
        .execute(&mut *tx)
        .await?;
    auth::audit(&mut tx, &actor.uid, &org, event).await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}
