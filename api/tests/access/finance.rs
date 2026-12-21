use super::*;
async fn read(a: &Router, u: &str) -> Value {
    call(a, &url("lluna"), u, Value::Null, 200).await.0
}
async fn change(a: &Router, u: &str, v: Value, status: u16) -> Value {
    let d = read(a, u).await;
    call(
        a,
        &format!("/api/finance/lluna/{}", seed::current()),
        u,
        json!({"revision":d["revision"],"change":v}),
        status,
    )
    .await
    .0
}
async fn setup() -> Router {
    let p = init("sqlite::memory:").await.unwrap();
    for (actor, role, m) in [
        ("admin", "admin", None),
        ("soc", "socio", Some(1)),
        ("guest", "invitado", None),
        ("second", "admin", None),
    ] {
        common::fixture(&p, actor, role, m).await;
    }
    app(p)
}
#[tokio::test]
async fn net_posting_repeated_is_stable_and_close_freezes() {
    let a = setup().await;
    let sync = json!({"action":"sync"});
    change(&a, "guest", sync.clone(), 403).await;
    change(&a, "admin", sync.clone(), 200).await;
    let book = read(&a, "admin").await["finance"].clone();
    assert!(book["delta"].as_array().unwrap().is_empty());
    assert!(book["summary"]["700"].as_i64().unwrap() < 0);
    change(&a, "admin", sync, 200).await;
    assert_eq!(
        book["entries"],
        read(&a, "admin").await["finance"]["entries"]
    );
    let mut post =
        json!({"action":"post","debit":"572","credit":"572","label":"Aportación","cents":5000});
    change(&a, "admin", post.clone(), 422).await;
    post["credit"] = json!("742");
    change(&a, "admin", post.clone(), 200).await;
    change(
        &a,
        "admin",
        json!({"action":"budget","code":"742","cents":6000}),
        200,
    )
    .await;
    change(&a, "admin", json!({"action":"close"}), 200).await;
    change(&a, "admin", post, 422).await;
    change(
        &a,
        "admin",
        json!({"action":"reopen","reason":"Corrección"}),
        200,
    )
    .await;
    let b = read(&a, "admin").await["finance"].clone();
    assert_eq!(b["summary"]["742"], -5000);
    let entry = b["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["credit"] == "742")
        .unwrap();
    let reverse = json!({"action":"reverse","id":entry["id"],"reason":"Error"});
    change(&a, "admin", reverse.clone(), 200).await;
    change(&a, "admin", reverse, 422).await;
    assert_eq!(read(&a, "admin").await["finance"]["summary"]["742"], 0);
}
#[tokio::test]
async fn expense_approval_has_separate_reviewer_and_scope() {
    let a = setup().await;
    let claim = json!({"action":"request","label":"Materiales","cents":450});
    change(&a, "admin", claim.clone(), 200).await;
    assert!(
        read(&a, "soc").await["finance"]["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    change(&a, "admin", json!({"action":"close"}), 422).await;
    let id = read(&a, "admin").await["finance"]["entries"][0]["id"].clone();
    let review = json!({"action":"review","id":id,"approve":true});
    change(&a, "admin", review.clone(), 422).await;
    change(&a, "second", review.clone(), 200).await;
    change(&a, "second", review, 422).await;
    change(&a, "soc", claim, 200).await;
    let d = read(&a, "soc").await;
    assert!(d["finance"]["summary"].is_null());
    assert_eq!(d["finance"]["entries"][0]["status"], "requested");
    assert_eq!(read(&a, "admin").await["finance"]["summary"]["6291"], 450);
}

#[tokio::test]
async fn calendar_compares_only_posted_net_amounts_for_each_season_and_club() {
    let p = init("sqlite::memory:").await.unwrap();
    common::fixture(&p, "admin", "admin", None).await;
    common::fixture(&p, "soc", "socio", Some(1)).await;
    let year = seed::current();
    for (org, y, d, c, cents, state) in [
        ("lluna", year - 1, "570", "700", 6000, "posted"),
        ("lluna", year - 1, "600", "400", 1500, "posted"),
        ("lluna", year - 1, "629", "570", 1200, "rejected"),
        ("lluna", year, "6291", "570", 2500, "requested"),
        ("lluna", year, "572", "741", 10000, "posted"),
        ("lluna", year, "741", "572", 400, "posted"),
        ("lluna", year, "629", "570", 2200, "posted"),
        ("lluna", year, "570", "629", 200, "posted"),
        ("lluna", year, "600", "629", 1500, "posted"),
        ("lluna", year, "570", "572", 5000, "posted"),
        ("alba", year, "572", "700", 55555, "posted"),
    ] {
        sqlx::query("INSERT INTO journal(org,yr,id,instant,actor,label,debit,credit,cents,status) VALUES($1,$2,$3,0,'admin','Prueba',$4,$5,$6,$7)")
           .bind(org).bind(y).bind(Uuid::new_v4().to_string()).bind(d).bind(c).bind(i64::from(cents)).bind(state).execute(&p).await.unwrap();
    }
    let a = app(p);
    let data = read(&a, "admin").await;
    let terms = &data["club"]["calendar"];
    for (i, (income, expenses, posted)) in [(9600, 2000, 6), (6000, 1500, 2), (0, 0, 0)]
        .into_iter()
        .enumerate()
    {
        assert_eq!(terms[i]["yr"], year - i as i64);
        assert_eq!(terms[i]["income"], income);
        assert_eq!(terms[i]["expenses"], expenses);
        assert_eq!(terms[i]["posted"], posted);
    }
    assert!(read(&a, "soc").await["club"]["calendar"].is_null());
    let history = call(
        &a,
        &format!("/api/demo/lluna/{}", year - 1),
        "admin",
        Value::Null,
        200,
    )
    .await
    .0;
    assert_eq!(history["club"]["calendar"], *terms);
    let total = |group: char| {
        data["finance"]["summary"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(k, _)| k.starts_with(group))
            .map(|(_, n)| n.as_i64().unwrap())
            .sum::<i64>()
    };
    assert_eq!(-total('7'), 9600);
    assert_eq!(total('6'), 2000);
}

#[tokio::test]
async fn evidence_scope_and_separate_approval_disbursements_and_corrections() {
    let a = setup().await;
    let ask = json!({"action":"request","label":"Material para la barra","cents":450,
        "proof":{"mime":"application/pdf","base64":"JVBERi0xLjQ="}});
    let id = change(&a, "admin", ask, 200).await["id"].clone();
    let path = format!(
        "/api/finance/lluna/{}/{}",
        seed::current(),
        id.as_str().unwrap()
    );
    call(&a, &path, "soc", json!({}), 403).await;
    assert_eq!(
        call(&a, &path, "second", json!({}), 200).await.0["data"],
        "JVBERi0xLjQ="
    );
    assert!(!read(&a, "admin").await.to_string().contains("JVBERi0xLjQ="));
    let approve = json!({"action":"review","id":id,"approve":true});
    change(&a, "admin", approve.clone(), 422).await;
    change(&a, "second", approve, 200).await;
    let book = read(&a, "second").await["finance"].clone();
    assert_eq!(book["claims"][0]["status"], "approved");
    assert_eq!(book["summary"]["6291"], 450);
    assert_eq!(book["summary"]["410"], -450);
    assert!(book["summary"]["572"].is_null());
    let pay = |n: i64, r: &str| json!({"action":"pay_claim","id":id,"method":"bank","cents":n,"reference":r});
    change(&a, "admin", pay(100, "B01"), 403).await;
    let p = change(&a, "second", pay(100, "B01"), 200).await["id"].clone();
    change(&a, "second", pay(100, " b01 "), 422).await;
    change(&a, "second", pay(351, "B02"), 422).await;
    change(
        &a,
        "second",
        json!({"action":"reverse","id":p,"reason":"Corrección"}),
        422,
    )
    .await;
    change(
        &a,
        "second",
        json!({"action":"reverse","id":id,"reason":"Corrección"}),
        422,
    )
    .await;
    change(&a, "second", json!({"action":"close"}), 422).await;
    let book = read(&a, "second").await["finance"].clone();
    assert_eq!(book["claims"][0]["status"], "partial");
    assert_eq!(book["claims"][0]["pending"], 350);
    assert_eq!(book["summary"]["572"], -100);
    change(&a, "second", pay(350, "B02"), 200).await;
    let undo = json!({"action":"undo_payment","id":p,"reason":"Transferencia devuelta"});
    change(&a, "admin", undo.clone(), 403).await;
    change(&a, "second", undo.clone(), 200).await;
    change(&a, "second", undo, 422).await;
    change(&a, "second", pay(100, "B03"), 200).await;
    let book = read(&a, "second").await["finance"].clone();
    assert_eq!(book["claims"][0]["status"], "paid");
    assert_eq!(book["summary"]["572"], -450);
    assert_eq!(book["summary"]["410"], 0);
    assert_eq!(book["summary"]["6291"], 450);
    change(&a, "second", json!({"action":"close"}), 200).await;
}

async fn drawer(a: &Router, change: Value) -> Value {
    let revision = read(a, "admin").await["revision"].clone();
    call(
        a,
        &format!("/api/pos/lluna/{}", seed::current()),
        "admin",
        json!({"revision":revision,"change":change}),
        200,
    )
    .await
    .0
}
#[tokio::test]
async fn cash_claim_uses_open_drawer_and_correction_never_rewrites_a_count() {
    let a = setup().await;
    let id = change(
        &a,
        "soc",
        json!({"action":"request","label":"Carteles","cents":2400}),
        200,
    )
    .await["id"]
        .clone();
    change(
        &a,
        "admin",
        json!({"action":"review","id":id,"approve":true}),
        200,
    )
    .await;
    drawer(&a, json!({"action":"integration","enabled":true})).await;
    let open = json!({"action":"open","site":"main","cents":2000});
    let first = drawer(&a, open.clone()).await["id"].clone();
    let pay = |n: i64, t: Value| json!({"action":"pay_claim","id":id,"method":"cash","reference":"Caja 001","cents":n,"till":t});
    change(&a, "admin", pay(100, Value::Null), 422).await;
    change(&a, "admin", pay(2001, first.clone()), 422).await;
    let p = change(&a, "admin", pay(1250, first.clone()), 200).await["id"].clone();
    let user = read(&a, "soc").await;
    let mine = &user["finance"]["claims"][0];
    assert_eq!(mine["paid"], 1250);
    assert_eq!(mine["pending"], 1150);
    assert!(mine["payments"][0].get("memo").is_none());
    assert!(mine.get("reviewer").is_none());
    let state = read(&a, "admin").await;
    assert_eq!(state["pos"]["tills"][0]["breakdown"]["expense"], -1250);
    assert_eq!(state["pos"]["tills"][0]["expected"], 750);
    drawer(
        &a,
        json!({"action":"close","id":first,"cents":750,"note":""}),
    )
    .await;
    drawer(&a, json!({"action":"integration","enabled":false})).await;
    let second = drawer(&a, open).await["id"].clone();
    let undo =
        |t: Value| json!({"action":"undo_payment","id":p,"till":t,"reason":"Dinero reintegrado"});
    change(&a, "admin", undo(first.clone()), 422).await;
    change(&a, "admin", undo(Value::Null), 422).await;
    change(&a, "admin", undo(second.clone()), 200).await;
    let state = read(&a, "admin").await;
    let drawers = state["pos"]["tills"].as_array().unwrap();
    assert_eq!(
        drawers.iter().find(|t| t["id"] == first).unwrap()["expected"],
        750
    );
    assert_eq!(
        drawers.iter().find(|t| t["id"] == second).unwrap()["expected"],
        3250
    );
    assert_eq!(state["finance"]["summary"]["570"], 0);
    change(
        &a,
        "admin",
        json!({"action":"reverse","id":id,"reason":"Solicitud errónea"}),
        200,
    )
    .await;
    assert_eq!(
        read(&a, "soc").await["finance"]["claims"][0]["status"],
        "reversed"
    );
}
#[tokio::test]
async fn withdrawal_and_rejection_are_not_postings() {
    let a = setup().await;
    let request = json!({"action":"request","cents":400,"label":"Material"});
    let id = change(&a, "soc", request.clone(), 200).await["id"].clone();
    let withdraw = json!({"action":"withdraw","id":id});
    change(&a, "second", withdraw.clone(), 422).await;
    change(&a, "soc", withdraw, 200).await;
    change(
        &a,
        "admin",
        json!({"action":"review","id":id,"approve":true}),
        422,
    )
    .await;
    let id = change(&a, "soc", request, 200).await["id"].clone();
    let reject = |reason: &str| json!({"action":"review","id":id,"approve":false,"reason":reason});
    change(&a, "admin", reject(""), 422).await;
    change(&a, "admin", reject("Falta la factura"), 200).await;
    let state = read(&a, "soc").await;
    let rows = state["finance"]["claims"].as_array().unwrap();
    assert!(rows.iter().any(|a| a["status"] == "withdrawn"));
    assert!(
        rows.iter()
            .any(|a| a["decision"] == "Falta la factura" && a["status"] == "rejected")
    );
    assert!(read(&a, "admin").await["finance"]["summary"]["6291"].is_null());
}
