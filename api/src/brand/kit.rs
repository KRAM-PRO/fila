use super::invalid;
use crate::Problem;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx::AnyConnection;

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Kit {
    edition: i64,
    font: String,
    backdrop: String,
    motif: String,
    pub card_color: String,
    pub card_title: String,
    pub welcome: String,
    pub ticket: String,
    pub signature: String,
    report: String,
}

fn damaged(_: serde_json::Error) -> Problem {
    Problem(
        StatusCode::INTERNAL_SERVER_ERROR,
        "No se pudo leer el diseño de la cábila.",
    )
}

pub(crate) async fn read(c: &mut AnyConnection, org: &str) -> Result<Kit, Problem> {
    let encoded: String = sqlx::query_scalar("SELECT brand_kit FROM org_policy WHERE org=$1")
        .bind(org)
        .fetch_one(c)
        .await?;
    serde_json::from_str(&encoded).map_err(damaged)
}

fn line(s: &str, limit: usize) -> bool {
    s.chars().count() <= limit
        && !s.chars().any(|ch| {
            ch.is_control() || matches!(ch,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'<'|'>')
        })
}
impl Kit {
    fn validate(&self) -> Result<(), Problem> {
        if !matches!(self.font.as_str(), "" | "system" | "serif")
            || !matches!(self.backdrop.as_str(), "" | "mist" | "sand" | "dots")
            || !matches!(self.motif.as_str(), "" | "bands" | "solid")
            || !(self.card_color.is_empty()
                || (self.card_color.starts_with('#')
                    && self.card_color.len() == 7
                    && self.card_color[1..].bytes().all(|b| b.is_ascii_hexdigit())))
        {
            return Err(invalid(
                "Revisa la tipografía, el fondo y el color del carnet.",
            ));
        }
        if !line(&self.card_title, 32)
            || !line(&self.welcome, 140)
            || !line(&self.ticket, 72)
            || !line(&self.signature, 120)
            || !line(&self.report, 80)
        {
            return Err(invalid(
                "Revisa la longitud de los textos. Usa una sola línea sin etiquetas ni caracteres de control.",
            ));
        }
        Ok(())
    }

    // The settings transaction has already locked this organisation's policy.
    pub(crate) async fn save(mut self, c: &mut AnyConnection, org: &str) -> Result<(), Problem> {
        self.validate()?;
        let current = read(c, org).await?;
        if self.edition != current.edition {
            return Err(Problem(
                StatusCode::CONFLICT,
                "Otra persona cambió el diseño. Recarga la página antes de guardar.",
            ));
        }
        self.edition += 1;
        let encoded = serde_json::to_string(&self).map_err(damaged)?;
        sqlx::query("UPDATE org_policy SET brand_kit=$1 WHERE org=$2")
            .bind(encoded)
            .bind(org)
            .execute(c)
            .await?;
        Ok(())
    }

    pub(crate) fn guest(&self) -> serde_json::Value {
        serde_json::json!({"font":self.font,"backdrop":self.backdrop,"welcome":self.welcome,"ticket":self.ticket})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_defaults_and_bounded_text() {
        let mut kit: Kit = serde_json::from_str("{}").unwrap();
        assert!(kit.validate().is_ok());
        kit.welcome = "Benvinguts a la filà!".into();
        kit.card_color = "#dc713F".into();
        kit.ticket = "à".repeat(72);
        assert!(kit.validate().is_ok());
        kit.ticket.push('!');
        assert!(kit.validate().is_err());
        kit.ticket = "\x1b@".into();
        assert!(kit.validate().is_err());
    }
    #[test]
    fn public_style_omits_internal_copy() {
        let mut kit = Kit {
            signature: "Secretaria".into(),
            report: "Assemblea".into(),
            ..Kit::default()
        };
        assert!(kit.guest().get("signature").is_none());
        assert!(kit.guest().get("report").is_none());
        kit.font = "url(https://example.org)".into();
        assert!(kit.validate().is_err());
        kit.font.clear();
        kit.signature = "<b>Filà</b>".into();
        assert!(kit.validate().is_err());
    }
}
