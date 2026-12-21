use super::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use time::{Date, macros::format_description};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Action {
    Payment {
        key: String,
        member: i64,
        cents: i64,
        method: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        channel: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        till: Option<String>,
    },
    Sale {
        key: String,
        pass: String,
        #[serde(default, skip_serializing)]
        pin: String,
        cart: BTreeMap<String, i64>,
        #[serde(default = "primary_site")]
        site: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        options: Option<auth::pos::Options>,
    },
    Settings {
        accent: String,
        emblem: String,
        #[serde(default)]
        logo: Option<String>,
        #[serde(default)]
        kit: Option<Box<crate::brand::kit::Kit>>,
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
    axum::Extension(vault): axum::Extension<auth::Vault>,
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
        Action::Payment {
            member,
            method,
            channel,
            ..
        } => {
            auth::require(rights.allows_fee(method))?;
            let sepa = channel.as_deref() == Some(auth::billing::gateway::debit::CHANNEL);
            if sepa {
                auth::require(
                    actor.terminal.is_empty() && rights.fee_tpv && method == "Domiciliación",
                )?;
                auth::billing::gateway::debit::adult(&mut tx, &org, yr, *member).await?;
            }
            if !rights.cash || sepa {
                auth::require(
                    rights.wallet && *member == rights.member && (method == "TPV" || sepa),
                )?;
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
        Action::Sale { options, .. } => {
            auth::require(if options.as_ref().is_some_and(|v| v.mobile) {
                rights.wallet || rights.guest
            } else {
                rights.bar
            })?;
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
        if let Some(result) = auth::billing::gateway::sales::repeat(
            &mut tx, &vault, &org, yr, key, &actor.uid, &payload,
        )
        .await?
        {
            return Ok(Json(result));
        }
        let previous = sqlx::query_scalar::<_, String>(
            "SELECT payload FROM demo_entry WHERE org=$1 AND yr=$2 AND request_id=$3 UNION ALL SELECT payload FROM sale_ticket WHERE org=$1 AND yr=$2 AND id=$3 LIMIT 1",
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
            if matches!(
                &action,
                Action::Payment {
                    channel: Some(_),
                    ..
                }
            ) {
                let mut ledger = auth::billing::Ledger {
                    c: &mut tx,
                    org: &org,
                    yr,
                };
                let mut result = ledger.resume_checkout(&vault, &actor.uid, key).await?;
                result["repeated"] = json!(true);
                return Ok(Json(result));
            }
            return Ok(Json(json!({"ok":true,"repeated":true})));
        }
    }
    let mut result = json!({"ok":true});
    match action {
        Action::Payment {
            key,
            member,
            cents,
            method,
            channel,
            till,
        } => {
            let mut ledger = auth::billing::Ledger {
                c: &mut tx,
                org: &org,
                yr,
            };
            let terminal = ledger
                .checkout_terminal(&method, channel.as_deref(), &vault)
                .await?;
            result = ledger
                .charge(
                    auth::billing::Attempt {
                        key: &key,
                        member,
                        cents,
                        method: &method,
                        channel: channel.as_deref(),
                        payload: &payload,
                    },
                    &season,
                )
                .await?;
            let reference = result["reference"]
                .as_str()
                .ok_or_else(|| invalid("Falta el recibo."))?;
            auth::pos::cash::Desk::new(&org, yr, &actor, &rights)
                .collect(
                    ledger.c,
                    &method,
                    till.as_deref(),
                    auth::pos::cash::Source::Fee(reference),
                    cents,
                )
                .await?;
            if let (Some(terminal), Some(channel)) = (terminal, channel) {
                result = ledger
                    .start_checkout(&terminal, &actor.uid, &key, reference, &channel)
                    .await?;
            }
        }
        Action::Sale {
            key,
            pass,
            cart,
            site,
            pin,
            options,
        } => {
            result = auth::pos::checkout(
                &mut tx,
                auth::pos::Checkout {
                    vault: Some(&vault),
                    o: &org,
                    y: yr,
                    key: &key,
                    site: &site,
                    pass: &pass,
                    pin: &pin,
                    cart,
                    options,
                    u: &actor,
                    r: &rights,
                    digest: &payload,
                },
            )
            .await?;
        }
        Action::Settings {
            accent,
            emblem,
            logo,
            kit,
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
                !methods.is_empty() && methods.iter().all(|v| method_ok(v) && rights.allows_fee(v)),
                "Activa algún método de pago.",
            )?;
            // Preserve a cábila's configured preferences while a platform
            // integration is temporarily unavailable.
            methods.extend(
                season
                    .methods
                    .split(',')
                    .filter(|m| !rights.allows_fee(m))
                    .map(str::to_owned),
            );
            if let Some(kit) = kit {
                kit.save(&mut tx, &org).await?;
            }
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
        }
    };
    auth::audit(&mut tx, &actor.uid, &org, event).await?;
    tx.commit().await?;
    Ok(Json(result))
}
