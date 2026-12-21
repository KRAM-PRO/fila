use super::*;
use sqlx::AnyPool;
const PANEL: &str = "/api/platform";
const SUPPORT: &str = "/api/platform/support/lluna";
async fn fixtures() -> AnyPool {
    populate("sqlite::memory:").await
}
async fn populate(database: &str) -> AnyPool {
    let db = init(database).await.unwrap();
    common::fixture(&db, "central", "admin", None).await;
    sqlx::query("UPDATE account SET root=1,factor='fixture' WHERE uid='central'")
        .execute(&db)
        .await
        .unwrap();
    common::fixture(&db, "worker", "camarero,cajero", None).await;
    db
}
async fn command(a: &Router, b: Value, status: u16) -> Value {
    call(a, PANEL, "central", b, status).await.0
}
#[tokio::test]
async fn platform_control_is_scoped_and_honours_suspension() {
    let db = fixtures().await;
    let a = app(db.clone());
    let path = url("lluna");
    call(&a, PANEL, "", Value::Null, 401).await;
    call(&a, PANEL, "worker", Value::Null, 403).await;
    let d = command(&a, Value::Null, 200).await;
    assert_eq!(d["members"], 500);
    assert!(!d.to_string().contains("@example.invalid"));
    assert_eq!(d["orgs"].as_array().unwrap().len(), 3);
    let status = |version, paused| json!({"action":"state","org":"lluna","version":version,"paused":paused,"reason":"Cambio de temporada"});
    call(&a, PANEL, "worker", status(1, true), 403).await;
    command(&a, status(1, true), 200).await;
    for actor in ["worker", "central"] {
        call(&a, &path, actor, Value::Null, 403).await;
        call(&a, "/api/team/lluna", actor, Value::Null, 403).await;
    }
    let index = call(&a, "/api/demo", "central", Value::Null, 200).await.0;
    assert_eq!(index["orgs"], json!([]));
    command(&a, status(1, false), 409).await;
    command(&a, status(2, false), 200).await;
    let options = |disabled: Value| json!({"action":"configure","org":"lluna","version":3,"locale":"va","disabled":disabled,"labels":{"wallet":"El meu carnet"}});
    command(&a, options(json!(["unknown"])), 422).await;
    command(&a, options(json!(["bar", "tpv", "gate", "wallet"])), 200).await;
    let data = call(&a, &path, "central", Value::Null, 200).await.0;
    assert_eq!(data["rights"]["locale"], "va");
    assert_eq!(data["rights"]["labels"]["wallet"], "El meu carnet");
    assert!(!data["season"]["methods"].as_str().unwrap().contains("TPV"));
    assert_eq!(data["members"][0]["pass"], "");
    for actor in ["worker", "central"] {
        call(&a,&path,actor,json!({"action":"sale","pass":"code","cart":{"agua":1},"key":Uuid::new_v4().to_string()}),403).await;
        call(&a,&path,actor,json!({"action":"payment","member":1,"cents":100,"method":"TPV","key":Uuid::new_v4().to_string()}),403).await;
    }
    call(
        &a,
        "/api/check/lluna",
        "central",
        json!({"pass":"code"}),
        403,
    )
    .await;
}
#[tokio::test]
async fn handing_over_revokes_direct_access_and_requires_approval() {
    let db = fixtures().await;
    let a = app(db.clone());
    call(
        &a,
        "/api/team/lluna",
        "central",
        json!({"action":"update","uid":"worker","assignment":{"roles":["admin"]}}),
        200,
    )
    .await;
    call(&a, &url("lluna"), "central", Value::Null, 403).await;
    call(&a, "/api/team/lluna", "central", Value::Null, 403).await;
    call(
        &a,
        SUPPORT,
        "central",
        json!({"action":"request","reason":"Comprobar el catálogo"}),
        200,
    )
    .await;
    let info = call(&a, "/api/team/lluna", "worker", Value::Null, 200)
        .await
        .0;
    let ticket = &info["support"]["ticket"];
    let approve = json!({"action":"approve","ticket":ticket});
    let view = json!({"action":"inspect","ticket":ticket});
    call(&a, SUPPORT, "central", approve.clone(), 403).await;
    call(&a, SUPPORT, "central", view.clone(), 403).await;
    call(&a, SUPPORT, "worker", approve, 200).await;
    let result = call(&a, SUPPORT, "central", view.clone(), 200).await.0;
    assert_eq!(result["accounts"], 1);
    assert!(result.get("members").is_none());
    call(&a, &url("lluna"), "central", Value::Null, 403).await;
    call(
        &a,
        SUPPORT,
        "worker",
        json!({"action":"close","ticket":ticket}),
        200,
    )
    .await;
    call(&a, SUPPORT, "central", view, 403).await;
    assert!(
        command(&a, Value::Null, 200).await["events"]
            .to_string()
            .contains("Consulta de diagnóstico")
    );
}
#[tokio::test]
async fn isolated_demo_and_targeted_messages() {
    let a = app(fixtures().await);
    call(&a,"/api/organizations","central",json!({"org":"test","label":"Aula","starts":"2026-01-01","ends":"2027-01-01","sample":true}),200).await;
    let msg =
        json!({"action":"publish","title":"Aviso","body":"Prueba de barra","days":1,"org":"test"});
    command(&a, msg, 200).await;
    let demo = call(&a, &url("test"), "central", Value::Null, 200).await.0;
    assert_eq!(demo["members"].as_array().unwrap().len(), 45);
    let id = &demo["notices"][0]["id"];
    assert!(id.is_string());
    let other = call(&a, &url("lluna"), "worker", Value::Null, 200).await.0;
    assert_eq!(other["notices"], json!([]));
    command(&a, json!({"action":"withdraw","id":id}), 200).await;
    assert_eq!(
        call(&a, &url("test"), "central", Value::Null, 200).await.0["notices"],
        json!([])
    );
}
#[tokio::test]
async fn snapshots_are_encrypted_and_recovered_separately() {
    use argon2::{Argon2, PasswordHasher, password_hash::SaltString};

    let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
    std::fs::create_dir(&dir).unwrap();
    let db = populate(&format!("sqlite://{}/test.sqlite?mode=rwc", dir.display())).await;
    let pw = Uuid::new_v4().to_string();
    let hash = Argon2::default()
        .hash_password(pw.as_bytes(), &SaltString::generate(&mut rand::rngs::OsRng))
        .unwrap()
        .to_string();
    sqlx::query("UPDATE account SET password_hash=$1 WHERE root=1")
        .bind(hash)
        .execute(&db)
        .await
        .unwrap();
    let a = fila_api::app_with_storage(db.clone(), fila_api::auth::Vault::temporary(), dir.clone());
    let path = "/api/platform/backup";
    call(&a, path, "worker", json!({"action":"create"}), 403).await;
    let result = call(&a, path, "central", json!({"action":"create"}), 200)
        .await
        .0;
    let id = &result["id"];
    let panel = command(&a, Value::Null, 200).await;
    assert_eq!(panel["backups"][0]["id"], *id);
    let file = dir
        .join("copias")
        .join(panel["instance"].as_str().unwrap())
        .join(format!("{}.fila", id.as_str().unwrap()));
    let content = std::fs::read_to_string(&file).unwrap();
    assert!(!content.contains("SQLite format"));
    let verify = json!({"action":"verify","id":id});
    call(&a, path, "central", verify.clone(), 200).await;
    call(
        &a,
        path,
        "central",
        json!({"action":"restore","password":"incorrecta","id":id}),
        422,
    )
    .await;
    let r = call(
        &a,
        path,
        "central",
        json!({"action":"restore","password":pw,"id":id}),
        200,
    )
    .await
    .0;
    let recovered = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(dir.join(r["file"].as_str().unwrap()))
            .read_only(true),
    )
    .await
    .unwrap();
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM access_session),(SELECT COUNT(*) FROM demo_member)",
    )
    .fetch_one(&recovered)
    .await
    .unwrap();
    assert_eq!(counts, (0, 500));
    recovered.close().await;
    std::fs::write(&file, format!("A{content}")).unwrap();
    call(&a, path, "central", verify, 422).await;
    call(&a, PANEL, "central", Value::Null, 200).await;
    db.close().await;
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn session_receipts_are_scoped_monotonic_and_removed_on_logout() {
    let a = app(fixtures().await);
    let path = "/api/sync/lluna";
    let receipt = |n| json!({"revision":n});
    call(&a, "/api/sync/alba", "worker", receipt(1), 403).await;
    call(&a, path, "worker", receipt(1000), 422).await;
    call(&a, path, "worker", receipt(1), 200).await;
    let summary = command(&a, Value::Null, 200).await;
    assert_eq!(summary["sync"][0][1], 1);
    assert_eq!(summary["sync"][0][2], 0);
    call(&a,&url("lluna"),"worker",json!({"action":"payment","key":Uuid::new_v4().to_string(),"member":1,"method":"Efectivo","cents":100}),200).await;
    assert_eq!(command(&a, Value::Null, 200).await["sync"][0][2], 1);
    call(&a, path, "worker", receipt(2), 200).await;
    call(&a, path, "worker", receipt(1), 200).await;
    assert_eq!(command(&a, Value::Null, 200).await["sync"][0][2], 0);
    call(&a, "/api/auth/logout", "worker", json!({}), 200).await;
    assert_eq!(command(&a, Value::Null, 200).await["sync"], json!([]));
}
#[tokio::test]
async fn changing_providers_preserves_tenant_preferences_and_last_method() {
    let a = app(fixtures().await);
    let ops = |v, d: Value| json!({"action":"configure","org":"lluna","version":v,"locale":"es","disabled":d,"labels":{}});
    let settings = |methods: Value| json!({"action":"settings","accent":"#126653","emblem":"luna","starts":"2026-03-01","ends":"2027-03-01","methods":methods});
    let p = &url("lluna");
    call(&a, p, "central", settings(json!(["TPV"])), 200).await;
    command(&a, ops(1, json!(["tpv"])), 422).await;
    call(&a, p, "central", settings(json!(["TPV", "Efectivo"])), 200).await;
    command(&a, ops(1, json!(["tpv"])), 200).await;
    call(&a, p, "central", settings(json!(["TPV"])), 422).await;
    call(&a, p, "central", settings(json!(["Efectivo"])), 200).await;
    command(&a, ops(2, json!([])), 200).await;
    let d = call(&a, p, "central", Value::Null, 200).await.0;
    assert_eq!(d["season"]["methods"], "Efectivo,TPV");
}

#[tokio::test]
async fn restored_account_can_replace_recovery_codes_with_a_fresh_factor() {
    let db = init("sqlite::memory:").await.unwrap();
    let a = app(db.clone());
    let email = "recovery@example.invalid";
    let password = Uuid::new_v4().to_string();
    let setup = call(&a, "/api/auth/start", "", json!({"email":email}), 200)
        .await
        .0;
    let otp = TOTP::from_url(setup["uri"].as_str().unwrap()).unwrap();
    let (old,sid)=call(&a,"/api/auth/register","",json!({"email":email,"name":"Cuenta de prueba","password":password,"ticket":setup["ticket"],"code":otp.generate_current().unwrap()}),200).await;
    sqlx::query("DELETE FROM recovery_code")
        .execute(&db)
        .await
        .unwrap();
    let renew = |code: &str| json!({"action":"recovery","current":password,"code":code});
    call(&a, "/api/auth/account", &sid, renew("incorrecto"), 422).await;
    // Simulate the passage of one TOTP period without sleeping.
    sqlx::query("UPDATE account SET last_code=last_code-1")
        .execute(&db)
        .await
        .unwrap();
    let result = call(
        &a,
        "/api/auth/account",
        &sid,
        renew(&otp.generate_current().unwrap()),
        200,
    )
    .await
    .0;
    assert_eq!(result["codes"].as_array().unwrap().len(), 6);
    let login = |c: &Value| json!({"email":email,"password":password,"code":c});
    call(&a, "/api/auth/login", "", login(&old["codes"][0]), 422).await;
    call(&a, "/api/auth/login", "", login(&result["codes"][0]), 200).await;
}

#[tokio::test]
async fn draft_subscriptions_are_root_only_and_never_charged() {
    let db = fixtures().await;
    let a = app(db.clone());
    let plan = json!({"name":"Prueba","basis":"event","cents":15000,"threshold":100,"discount":500,"commission":150});
    let settings = json!({"action":"configure","org":"lluna","version":1,"locale":"es","disabled":[],"labels":{"offline":"Terminales"},"plan":plan});
    let mut invalid = settings.clone();
    invalid["plan"]["discount"] = json!(10001);
    command(&a, invalid, 422).await;
    call(&a, PANEL, "worker", settings.clone(), 403).await;
    let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demo_entry")
        .fetch_one(&db)
        .await
        .unwrap();
    command(&a, settings, 200).await;
    let d = command(&a, Value::Null, 200).await;
    for o in d["orgs"].as_array().unwrap() {
        if o["org"] == "lluna" {
            assert_eq!(o["plan"], plan)
        } else {
            assert!(o["plan"].is_null())
        }
    }
    call(&a, "/api/menu/lluna", "worker", json!({"locale":"en"}), 200).await;
    call(
        &a,
        "/api/menu/lluna",
        "worker",
        json!({"locale":"other"}),
        422,
    )
    .await;
    call(
        &a,
        "/api/menu/torres",
        "worker",
        json!({"locale":"va"}),
        403,
    )
    .await;
    for (actor, lang) in [("worker", "en"), ("central", "es")] {
        let d = call(&a, &url("lluna"), actor, Value::Null, 200).await.0;
        assert_eq!(d["rights"]["locale"], lang);
        assert!(d["rights"]["plan"].is_null());
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM demo_entry")
            .fetch_one(&db)
            .await
            .unwrap(),
        before
    );
}

#[tokio::test]
async fn translations_are_scoped_versioned_and_follow_membership() {
    let db = fixtures().await;
    common::fixture(&db, "manager", "admin", None).await;
    let a = app(db);
    let path = "/api/languages/lluna";
    let menu = "/api/menu/lluna";
    let pack = json!({"version":1,"code":"fr","base":"en","name":"Français","terms":{"Mi carnet":"Ma carte"},"make_default":true});
    call(&a, path, "worker", Value::Null, 403).await;
    call(&a, path, "worker", pack.clone(), 403).await;
    call(&a, "/api/languages/torres", "manager", pack.clone(), 403).await;
    for terms in [json!({"__proto__":"bad"}), json!({"Mi carnet":"<script>"})] {
        let mut bad = pack.clone();
        bad["terms"] = terms;
        call(&a, path, "manager", bad, 422).await;
    }
    call(&a, path, "manager", pack.clone(), 200).await;
    call(&a, path, "central", pack, 409).await;
    let index = call(&a, "/api/demo", "worker", Value::Null, 200).await.0;
    let org = &index["orgs"][0];
    assert_eq!(org["rights"]["locale"], "fr");
    assert_eq!(org["languages"]["choice"], "");
    assert_eq!(org["languages"]["terms"]["Mi carnet"], "Ma carte");
    assert_eq!(org["languages"]["options"]["fr"]["base"], "en");
    call(&a, menu, "manager", json!({"locale":"en"}), 200).await;
    call(&a, menu, "worker", json!({"locale":"fr"}), 200).await;
    let delete = |v| json!({"version":v,"code":"fr","remove":true});
    call(&a, path, "central", delete(2), 422).await;
    call(&a,path,"manager",json!({"version":2,"code":"va","base":"va","name":"Valencià","terms":{"Socios y cuotas":"La nostra gent"},"make_default":true}),200).await;
    call(&a, path, "central", delete(3), 200).await;
    call(&a, menu, "worker", json!({"locale":"fr"}), 422).await;
    for (actor, choice, lang) in [("worker", "", "va"), ("manager", "en", "en")] {
        let d = call(&a, "/api/demo", actor, Value::Null, 200).await.0;
        assert_eq!(d["orgs"][0]["rights"]["locale"], lang);
        assert_eq!(d["orgs"][0]["languages"]["choice"], choice);
    }
}

#[tokio::test]
async fn protected_prompts_ignore_old_overrides_and_reject_new_changes() {
    let db = fixtures().await;
    let key = "Pago confirmado";
    let old = json!({"Pago confirmado":"Pendiente","Mi carnet":"Mi tarjeta"});
    sqlx::query("INSERT INTO language_pack(org,code,name,base,terms) VALUES('lluna','es','Castellano','es',$1)")
        .bind(old.to_string()).execute(&db).await.unwrap();
    let a = app(db);
    let path = "/api/languages/lluna";
    let board = call(&a, path, "central", Value::Null, 200).await.0;
    assert!(board["packs"]["es"]["terms"].get(key).is_none());
    let index = call(&a, "/api/demo", "worker", Value::Null, 200).await.0;
    let terms = &index["orgs"][0]["languages"]["terms"];
    assert_eq!(terms["Mi carnet"], "Mi tarjeta");
    assert!(terms.get(key).is_none());
    let attempt =
        json!({"version":board["version"],"code":"es","base":"es","name":"Castellano","terms":old});
    call(&a, path, "central", attempt, 422).await;
    let after = call(&a, path, "central", Value::Null, 200).await.0;
    assert_eq!(after["version"], board["version"]);
}

#[tokio::test]
async fn service_totals_require_a_separate_grant_and_exclude_other_tenants() {
    let db = fixtures().await;
    let a = app(db.clone());
    let local = json!({"action":"overview"});
    let panel = command(&a, Value::Null, 200).await;
    assert_eq!(panel["tasks"]["rows"].as_array().unwrap().len(), 5);
    assert!(panel.get("operations").is_none());
    call(&a, SUPPORT, "worker", local.clone(), 403).await;
    call(
        &a,
        "/api/team/lluna",
        "central",
        json!({
            "action":"update","uid":"worker","assignment":{"roles":["admin"]}
        }),
        200,
    )
    .await;
    call(&a, SUPPORT, "central", local.clone(), 403).await;
    let yr = seed::current();
    let stamp = fila_api::auth::now();
    for (org, y, key) in [
        ("lluna", yr, "one"),
        ("lluna", yr - 1, "old"),
        ("torres", yr, "other"),
    ] {
        sqlx::query("INSERT INTO print_device(org,yr,id,label,kind,site,zone,width,automatic,fingerprint,created)
            VALUES($1,$2,$3,'Private device name','ticket','main','',80,0,$3,$4)")
            .bind(org).bind(y).bind(key).bind(stamp).execute(&db).await.unwrap();
        sqlx::query("INSERT INTO print_job VALUES ($1,$2,$3,$3,'sale','private-note','worker',$4,'taken',$4)")
            .bind(org).bind(y).bind(key).bind(stamp-90).execute(&db).await.unwrap();
    }
    sqlx::query("INSERT INTO payment_terminal VALUES ('lluna','hidden-key','stripe-live',1,'private-settings',0)")
        .execute(&db).await.unwrap();
    sqlx::query("INSERT INTO sale_access(org,yr,terminal,mobile,bar,physical) VALUES ('lluna',$1,'hidden-key',1,0,1)")
        .bind(yr).execute(&db).await.unwrap();
    let summary = call(&a, SUPPORT, "worker", local, 200).await.0;
    assert_eq!(summary["merchant"]["provider"], "stripe");
    assert_eq!(summary["merchant"]["reader"], true);
    assert_eq!(summary["merchant"]["bar"], false);
    let list = summary["rows"].as_array().unwrap();
    assert_eq!(list.len(), 12);
    let print = list.iter().find(|r| r["service"] == "printing").unwrap();
    assert_eq!(print["review"], 1);
    assert_eq!(print["pending"], 0);
    for marker in [
        "private-settings",
        "Private device name",
        "hidden-key",
        "private-note",
        "worker",
        "@example.invalid",
    ] {
        assert!(!summary.to_string().contains(marker));
    }
    for extended in [true, false] {
        call(
            &a,
            SUPPORT,
            "central",
            json!({"action":"request","reason":"Diagnóstico de red"}),
            200,
        )
        .await;
        let info = call(&a, "/api/team/lluna", "worker", Value::Null, 200)
            .await
            .0;
        assert_eq!(info["support"]["operations"], 0);
        let ticket = &info["support"]["ticket"];
        let inspect = json!({"action":"inspect","ticket":ticket});
        call(&a, SUPPORT, "central", inspect.clone(), 403).await;
        let mut grant = json!({"action":"approve","ticket":ticket});
        if extended {
            grant["operations"] = json!(true);
        }
        call(&a, SUPPORT, "worker", grant, 200).await;
        let view = call(&a, SUPPORT, "central", inspect.clone(), 200).await.0;
        assert_eq!(view.get("operations").is_some(), extended);
        if extended {
            assert_eq!(view["operations"]["rows"], summary["rows"]);
            assert_eq!(view["operations"]["merchant"], summary["merchant"]);
        }
        // An expired request must not pass its scope to the next approval.
        sqlx::query("UPDATE support_request SET until_at=0 WHERE org='lluna'")
            .execute(&db)
            .await
            .unwrap();
        call(&a, SUPPORT, "central", inspect, 403).await;
    }
}

#[tokio::test]
async fn sales_overview_counts_active_guest_and_mixed_tickets_once() {
    let db = fixtures().await;
    let a = app(db.clone());
    let total = command(&a, Value::Null, 200).await["sales"]
        .as_i64()
        .unwrap();
    for (key, n, guest, voided) in [
        ("sale-guest", 80001_i64, "guest", 0_i64),
        ("sale-member", 80002_i64, "", 0_i64),
        ("sale-voided", 80003_i64, "", 1_i64),
    ] {
        sqlx::query("INSERT INTO sale_ticket(org,yr,id,number,member,operator,site,till,meeting,instant,channel,place,detail,note,points,cents,method,payload,guest,voided)
            VALUES('lluna',$1,$2,$3,$4,'worker','main','','',100,'bar','','[]','',2,100,'Efectivo','',$5,$6)")
            .bind(seed::current()).bind(key).bind(n).bind(i64::from(guest.is_empty())).bind(guest)
            .bind(voided).execute(&db).await.unwrap();
        if guest.is_empty() {
            sqlx::query("INSERT INTO demo_entry VALUES('lluna',$1,$2,1,100,0,-2,'Puntos','','')")
                .bind(seed::current())
                .bind(key)
                .execute(&db)
                .await
                .unwrap();
        }
    }
    assert_eq!(command(&a, Value::Null, 200).await["sales"], total + 2);
}
