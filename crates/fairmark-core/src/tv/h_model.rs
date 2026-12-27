//! `tv.h_model`: growth declining linearly to a stable rate (SPEC-0006 R3).
//!
//! Source: Fuller, R. J. and Hsia, C.-C. (1984), "A Simplified Common Stock Valuation Model",
//! Financial Analysts Journal 40(5).

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    check_below_rate, check_growth_cap, checked, domain, on, rate_convention, Checked,
    GrowthCapCheck, NOT_DISCOUNTED,
};
use crate::error::Result;
use crate::explain::Explain;
use crate::input_checks::check_growth;
use crate::method::Method;
use crate::num::{formulas_convention, mul, operand, quotient, text, total, totals_convention};
use crate::wide::Exact;

/// Input of `tv.h_model`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HModelInput {
    /// Flow of the last explicit period, CF_N, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub last_flow: Decimal,
    /// Growth at the start of the decline, g_s, decimal fraction per period, greater than -1.
    pub short_term_growth: Decimal,
    /// Stable growth reached after 2H periods and kept forever, g_l, decimal fraction per
    /// period, greater than -1 and below `rate`.
    pub long_term_growth: Decimal,
    /// Half-life H, in periods: the decline from g_s to g_l lasts 2H periods. Zero or positive;
    /// may be fractional.
    pub half_life: Decimal,
    /// Discount rate of the terminal phase, decimal fraction per period; must exceed
    /// `long_term_growth`.
    pub rate: Decimal,
    /// Upper bound for the long-term growth, decimal fraction per period. Default: none,
    /// reported as absent. A growth above the cap is reported, not refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_cap: Option<Decimal>,
}

/// The terms of `tv.h_model` inside `tv.compare`: the rate and the growth cap are shared.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HModelTerms {
    /// CF_N, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub last_flow: Decimal,
    /// g_s, decimal fraction per period.
    pub short_term_growth: Decimal,
    /// g_l, decimal fraction per period, below the shared rate.
    pub long_term_growth: Decimal,
    /// H, in periods, zero or positive.
    pub half_life: Decimal,
}

impl HModelTerms {
    pub(crate) fn with(&self, rate: Decimal, growth_cap: Option<Decimal>) -> HModelInput {
        HModelInput {
            last_flow: self.last_flow,
            short_term_growth: self.short_term_growth,
            long_term_growth: self.long_term_growth,
            half_life: self.half_life,
            rate,
            growth_cap,
        }
    }
}

/// Output of `tv.h_model`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct HModelOutput {
    /// Terminal value at N, not discounted, in currency units.
    pub terminal_value: Decimal,
    /// Value at stable growth, CF_N × (1 + g_l) / (r − g_l), in currency units.
    pub stable_growth_value: Decimal,
    /// Value of the growth above g_l during the decline, CF_N × H × (g_s − g_l) / (r − g_l),
    /// in currency units.
    pub extra_growth_value: Decimal,
    /// Long-term growth compared with the cap; `null` when no cap is given.
    pub growth_cap: Option<GrowthCapCheck>,
}

/// Validates the input; each error names its field.
pub(crate) fn check(input: &HModelInput) -> Checked {
    let (gs, gl, h) = (
        input.short_term_growth,
        input.long_term_growth,
        input.half_life,
    );
    let mut errors = Vec::new();
    if let Err(e) = check_growth(gs, "short_term_growth") {
        errors.push(on("short_term_growth")(e));
    }
    let long_valid = match check_growth(gl, "long_term_growth") {
        Err(e) => {
            errors.push(on("long_term_growth")(e));
            false
        }
        Ok(()) => true,
    };
    if h < Decimal::ZERO {
        errors.push(on("half_life")(domain(format!(
            "the half-life must be zero or positive (got {h})",
            h = text(h)
        ))));
    }
    if long_valid {
        if let Err(e) = check_below_rate(gl, input.rate, "long_term_growth", "rate") {
            errors.push(on("long_term_growth")(e));
        }
    }
    checked(errors)
}

/// TV_N = CF_N × [(1 + g_l) + H × (g_s − g_l)] / (r − g_l).
pub fn h_model(input: &HModelInput) -> Result<(HModelOutput, Explain)> {
    check(input).map_err(super::into_error)?;
    let (cf, gs, gl, h, r) = (
        input.last_flow,
        input.short_term_growth,
        input.long_term_growth,
        input.half_life,
        input.rate,
    );
    let mut ex = Explain::new("TV_N = CF_N × [(1 + g_l) + H × (g_s − g_l)] / (r − g_l)");
    ex.convention(NOT_DISCOUNTED);
    let two_h = mul(Decimal::TWO, h)?;
    ex.convention(format!(
        "H-model (Fuller and Hsia): approximation of growth declining linearly from {gs} to \
        {gl} over 2H = {two_h} periods, then {gl} forever",
        gs = text(gs),
        gl = text(gl),
        two_h = text(two_h)
    ));
    rate_convention(&mut ex, r);
    ex.convention(formulas_convention(
        "the value at stable growth and the value of the extra growth",
    ));
    ex.convention(totals_convention("the terminal value"));
    // Each value is one closed formula of the inputs, computed exactly and rounded once: no
    // 1 + g_l, g_s − g_l or r − g_l is rounded first (ADR 0019 decision 8).
    let (cf_exact, gl_exact) = (Exact::of(cf), Exact::of(gl));
    let spread = Exact::of(r).sub(&gl_exact);
    let stable = quotient(
        &cf_exact.mul(&Exact::one().add(&gl_exact)),
        &spread,
        "division",
    )?;
    ex.step(
        "Value at stable growth",
        format!(
            "{cf} × (1 + {gl}) / ({r} − {gl})",
            cf = text(cf),
            gl = crate::num::operand(gl),
            r = text(r)
        ),
        stable,
    );
    let extra = quotient(
        &cf_exact
            .mul(&Exact::of(h))
            .mul(&Exact::of(gs).sub(&gl_exact)),
        &spread,
        "division",
    )?;
    ex.step(
        "Value of the extra growth",
        format!(
            "{cf} × {h} × ({gs} − {gl}) / ({r} − {gl})",
            cf = text(cf),
            h = crate::num::operand(h),
            gs = text(gs),
            gl = crate::num::operand(gl),
            r = text(r)
        ),
        extra,
    );
    let tv = total([stable, extra])?;
    ex.step(
        "Terminal value at N",
        format!(
            "{stable} + {extra}",
            stable = text(stable),
            extra = operand(extra)
        ),
        tv,
    );
    let cap = check_growth_cap(&mut ex, "long-term growth", gl, input.growth_cap);
    Ok((
        HModelOutput {
            terminal_value: tv,
            stable_growth_value: stable,
            extra_growth_value: extra,
            growth_cap: cap,
        },
        ex,
    ))
}

/// `tv.h_model`: see the methodology page.
pub struct HModel;

impl Method for HModel {
    const ID: &'static str = "tv.h_model";
    const TITLE: &'static str = "Terminal value, H-model (declining growth)";
    const DESCRIPTION: &'static str =
        "Terminal value at the horizon N when growth declines linearly from g_s to g_l over 2H \
        periods: CF_N × [(1 + g_l) + H × (g_s − g_l)] / (r − g_l), an approximation.";
    const VERSION: &'static str = "3";
    type Input = HModelInput;
    type Output = HModelOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        check(input).map_err(super::into_error)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        h_model(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tv::{d, gordon, GordonInput};

    fn input(gs: &str, gl: &str, h: &str, r: &str) -> HModelInput {
        HModelInput {
            last_flow: d("100"),
            short_term_growth: d(gs),
            long_term_growth: d(gl),
            half_life: d(h),
            rate: d(r),
            growth_cap: None,
        }
    }

    /// AC3: with g_s = g_l the H-model equals the Gordon model on the last flow.
    #[test]
    fn ac3_equal_growths_give_gordon() {
        for (g, h, r) in [
            ("0.02", "5", "0.09"),
            ("0", "0", "0.07"),
            ("-0.01", "2.5", "0.11"),
            ("0.035", "10", "0.08"),
        ] {
            let (hm, _) = h_model(&input(g, g, h, r)).unwrap();
            let (gm, _) = gordon(&GordonInput {
                rate: d(r),
                growth: d(g),
                next_flow: None,
                last_flow: Some(d("100")),
                growth_cap: None,
            })
            .unwrap();
            assert_eq!(hm.extra_growth_value, Decimal::ZERO);
            assert_eq!(hm.terminal_value, gm.terminal_value, "g = {g}, r = {r}");
        }
    }

    #[test]
    fn invalid_inputs_are_refused() {
        assert_eq!(
            h_model(&input("0.1", "0.03", "-1", "0.09"))
                .unwrap_err()
                .code(),
            "FM-E018"
        );
        assert_eq!(
            h_model(&input("0.1", "0.09", "5", "0.09"))
                .unwrap_err()
                .code(),
            "FM-E004"
        );
        assert_eq!(
            h_model(&input("-1", "0.03", "5", "0.09"))
                .unwrap_err()
                .code(),
            "FM-E001"
        );
    }
}
