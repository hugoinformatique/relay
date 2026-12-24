//! Échecs transmis à l'interface. Le code est stable, le texte affiché est écrit dans l'interface.

use std::borrow::Cow;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failure {
    pub code: Cow<'static, str>,
    /// Précision technique, montrée à la demande. Jamais un secret.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

pub type Outcome<T> = Result<T, Failure>;

impl Failure {
    #[must_use]
    pub const fn new(code: &'static str) -> Self {
        Self { code: Cow::Borrowed(code), detail: None }
    }

    #[must_use]
    pub fn with(code: &'static str, detail: impl ToString) -> Self {
        Self { code: Cow::Borrowed(code), detail: Some(detail.to_string()) }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.detail {
            Some(detail) => write!(formatter, "{} ({detail})", self.code),
            None => formatter.write_str(&self.code),
        }
    }
}

impl std::error::Error for Failure {}
