use sqlx::AnyPool;
use time::{Month, OffsetDateTime};
use uuid::Uuid;

pub fn current() -> i64 {
    let now = OffsetDateTime::now_utc();
    i64::from(now.year()) + i64::from(now.month() >= Month::September)
}

pub async fn init(pool: &AnyPool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demo_org")
        .fetch_one(&mut *tx)
        .await?;
    if count > 0 {
        return Ok(());
    }
    let first = [
        "Marina", "Pau", "Irene", "Vicent", "Núria", "Jordi", "Clara", "Adrià", "Teresa", "Ferran",
        "Aina", "Joan", "Inés", "Roc", "Mireia", "Andreu", "Alba", "Hugo", "Elena", "Marc",
    ];
    let last = [
        "Ferrer",
        "Soler",
        "Gisbert",
        "Miró",
        "Vidal",
        "Berenguer",
        "Bataller",
        "Pons",
        "Calatayud",
        "Moltó",
        "Valls",
        "Cerdà",
        "Ribes",
        "Navarro",
        "Esteve",
        "Sanchis",
        "Llorens",
        "Costa",
        "Serra",
        "Pérez",
        "Seguí",
        "Benavent",
        "Grau",
        "Torres",
        "Oliver",
    ];
    let now = OffsetDateTime::now_utc().unix_timestamp();
    for (offset, (org, label, accent, emblem, n)) in [
        ("lluna", "Càbila La Lluna", "#126653", "luna", 180_i64),
        ("alba", "Filà de l’Alba", "#345aae", "sol", 164),
        ("torres", "Comparsa Les Torres", "#983e37", "torre", 156),
    ]
    .iter()
    .copied()
    .enumerate()
    {
        sqlx::query("INSERT INTO demo_org VALUES ($1,$2,$3,$4)")
            .bind(org)
            .bind(label)
            .bind(accent)
            .bind(emblem)
            .execute(&mut *tx)
            .await?;
        let mut families = std::collections::BTreeMap::new();
        for i in 1..=n {
            let part = (i - 1) % 9;
            let h = if part < 3 { i - part } else { i };
            let k = (i - 1) as usize + offset * 7;
            let name = format!(
                "{} {} {}",
                first[k % 20],
                last[if part == 2 { (k - 2) % 25 } else { k % 25 }],
                last[(k * 7 + k / 20 + 3) % 25]
            );
            *families.entry(h).or_insert(0) += 1;
            sqlx::query("INSERT INTO demo_member VALUES ($1,$2,$3,$4,$5,$6)")
                .bind(org)
                .bind(i)
                .bind(h)
                .bind(name)
                .bind(i64::from(part == 2))
                .bind(Uuid::new_v4().simple().to_string())
                .execute(&mut *tx)
                .await?;
        }
        for age in 0..3 {
            let yr = current() - age;
            sqlx::query("INSERT INTO demo_season VALUES ($1,$2,$3,$4,$5)")
                .bind(org)
                .bind(yr)
                .bind(format!("{}-09-01", yr - 1))
                .bind(format!("{yr}-08-31"))
                .bind("Efectivo,TPV,Domiciliación")
                .execute(&mut *tx)
                .await?;
            for (&h, &size) in &families {
                let due: i64 =
                    if size > 1 { 30000 } else { 15000 } - age * 1000 + offset as i64 * 500;
                let award = due / 200;
                let mode = (h * 13 + offset as i64 * 23 + age * 7) % 20;
                let paid = if h == 1 && age == 0 {
                    due - 10000
                } else if age > 0 || mode < 13 {
                    due
                } else if mode < 18 {
                    due / 2
                } else {
                    0
                };
                let granted = if paid == due { award } else { 0 };
                sqlx::query("INSERT INTO demo_fee VALUES ($1,$2,$3,$4,$5,$6,$7)")
                    .bind(org)
                    .bind(yr)
                    .bind(h)
                    .bind(due)
                    .bind(paid)
                    .bind(award)
                    .bind(granted)
                    .execute(&mut *tx)
                    .await?;
                if paid > 0 {
                    let stamp = now - age * 31536000 - ((h * 73 + age * 79) % n) * 853 - 300;
                    let method = ["Efectivo", "TPV", "Domiciliación"][((h * 5 + age) % 3) as usize];
                    sqlx::query("INSERT INTO demo_entry VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,'')")
                        .bind(org)
                        .bind(yr)
                        .bind(format!("seed-{h}"))
                        .bind(h)
                        .bind(stamp)
                        .bind(paid)
                        .bind(granted)
                        .bind(method)
                        .bind(if size > 1 {
                            "Cuota familiar"
                        } else {
                            "Cuota individual"
                        })
                        .execute(&mut *tx)
                        .await?;
                }
            }
            for (id, name, cat, cost, stock) in [
                ("agua", "Agua mineral", "Bebida", 1_i64, 96_i64),
                ("cola", "Refresco", "Bebida", 2, 72),
                ("cerveza", "Cerveza", "Alcohol", 2, 140),
                ("bocata", "Bocadillo", "Comida", 4, 32),
                ("papas", "Patatas", "Comida", 2, 25),
                ("cafe", "Café", "Bebida", 1, 65),
                ("vino", "Copa de vino", "Alcohol", 3, 16),
                ("tapa", "Tapa de olivas", "Comida", 2, 18),
            ] {
                sqlx::query("INSERT INTO demo_item VALUES ($1,$2,$3,$4,$5,$6,$7)")
                    .bind(org)
                    .bind(yr)
                    .bind(id)
                    .bind(name)
                    .bind(cat)
                    .bind(cost)
                    .bind(stock + offset as i64 * 3)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }
    tx.commit().await
}
