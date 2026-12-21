use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

// Both the service and the web editor consume the same catalogue. A previous
// override must stop applying as soon as its phrase becomes system-controlled.
static EDITABLE: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    let catalog: BTreeMap<String, Vec<String>> =
        serde_json::from_str(include_str!("../../../web/lib/catalog.json"))
            .expect("Filà translation catalogue");
    catalog
        .into_iter()
        .filter_map(|(key, entry)| (entry.len() == 3).then_some(key))
        .collect()
});

fn active_terms(encoded: &str) -> Result<Terms> {
    let mut terms = serde_json::from_str::<Terms>(encoded).map_err(fail)?;
    terms.retain(|key, _| EDITABLE.contains(key));
    Ok(terms)
}

const BUILTIN: [(&str, &str); 3] = [("es", "Castellano"), ("va", "Valencià"), ("en", "English")];
type Terms = BTreeMap<String, String>;

fn builtin(code: &str) -> Option<&'static str> {
    BUILTIN
        .into_iter()
        .find(|(k, _)| *k == code)
        .map(|(_, n)| n)
}

pub(super) async fn options(db: &mut AnyConnection, org: &str) -> Result<Value> {
    let mut list = json!({});
    for (code, name) in BUILTIN {
        list[code] = json!({"name":name,"base":code});
    }
    let rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT code,name,base FROM language_pack WHERE org=$1 ORDER BY name,code")
            .bind(org)
            .fetch_all(&mut *db)
            .await?;
    for (code, name, base) in rows {
        list[code] = json!({"name":name,"base":base});
    }
    Ok(list)
}

pub(super) async fn personal(
    db: &mut AnyConnection,
    org: &str,
    uid: &str,
    locale: &str,
) -> Result<Value> {
    let choice:String = sqlx::query_scalar("SELECT COALESCE(NULLIF(language_code,''), menu_locale) FROM membership WHERE org=$1 AND uid=$2")
        .bind(org).bind(uid).fetch_one(&mut *db).await?;
    let terms: Option<String> =
        sqlx::query_scalar("SELECT terms FROM language_pack WHERE org=$1 AND code=$2")
            .bind(org)
            .bind(locale)
            .fetch_optional(&mut *db)
            .await?;
    Ok(json!({"options":options(db,org).await?,"choice":choice,
        "terms":active_terms(terms.as_deref().unwrap_or("{}"))?}))
}

// Serialise selection and removal on the same policy row in both SQL engines.
pub(super) async fn split(
    db: &mut AnyConnection,
    org: &str,
    code: &str,
) -> Result<(String, String)> {
    if builtin(code).is_some() {
        return Ok((code.to_owned(), String::new()));
    }
    let base: Option<String> =
        sqlx::query_scalar("SELECT base FROM language_pack WHERE org=$1 AND code=$2")
            .bind(org)
            .bind(code)
            .fetch_optional(&mut *db)
            .await?;
    Ok((
        base.ok_or(invalid("Idioma no disponible."))?,
        code.to_owned(),
    ))
}

async fn allowed(db: &mut AnyConnection, org: &str, u: &User) -> Result<()> {
    require(u.terminal.is_empty() && u.preview_role.is_empty())?;
    require(u.root == 1 || team::scope(db, u, org).await?.admin)
}

pub async fn read(State(pool): State<AnyPool>, h: HeaderMap, Path(org): Path<String>) -> Output {
    let u = user(&pool, &h).await?;
    let mut tx = pool.begin().await?;
    allowed(&mut tx, &org, &u).await?;
    let (version, default): (i64, String) = sqlx::query_as(
        "SELECT version,COALESCE(NULLIF(language_code,''),locale) FROM org_policy WHERE org=$1",
    )
    .bind(&org)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(denied)?;
    let mut packs = options(&mut tx, &org).await?;
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT code,terms FROM language_pack WHERE org=$1")
            .bind(&org)
            .fetch_all(&mut *tx)
            .await?;
    for (code, terms) in rows {
        packs[code]["terms"] = json!(active_terms(&terms)?);
    }
    tx.commit().await?;
    Ok(Json(
        json!({"version":version,"default":default,"packs":packs}),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    version: i64,
    code: String,
    #[serde(default)]
    remove: bool,
    #[serde(default)]
    name: String,
    #[serde(default)]
    base: String,
    #[serde(default)]
    terms: Terms,
    #[serde(default)]
    make_default: bool,
}

fn valid_text(s: &str, size: usize) -> bool {
    !s.trim().is_empty()
        && s.chars().count() <= size
        && !s.chars().any(|c| {
            c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'<'|'>')
        })
}

fn validate(v: &Change) -> Result<String> {
    let mut parts = v.code.split('-');
    let lang = parts.next().unwrap_or("");
    let region = parts.next();
    if !(2..=3).contains(&lang.len())
        || !lang.bytes().all(|c| c.is_ascii_lowercase())
        || region.is_some_and(|r| r.len() != 2 || !r.bytes().all(|c| c.is_ascii_lowercase()))
        || parts.next().is_some()
        || builtin(&v.base).is_none()
        || !valid_text(&v.name, 40)
        || builtin(&v.code).is_some_and(|n| v.name != n || v.base != v.code)
    {
        return Err(invalid(
            "Revisa el código, el nombre y el idioma de referencia.",
        ));
    }
    for (key, value) in &v.terms {
        if !EDITABLE.contains(key) || !valid_text(value, (key.chars().count() * 3).clamp(48, 600)) {
            return Err(invalid(
                "Hay un texto protegido, desconocido, demasiado largo o con caracteres no permitidos.",
            ));
        }
    }
    let terms = serde_json::to_string(&v.terms).map_err(fail)?;
    if terms.len() > 256 * 1024 {
        return Err(invalid("El idioma supera los 256 KiB."));
    }
    Ok(terms)
}

pub async fn change(
    State(pool): State<AnyPool>,
    h: HeaderMap,
    Path(org): Path<String>,
    Json(v): Json<Change>,
) -> Output {
    let u = user(&pool, &h).await?;
    let mut tx = pool.begin().await?;
    allowed(&mut tx, &org, &u).await?;
    let rows = sqlx::query(
        "UPDATE org_policy SET version=version+1,data_rev=data_rev+1 WHERE org=$1 AND version=$2",
    )
    .bind(&org)
    .bind(v.version)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    platform::changed(rows)?;
    let current: String = sqlx::query_scalar(
        "SELECT COALESCE(NULLIF(language_code,''),locale) FROM org_policy WHERE org=$1",
    )
    .bind(&org)
    .fetch_one(&mut *tx)
    .await?;
    if v.remove {
        if builtin(&v.code).is_some() || current == v.code || v.code.is_empty() {
            return Err(invalid(
                "Solo puedes quitar un idioma añadido que no sea el predeterminado.",
            ));
        }
        let rows = sqlx::query("DELETE FROM language_pack WHERE org=$1 AND code=$2")
            .bind(&org)
            .bind(&v.code)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        platform::changed(rows)?;
        sqlx::query("UPDATE membership SET language_code='',menu_locale='' WHERE org=$1 AND language_code=$2")
            .bind(&org).bind(&v.code).execute(&mut *tx).await?;
    } else {
        let terms = validate(&v)?;
        let list = options(&mut tx, &org).await?;
        if list.get(&v.code).is_none() && list.as_object().is_some_and(|l| l.len() >= 15) {
            return Err(invalid("Puedes añadir hasta 12 idiomas por cábila."));
        }
        if list.as_object().is_some_and(|l| {
            l.iter().any(|(code, item)| {
                code != &v.code
                    && item["name"]
                        .as_str()
                        .is_some_and(|s| s.to_lowercase() == v.name.trim().to_lowercase())
            })
        }) {
            return Err(invalid("Ya hay un idioma con ese nombre."));
        }
        sqlx::query("INSERT INTO language_pack(org,code,name,base,terms) VALUES($1,$2,$3,$4,$5)
            ON CONFLICT(org,code) DO UPDATE SET name=excluded.name,base=excluded.base,terms=excluded.terms")
            .bind(&org).bind(&v.code).bind(v.name.trim()).bind(&v.base).bind(&terms).execute(&mut *tx).await?;
        if v.make_default || current == v.code {
            let (base, custom) = split(&mut tx, &org, &v.code).await?;
            sqlx::query("UPDATE org_policy SET locale=$2,language_code=$3 WHERE org=$1")
                .bind(&org)
                .bind(base)
                .bind(custom)
                .execute(&mut *tx)
                .await?;
        }
    }
    let action = if v.remove {
        "retirado"
    } else if v.make_default {
        "predeterminado"
    } else {
        "guardado"
    };
    platform::log(
        &mut tx,
        &u.uid,
        &org,
        &format!(
            "Idioma {action} · {} · {} traducciones",
            v.code,
            v.terms.len()
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}
