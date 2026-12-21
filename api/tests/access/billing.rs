use super::*;
async fn fixture() -> (Router, sqlx::AnyPool) {
    let p = init("sqlite::memory:").await.unwrap();
    for (id, roles, member) in [
        ("admin", "admin", None),
        ("soc", "socio", Some(1)),
        ("kid", "socio", Some(3)),
        ("cash", "cajero", None),
    ] {
        common::fixture(&p, id, roles, member).await;
    }
    (app(p.clone()), p)
}
async fn read(a: &Router) -> Value {
    call(a, &url("lluna"), "admin", Value::Null, 200).await.0
}
async fn api(a: &Router, v: Value, status: u16) -> Value {
    let d = read(a).await;
    call(
        a,
        &format!("/api/billing/lluna/{}", seed::current()),
        "admin",
        json!({"revision":d["revision"],"change":v}),
        status,
    )
    .await
    .0
}
async fn pay(a: &Router, h: i64, method: &str, cents: i64, status: u16) -> Value {
    call(a,&url("lluna"),"admin",json!({"action":"payment","key":Uuid::new_v4().to_string(),"member":h,"method":method,"cents":cents}),status).await.0
}
fn action(name: &str, id: &Value) -> Value {
    json!({"action":name,"reference":id,"reason":"Comprobación de prueba"})
}
fn rules(debit: &str) -> Value {
    json!({"action":"rules","rules":{"mixed":true,"cash":"instant","tpv":"instant","debit":debit,"delay":3,"returns":"reverse","costs":0,"gateway":"local"}})
}
async fn bank(a: &Router) -> Value {
    let input = json!({"action":"account","account":{"label":"Pruebas","holder":"Socios & Familia","iban":"ES9121000418450200051332","identifier":"ES37ZZZA00000000"}});
    api(a, input.clone(), 200).await;
    api(a, input, 422).await;
    let summary = read(a).await;
    assert!(!summary.to_string().contains("ES912100"));
    summary["billing"]["accounts"][0][0].clone()
}
fn n43(id: &str, credit: bool) -> String {
    let num = "210004180200051332";
    let start = if credit { 0 } else { 10000 };
    let end = 10000 - start;
    let currency = "978";
    let amount = "00000000010000";
    let debit = if credit { 0 } else { 1 };
    let sign = if credit { 2 } else { 1 };
    let records = [
        format!("11{num}2601012612312{start:014}{currency}2{:<29}", "FILA"),
        format!("22    041826041226041201123{sign}{amount}0000000001            {id:16}"),
        format!("2301{:<76}", "CUOTA DE PRUEBA"),
        format!(
            "33{num}{debit:05}{start:014}{:05}{end:014}2{end:014}{currency}    ",
            1 - debit
        ),
        format!("88{}000004{}", "9".repeat(18), " ".repeat(54)),
    ];
    assert!(records.iter().all(|l| l.len() == 80));
    records.join("\r\n")
}
#[tokio::test]
async fn mixed_300_pending_is_not_money_and_confirmation_is_unique() {
    let (a, _) = fixture().await;
    call(
        &a,
        &url("lluna"),
        "admin",
        json!({"action":"enrol","people":[["Socia",false],["Hija",true]],"due":30000,"award":150}),
        200,
    )
    .await;
    pay(&a, 181, "Efectivo", 5000, 200).await;
    let debit = pay(&a, 181, "Domiciliación", 10000, 200).await;
    assert_eq!(debit["pending"], true);
    pay(&a, 181, "TPV", 15000, 200).await;
    pay(&a, 181, "Efectivo", 1, 422).await;
    let d = read(&a).await;
    let fee = &d["fees"][140];
    assert_eq!(fee["paid"], 20000);
    assert_eq!(fee["balance"], 0);
    let body = action("confirm", &debit["reference"]);
    call(
        &a,
        &format!("/api/billing/lluna/{}", seed::current()),
        "cash",
        json!({"revision":d["revision"],"change":body}),
        403,
    )
    .await;
    api(&a, body.clone(), 200).await;
    api(&a, body, 422).await;
    assert_eq!(read(&a).await["fees"][140]["balance"], 150);
}
#[tokio::test]
async fn norma43_checks_totals_and_never_credits_twice_or_restores_spent_points() {
    let (a, _) = fixture().await;
    bank(&a).await;
    let r = pay(&a, 1, "Domiciliación", 10000, 200).await;
    let id = r["reference"].as_str().unwrap();
    let credit = n43(id, true);
    let input = |text: &str| json!({"action":"statement","text":text,"auto":true});
    api(&a, input(&credit.replace("000004 ", "000002 ")), 422).await;
    api(&a, input(&credit.replace("21000418", "21000419")), 422).await;
    assert_eq!(read(&a).await["billing"]["lines"], json!([]));
    let v = api(&a, input(&credit), 200).await;
    assert_eq!(v, json!({"added":1,"duplicates":0,"matched":1}));
    let v = api(&a, input(&credit.replace("\r\n", "\n")), 200).await;
    assert_eq!(v["duplicates"], 1);
    let s = read(&a).await;
    assert_eq!(s["fees"][0]["balance"], 150);
    call(&a,&url("lluna"),"admin",json!({"action":"sale","pass":s["members"][0]["pass"],"cart":{"agua":3},"key":Uuid::new_v4().to_string()}),200).await;
    let debit = n43(id, false);
    assert_eq!(api(&a, input(&debit), 200).await["matched"], 1);
    assert_eq!(api(&a, input(&debit), 200).await["duplicates"], 1);
    assert_eq!(read(&a).await["fees"][0]["balance"], 0);
    pay(&a, 1, "TPV", 10000, 200).await;
    let final_data = read(&a).await;
    assert_eq!(final_data["fees"][0]["balance"], 147);
    assert_eq!(final_data["club"]["calendar"][0]["consumed"], 3);
}
#[tokio::test]
async fn encrypted_sepa_export_send_and_revoke() {
    let (a, p) = fixture().await;
    let account = bank(&a).await;
    api(&a, rules("sent"), 200).await;
    let r = pay(&a, 1, "Domiciliación", 10000, 200).await;
    let input = json!({"action":"batch","account":account,"date":format!("{}-03-01",seed::current()+1),"receipts":[r["reference"]]});
    api(&a, input.clone(), 422).await;
    let mandate = json!({"action":"mandate","mandate":{"household":1,"holder":"Prueba <Socio>","iban":"ES7921000813610123456789","reference":"FILA0001","signed":"2025-01-01","evidence":"Firma en papel 001"}});
    api(&a, mandate, 200).await;
    let xml = api(&a, input.clone(), 200).await;
    let raw = xml["xml"].as_str().unwrap();
    let doc = roxmltree::Document::parse(raw).unwrap();
    let get = |tag: &str| {
        doc.descendants()
            .find(|e| e.has_tag_name(tag))
            .unwrap()
            .text()
            .unwrap()
    };
    assert_eq!(get("EndToEndId"), r["reference"]);
    assert_eq!(get("CtrlSum"), "100.00");
    assert_eq!(get("Nm"), "Socios & Familia");
    let encrypted: String = sqlx::query_scalar("SELECT xml FROM debit_batch")
        .fetch_one(&p)
        .await
        .unwrap();
    assert!(!encrypted.contains("ES9121"));
    assert!(!read(&a).await.to_string().contains("ES7921"));
    api(&a, input, 422).await;
    api(&a, json!({"action":"revoke","reference":"FILA0001"}), 422).await;
    assert_eq!(read(&a).await["fees"][0]["balance"], 0);
    api(&a, json!({"action":"send","id":xml["id"],"send":true}), 200).await;
    assert_eq!(read(&a).await["fees"][0]["balance"], 150);
    api(&a, json!({"action":"revoke","reference":"FILA0001"}), 200).await;
    if let Ok(path) = std::env::var("FILA_SAMPLE_XML") {
        std::fs::write(path, raw).unwrap();
    }
}
#[tokio::test]
async fn waiting_period_manual_reconciliation_and_privacy() {
    let (a, p) = fixture().await;
    bank(&a).await;
    api(&a, rules("delay"), 200).await;
    let r = pay(&a, 1, "Domiciliación", 10000, 200).await;
    let imported = api(
        &a,
        json!({"action":"statement","text":n43("SIN REF",true),"auto":true}),
        200,
    )
    .await;
    assert_eq!(imported["matched"], 0);
    let d = read(&a).await;
    let link = json!({"action":"link","line":d["billing"]["lines"][0][0],"reference":r["reference"],"reason":"Cotejo de prueba"});
    api(&a, link.clone(), 200).await;
    api(&a, link, 404).await;
    fila_api::auth::billing::settle(&p).await.unwrap();
    assert_eq!(read(&a).await["fees"][0]["balance"], 0);
    for role in ["soc", "cash", "kid"] {
        let d = call(&a, &url("lluna"), role, Value::Null, 200).await.0;
        assert!(d["billing"].get("lines").is_none());
        assert!(d["billing"].get("accounts").is_none());
        assert!(d["billing"].get("receipts").is_none());
        assert_eq!(d["billing"]["quotes"][0]["pending"], 10000);
    }
    sqlx::query("UPDATE receipt SET release_at=1 WHERE status='waiting'")
        .execute(&p)
        .await
        .unwrap();
    for _ in 0..2 {
        fila_api::auth::billing::settle(&p).await.unwrap();
    }
    assert_eq!(read(&a).await["fees"][0]["balance"], 150);
}
#[tokio::test]
async fn rates_use_age_discount_installments_and_scoped_deadlines() {
    let (a, _) = fixture().await;
    call(
        &a,
        &url("lluna"),
        "admin",
        json!({"action":"enrol","people":[["Aina",false],["Pau",true]],"due":1000,"award":1}),
        200,
    )
    .await;
    let rate = json!({"action":"rate","rate":{"title":"Dos personas","base":10000,"adult":5000,"minor":2000,"discount":1000,"award":80,"min":2,"max":2,"plan":3,"opens":"2024-01-01","closes":"2024-07-01","grace":2,"percent":false,"penalty":0}});
    let code = api(&a, rate, 200).await;
    api(
        &a,
        json!({"action":"assign","household":181,"code":code["code"]}),
        200,
    )
    .await;
    pay(&a, 181, "TPV", 5333, 422).await;
    let s = read(&a).await;
    assert_eq!(s["fees"][140]["due"], 16000);
    api(&a,json!({"action":"extend","household":181,"until":"2099-01-01","reason":"Permiso excepcional"}),200).await;
    pay(&a, 181, "TPV", 100, 422).await;
    for cents in [5333, 5333, 5334] {
        pay(&a, 181, "TPV", cents, 200).await;
    }
    assert_eq!(read(&a).await["fees"][140]["balance"], 80);
}

#[path = "checkout.rs"]
mod checkout;
#[path = "multibank.rs"]
mod multibank;

#[tokio::test]
async fn family_brackets_preview_approval_and_unlock() {
    let (a, _) = fixture().await;
    call(&a, &url("lluna"),"admin",
        json!({"action":"enrol","people":[["Laia",false],["Pep",true],["Joan",true]],"due":1000,"award":1}),200).await;
    let rate = json!({"action":"rate","rate":{"title":"Familia con tramos","base":10000,"adult":5000,"minor":2000,
        "discount":1000,"discount_bp":1000,"award":80,"min":2,"max":5,"plan":0,"opens":"2020-01-01","closes":"2099-12-30",
        "grace":2,"percent":false,"penalty":0,
        "bands":[{"from":0,"to":5,"cents":0,"bonus":2},{"from":6,"to":12,"cents":1000,"bonus":5}]}});
    let mut overlap = rate.clone();
    overlap["rate"]["bands"][1]["from"] = json!(5);
    api(&a, overlap, 422).await;
    let code = api(&a, rate, 200).await;
    let before = read(&a).await;
    let mut input =
        json!({"action":"estimate","code":code["code"],"household":181,"ages":[[182,5],[183,6]]});
    for ages in [
        json!([[182, 5]]),
        json!([[182, 6], [183, 18]]),
        json!([[182, 5], [182, 7]]),
        json!([[182, 5], [1, 8]]),
    ] {
        let mut bad = input.clone();
        bad["ages"] = ages;
        api(&a, bad, 422).await;
    }
    let quote = api(&a, input.clone(), 200).await;
    assert_eq!(quote["calculation"]["due"], 13500);
    assert_eq!(quote["calculation"]["award"], 87);
    assert_eq!(read(&a).await["revision"], before["revision"]);
    input["action"] = json!("assign");
    api(&a, input.clone(), 422).await;
    input["approval"] = quote["approval"].clone();
    let mut different = input.clone();
    different["ages"][0][1] = json!(7);
    api(&a, different, 422).await;
    api(&a, input.clone(), 200).await;
    let saved = read(&a).await;
    let detail = saved["billing"]["quotes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["household"] == 181)
        .unwrap();
    assert_eq!(detail["calculation"], quote["calculation"]);
    assert!(!detail["calculation"].to_string().contains("ages"));
    pay(&a, 181, "Efectivo", 1000, 200).await;
    api(&a, input, 422).await;
    assert_eq!(read(&a).await["fees"][140]["balance"], 0);
    pay(&a, 181, "Efectivo", 12500, 200).await;
    assert_eq!(read(&a).await["fees"][140]["balance"], 87);
}

#[tokio::test]
async fn holder_can_choose_offered_schedule_until_first_receipt() {
    let (a, p) = fixture().await;
    call(
        &a,
        &url("lluna"),
        "admin",
        json!({"action":"enrol","people":[["Joan",false],["Andrea",false]],"due":1000,"award":1}),
        200,
    )
    .await;
    common::fixture(&p, "holder", "socio", Some(181)).await;
    common::fixture(&p, "partner", "socio", Some(182)).await;
    let rate = json!({"action":"rate","rate":{"title":"Elección de plazos","base":10000,"adult":0,"minor":0,
        "discount":0,"award":85,"min":2,"max":5,"plan":1,"plans":[3,0,3],"opens":"2020-01-01","closes":"2099-12-30",
        "grace":2,"percent":false,"penalty":0}});
    let code = api(&a, rate, 200).await;
    api(
        &a,
        json!({"action":"assign","household":181,"code":code["code"]}),
        200,
    )
    .await;
    let own = call(&a, &url("lluna"), "holder", Value::Null, 200).await.0;
    let choices = &own["billing"]["quotes"][0]["choices"];
    assert_eq!(choices.as_array().unwrap().len(), 3);
    assert_eq!(choices[2]["schedule"][2][1], 3334);
    let change = json!({"action":"choose_plan","household":181,"plan":3});
    let path = format!("/api/billing/lluna/{}", seed::current());
    let command = json!({"change":change,"revision":own["revision"]});
    for role in ["soc", "partner", "kid", "cash"] {
        call(&a, &path, role, command.clone(), 403).await;
    }
    api(
        &a,
        json!({"action":"choose_plan","household":181,"plan":2}),
        422,
    )
    .await;
    call(&a, &path, "holder", command.clone(), 200).await;
    call(&a, &path, "holder", command, 409).await;
    let state = call(&a, &url("lluna"), "holder", Value::Null, 200).await.0;
    assert_eq!(state["billing"]["quotes"][0]["next"], 3333);
    assert_eq!(state["fees"][0]["paid"], 0);
    assert_eq!(state["fees"][0]["award"], 85);
    pay(&a, 181, "Domiciliación", 3333, 200).await;
    let state = call(&a, &url("lluna"), "holder", Value::Null, 200).await.0;
    assert!(state["billing"]["quotes"][0].get("choices").is_none());
    api(
        &a,
        json!({"action":"choose_plan","household":181,"plan":1}),
        422,
    )
    .await;
}

async fn mandate_change(a: &Router, who: &str, change: Value, status: u16) -> Value {
    let d = read(a).await;
    call(
        a,
        &format!("/api/mandates/lluna/{}", seed::current()),
        who,
        json!({"revision":d["revision"],"change":change}),
        status,
    )
    .await
    .0
}

#[tokio::test]
async fn document_request_is_private_and_never_activates_a_mandate() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let (a, p) = fixture().await;
    let account = bank(&a).await;
    let pdf = STANDARD.encode(b"%PDF-1.6\nmodelo de ejemplo\n%%EOF\n");
    let request =
        json!({"action":"request","household":1,"account":account,"reference":"sepa-01","pdf":pdf});
    mandate_change(&a, "cash", request.clone(), 403).await;
    mandate_change(&a, "admin", request.clone(), 200).await;
    mandate_change(&a, "admin", request.clone(), 422).await;
    let original: String =
        sqlx::query_scalar("SELECT original FROM mandate_request WHERE reference='SEPA-01'")
            .fetch_one(&p)
            .await
            .unwrap();
    assert!(!original.contains(&pdf) && !original.contains("modelo de ejemplo"));
    let view = call(&a, &url("lluna"), "soc", Value::Null, 200).await.0;
    let entry = &view["billing"]["documents"]["entries"][0];
    assert_eq!(entry["status"], "requested");
    assert_eq!(entry["mine"], 1);
    assert_eq!(entry["account"], "");
    assert!(!view.to_string().contains(&pdf));
    let get = json!({"action":"download","reference":"SEPA-01","signed":false});
    for uid in ["cash", "kid"] {
        mandate_change(&a, uid, get.clone(), 403).await;
    }
    assert_eq!(
        mandate_change(&a, "soc", get.clone(), 200).await["pdf"],
        pdf
    );
    let mut body = json!({"action":"deliver","reference":"SEPA-01","pdf":pdf,"holder":"Titular de ejemplo",
        "iban":"ES7921000813610123456789","accepted":true,"signed":"2025-01-01"});
    mandate_change(&a, "soc", body.clone(), 422).await;
    body["pdf"] = json!(STANDARD.encode(b"%PDF-1.6\notra copia de ejemplo\n%%EOF"));
    mandate_change(&a, "kid", body.clone(), 403).await;
    mandate_change(&a, "soc", body.clone(), 422).await; // No registered passkey.
    body["proof"] = json!({"ticket":"X".repeat(43),"credential":{}});
    mandate_change(&a, "soc", body, 422).await;
    mandate_change(
        &a,
        "admin",
        json!({"action":"activate","reference":"SEPA-01",
        "reviewed":true,"fingerprint":"","iban":"ES7921000813610123456789"}),
        422,
    )
    .await;
    let r = pay(&a, 1, "Domiciliación", 10000, 200).await;
    api(&a,json!({"action":"batch","account":account,"date":format!("{}-03-01",seed::current()+1),"receipts":[r["reference"]]}),422).await;
    assert!(
        read(&a).await["billing"]["mandates"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let close = json!({"action":"close","reference":"SEPA-01"});
    mandate_change(&a, "kid", close.clone(), 403).await;
    mandate_change(&a, "soc", close, 200).await;
    mandate_change(&a, "admin", get, 403).await;
    mandate_change(&a, "admin", request, 422).await;
    let after: (String, String, String) = sqlx::query_as(
        "SELECT original,document,details FROM mandate_request WHERE reference='SEPA-01'",
    )
    .fetch_one(&p)
    .await
    .unwrap();
    assert_eq!(after, Default::default());
}
