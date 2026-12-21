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
