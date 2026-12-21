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
        #[serde(default, skip_serializing)]
        pin: String,
        cart: BTreeMap<String, i64>,
        #[serde(default = "primary_site")]
        site: String,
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
        #[serde(default)]
        contact: String,
        people: Vec<(String, bool)>,
        due: i64,
        award: i64,
    },
}

fn primary_site() -> String {
    "main".into()
}
fn invalid(msg: &'static str) -> Problem {
    Problem(StatusCode::UNPROCESSABLE_ENTITY, msg)
}
pub(crate) fn ensure(value: bool, msg: &'static str) -> Result<(), Problem> {
    if value { Ok(()) } else { Err(invalid(msg)) }
}
pub(crate) fn date(s: &str) -> Result<Date, Problem> {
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
    if let Action::Sale { pin, pass, .. } = &action
        && !pin.is_empty()
    {
        auth::limit(&pool, &format!("carnet:{org}:{pass}"), 10).await?
    }
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1")
        .bind(&org)
        .execute(&mut *tx)
        .await?;
    let rights = auth::team::scope(&mut tx, &actor, &org).await?;
    ensure(
        yr == auth::club::active(&mut tx, &org).await?,
        "La temporada está cerrada.",
    )?;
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
        let legacy = payload.clone();
        if matches!(action, Action::Sale { .. }) {
            payload = auth::digest(&payload);
        }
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
                previous == payload || previous == legacy,
                "La operación ya existe con datos diferentes.",
            )?;
            return Ok(Json(json!({"ok":true,"repeated":true})));
        }
    }
    let mut result = json!({"ok":true});
    let entry = match action {
        Action::Payment {
            key,
            member,
            cents,
            method,
        } => {
            result = auth::billing::Ledger {
                c: &mut tx,
                org: &org,
                yr,
            }
            .charge(
                auth::billing::Attempt {
                    key: &key,
                    member,
                    cents,
                    method: &method,
                    payload: &payload,
                },
                &season,
            )
            .await?;
            None
        }
        Action::Sale {
            key,
            pass,
            cart,
            site,
            pin,
        } => {
            ensure(
                !cart.is_empty() && cart.len() <= 80,
                "La cesta debe contener entre 1 y 80 referencias.",
            )?;
            let m = auth::wallet::resolve(&mut tx, &org, yr, &pass).await?;
            let mut products = vec![];
            let mut total = 0;
            let mut details = vec![];
            let mut inventory = auth::inventory::Stock::load(&mut tx, &org, yr).await?;
            for (id, qty) in cart.clone() {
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
                    m.minor == 0 || !inventory.alcohol(&id),
                    "No se puede vender alcohol a menores.",
                )?;
                if inventory.alcohol(&id) {
                    products.push((id.clone(), "Alcohol".into()))
                }
                for k in inventory.skus[&id].recipe.keys() {
                    products.push((k.clone(), inventory.skus[k].category.clone()));
                }
                products.push((item.id.clone(), item.category.clone()));
                total += item.cost * qty;
                details.push(format!("{qty} × {}", item.label));
            }
            inventory
                .sell(&mut tx, &org, yr, &key, &site, &cart)
                .await?;
            auth::wallet::spend(
                &mut tx,
                &org,
                yr,
                &m,
                auth::wallet::Debit {
                    operation: &key,
                    points: total,
                    target: 0,
                    items: &products,
                    pin: &pin,
                },
            )
            .await?;
            Some((
                key,
                m.id,
                0_i64,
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
                    && (0..=100000000).contains(&stock),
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
                auth::inventory::edit(&mut tx, &org, yr, &id, original, stock).await?;
                let n=sqlx::query("UPDATE demo_item SET label=$1,category=$2,cost=$3 WHERE org=$4 AND yr=$5 AND id=$6 AND stock=$7").bind(label.trim()).bind(category).bind(cost).bind(&org).bind(yr).bind(id).bind(stock).execute(&mut *tx).await?.rows_affected();
                ensure(n == 1, "Ha cambiado el stock. Actualiza antes de editar.")?;
            }
            None
        }
        Action::Enrol {
            people,
            due,
            award,
            contact,
        } => {
            let on: i64 = sqlx::query_scalar("SELECT manual FROM club WHERE org=$1")
                .bind(&org)
                .fetch_one(&mut *tx)
                .await?;
            auth::require(on == 1)?;
            auth::club::enrol(
                &mut tx,
                &org,
                yr,
                auth::club::Family {
                    people,
                    due,
                    award,
                    contact,
                    reference: String::new(),
                },
            )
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
    auth::audit(&mut tx, &actor.uid, &org, event).await?;
    tx.commit().await?;
    Ok(Json(result))
}
