use super::*;
async fn fixture() -> Router {
    let p = init("sqlite::memory:").await.unwrap();
    for (id, roles, member) in [
        ("admin", "admin", None),
        ("soc", "socio", Some(1)),
        ("kid", "socio", Some(3)),
        ("other", "socio", Some(4)),
        ("cash", "cajero", None),
    ] {
        common::fixture(&p, id, roles, member).await;
    }
    app(p)
}
fn path(y: i64) -> String {
    format!("/api/club/lluna/{}", seed::current() + y)
}
async fn read(a: &Router, y: i64, who: &str) -> Value {
    call(
        a,
        &format!("/api/demo/lluna/{}", seed::current() + y),
        who,
        Value::Null,
        200,
    )
    .await
    .0
}
async fn edit(a: &Router, y: i64, who: &str, change: Value, status: u16) {
    let rev = read(a, 0, "admin").await["revision"].clone();
    call(
        a,
        &path(y),
        who,
        json!({"revision":rev,"change":change}),
        status,
    )
    .await;
}
async fn prepare(a: &Router) {
    let y = seed::current();
    edit(a,0,"admin",json!({"action":"season","begins":format!("{y}-09-01"),"finishes":format!("{}-08-31",y+1),"create":true}),200).await;
}
#[tokio::test]
async fn per_club_calendars_and_renewals_keep_history() {
    let a = fixture().await;
    let original = read(&a, 0, "admin").await;
    let y = seed::current();
    let wrong = json!({"action":"season","begins":format!("{y}-08-31"),"finishes":format!("{y}-12-31"),"create":true});
    edit(&a, 0, "soc", wrong.clone(), 403).await;
    edit(&a, 0, "admin", wrong, 422).await;
    edit(&a,0,"admin",json!({"action":"season","begins":format!("{y}-05-01"),"finishes":format!("{y}-08-31"),"create":false}),422).await;
    prepare(&a).await;
    call(
        &a,
        &format!("/api/demo/lluna/{}", y + 1),
        "soc",
        Value::Null,
        403,
    )
    .await;
    assert_eq!(
        call(&a, "/api/demo", "soc", Value::Null, 200).await.0["orgs"][0]["years"][0],
        y
    );
    let open = json!({"action":"activate","renew":true,"catalog":true});
    edit(&a, 0, "admin", open.clone(), 422).await;
    edit(&a, 1, "admin", open, 200).await;
    let s = read(&a, 1, "admin").await;
    for k in ["members", "fees", "entries", "items"] {
        assert_eq!(original[k], read(&a, 0, "admin").await[k]);
    }
    assert_eq!(s["members"], original["members"]);
    assert_eq!(s["fees"][0]["due"], original["fees"][0]["due"]);
    assert!(
        s["fees"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["paid"] == 0 && f["balance"] == 0)
    );
    assert_eq!(s["entries"], json!([]));
    assert_eq!(s["items"][0]["stock"], 0);
    assert_eq!(s["club"]["events"], json!([]));
    assert_eq!(
        call(&a, "/api/demo", "soc", Value::Null, 200).await.0["orgs"][0]["active"],
        y + 1
    );
    call(
        &a,
        &url("lluna"),
        "admin",
        json!({"action":"enrol","people":[["Joan",false]],"due":1000,"award":9}),
        422,
    )
    .await;
    let gate = call(
        &a,
        "/api/check/lluna",
        "admin",
        json!({"pass":original["members"][3]["pass"]}),
        200,
    )
    .await
    .0;
    assert_eq!(gate["paid"], false);
}
#[tokio::test]
async fn household_and_suspension_are_seasonal() {
    let a = fixture().await;
    let prev = read(&a, -1, "admin").await;
    let s = read(&a, 0, "admin").await;
    let mut people = vec![
        json!({"id":1,"fullname":"Iris","minor":false,"enabled":true}),
        json!({"id":2,"fullname":"Vicent","minor":false,"enabled":true}),
        json!({"id":3,"fullname":"Pau","minor":true,"enabled":false}),
        json!({"id":0,"fullname":"Eva","minor":true,"enabled":true}),
    ];
    let body = |p: &[Value]| json!({"action":"family","household":1,"people":p,"contact":"adult@example.invalid"});
    edit(&a, 0, "cash", body(&people), 403).await;
    people[1]["id"] = json!(4);
    edit(&a, 0, "admin", body(&people), 422).await;
    people[1]["id"] = json!(2);
    edit(&a, 0, "admin", body(&people), 200).await;
    let fresh = read(&a, 0, "admin").await;
    assert_eq!(fresh["members"][0]["fullname"], "Iris");
    assert_eq!(fresh["fees"], s["fees"]);
    assert_eq!(fresh["members"][180]["household"], 1);
    assert_eq!(fresh["club"]["contacts"][0][1], "adult@example.invalid");
    assert_eq!(prev["members"], read(&a, -1, "admin").await["members"]);
    assert_eq!(read(&a, 0, "kid").await["members"], json!([]));
    let soc = read(&a, 0, "soc").await;
    assert!(soc["club"].get("contacts").is_none());
    assert_eq!(soc["members"][2]["pass"], "");
    assert!(soc["members"][3]["pass"].as_str().unwrap().len() > 10);
    let qr = &s["members"][2]["pass"];
    call(&a, "/api/check/lluna", "admin", json!({"pass":qr}), 422).await;
    call(
        &a,
        &url("lluna"),
        "admin",
        json!({"action":"sale","pass":qr,"cart":{"agua":1},"key":Uuid::new_v4().to_string()}),
        422,
    )
    .await;
    call(
        &a,
        &path(0),
        "admin",
        json!({"revision":s["revision"],"change":body(&people)}),
        409,
    )
    .await;
}
#[tokio::test]
async fn import_validates_responsible_and_rolls_back_duplicate_references() {
    let a = fixture().await;
    let f = |k: &str, child: bool| json!({"reference":k,"people":[["Toni",child],["Mireia",true]],"due":30000,"award":120});
    let batch = |v: Vec<Value>| json!({"action":"import","families":v});
    edit(&a, 0, "admin", batch(vec![f("A", true)]), 422).await;
    edit(&a, 0, "admin", batch(vec![f("A", false)]), 200).await;
    edit(
        &a,
        0,
        "admin",
        batch(vec![f("B", false), f("a", false)]),
        422,
    )
    .await;
    let s = read(&a, 0, "admin").await;
    assert_eq!(s["members"].as_array().unwrap().len(), 182);
    assert_eq!(s["members"][181]["household"], 181);
    edit(&a, 0, "admin", batch(vec![f("B", false)]), 200).await;
}
#[tokio::test]
async fn applications_use_revocable_links_and_explicit_review() {
    let a = fixture().await;
    let cfg =
        json!({"action":"channels","requests":true,"manual":false,"imports":false,"invites":false});
    edit(&a, 0, "admin", cfg.clone(), 200).await;
    edit(
        &a,
        0,
        "admin",
        json!({"action":"import","families":[]}),
        403,
    )
    .await;
    call(
        &a,
        &url("lluna"),
        "admin",
        json!({"action":"enrol","people":[["Joan",false]],"due":1,"award":1}),
        403,
    )
    .await;
    call(&a,"/api/team/lluna","admin",json!({"action":"invite","email":"a@example.invalid","assignment":{"roles":["socio"],"member":1}}),422).await;
    let s = read(&a, 0, "admin").await;
    let request = json!({"code":s["club"]["policy"]["code"],"email":"test@example.invalid","people":[["Aina",false],["Pep",true]]});
    let preview = json!({"code":request["code"]});
    let target = call(&a, "/api/apply/preview", "", preview.clone(), 200)
        .await
        .0;
    assert_eq!(
        target,
        json!({"label":"Càbila La Lluna","yr":seed::current()})
    );
    for _ in 0..2 {
        call(&a, "/api/apply", "", request.clone(), 200).await;
    }
    let mut rotate = cfg;
    rotate["rotate"] = json!(true);
    edit(&a, 0, "admin", rotate, 200).await;
    call(&a, "/api/apply/preview", "", preview, 422).await;
    call(&a, "/api/apply", "", request, 422).await;
    let s = read(&a, 0, "admin").await;
    assert_eq!(s["club"]["requests"].as_array().unwrap().len(), 1);
    assert!(read(&a, 0, "cash").await["club"].get("requests").is_none());
    assert_eq!(s["members"].as_array().unwrap().len(), 180);
    prepare(&a).await;
    edit(
        &a,
        1,
        "admin",
        json!({"action":"activate","renew":false,"catalog":false}),
        422,
    )
    .await;
    let decision = json!({"action":"decide","id":s["club"]["requests"][0]["id"],"approve":true,"due":10000,"award":50});
    edit(&a, 0, "admin", decision.clone(), 200).await;
    edit(&a, 0, "admin", decision, 404).await;
    let s = read(&a, 0, "admin").await;
    assert_eq!(s["members"].as_array().unwrap().len(), 182);
    assert_eq!(s["club"]["requests"], json!([]));
}
#[tokio::test]
async fn event_capacity_privacy_and_minor_supervision() {
    let a = fixture().await;
    let year = seed::current();
    let event = |day: &str, capacity: i64| json!({"action":"event","event":{"begins":format!("{year}-{day}T18:00"),"finishes":format!("{year}-{day}T20:00"),"title":"Fiesta","place":"Sede","capacity":capacity}});
    edit(&a, 0, "admin", event("10-02", 1), 422).await;
    edit(&a, 0, "admin", event("08-31", 1), 200).await;
    let s = read(&a, 0, "admin").await;
    let id = &s["club"]["events"][3]["id"];
    let reserve = |member, going| json!({"action":"reserve","id":id,"member":member,"going":going});
    edit(&a, 0, "kid", reserve(3, true), 403).await;
    edit(&a, 0, "soc", reserve(2, true), 403).await;
    edit(&a, 0, "other", reserve(3, true), 403).await;
    edit(&a, 0, "soc", reserve(3, true), 200).await;
    let s = read(&a, 0, "other").await;
    assert_eq!(s["club"]["events"][3]["taken"], 1);
    assert_eq!(s["club"]["events"][3]["booked"], json!([]));
    edit(&a, 0, "other", reserve(4, true), 422).await;
    edit(&a, 0, "soc", reserve(3, false), 200).await;
    let path = path(0);
    let compete = |member| json!({"revision":0,"change":reserve(member,true)});
    let contend = |who: &'static str, member| {
        let a = a.clone();
        let p = path.clone();
        let b = compete(member);
        async move {
            let req = Request::post(p)
                .header("x-fila-client", "web")
                .header("content-type", "application/json")
                .header("cookie", format!("fila_session={who}"))
                .body(Body::from(b.to_string()))
                .unwrap();
            a.oneshot(req).await.unwrap().status().as_u16()
        }
    };
    let (x, y) = tokio::join!(contend("soc", 1), contend("other", 4));
    assert!(matches!((x, y), (200, 422) | (422, 200)));
    edit(&a, 0, "admin", json!({"action":"cancel","id":id}), 200).await;
    edit(&a, 0, "soc", reserve(1, true), 422).await;
}

#[tokio::test]
async fn individual_renewals_keep_qrs_and_are_atomic() {
    let a = fixture().await;
    let original = read(&a, 0, "admin").await;
    prepare(&a).await;
    edit(
        &a,
        1,
        "admin",
        json!({"action":"activate","renew":false,"catalog":false}),
        200,
    )
    .await;
    let empty = read(&a, 1, "admin").await;
    assert_eq!(empty["members"], json!([]));
    assert_eq!(empty["club"]["renewable"].as_array().unwrap().len(), 140);
    assert_eq!(read(&a, 1, "soc").await["club"]["renewable"], Value::Null);
    let body = |h: Vec<i64>| json!({"action":"renew","households":h});
    edit(&a, 1, "admin", body(vec![1]), 200).await;
    edit(&a, 1, "admin", body(vec![4, 1]), 422).await;
    let renewed = read(&a, 1, "admin").await;
    assert_eq!(renewed["members"].as_array().unwrap().len(), 3);
    assert_eq!(
        renewed["members"][0]["pass"],
        original["members"][0]["pass"]
    );
    assert_eq!(renewed["fees"][0]["paid"], 0);
    assert_eq!(
        read(&a, 1, "soc").await["fees"].as_array().unwrap().len(),
        1
    );
}
