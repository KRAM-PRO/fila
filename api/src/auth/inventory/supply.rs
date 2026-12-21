//! A purchase commits a quantity, each delivery adds a traceable batch, and
//! clearing a supplier balance never produces a second stock movement.
use super::*;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Progress {
    // None keeps the original all-at-once receipts readable.
    received: Option<i64>,
    pub(super) cancelled: i64,
    containers: i64,
    empties: i64,
    lost: i64,
    forfeited: i64,
    returned_value: Option<i64>,
    refunded: i64,
    due_date: String,
}
impl Progress {
    pub(super) fn new(due_date: String) -> Self {
        Self {
            received: Some(0),
            due_date,
            ..Self::default()
        }
    }
}
pub(super) struct Delivery {
    pub note: String,
    pub code: String,
    pub until: String,
    pub units: Option<i64>,
    pub containers: i64,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Adjustment {
    due_date: Option<String>,
    reference: String,
    empties: i64,
    lost: i64,
    forfeited: i64,
    refunded: i64,
    returned_value: Option<i64>,
    site: String,
    delivery: String,
}
impl Order {
    pub(crate) fn received(&self) -> i64 {
        self.deliveries.received.unwrap_or_else(|| {
            if matches!(self.state.as_str(), "open" | "cancelled") {
                0
            } else {
                self.units
            }
        })
    }
    pub(super) fn remaining(&self) -> i64 {
        self.units - self.received() - self.deliveries.cancelled
    }
    // Allocate on cumulative quantities, not on individual packing slips.
    // The last delivery always reconciles to the original cent amount.
    fn share(&self, amount: i64) -> i64 {
        (amount * self.received() + self.units / 2) / self.units
    }
    fn billed(&self) -> i64 {
        self.share(self.total - self.deposit) + self.share(self.deposit)
    }
    fn credited_goods(&self) -> i64 {
        self.deliveries
            .returned_value
            .unwrap_or(self.returned * self.price)
    }
    fn deposit_due(&self) -> i64 {
        self.share(self.deposit) - self.credit - self.deliveries.forfeited
    }
    pub(crate) fn net_cost(&self) -> i64 {
        self.billed() - self.credited_goods() - self.credit
    }
    pub(crate) fn net_paid(&self) -> i64 {
        self.paid - self.deliveries.refunded
    }
    fn balance(&self) -> i64 {
        self.net_cost() - self.net_paid()
    }
    pub(super) fn update_state(&mut self) {
        self.state = if self.remaining() > 0 {
            if self.received() == 0 {
                "open"
            } else {
                "partial"
            }
        } else if self.received() == 0 {
            "cancelled"
        } else if !self.invoice.is_empty()
            && self.balance() == 0
            && self.deposit_due() == 0
            && self.deliveries.containers == self.deliveries.empties + self.deliveries.lost
        {
            "closed"
        } else {
            "received"
        }
        .into()
    }
    pub(super) fn summary(&self) -> Value {
        let balance = self.balance();
        let d = &self.deliveries;
        let due = deadline(&d.due_date).unwrap_or_default();
        json!({"received":self.received(),"remaining":self.remaining(),"cancelled":d.cancelled,
            "billed":self.billed(),"committed":if self.remaining()>0{self.total-self.billed()}else{0},
            "goods_limit":self.share(self.total-self.deposit)-self.credited_goods(),"balance":balance,"net_cost":self.net_cost(),"returned_value":self.credited_goods(),
            "deposit_due":self.deposit_due(),"containers":d.containers,"empties":d.empties,"lost":d.lost,
            "forfeited":d.forfeited,"refunded":d.refunded,"due_date":d.due_date,
            "overdue":balance>0 && due>0 && due<=now(),"legacy":d.received.is_none()})
    }
}

pub(super) struct Activity {
    purchase: String,
    kind: &'static str,
    fingerprint: String,
    details: Value,
}
impl Activity {
    pub(super) fn new(id: &str, kind: &'static str, details: Value) -> Self {
        Self {
            purchase: id.into(),
            kind,
            details,
            fingerprint: String::new(),
        }
    }
    fn unique(mut self, reference: &str) -> Self {
        if !reference.is_empty() {
            self.fingerprint = digest(&reference.to_uppercase())
        }
        self
    }
    pub(super) async fn save(
        mut self,
        d: &mut Db<'_>,
        v: &Vault,
        uid: &str,
        stock: &Stock,
    ) -> Result<()> {
        let a = stock
            .orders
            .iter()
            .find(|p| p.id == self.purchase)
            .ok_or_else(denied)?;
        self.details["balance"] = json!(a.balance());
        self.details["due_date"] = json!(a.deliveries.due_date);
        let sealed = v.seal(&serde_json::to_vec(&self.details).map_err(fail)?)?;
        let n=sqlx::query("INSERT INTO supply_activity(org,yr,purchase,operation,revision,actor,instant,kind,fingerprint,details)
            VALUES($1,$2,$3,$4,(SELECT data_rev FROM org_policy WHERE org=$1),$5,$6,$7,$8,$9) ON CONFLICT DO NOTHING")
            .bind(d.o).bind(d.y).bind(self.purchase).bind(d.key).bind(uid).bind(now()).bind(self.kind)
            .bind(self.fingerprint).bind(sealed).execute(&mut *d.c).await?.rows_affected();
        ensure(
            n == 1,
            "Este albarán y lote o esta referencia de liquidación ya figura en el pedido.",
        )
    }
}
pub(super) async fn history(
    c: &mut AnyConnection,
    v: &Vault,
    o: &str,
    y: i64,
    key: &str,
) -> Output {
    let rows:Vec<(String,String,i64,String,String)>=sqlx::query_as(
        "SELECT h.operation,h.kind,h.instant,h.details,COALESCE(a.name,'') FROM supply_activity h
        LEFT JOIN account a ON a.uid=h.actor WHERE h.org=$1 AND h.yr=$2 AND h.purchase=$3 ORDER BY h.revision DESC,h.operation")
        .bind(o).bind(y).bind(key).fetch_all(c).await?;
    let events = rows
        .into_iter()
        .map(|(id, kind, instant, raw, actor)| {
            let details: Value = serde_json::from_slice(&v.open(&raw)?).map_err(fail)?;
            Ok(json!({"id":id,"kind":kind,"instant":instant,"actor":actor,"details":details}))
        })
        .collect::<Result<Vec<Value>>>()?;
    Ok(Json(json!({"events":events})))
}

impl Stock {
    pub(super) fn purchase(&mut self, id: &str) -> Result<&mut Order> {
        self.orders
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or(invalid("Pedido desconocido."))
    }
    pub(super) async fn receive(
        &mut self,
        d: &mut Db<'_>,
        order: &str,
        receipt: Delivery,
    ) -> Result<Activity> {
        let v = self.purchase(order)?;
        let units = receipt.units.unwrap_or_else(|| v.remaining());
        ensure(
            units > 0 && units <= v.remaining(),
            "La entrega supera los envases pendientes o el pedido ya está completo.",
        )?;
        amount(receipt.containers)?;
        ensure(
            v.deliveries.containers + receipt.containers <= 100_000_000,
            "Revisa los envases retornables.",
        )?;
        let note = name(&receipt.note)?;
        let code = receipt.code.trim();
        ensure(
            !note.chars().chain(code.chars()).any(char::is_control),
            "Revisa el albarán y el lote.",
        )?;
        let fingerprint = encode(&(&note, code))?;
        let batch = Batch {
            site: v.site.clone(),
            sku: v.sku.clone(),
            quantity: units * v.size,
            code: code.into(),
            expires: deadline(&receipt.until)?,
            purchase: order.into(),
            delivery: d.key.into(),
        };
        v.note = note.clone();
        let before = v.billed();
        v.deliveries.received = Some(v.received() + units);
        v.deliveries.containers += receipt.containers;
        v.update_state();
        let item = Activity::new(
            order,
            "delivery",
            json!({"note":note,"code":code,"until":receipt.until,
            "units":units,"containers":receipt.containers,"total":v.billed()-before}),
        )
        .unique(&fingerprint);
        let (price, size) = (v.price, v.size);
        let a = self
            .skus
            .get_mut(&batch.sku)
            .ok_or(invalid("Referencia desconocida."))?;
        ensure(
            a.controlled && a.recipe.is_empty(),
            "El producto debe tener control de existencias y no ser una receta.",
        )?;
        a.cost = price;
        a.pack = size;
        self.add(d, batch, "Recepción de pedido").await?;
        Ok(item)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn settle_order(
        &mut self,
        d: &mut Db<'_>,
        order: &str,
        invoice: String,
        returned: i64,
        credit: i64,
        paid: i64,
        adjustment: Adjustment,
    ) -> Result<Activity> {
        let v = self.purchase(order)?;
        ensure(v.received() > 0, "Falta dar entrada a la mercancía.")?;
        let Adjustment {
            due_date,
            reference,
            empties,
            lost,
            forfeited,
            refunded,
            returned_value,
            site,
            delivery,
        } = adjustment;
        let reference = reference.trim();
        ensure(
            reference.chars().count() <= 100 && !reference.chars().any(char::is_control),
            "Revisa la referencia de la operación.",
        )?;
        for n in [returned, credit, paid, empties, lost, forfeited, refunded] {
            amount(n)?;
        }
        ensure(
            returned <= v.received() - v.returned,
            "La devolución supera la mercancía recibida.",
        )?;
        let returned_value = returned_value.unwrap_or(returned * v.price);
        ensure(
            (0..=returned * v.price).contains(&returned_value)
                && v.credited_goods() + returned_value <= v.share(v.total - v.deposit),
            "Revisa el importe abonado por los sobrantes y los descuentos.",
        )?;
        ensure(
            credit + forfeited <= v.deposit_due(),
            "El abono y la pérdida superan la fianza pendiente.",
        )?;
        ensure(
            empties + lost <= v.deliveries.containers - v.deliveries.empties - v.deliveries.lost,
            "Revisa los retornables pendientes.",
        )?;
        let old_invoice = v.invoice.clone();
        let old_due = v.deliveries.due_date.clone();
        if !invoice.trim().is_empty() {
            v.invoice = name(&invoice)?;
        }
        if let Some(day) = due_date {
            deadline(&day)?;
            v.deliveries.due_date = day;
        }
        ensure(
            old_invoice != v.invoice
                || old_due != v.deliveries.due_date
                || returned + credit + paid + empties + lost + forfeited + refunded > 0,
            "Anota una operación o actualiza la factura o su vencimiento.",
        )?;
        v.deliveries.returned_value = Some(v.credited_goods() + returned_value);
        v.returned += returned;
        v.credit += credit;
        v.deliveries.empties += empties;
        v.deliveries.lost += lost;
        v.deliveries.forfeited += forfeited;
        let due = v.balance();
        ensure(
            v.net_cost() >= 0 && paid <= due.max(0) && refunded <= (-due).max(0),
            "El pago o el reintegro supera el saldo tras los abonos.",
        )?;
        v.paid += paid;
        v.deliveries.refunded += refunded;
        v.update_state();
        let source = if site.is_empty() {
            v.site.clone()
        } else {
            site
        };
        let purchase = if v.deliveries.received.is_none() {
            ""
        } else {
            order
        };
        let (sku, size, invoice) = (v.sku.clone(), v.size, v.invoice.clone());
        let lots = if returned > 0 {
            self.take_matching(
                d,
                &source,
                &sku,
                returned * size,
                "Devolución al proveedor",
                true,
                |lot| lot.purchase == purchase && (delivery.is_empty() || lot.delivery == delivery),
            )
            .await?
        } else {
            Vec::new()
        };
        Ok(Activity::new(
            order,
            "settle",
            json!({"invoice":invoice,"reference":reference,
            "returned":returned,"returned_value":returned_value,"credit":credit,"paid":paid,
            "empties":empties,"lost":lost,"forfeited":forfeited,"refunded":refunded,"lots":lots}),
        )
        .unique(reference))
    }
}
