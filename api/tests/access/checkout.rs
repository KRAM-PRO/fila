use super::*;
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD as B64},
};
use openssl::{
    hash::MessageDigest,
    pkey::PKey,
    sign::Signer,
    symm::{Cipher, encrypt},
};

const KEY: &str = "ClaveFicticiaDePruebaParaTPV";
const KEY2: &str = "OtraClavePruebaDelTerminal";
fn terminal(key: &str) -> Value {
    json!({"action":"terminal","config":{"fuc":"999008881","terminal":"001","key":key,"origin":"https://demo.example.invalid","bizum":true}})
}
fn order(channel: &str, cents: i64) -> Value {
    json!({"action":"payment","method":"TPV","channel":channel,"member":1,"cents":cents,"key":Uuid::new_v4().to_string()})
}
struct Notice {
    path: String,
    code: String,
    cents: String,
}
impl Notice {
    fn from(v: &Value) -> Self {
        let checkout = &v["checkout"];
        assert_eq!(
            checkout["action"],
            "https://sis-t.redsys.es:25443/sis/realizarPago"
        );
        assert_eq!(checkout["fields"]["Ds_SignatureVersion"], "HMAC_SHA512_V2");
        let raw = B64
            .decode(
                checkout["fields"]["Ds_MerchantParameters"]
                    .as_str()
                    .unwrap(),
            )
            .unwrap();
        let data: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(data["DS_MERCHANT_ORDER"], checkout["order"]);
        assert_eq!(
            data["DS_MERCHANT_PAYMETHODS"],
            if checkout["channel"] == "redsys_card" {
                "C"
            } else {
                "z"
            }
        );
        let dest = data["DS_MERCHANT_MERCHANTURL"].as_str().unwrap();
        Self {
            path: dest
                .strip_prefix("https://demo.example.invalid")
                .unwrap()
                .into(),
            code: checkout["order"].as_str().unwrap().into(),
            cents: checkout["cents"].to_string(),
        }
    }
    async fn deliver(
        &self,
        a: &Router,
        key: &str,
        result: &str,
        change: Option<(&str, &str)>,
    ) -> u16 {
        let mut json = json!({"Ds_Order":self.code,"Ds_Amount":self.cents,"Ds_MerchantCode":"999008881","Ds_Terminal":"1","Ds_Currency":"978","Ds_Response":result,"Ds_TransactionType":"0"});
        if let Some((name, v)) = change {
            json[name] = json!(v);
        }
        let params = B64.encode(json.to_string());
        let bytes = encrypt(
            Cipher::aes_128_cbc(),
            &key.as_bytes()[..16],
            Some(&[0; 16]),
            self.code.as_bytes(),
        )
        .unwrap();
        let mac = PKey::hmac(STANDARD.encode(bytes).as_bytes()).unwrap();
        let mut signer = Signer::new(MessageDigest::sha512(), &mac).unwrap();
        let sig = B64.encode(signer.sign_oneshot_to_vec(params.as_bytes()).unwrap());
        let body = format!(
            "Ds_SignatureVersion=HMAC_SHA512_V2&Ds_MerchantParameters={params}&Ds_Signature={sig}"
        );
        // No browser headers or session. The provider authenticates the message.
        let req = Request::post(&self.path)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap();
        a.clone().oneshot(req).await.unwrap().status().as_u16()
    }
}
#[tokio::test]
async fn secure_checkout_concurrent_notification_and_replay() {
    let (a, p) = fixture().await;
    api(&a, terminal(KEY), 200).await;
    let input = order("redsys_bizum", 10000);
    let response = call(&a, &url("lluna"), "soc", input.clone(), 200).await.0;
    let notice = Notice::from(&response);
    assert_eq!(response["pending"], true);
    assert!(!response.to_string().contains(KEY));
    let before = read(&a).await;
    assert_eq!(before["fees"][0]["balance"], 0);
    assert_eq!(before["billing"]["quotes"][0]["pending"], 10000);
    assert!(!before.to_string().contains(KEY));
    let raw: String = sqlx::query_scalar("SELECT settings FROM payment_terminal")
        .fetch_one(&p)
        .await
        .unwrap();
    assert!(!raw.contains(KEY));
    let buyer = call(&a, &url("lluna"), "soc", Value::Null, 200).await.0;
    assert!(buyer["billing"]["terminal"]["fuc"].is_null());
    assert_eq!(buyer["billing"]["orders"][0]["resume"], input["key"]);
    assert_eq!(before["billing"]["orders"][0]["resume"], "");
    let cashier = call(&a, &url("lluna"), "cash", Value::Null, 200).await.0;
    assert_eq!(cashier["billing"]["orders"], json!([]));
    let retry = call(&a, &url("lluna"), "soc", input.clone(), 200).await.0;
    assert_eq!(response["checkout"], retry["checkout"]);
    call(&a, &url("lluna"), "cash", input.clone(), 403).await;
    call(&a, &url("lluna"), "soc", order("redsys_card", 10000), 422).await;
    let mut confirm = action("confirm", &response["reference"]);
    confirm["force"] = json!(true);
    api(&a, confirm, 422).await;
    for code in ["9998", "9999"] {
        assert_eq!(notice.deliver(&a, KEY, code, None).await, 200);
    }
    assert_eq!(notice.deliver(&a, KEY2, "0000", None).await, 403);
    for pair in [
        ("Ds_Amount", "9999"),
        ("Ds_Order", "0033OTRO"),
        ("Ds_MerchantCode", "888008881"),
        ("Ds_Currency", "840"),
        ("Ds_Terminal", "2"),
        ("Ds_TransactionType", "3"),
    ] {
        assert_eq!(notice.deliver(&a, KEY, "0000", Some(pair)).await, 403);
    }
    assert_eq!(before["revision"], read(&a).await["revision"]);
    assert_eq!(before["fees"], read(&a).await["fees"]);
    let (a1, a2) = tokio::join!(
        notice.deliver(&a, KEY, "0000", None),
        notice.deliver(&a, KEY, "0000", None)
    );
    assert_eq!((a1, a2), (200, 200));
    let after = read(&a).await;
    assert_eq!(after["fees"][0]["balance"], 150);
    assert_eq!(after["billing"]["orders"][0]["status"], "authorized");
    assert_eq!(
        after["revision"].as_i64().unwrap(),
        before["revision"].as_i64().unwrap() + 1
    );
    let retry = call(&a, &url("lluna"), "soc", input, 200).await.0;
    assert!(retry["checkout"].is_null());
    assert_eq!(retry["status"], "authorized");
    api(&a, action("return", &response["reference"]), 200).await;
    assert_eq!(notice.deliver(&a, KEY, "0000", None).await, 200);
    assert_eq!(read(&a).await["fees"][0]["balance"], 0);
}
#[tokio::test]
async fn declined_attempt_releases_reservation_and_late_approval_requires_review() {
    let (a, _) = fixture().await;
    api(&a, terminal(KEY), 200).await;
    let first = call(&a, &url("lluna"), "soc", order("redsys_card", 10000), 200)
        .await
        .0;
    let n = Notice::from(&first);
    for _ in 0..2 {
        assert_eq!(n.deliver(&a, KEY, "0116", None).await, 200);
    }
    let d = read(&a).await;
    assert_eq!(d["billing"]["quotes"][0]["pending"], 0);
    assert_eq!(d["billing"]["orders"][0]["status"], "declined");
    let second = call(&a, &url("lluna"), "soc", order("redsys_card", 10000), 200)
        .await
        .0;
    let s = Notice::from(&second);
    api(&a, action("return", &second["reference"]), 200).await;
    assert_eq!(s.deliver(&a, KEY, "0000", None).await, 200);
    let d = read(&a).await;
    assert_eq!(d["fees"][0]["balance"], 0);
    assert!(
        d["billing"]["orders"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["status"] == "review")
    );
}
#[tokio::test]
async fn credential_rotation_preserves_order_and_manual_policies() {
    let (a, _) = fixture().await;
    let mut rule = rules("bank");
    rule["rules"]["tpv"] = json!("manual");
    api(&a, rule, 200).await;
    api(&a, terminal(KEY), 200).await;
    let input = order("redsys_card", 6000);
    let pay1 = call(&a, &url("lluna"), "admin", input.clone(), 200).await.0;
    let n = Notice::from(&pay1);
    api(&a, terminal(KEY2), 200).await;
    let replay = call(&a, &url("lluna"), "admin", input, 200).await.0;
    assert!(replay["checkout"].is_null());
    assert_eq!(n.deliver(&a, KEY2, "0000", None).await, 403);
    assert_eq!(n.deliver(&a, KEY, "0000", None).await, 200);
    assert_eq!(read(&a).await["fees"][0]["balance"], 0);
    api(&a, action("confirm", &pay1["reference"]), 200).await;
    let d = read(&a).await;
    assert_eq!(d["billing"]["quotes"][0]["left"], 4000);
    assert_eq!(d["fees"][0]["balance"], 0);
    pay(&a, 1, "Efectivo", 4000, 200).await;
    assert_eq!(read(&a).await["fees"][0]["balance"], 150);
}
#[tokio::test]
async fn terminal_respects_role_org_mode_and_explicit_choice() {
    let (a, p) = fixture().await;
    let d = read(&a).await;
    let cmd = json!({"change":terminal(KEY),"revision":d["revision"]});
    let path = format!("/api/billing/lluna/{}", seed::current());
    call(&a, &path, "cash", cmd, 403).await;
    call(&a, &url("lluna"), "soc", order("redsys_card", 10000), 422).await;
    let mut setup = terminal(KEY);
    setup["config"]["origin"] = json!("http://example.invalid");
    api(&a, setup.clone(), 422).await;
    setup = terminal(KEY);
    setup["config"]["bizum"] = json!(false);
    api(&a, setup, 200).await;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM payment_terminal WHERE org<>'lluna'")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(count, 0);
    call(&a, &url("lluna"), "soc", order("redsys_bizum", 10000), 422).await;
    let mut cash = order("redsys_card", 10000);
    cash["method"] = json!("Efectivo");
    call(&a, &url("lluna"), "admin", cash, 422).await;
    pay(&a, 1, "TPV", 10000, 422).await;
    api(&a, json!({"action":"terminal","config":null}), 200).await;
    pay(&a, 1, "TPV", 10000, 200).await;
    sqlx::query("UPDATE workspace_mode SET mode='local'")
        .execute(&p)
        .await
        .unwrap();
    api(&a, terminal(KEY), 403).await;
}

#[path = "stripe.rs"]
mod stripe;
