use super::{ops::*, *};
use crate::{Item, write::ensure};
use base64::engine::general_purpose::STANDARD;
use std::collections::BTreeMap as Map;
mod supply;

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Stock {
    pub sites: Map<String, String>,
    pub skus: Map<String, Sku>,
    lots: Vec<Batch>,
    vendors: Map<String, String>,
    pub orders: Vec<Order>,
}
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Sku {
    pub label: String,
    pub unit: String,
    pub category: String,
    pub price: i64,
    pub pack: i64,
    pub cost: i64,
    pub minimum: i64,
    pub controlled: bool,
    pub recipe: Map<String, i64>,
    pub zone: String,
    pub allergens: String,
}
#[derive(Serialize, Deserialize, Clone)]
struct Batch {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    purchase: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    delivery: String,
    sku: String,
    site: String,
    quantity: i64,
    code: String,
    expires: i64,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Order {
    pub id: String,
    pub supplier: String,
    pub sku: String,
    pub units: i64,
    pub size: i64,
    pub price: i64,
    pub deposit: i64,
    pub discount: i64,
    pub shipping: i64,
    pub tax: i64,
    pub total: i64,
    pub paid: i64,
    pub site: String,
    pub note: String,
    pub invoice: String,
    pub state: String,
    pub returned: i64,
    pub credit: i64,
    pub created: i64,
    pub docs: Vec<String>,
    #[serde(default)]
    pub deliveries: supply::Progress,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Change {
    Site {
        label: String,
    },
    Vendor {
        label: String,
    },
    Material {
        label: String,
        unit: String,
        pack: i64,
        cost: i64,
        alcohol: bool,
    },
    Spec {
        sku: String,
        minimum: i64,
        pack: i64,
        cost: i64,
        price: i64,
        controlled: bool,
        recipe: Map<String, i64>,
        zone: String,
        allergens: String,
    },
    Move {
        sku: String,
        site: String,
        to: String,
        kind: String,
        quantity: i64,
        reason: String,
        code: String,
        until: String,
    },
    Order {
        supplier: String,
        sku: String,
        site: String,
        units: i64,
        price: i64,
        deposit: i64,
        discount: i64,
        shipping: i64,
        tax: i64,
        #[serde(default)]
        due_date: String,
    },
    CancelRemainder {
        order: String,
        reason: String,
    },
    Receive {
        order: String,
        units: Option<i64>,
        #[serde(default)]
        containers: i64,
        note: String,
        code: String,
        until: String,
    },
    Settle {
        order: String,
        #[serde(default)]
        adjustment: supply::Adjustment,
        invoice: String,
        returned: i64,
        credit: i64,
        paid: i64,
    },
    Attach {
        order: String,
        mime: String,
        base64: String,
    },
}
#[derive(FromRow, Serialize)]
struct Record {
    instant: i64,
    site: String,
    sku: String,
    quantity: i64,
    reason: String,
    operation: String,
}
struct Db<'a> {
    c: &'a mut AnyConnection,
    o: &'a str,
    y: i64,
    key: &'a str,
}
impl Db<'_> {
    async fn event(
        &mut self,
        site: &str,
        sku: &str,
        quantity: i64,
        reason: &str,
        details: &[Batch],
    ) -> Result<()> {
        sqlx::query("INSERT INTO warehouse_event VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
            .bind(id())
            .bind(self.o)
            .bind(self.y)
            .bind(now())
            .bind(site)
            .bind(sku)
            .bind(quantity)
            .bind(reason)
            .bind(self.key)
            .bind(encode(&details)?)
            .execute(&mut *self.c)
            .await?;
        Ok(())
    }
}
fn valid(t: i64) -> bool {
    t == 0 || t > now()
}
fn amount(n: i64) -> Result<()> {
    ensure((0..=100_000_000).contains(&n), "Cantidad fuera de rango.")
}
impl Stock {
    pub(crate) async fn load(c: &mut AnyConnection, o: &str, y: i64) -> Result<Self> {
        let mut st: Self = read(c, o, y, "stock").await?;
        st.sites.insert("main".into(), "Almacén principal".into());
        for a in sqlx::query_as::<_, Item>("SELECT * FROM demo_item WHERE org=$1 AND yr=$2")
            .bind(o)
            .bind(y)
            .fetch_all(c)
            .await?
        {
            if !st.skus.contains_key(&a.id) {
                st.skus.insert(
                    a.id.clone(),
                    Sku {
                        unit: "ud".into(),
                        pack: 1,
                        controlled: true,
                        price: a.cost * 100,
                        zone: "Barra".into(),
                        ..Default::default()
                    },
                );
                if a.stock > 0 {
                    st.lots.push(Batch {
                        sku: a.id.clone(),
                        site: "main".into(),
                        quantity: a.stock,
                        code: "Inicial".into(),
                        purchase: String::new(),
                        delivery: String::new(),
                        expires: 0,
                    })
                }
            }
            let s = st.skus.get_mut(&a.id).unwrap();
            s.label = a.label;
            s.category = a.category;
        }
        Ok(st)
    }
    fn sku(&self, key: &str) -> Result<&Sku> {
        self.skus.get(key).ok_or(invalid("Referencia desconocida."))
    }
    fn on_hand(&self, site: &str, sku: &str, expired: bool) -> i64 {
        self.lots
            .iter()
            .filter(|l| l.site == site && l.sku == sku && (expired || valid(l.expires)))
            .map(|l| l.quantity)
            .sum()
    }
    pub(crate) fn stock(&self, site: &str, key: &str) -> i64 {
        let Some(s) = self.skus.get(key) else {
            return 0;
        };
        if !s.controlled {
            return 1_000_000;
        }
        s.recipe
            .iter()
            .map(|(k, n)| self.on_hand(site, k, false) / n)
            .min()
            .unwrap_or_else(|| self.on_hand(site, key, false))
    }
    fn cost(&self, key: &str) -> i64 {
        let v = &self.skus[key];
        if v.recipe.is_empty() {
            return (v.cost + v.pack / 2) / v.pack;
        }
        v.recipe
            .iter()
            .map(|(k, n)| {
                let a = &self.skus[k];
                (n * a.cost + a.pack / 2) / a.pack
            })
            .sum()
    }
    pub(crate) fn alcohol(&self, key: &str) -> bool {
        let s = &self.skus[key];
        s.category == "Alcohol" || s.recipe.keys().any(|k| self.skus[k].category == "Alcohol")
    }
    async fn persist(&mut self, d: &mut Db<'_>) -> Result<()> {
        self.lots.retain(|l| l.quantity > 0);
        for k in self.skus.keys().filter(|k| !k.starts_with("mat-")) {
            sqlx::query(
                "UPDATE demo_item SET stock=$4 WHERE org=$1 AND yr=$2 AND id=$3 AND stock<>$4",
            )
            .bind(d.o)
            .bind(d.y)
            .bind(k)
            .bind(self.stock("main", k))
            .execute(&mut *d.c)
            .await?;
        }
        save(d.c, d.o, d.y, "stock", self).await
    }
    async fn add(&mut self, d: &mut Db<'_>, l: Batch, reason: &str) -> Result<()> {
        ensure(
            self.sites.contains_key(&l.site) && l.quantity > 0 && l.code.len() <= 100,
            "Revisa almacén, cantidad y lote.",
        )?;
        amount(self.on_hand(&l.site, &l.sku, true) + l.quantity)?;
        d.event(
            &l.site,
            &l.sku,
            l.quantity,
            reason,
            std::slice::from_ref(&l),
        )
        .await?;
        self.lots.push(l);
        Ok(())
    }
    async fn take(
        &mut self,
        d: &mut Db<'_>,
        site: &str,
        key: &str,
        n: i64,
        reason: &str,
        expired: bool,
    ) -> Result<Vec<Batch>> {
        self.take_matching(d, site, key, n, reason, expired, |_| true)
            .await
    }
    #[allow(clippy::too_many_arguments)]
    async fn take_matching(
        &mut self,
        d: &mut Db<'_>,
        site: &str,
        key: &str,
        n: i64,
        reason: &str,
        expired: bool,
        matches: impl Fn(&Batch) -> bool,
    ) -> Result<Vec<Batch>> {
        ensure(
            n > 0 && self.on_hand(site, key, expired) >= n,
            "Stock insuficiente o caducado en la ubicación elegida.",
        )?;
        self.lots
            .sort_by_key(|l| if l.expires == 0 { i64::MAX } else { l.expires });
        let mut left = n;
        let mut parts = vec![];
        for l in &mut self.lots {
            if left == 0 {
                break;
            }
            if l.site != site || l.sku != key || l.quantity == 0 || !expired && !valid(l.expires) {
                continue;
            }
            if !matches(l) {
                continue;
            }
            let q = l.quantity.min(left);
            l.quantity -= q;
            left -= q;
            parts.push(Batch {
                quantity: q,
                ..l.clone()
            })
        }
        ensure(
            left == 0,
            "No hay suficiente mercancía del pedido en los lotes elegidos.",
        )?;
        d.event(site, key, -n, reason, &parts).await?;
        Ok(parts)
    }
    pub(crate) async fn sell(
        &mut self,
        c: &mut AnyConnection,
        o: &str,
        y: i64,
        key: &str,
        site: &str,
        cart: &Map<String, i64>,
    ) -> Result<()> {
        ensure(
            self.sites.contains_key(site),
            "Elige un almacén o barra válido.",
        )?;
        let mut required = Map::new();
        for (k, q) in cart {
            let s = self.sku(k)?;
            if !s.controlled {
                continue;
            }
            if s.recipe.is_empty() {
                *required.entry(k.clone()).or_insert(0) += q
            } else {
                for (id, m) in &s.recipe {
                    *required.entry(id.clone()).or_insert(0) += m * q
                }
            }
        }
        let mut db = Db { c, o, y, key };
        for (k, q) in required {
            self.take(&mut db, site, &k, q, "Venta", false).await?;
        }
        self.persist(&mut db).await
    }
}
pub(crate) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    r: &team::Rights,
    items: &mut [Item],
) -> Result<Value> {
    if items.is_empty() && !r.catalog {
        return Ok(Value::Null);
    }
    let mut s = Stock::load(c, o, y).await?;
    let mut locations = Map::new();
    let mut specs = Map::new();
    for item in items {
        let a = &s.skus[&item.id];
        item.stock = s.stock("main", &item.id);
        if s.alcohol(&item.id) {
            item.category = "Alcohol".into()
        }
        specs.insert(item.id.clone(),json!({"price":a.price,"zone":a.zone,"allergens":a.allergens,"controlled":a.controlled}));
    }
    if r.catalog || r.bar || r.kitchen || r.cash || r.wallet || r.guest {
        for k in s.sites.keys() {
            locations.insert(
                k.clone(),
                s.skus
                    .keys()
                    .filter(|i| r.catalog || !i.starts_with("mat-"))
                    .map(|i| {
                        (
                            i.clone(),
                            if r.catalog || r.kitchen || r.bar {
                                s.stock(k, i)
                            } else {
                                i64::from(s.stock(k, i) > 0)
                            },
                        )
                    })
                    .collect::<Map<_, _>>(),
            );
        }
    }
    let mut value = json!({"products":specs,"locations":locations});
    if r.catalog || r.bar || r.kitchen || r.cash || r.wallet || r.guest {
        value["sites"] = json!(s.sites);
    }
    if r.catalog {
        value["costs"] = json!(s.skus.keys().map(|k| (k, s.cost(k))).collect::<Map<_, _>>());
        value["usage"]=json!(sqlx::query_as::<_,(String,i64)>("SELECT sku,CAST(-SUM(quantity) AS BIGINT) FROM warehouse_event WHERE org=$1 AND yr=$2 AND reason='Venta' AND instant>=$3 GROUP BY sku").bind(o).bind(y).bind(now()-30*86400).fetch_all(&mut *c).await?);
        value["events"]=json!(sqlx::query_as::<_,Record>("SELECT * FROM warehouse_event WHERE org=$1 AND yr=$2 ORDER BY instant DESC,id LIMIT 200").bind(o).bind(y).fetch_all(&mut *c).await?);
        value["site_usage"]=json!(sqlx::query_as::<_,(String,String,i64)>("SELECT site,sku,CAST(-SUM(quantity) AS BIGINT) FROM warehouse_event WHERE org=$1 AND yr=$2 AND reason='Venta' AND instant>=$3 GROUP BY site,sku").bind(o).bind(y).bind(now()-30*86400).fetch_all(&mut *c).await?);
        if r.admin {
            let images:Vec<String>=sqlx::query_scalar("SELECT id FROM supply_document WHERE org=$1 AND yr=$2 AND mime IN ('image/png','image/jpeg')")
                .bind(o).bind(y).fetch_all(&mut *c).await?;
            value["document_images"] = json!(images);
            value["purchases"] = json!(
                s.orders
                    .iter()
                    .map(|a| (&a.id, a.summary()))
                    .collect::<Map<_, _>>()
            );
        } else {
            for lot in &mut s.lots {
                lot.purchase.clear();
                lot.delivery.clear();
            }
            s.vendors.clear();
            s.orders.clear();
        }
        value["book"] = json!(s);
    }
    Ok(value)
}
pub async fn edit(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    sku: &str,
    original: i64,
    n: i64,
) -> Result<()> {
    if n == original {
        return Ok(());
    }
    let mut s = Stock::load(c, o, y).await?;
    let a = s.sku(sku)?;
    ensure(
        a.controlled && a.recipe.is_empty() && s.stock("main", sku) == original,
        "Ajusta el stock de la receta o actualiza el catálogo.",
    )?;
    let mut db = Db {
        c,
        o,
        y,
        key: &id(),
    };
    if n > original {
        s.add(
            &mut db,
            Batch {
                site: "main".into(),
                sku: sku.into(),
                quantity: n - original,
                expires: 0,
                code: "Recuento".into(),
                purchase: String::new(),
                delivery: String::new(),
            },
            "Inventario",
        )
        .await?;
    } else {
        s.take(&mut db, "main", sku, original - n, "Inventario", false)
            .await?;
    }
    s.persist(&mut db).await
}
pub(crate) async fn change(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Path((o, y)): Path<(String, i64)>,
    Json(input): Json<Command<Change>>,
) -> Output {
    let u = user(&pool, &h).await?;
    let mut tx = pool.begin().await?;
    let r = ops::lock(&mut tx, &o, y, &u, input.revision).await?;
    require(r.catalog)?;
    let mut s = Stock::load(&mut tx, &o, y).await?;
    let key = id();
    let mut d = Db {
        c: &mut tx,
        o: &o,
        y,
        key: &key,
    };
    let mut activity = None;
    let action = match input.change {
        Change::Site { label } => {
            let l = name(&label)?;
            ensure(
                !s.sites.values().any(|v| v == &l),
                "Ya existe esta ubicación.",
            )?;
            s.sites.insert(key.clone(), l);
            "Nueva ubicación"
        }
        Change::Vendor { label } => {
            require(r.admin)?;
            let l = name(&label)?;
            ensure(!s.vendors.values().any(|v| v == &l), "Proveedor duplicado.")?;
            s.vendors.insert(key.clone(), l);
            "Nuevo proveedor"
        }
        Change::Material {
            label,
            unit,
            pack,
            cost,
            alcohol,
        } => {
            amount(cost)?;
            amount(pack)?;
            ensure(
                matches!(unit.as_str(), "ud" | "ml" | "g") && pack > 0,
                "Usa unidades, mililitros o gramos.",
            )?;
            s.skus.insert(
                format!("mat-{key}"),
                Sku {
                    label: name(&label)?,
                    unit,
                    pack,
                    cost,
                    category: if alcohol { "Alcohol" } else { "Ingrediente" }.into(),
                    controlled: true,
                    ..Default::default()
                },
            );
            "Nuevo ingrediente"
        }
        Change::Spec {
            sku,
            minimum,
            pack,
            cost,
            price,
            controlled,
            recipe,
            zone,
            allergens,
        } => {
            for n in [minimum, pack, cost, price] {
                amount(n)?;
            }
            ensure(
                pack > 0 && zone.len() <= 60 && allergens.len() <= 300 && recipe.len() <= 40,
                "Revisa el envase, las cantidades y la zona.",
            )?;
            ensure(
                recipe.is_empty()
                    || !sku.starts_with("mat-")
                        && controlled
                        && !s.skus.values().any(|a| a.recipe.contains_key(&sku)),
                "Un ingrediente no puede depender de otra receta.",
            )?;
            for (k, q) in &recipe {
                let b = s.sku(k)?;
                ensure(
                    k != &sku && b.recipe.is_empty() && b.controlled && (1..=100000).contains(q),
                    "Una receta solo admite ingredientes controlados y sin subrecetas.",
                )?;
            }
            ensure(
                controlled || !s.skus.values().any(|a| a.recipe.contains_key(&sku)),
                "El artículo se utiliza en una receta.",
            )?;
            ensure(
                controlled && recipe.is_empty()
                    || !s.orders.iter().any(|a| a.sku == sku && a.remaining() > 0),
                "Resuelve las entregas pendientes antes de cambiar el control de este producto.",
            )?;
            let a = s
                .skus
                .get_mut(&sku)
                .ok_or(invalid("Referencia desconocida."))?;
            a.minimum = minimum;
            a.price = price;
            a.cost = cost;
            a.pack = pack;
            a.controlled = controlled;
            a.recipe = recipe;
            a.zone = zone;
            a.allergens = allergens;
            "Ficha de producto y receta"
        }
        Change::Move {
            sku,
            site,
            to,
            kind,
            quantity,
            reason,
            code,
            until,
        } => {
            let a = s.sku(&sku)?;
            ensure(
                a.recipe.is_empty() && a.controlled && s.sites.contains_key(&site),
                "Elige un ingrediente o producto con control de existencias.",
            )?;
            amount(quantity)?;
            let note = format!(
                "{} · {}",
                match kind.as_str() {
                    "in" => "Entrada",
                    "waste" => "Merma",
                    "move" => "Traspaso",
                    "count" => "Recuento",
                    _ => return Err(invalid("Tipo de ajuste no válido.")),
                },
                name(&reason)?
            );
            let diff = if kind == "count" {
                quantity - s.on_hand(&site, &sku, true)
            } else {
                quantity
            };
            if (kind == "count" || kind == "in") && diff > 0 {
                s.add(
                    &mut d,
                    Batch {
                        sku,
                        site,
                        quantity: diff,
                        purchase: String::new(),
                        delivery: String::new(),
                        code,
                        expires: deadline(&until)?,
                    },
                    &note,
                )
                .await?;
            } else if kind == "move" {
                ensure(
                    site != to && s.sites.contains_key(&to),
                    "Ubicación de destino no válida.",
                )?;
                for lot in s.take(&mut d, &site, &sku, quantity, &note, false).await? {
                    s.add(
                        &mut d,
                        Batch {
                            site: to.clone(),
                            ..lot
                        },
                        &note,
                    )
                    .await?;
                }
            } else if kind == "count" && diff == 0 {
                d.event(&site, &sku, 0, &note, &[]).await?;
            } else {
                s.take(&mut d, &site, &sku, diff.abs(), &note, true).await?;
            }
            "Movimiento de almacén"
        }
        Change::Order {
            supplier,
            sku,
            site,
            units,
            price,
            deposit,
            discount,
            shipping,
            tax,
            due_date,
        } => {
            require(r.admin)?;
            deadline(&due_date)?;
            let a = s.sku(&sku)?;
            for n in [units, price, deposit, discount, shipping, tax] {
                amount(n)?
            }
            ensure(
                a.recipe.is_empty()
                    && a.controlled
                    && s.vendors.contains_key(&supplier)
                    && s.sites.contains_key(&site)
                    && units > 0
                    && units * a.pack <= 100_000_000
                    && discount <= price * units,
                "Pedido o importe no válido.",
            )?;
            let total = units * price + deposit - discount + shipping + tax;
            ensure(total <= 1_000_000_000, "Importe fuera de rango.")?;
            s.orders.push(Order {
                id: key.clone(),
                supplier,
                site,
                sku,
                units,
                price,
                deposit,
                discount,
                shipping,
                tax,
                total,
                created: now(),
                state: "open".into(),
                size: a.pack,
                deliveries: supply::Progress::new(due_date),
                ..Default::default()
            });
            activity = Some(supply::Activity::new(
                &key,
                "order",
                json!({"units":units,"total":total}),
            ));
            "Pedido a proveedor"
        }
        Change::Receive {
            order,
            note,
            code,
            until,
            units,
            containers,
        } => {
            require(r.admin)?;
            let receipt = supply::Delivery {
                note,
                code,
                until,
                units,
                containers,
            };
            activity = Some(s.receive(&mut d, &order, receipt).await?);
            "Entrada de albarán"
        }
        Change::CancelRemainder { order, reason } => {
            require(r.admin)?;
            let v = s.purchase(&order)?;
            let remaining = v.remaining();
            ensure(
                remaining > 0,
                "Este pedido ya no tiene entregas pendientes.",
            )?;
            v.deliveries.cancelled = remaining;
            v.update_state();
            activity = Some(supply::Activity::new(
                &order,
                "cancel",
                json!({"units":remaining,"reason":name(&reason)?}),
            ));
            "Cancelación del resto del pedido"
        }
        Change::Settle {
            order,
            invoice,
            returned,
            credit,
            paid,
            adjustment,
        } => {
            require(r.admin)?;
            activity = Some(
                s.settle_order(&mut d, &order, invoice, returned, credit, paid, adjustment)
                    .await?,
            );
            "Liquidación de proveedor"
        }
        Change::Attach {
            order,
            mime,
            base64,
        } => {
            require(r.admin)?;
            let v = s
                .orders
                .iter_mut()
                .find(|a| a.id == order)
                .ok_or(invalid("Pedido desconocido."))?;
            let bytes = STANDARD
                .decode(&base64)
                .map_err(|_| invalid("Archivo incorrecto."))?;
            ensure(
                v.docs.len() < 10
                    && bytes.len() <= 1_400_000
                    && match mime.as_str() {
                        "application/pdf" => bytes.starts_with(b"%PDF-"),
                        "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
                        "image/jpeg" => bytes.starts_with(&[255, 216, 255]),
                        _ => false,
                    },
                "Adjunta un PDF, PNG o JPEG de hasta 1,4 MB.",
            )?;
            sqlx::query("INSERT INTO supply_document VALUES($1,$2,$3,$4,$5,$6)")
                .bind(&o)
                .bind(y)
                .bind(order)
                .bind(&key)
                .bind(&mime)
                .bind(vault.seal(&bytes)?)
                .execute(&mut *d.c)
                .await?;
            v.docs.push(key.clone());
            activity = Some(supply::Activity::new(
                &v.id,
                "attachment",
                json!({"mime":mime}),
            ));
            "Justificante de proveedor"
        }
    };
    if let Some(record) = activity {
        record.save(&mut d, &vault, &u.uid, &s).await?;
    }
    s.persist(&mut d).await?;
    audit(&mut tx, &u.uid, &o, &format!("{action} · {key}")).await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true,"id":key})))
}
pub async fn document(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Path((o, y, key)): Path<(String, i64, String)>,
    Json(q): Json<Value>,
) -> Output {
    let u = user(&pool, &h).await?;
    let mut c = pool.acquire().await?;
    require(team::scope(&mut c, &u, &o).await?.admin)?;
    if q["history"] == true {
        return supply::history(&mut c, &vault, &o, y, &key).await;
    }
    let (mime, raw): (String, String) =
        sqlx::query_as("SELECT mime,content FROM supply_document WHERE org=$1 AND yr=$2 AND id=$3")
            .bind(&o)
            .bind(y)
            .bind(&key)
            .fetch_one(&mut *c)
            .await?;
    drop(c);
    let bytes = vault.open(&raw)?;
    if q["ocr"] == true {
        let bin = std::env::var_os("FILA_OCR").ok_or(invalid(
            "El reconocimiento local de texto no está configurado.",
        ))?;
        let text = tokio::task::spawn_blocking(move || -> Result<String> {
            use std::{
                io::Write,
                process::{Command, Stdio},
            };
            let mut p = Command::new(bin)
                .env_remove("FILA_SIGNIN_GOOGLE_SECRET")
                .env_remove("FILA_SIGNIN_APPLE_KEY_FILE")
                .env_remove("FILA_ACCESS_RESEND_KEY")
                .env_remove("FILA_RELAY_KEY")
                .env_remove("FILA_DATABASE_URL")
                .env_remove("FILA_DEMO_DATABASE_URL")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .map_err(fail)?;
            p.stdin
                .take()
                .ok_or_else(|| fail(()))?
                .write_all(&bytes)
                .map_err(fail)?;
            let output = p.wait_with_output().map_err(fail)?;
            ensure(output.status.success(), "No se pudo leer el documento.")?;
            Ok(String::from_utf8_lossy(&output.stdout)
                .chars()
                .take(10000)
                .collect())
        })
        .await
        .map_err(fail)??;
        return Ok(Json(json!({"text":text})));
    }
    Ok(Json(json!({"mime":mime,"data":STANDARD.encode(bytes)})))
}
pub(crate) async fn renew(c: &mut AnyConnection, o: &str, old: i64, y: i64) -> Result<()> {
    let mut s = Stock::load(c, o, old).await?;
    s.lots.clear();
    s.orders.clear();
    save(c, o, y, "stock", &s).await
}
pub(crate) async fn restore(c: &mut AnyConnection, o: &str, y: i64, ticket: &str) -> Result<()> {
    let mut s = Stock::load(c, o, y).await?;
    let rows:Vec<String>=sqlx::query_scalar("SELECT details FROM warehouse_event WHERE org=$1 AND yr=$2 AND operation=$3 AND reason='Venta'").bind(o).bind(y).bind(ticket).fetch_all(&mut *c).await?;
    let mut db = Db {
        c,
        o,
        y,
        key: ticket,
    };
    for data in rows {
        for lot in decode::<Vec<Batch>>(&data)? {
            s.add(&mut db, lot, "Anulación").await?;
        }
    }
    s.persist(&mut db).await
}
