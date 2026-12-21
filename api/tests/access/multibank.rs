use super::*;
const IBAN: &str = "ES9121000418450200051332";
const WHY: &str = "Cotejo con el informe de prueba";
async fn sent(a: &Router, account: &Value) -> (String, Vec<String>) {
    api(
        a,
        json!({"action":"booking","booking":"group","account":account}),
        200,
    )
    .await;
    let mut refs = vec![];
    for (name, cents) in [("Familia A", 4000), ("Familia B", 6000)] {
        call(
            a,
            &url("lluna"),
            "admin",
            json!({"action":"enrol","people":[[name,false]],"due":cents,"award":100}),
            200,
        )
        .await;
        let h = read(a).await["fees"].as_array().unwrap().last().unwrap()["household"]
            .as_i64()
            .unwrap();
        api(a,json!({"action":"mandate","mandate":{"household":h,"holder":"Titular","iban":"ES7921000813610123456789","reference":format!("M{h}"),"signed":"2025-01-01","evidence":"Ensayo"}}),200).await;
        refs.push(
            pay(a, h, "Domiciliación", cents, 200).await["reference"]
                .as_str()
                .unwrap()
                .to_string(),
        );
    }
    let day = time::OffsetDateTime::now_utc().date().to_string();
    let result = api(
        a,
        json!({"action":"batch","account":account,"date":day,"receipts":refs}),
        200,
    )
    .await;
    assert!(
        result["xml"]
            .as_str()
            .unwrap()
            .contains("<BtchBookg>true</BtchBookg>")
    );
    api(
        a,
        json!({"action":"send","id":result["id"],"send":true}),
        200,
    )
    .await;
    (result["id"].as_str().unwrap().to_string(), refs)
}
async fn balances(a: &Router) -> Vec<i64> {
    read(a).await["fees"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .take(2)
        .map(|v| v["balance"].as_i64().unwrap())
        .collect()
}
fn camt(refs: &[String], notice: bool) -> String {
    let (version, root, tag) = if notice {
        ("054", "BkToCstmrDbtCdtNtfctn", "Ntfctn")
    } else {
        ("053", "BkToCstmrStmt", "Stmt")
    };
    let date = time::OffsetDateTime::now_utc().date().to_string();
    let parts=refs.iter().zip(["40.00","60.00"]).map(|(id,amount)|format!(r#"<TxDtls><Refs><EndToEndId>{id}</EndToEndId></Refs><Amt Ccy="EUR">{amount}</Amt><CdtDbtInd>CRDT</CdtDbtInd></TxDtls>"#)).collect::<String>();
    format!(
        r#"<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.{version}.001.08"><{root}>
    <GrpHdr><MsgId>PRUEBA</MsgId><CreDtTm>{date}T10:30:00Z</CreDtTm></GrpHdr><{tag}><Id>FILA</Id><Acct><Id><IBAN>{IBAN}</IBAN></Id><Ccy>EUR</Ccy></Acct>
    <Ntry><Amt Ccy="EUR">100.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Sts><Cd>BOOK</Cd></Sts><BookgDt><Dt>{date}</Dt></BookgDt>
    <AcctSvcrRef>APUNTE-1</AcctSvcrRef><NtryDtls>{parts}</NtryDtls></Ntry></{tag}></{root}></Document>"#
    )
}
fn report(reference: &str, batch: &str, returned: bool) -> String {
    let (id, original, group, sts) = if returned {
        (
            "DA-UNO",
            "2026-03-16-DEV",
            "<OrgnlNbOfTxs>1</OrgnlNbOfTxs><OrgnlCtrlSum>40.00</OrgnlCtrlSum>",
            "",
        )
    } else {
        ("R-UNO", batch, "", "<TxSts>RJCT</TxSts>")
    };
    format!(
        r#"<Document xmlns="urn:iso:std:iso:20022:tech:xsd:pain.002.001.10"><CstmrPmtStsRpt>
    <GrpHdr><MsgId>{id}</MsgId><CreDtTm>2026-03-16T08:30:00Z</CreDtTm></GrpHdr>
    <OrgnlGrpInfAndSts><OrgnlMsgId>{original}</OrgnlMsgId><OrgnlMsgNmId>pain.008.001.08</OrgnlMsgNmId>{group}</OrgnlGrpInfAndSts>
    <OrgnlPmtInfAndSts><OrgnlPmtInfId>{batch}</OrgnlPmtInfId><TxInfAndSts><OrgnlEndToEndId>{reference}</OrgnlEndToEndId>{sts}
    <StsRsnInf><Rsn><Cd>AM04</Cd></Rsn></StsRsnInf><OrgnlTxRef><Amt><InstdAmt Ccy="EUR">40.00</InstdAmt></Amt></OrgnlTxRef>
    </TxInfAndSts></OrgnlPmtInfAndSts></CstmrPmtStsRpt></Document>"#
    )
}
fn xml(account: &Value, body: &str) -> Value {
    json!({"action":"bank_xml","text":body,"account":account})
}
async fn post(a: &Router, mut input: Value) -> Value {
    let before = read(a).await;
    let preview = api(a, input.clone(), 200).await;
    assert!(preview["approval"].is_string());
    let after = read(a).await;
    for k in ["billing", "fees", "revision", "entries"] {
        assert_eq!(before[k], after[k]);
    }
    input["approval"] = preview["approval"].clone();
    input["reason"] = json!(WHY);
    let response = api(a, input, 200).await;
    assert_eq!(response["rows"], preview["rows"]);
    response
}
#[tokio::test]
async fn camt_preview_confirm_replay_and_return_once() {
    let (a, p) = fixture().await;
    let account = bank(&a).await;
    let (batch, refs) = sent(&a, &account).await;
    let data = xml(&account, &camt(&refs, false));
    let out = post(&a, data.clone()).await;
    assert_eq!(out["rows"].as_array().unwrap().len(), 2);
    assert_eq!(balances(&a).await, [100, 100]);
    for file in [data, xml(&account, &camt(&refs, true))] {
        let seen = api(&a, file, 200).await;
        assert_eq!(seen["duplicates"], 2);
        assert!(seen["approval"].is_null());
    }
    let b = read(&a).await;
    assert_eq!(b["billing"]["lines"].as_array().unwrap().len(), 1);
    assert_eq!(b["billing"]["allocations"].as_array().unwrap().len(), 2);
    let notice = xml(&account, &report(&refs[0], &batch, true));
    let r = post(&a, notice.clone()).await;
    assert_eq!(r["rows"][0]["effect"], "return");
    assert_eq!(balances(&a).await, [100, 0]);
    assert_eq!(api(&a, notice, 200).await["duplicates"], 1);
    let debit = n43(&refs[0], false).replace("00000000010000", "00000000004000");
    assert_eq!(
        api(
            &a,
            json!({"action":"statement","text":debit,"auto":true}),
            200
        )
        .await["matched"],
        1
    );
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demo_entry WHERE cents=-4000")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(n, 1);
    assert_eq!(balances(&a).await, [100, 0]);
}
#[tokio::test]
async fn malformed_inconsistent_or_unapproved_files_never_release_points() {
    let (a, _) = fixture().await;
    let account = bank(&a).await;
    let (batch, refs) = sent(&a, &account).await;
    let report1 = report(&refs[0], &batch, false);
    let content = camt(&refs, false);
    let v = api(&a, xml(&account, &report1.replace("RJCT", "ACTC")), 200).await;
    assert_eq!(v["skipped"], 1);
    assert!(v["approval"].is_null());
    for bad in [
        content.replace("40.00", "39.99"),
        content.replace("<NtryDtls>", "<NtryDtls><Btch><NbOfTxs>3</NbOfTxs></Btch>"),
        content.replace("<Refs>", "<Refs><PmtInfId>OTRA</PmtInfId>"),
        content.replace("<Refs>", "<Refs><MndtId>FALSO</MndtId>"),
        content.replace(
            "</TxDtls>",
            r#"<AmtDtls><TxAmt><Amt Ccy="EUR">39.99</Amt></TxAmt></AmtDtls></TxDtls>"#,
        ),
        content.replace(&refs[0], &refs[1]),
        content.replace("EUR", "USD"),
        content.replace(IBAN, "ES7921000813610123456789"),
        content.replace("BOOK", "BOOK</Cd><Cd>BOOK"),
        content.replace("001.08", "001.99"),
        content[..20].to_owned(),
        report1.replace(&batch, "OTRA"),
        report1.replace("40.00", "45.00"),
    ] {
        api(&a, xml(&account, &bad), 422).await;
    }
    let preview = api(&a, xml(&account, &content), 200).await;
    let mut mismatch = xml(&account, &content.replace("APUNTE-1", "APUNTE-2"));
    mismatch["approval"] = preview["approval"].clone();
    mismatch["reason"] = json!(WHY);
    api(&a, mismatch, 403).await;
    let d = read(&a).await;
    call(
        &a,
        &format!("/api/billing/lluna/{}", seed::current()),
        "cash",
        json!({"revision":d["revision"],"change":xml(&account,&content)}),
        403,
    )
    .await;
    assert_eq!(balances(&a).await, [0, 0]);
    assert_eq!(read(&a).await["billing"]["lines"], json!([]));
    let out = post(&a, xml(&account, &report1)).await;
    assert_eq!(out["rows"][0]["effect"], "cancel");
    api(&a, xml(&account, &content), 422).await;
    assert_eq!(read(&a).await["billing"]["lines"], json!([]));
}
fn grouped_n43(batch: &str) -> String {
    let today = time::OffsetDateTime::now_utc()
        .date()
        .to_string()
        .replace('-', "")[2..]
        .to_string();
    let raw = n43("", true)
        .replace(
            &format!("{:<76}", "CUOTA DE PRUEBA"),
            &format!("{batch:<76}"),
        )
        .replace("260412", &today)
        .replace("260101261231", &today.repeat(2));
    assert!(raw.contains(batch));
    raw
}
#[tokio::test]
async fn grouped_statement_reconciles_exact_batch_atomically() {
    let (a, _) = fixture().await;
    let account = bank(&a).await;
    let (batch, refs) = sent(&a, &account).await;
    let raw = grouped_n43(&batch);
    api(
        &a,
        json!({"action":"statement","text":raw,"auto":true}),
        200,
    )
    .await;
    let d = read(&a).await;
    let line = &d["billing"]["lines"][0][0];
    let mut change = json!({"action":"link_group","line":line,"batch":"OTRA","reason":WHY});
    api(&a, change.clone(), 422).await;
    assert_eq!(balances(&a).await, [0, 0]);
    change["batch"] = json!(batch);
    api(&a, change.clone(), 200).await;
    assert_eq!(balances(&a).await, [100, 100]);
    api(&a, change, 404).await;
    assert_eq!(
        api(&a, xml(&account, &camt(&refs, false)), 200).await["duplicates"],
        2
    );
    assert_eq!(
        read(&a).await["billing"]["lines"].as_array().unwrap().len(),
        1
    );
}
#[tokio::test]
async fn group_is_never_guessed_or_split_and_duplicate_lines_are_blocked() {
    let (a, _) = fixture().await;
    let account = bank(&a).await;
    let (batch, _) = sent(&a, &account).await;
    let raw = grouped_n43(&batch);
    let unrelated = pay(&a, 1, "TPV", 10000, 200).await["reference"].clone();
    for file in [
        &raw,
        &raw.replace("0000000001            ", "0000000002            "),
    ] {
        api(
            &a,
            json!({"action":"statement","text":file,"auto":true}),
            200,
        )
        .await;
    }
    let d = read(&a).await;
    assert_eq!(d["billing"]["lines"].as_array().unwrap().len(), 2);
    let id = &d["billing"]["lines"][0][0];
    api(
        &a,
        json!({"action":"link","line":id,"reference":unrelated,"reason":WHY}),
        422,
    )
    .await;
    api(
        &a,
        json!({"action":"link_group","line":id,"batch":batch,"reason":WHY}),
        422,
    )
    .await;
    assert_eq!(balances(&a).await, [0, 0]);
}
#[tokio::test]
async fn stale_review_cannot_confirm_and_n43_cannot_repeat_an_xml_group() {
    let (a, _) = fixture().await;
    let account = bank(&a).await;
    let (batch, refs) = sent(&a, &account).await;
    let data = xml(&account, &camt(&refs, false));
    let mut stale = data.clone();
    stale["approval"] = api(&a, data.clone(), 200).await["approval"].clone();
    stale["reason"] = json!(WHY);
    api(
        &a,
        json!({"action":"booking","booking":"contract","account":account}),
        200,
    )
    .await;
    api(&a, stale, 403).await;
    assert_eq!(balances(&a).await, [0, 0]);
    post(&a, data).await;
    let seen = api(
        &a,
        json!({"action":"statement","text":grouped_n43(&batch),"auto":true}),
        200,
    )
    .await;
    assert_eq!(seen, json!({"added":0,"matched":0,"duplicates":1}));
    assert_eq!(
        read(&a).await["billing"]["lines"].as_array().unwrap().len(),
        1
    );
    assert_eq!(balances(&a).await, [100, 100]);
}
#[tokio::test]
async fn camt_debit_needs_reason_and_cannot_repeat_a_return() {
    let (a, _) = fixture().await;
    let account = bank(&a).await;
    let (batch, refs) = sent(&a, &account).await;
    post(&a, xml(&account, &camt(&refs, false))).await;
    let debit = camt(&refs, true)
        .replace("CRDT", "DBIT")
        .replace("APUNTE-1", "APUNTE-2");
    api(&a, xml(&account, &debit), 422).await;
    let details = debit.replace(
        "</TxDtls>",
        "<RtrInf><Rsn><Cd>AM04</Cd></Rsn></RtrInf></TxDtls>",
    );
    let applied = post(&a, xml(&account, &details)).await;
    assert_eq!(applied["rows"][0]["effect"], "return");
    assert_eq!(balances(&a).await, [0, 0]);
    assert_eq!(api(&a, xml(&account, &details), 200).await["duplicates"], 2);
    let notice = post(&a, xml(&account, &report(&refs[0], &batch, true))).await;
    assert_eq!(notice["rows"][0]["effect"], "noted");
    assert_eq!(balances(&a).await, [0, 0]);
}
#[tokio::test]
async fn bank_booking_honours_the_wait_even_with_a_grouped_notice() {
    let (a, _) = fixture().await;
    api(&a, rules("delay"), 200).await;
    let account = bank(&a).await;
    let (batch, refs) = sent(&a, &account).await;
    let note = camt(&refs, true).replace(
        "<NtryDtls>",
        &format!("<NtryDtls><Btch><PmtInfId>{batch}</PmtInfId><NbOfTxs>2</NbOfTxs></Btch>"),
    );
    let out = post(&a, xml(&account, &note)).await;
    assert!(
        out["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["effect"] == "wait")
    );
    assert_eq!(balances(&a).await, [0, 0]);
}
