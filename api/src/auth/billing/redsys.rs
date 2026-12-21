//! Adaptador de redirección. No abre conexiones.
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD},
};
use openssl::{
    hash::MessageDigest,
    memcmp,
    pkey::PKey,
    sign::Signer,
    symm::{Cipher, encrypt},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

pub(super) const SANDBOX: &str = "https://sis-t.redsys.es:25443/sis/realizarPago";
pub(super) const LIVE: &str = "https://sis.redsys.es/sis/realizarPago";
const VERSION: &str = "HMAC_SHA512_V2";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Card,
    Bizum,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Authorized,
    Declined,
    Processing,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Config,
    Signature,
    Invalid,
    Mismatch,
}
type Result<T> = std::result::Result<T, Error>;
pub struct Merchant<'a> {
    pub fuc: &'a str,
    pub terminal: &'a str,
    pub key: &'a str,
    pub notification: &'a str,
}
pub struct Payment<'a> {
    pub order: &'a str,
    pub cents: i64,
    pub method: Method,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Form {
    #[serde(rename = "Ds_SignatureVersion")]
    pub version: String,
    #[serde(rename = "Ds_MerchantParameters")]
    pub parameters: String,
    #[serde(rename = "Ds_Signature")]
    pub signature: String,
}
#[derive(Deserialize)]
struct Report {
    #[serde(rename = "Ds_Order")]
    order: String,
    #[serde(rename = "Ds_MerchantCode")]
    code: String,
    #[serde(rename = "Ds_Terminal")]
    terminal: String,
    #[serde(rename = "Ds_Amount")]
    cents: String,
    #[serde(rename = "Ds_Currency")]
    currency: String,
    #[serde(rename = "Ds_TransactionType")]
    kind: String,
    #[serde(rename = "Ds_Response")]
    response: String,
}
fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
fn decode(s: &str) -> Result<Vec<u8>> {
    URL_SAFE_NO_PAD
        .decode(s)
        .or_else(|_| URL_SAFE.decode(s))
        .map_err(|_| Error::Invalid)
}
fn signature(key: &str, order: &str, parameters: &str) -> Result<Vec<u8>> {
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Error::Config);
    }
    let mut key16 = [b'0'; 16];
    let n = key.len().min(16);
    key16[..n].copy_from_slice(&key.as_bytes()[..n]);
    let ciphertext = encrypt(
        Cipher::aes_128_cbc(),
        &key16,
        Some(&[0; 16]),
        order.as_bytes(),
    )
    .map_err(|_| Error::Signature)?;
    let mac = PKey::hmac(STANDARD.encode(ciphertext).as_bytes()).map_err(|_| Error::Signature)?;
    let mut signer = Signer::new(MessageDigest::sha512(), &mac).map_err(|_| Error::Signature)?;
    signer
        .sign_oneshot_to_vec(parameters.as_bytes())
        .map_err(|_| Error::Signature)
}
impl Merchant<'_> {
    pub(super) fn validate(&self, p: &Payment<'_>) -> Result<()> {
        let dest = url::Url::parse(self.notification).map_err(|_| Error::Config)?;
        if dest.scheme() != "https"
            || dest.host_str().is_none()
            || !dest.username().is_empty()
            || dest.password().is_some()
            || dest.fragment().is_some()
            || dest.query().is_some()
            || self.notification.len() > 250
            || !digits(self.fuc)
            || self.fuc.len() != 9
            || !digits(self.terminal)
            || self.terminal.len() > 3
            || self.terminal.parse::<u16>().unwrap_or_default() == 0
        {
            return Err(Error::Config);
        }
        if !(1..=999_999_999_999).contains(&p.cents)
            || !(4..=12).contains(&p.order.len())
            || !p.order.bytes().all(|b| b.is_ascii_alphanumeric())
            || !digits(&p.order[..4])
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }
    pub fn form(&self, p: &Payment<'_>) -> Result<Form> {
        self.validate(p)?;
        let js = json!({
         "DS_MERCHANT_ORDER":p.order,
         "DS_MERCHANT_MERCHANTCODE":self.fuc,
         "DS_MERCHANT_TERMINAL":self.terminal,
         "DS_MERCHANT_CURRENCY":"978",
         "DS_MERCHANT_TRANSACTIONTYPE":"0",
         "DS_MERCHANT_PAYMETHODS":match p.method{Method::Card=>"C",Method::Bizum=>"z"},
         "DS_MERCHANT_AMOUNT":p.cents.to_string(),
         "DS_MERCHANT_MERCHANTURL":self.notification,
        });
        let parameters = URL_SAFE_NO_PAD.encode(js.to_string());
        let signature = URL_SAFE_NO_PAD.encode(signature(self.key, p.order, &parameters)?);
        Ok(Form {
            parameters,
            signature,
            version: VERSION.to_owned(),
        })
    }
    /// The merchant, order and amount must come from the stored payment attempt.
    /// The caller must commit the result idempotently inside a transaction.
    pub fn check(&self, p: &Payment<'_>, form: &Form) -> Result<Decision> {
        self.validate(p)?;
        if form.version != VERSION || form.parameters.len() > 16384 || form.signature.len() > 88 {
            return Err(Error::Invalid);
        }
        let expected = signature(self.key, p.order, &form.parameters)?;
        let actual = decode(&form.signature)?;
        if actual.len() != expected.len() || !memcmp::eq(&actual, &expected) {
            return Err(Error::Signature);
        }
        let r: Report =
            serde_json::from_slice(&decode(&form.parameters)?).map_err(|_| Error::Invalid)?;
        if r.order != p.order
            || r.code != self.fuc
            || !digits(&r.terminal)
            || r.terminal.len() > 3
            || r.terminal.trim_start_matches('0') != self.terminal.trim_start_matches('0')
            || r.currency != "978"
            || r.kind != "0"
            || !digits(&r.cents)
            || r.cents.len() > 12
            || r.cents.parse::<i64>() != Ok(p.cents)
        {
            return Err(Error::Mismatch);
        }
        if !digits(&r.response) || r.response.len() != 4 {
            return Err(Error::Invalid);
        }
        Ok(if r.response.starts_with("00") {
            Decision::Authorized
        } else if matches!(r.response.as_str(), "9997" | "9998" | "9999") {
            Decision::Processing
        } else if matches!(r.response.as_str(), "0400" | "0900") {
            return Err(Error::Mismatch);
        } else {
            Decision::Declined
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn merchant() -> Merchant<'static> {
        Merchant {
            fuc: "999008881",
            terminal: "001",
            key: "FILA-SOLO-ENSAYO-LOCAL",
            notification: "https://fila.example.invalid/redsys/prueba",
        }
    }
    fn payment() -> Payment<'static> {
        Payment {
            order: "0057Pruebas1",
            cents: 249,
            method: Method::Card,
        }
    }
    fn response(change: Option<(&str, &str)>) -> Form {
        let m = merchant();
        let p = payment();
        let mut data = json!({"Ds_Amount":"249","Ds_Order":p.order,"Ds_MerchantCode":m.fuc,"Ds_Terminal":"1","Ds_Currency":"978","Ds_Response":"0000","Ds_TransactionType":"0"});
        if let Some((field, v)) = change {
            data[field] = json!(v);
        }
        let parameters = URL_SAFE_NO_PAD.encode(data.to_string());
        let signature = URL_SAFE_NO_PAD.encode(signature(m.key, p.order, &parameters).unwrap());
        Form {
            parameters,
            signature,
            version: VERSION.to_owned(),
        }
    }
    #[test]
    fn redsys_vector() {
        // Vector público de interoperabilidad de Redsys. Datos y clave de ejemplo.
        // https://pagosonline.redsys.es/desarrolladores-inicio/documentacion-operativa/firmar-una-operacion/
        let data = "eyJEU19NRVJDSEFOVF9BTU9VTlQiOiI5OTkiLCJEU19NRVJDSEFOVF9PUkRFUiI6IjEyMzQ1Njc4OTAiLCJEU19NRVJDSEFOVF9NRVJDSEFOVENPREUiOiI5OTkwMDg4ODEiLCJEU19NRVJDSEFOVF9DVVJSRU5DWSI6Ijk3OCIsIkRTX01FUkNIQU5UX1RSQU5TQUNUSU9OVFlQRSI6IjAiLCJEU19NRVJDSEFOVF9URVJNSU5BTCI6IjEiLCJEU19NRVJDSEFOVF9NRVJDSEFOVFVSTCI6Imh0dHA6XC9cL3d3dy5wcnVlYmEuY29tXC91cmxOb3RpZmljYWNpb24ucGhwIiwiRFNfTUVSQ0hBTlRfVVJMT0siOiJodHRwOlwvXC93d3cucHJ1ZWJhLmNvbVwvdXJsT0sucGhwIiwiRFNfTUVSQ0hBTlRfVVJMS08iOiJodHRwOlwvXC93d3cucHJ1ZWJhLmNvbVwvdXJsS08ucGhwIn0";
        let mac = signature("sq7HjrUOBfKmC576ILgskD5srU870gJ7", "1234567890", data).unwrap();
        assert_eq!(
            URL_SAFE_NO_PAD.encode(mac),
            "Vjo02eSWq249IeZZp3R-ArFnGLhKY0OuzDDlx1BuVtZDC2yhczA7_11uZhsYzLZBCMFAz8u8uzGDX3AErHKmmw"
        );
    }
    #[test]
    fn redirects_card_and_bizum() {
        for (method, flag) in [(Method::Card, "C"), (Method::Bizum, "z")] {
            let p = Payment {
                method,
                ..payment()
            };
            let f = merchant().form(&p).unwrap();
            let r: serde_json::Value =
                serde_json::from_slice(&decode(&f.parameters).unwrap()).unwrap();
            assert_eq!(r["DS_MERCHANT_PAYMETHODS"], flag);
            assert_eq!(r["DS_MERCHANT_AMOUNT"], "249");
            assert_eq!(r["DS_MERCHANT_ORDER"], p.order);
            assert_eq!(r["DS_MERCHANT_CURRENCY"], "978");
            assert!(merchant().check(&p, &f).is_err());
        }
    }
    #[test]
    fn verifies_status() {
        for (value, decision) in [
            ("0000", Decision::Authorized),
            ("0099", Decision::Authorized),
            ("0100", Decision::Declined),
            ("9998", Decision::Processing),
            ("9999", Decision::Processing),
        ] {
            assert_eq!(
                merchant().check(&payment(), &response(Some(("Ds_Response", value)))),
                Ok(decision)
            );
        }
    }
    #[test]
    fn rejects_different_attempt() {
        for pair in [
            ("Ds_Amount", "248"),
            ("Ds_Order", "0057Pruebas2"),
            ("Ds_MerchantCode", "999008882"),
            ("Ds_Terminal", "2"),
            ("Ds_Currency", "840"),
            ("Ds_TransactionType", "3"),
        ] {
            assert_eq!(
                merchant().check(&payment(), &response(Some(pair))),
                Err(Error::Mismatch)
            );
        }
    }
    #[test]
    fn rejects_unexpected_form() {
        let m = merchant();
        let p = payment();
        let mut f = response(None);
        f.parameters.push('A');
        assert_eq!(m.check(&p, &f), Err(Error::Signature));
        let mut f = response(None);
        f.version = "OTHER".into();
        assert_eq!(m.check(&p, &f), Err(Error::Invalid));
        assert_eq!(
            m.check(&p, &response(Some(("Ds_Response", "0")))),
            Err(Error::Invalid)
        );
        assert_eq!(
            Merchant {
                key: "OTRA-CLAVE-DEMO",
                ..m
            }
            .check(&p, &response(None)),
            Err(Error::Signature)
        );
    }
    #[test]
    fn invalid_settings_do_not_sign() {
        let m = merchant();
        assert!(
            Merchant {
                notification: "http://example.invalid",
                ..m
            }
            .form(&payment())
            .is_err()
        );
        for id in ["q12345", "123", "1234567891234", "0001<xx>"] {
            assert!(
                m.form(&Payment {
                    order: id,
                    ..payment()
                })
                .is_err()
            );
        }
        assert!(
            m.form(&Payment {
                cents: 0,
                ..payment()
            })
            .is_err()
        );
    }
}
