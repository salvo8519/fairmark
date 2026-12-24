//! Shared domain types.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// When cash flows arrive within each period.
///
/// Rates are always decimal fractions per period: `0.10` means 10%.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Timing {
    /// Cash flows at the end of each period (t = 1, 2, ..., n).
    #[default]
    EndOfPeriod,
    /// Cash flows spread evenly, discounted at mid period (t = 0.5, 1.5, ...).
    MidPeriod,
}

impl Timing {
    pub fn label(self) -> &'static str {
        match self {
            Self::EndOfPeriod => "end of period",
            Self::MidPeriod => "mid period",
        }
    }
}

/// The canonical form of an optional list whose documented default is `[]` (ADR 0014 G3): the
/// list as given, `[]` when not given. An absent list and `[]` are written alike, so
/// `meta.input_hash` reads them alike, while the field keeps telling the method whether the
/// list was given, to report the default.
pub(crate) fn list_or_empty<T: Serialize, S: serde::Serializer>(
    items: &Option<Vec<T>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(items.iter().flatten())
}
