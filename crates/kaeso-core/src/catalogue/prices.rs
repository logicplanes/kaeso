use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{FieldError, Fields};

/// The fields of a catalogue entry that are prices, with the currency they are in.
pub const PRICE_FIELDS: &[&str] = &[
    "input_price",
    "output_price",
    "cache_read_price",
    "cache_write_price",
    "cache_write_1h_price",
    "price_tiers",
    "input_image_price",
    "output_image_price",
    "cache_read_image_price",
    "input_audio_price",
    "output_audio_price",
    "cache_read_audio_price",
    "reasoning_price",
    "unit_prices",
    "currency",
];

/// The highest percentage of the catalogue price a project may pay, ten times the price.
pub const MAX_PERCENT: Decimal = Decimal::from_parts(1000, 0, 0, false, 0);

const HUNDRED: Decimal = Decimal::from_parts(100, 0, 0, false, 0);

impl Fields {
    /// Its prices and their currency, without any other field.
    #[must_use]
    pub fn prices_only(&self) -> Fields {
        Fields {
            input_price: self.input_price,
            output_price: self.output_price,
            cache_read_price: self.cache_read_price,
            cache_write_price: self.cache_write_price,
            cache_write_1h_price: self.cache_write_1h_price,
            price_tiers: self.price_tiers.clone(),
            input_image_price: self.input_image_price,
            output_image_price: self.output_image_price,
            cache_read_image_price: self.cache_read_image_price,
            input_audio_price: self.input_audio_price,
            output_audio_price: self.output_audio_price,
            cache_read_audio_price: self.cache_read_audio_price,
            reasoning_price: self.reasoning_price,
            unit_prices: self.unit_prices.clone(),
            currency: self.currency.clone(),
            ..Fields::default()
        }
    }

    /// Everything but its prices and their currency.
    #[must_use]
    pub fn without_prices(self) -> Fields {
        Fields {
            input_price: None,
            output_price: None,
            cache_read_price: None,
            cache_write_price: None,
            cache_write_1h_price: None,
            price_tiers: None,
            input_image_price: None,
            output_image_price: None,
            cache_read_image_price: None,
            input_audio_price: None,
            output_audio_price: None,
            cache_read_audio_price: None,
            reasoning_price: None,
            unit_prices: None,
            currency: None,
            ..self
        }
    }

    /// Whether it sets any price.
    pub fn sets_a_price(&self) -> bool {
        self.set_names()
            .iter()
            .any(|n| *n != "currency" && PRICE_FIELDS.contains(n))
    }

    /// Every price at `share` of itself, such as `0.8` for 80 %.
    #[must_use]
    pub fn scaled(&self, share: Decimal) -> Fields {
        let scale = |p: &mut Option<Decimal>| {
            if let Some(v) = p.as_mut() {
                *v *= share;
            }
        };
        let mut out = self.clone();
        for p in [
            &mut out.input_price,
            &mut out.output_price,
            &mut out.cache_read_price,
            &mut out.cache_write_price,
            &mut out.cache_write_1h_price,
            &mut out.input_image_price,
            &mut out.output_image_price,
            &mut out.cache_read_image_price,
            &mut out.input_audio_price,
            &mut out.output_audio_price,
            &mut out.cache_read_audio_price,
            &mut out.reasoning_price,
        ] {
            scale(p);
        }
        for t in out.price_tiers.iter_mut().flatten() {
            for p in [
                &mut t.input_price,
                &mut t.output_price,
                &mut t.cache_read_price,
                &mut t.cache_write_price,
                &mut t.cache_write_1h_price,
            ] {
                scale(p);
            }
        }
        for u in out.unit_prices.iter_mut().flatten() {
            u.usd *= share;
        }
        out
    }
}

/// One version of a project's price for a model, or for every model of a provider, in force
/// from `starts_at` until the next version starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceVersion {
    pub id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    /// The prices it sets, in their `currency` (US dollars when it names none); only price
    /// fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prices: Option<Fields>,
    /// The percentage of the catalogue price it pays for what `prices` leaves out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<Decimal>,
    /// From `starts_at` on, the project pays the catalogue price again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}

impl PriceVersion {
    fn in_force(&self) -> Option<&PriceVersion> {
        (!self.removed).then_some(self)
    }
}

/// A project's price versions for one catalogue entry: those of its model and those of its
/// provider, each oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceSchedule {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model: Vec<PriceVersion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provider: Vec<PriceVersion>,
}

/// The versions of a schedule in force at one time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InForce<'a> {
    pub model: Option<&'a PriceVersion>,
    pub provider: Option<&'a PriceVersion>,
}

fn latest(versions: &[PriceVersion], at: OffsetDateTime) -> Option<&PriceVersion> {
    versions
        .iter()
        .rfind(|v| v.starts_at <= at)
        .and_then(PriceVersion::in_force)
}

impl PriceSchedule {
    pub fn is_empty(&self) -> bool {
        self.model.is_empty() && self.provider.is_empty()
    }

    pub fn at(&self, at: OffsetDateTime) -> InForce<'_> {
        InForce {
            model: latest(&self.model, at),
            provider: latest(&self.provider, at),
        }
    }
}

/// Where the prices a request is costed at come from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PriceSource {
    /// KPMR's catalogue.
    #[default]
    Kpmr,
    /// The project's own price, in part or whole.
    Project,
}

impl PriceSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            PriceSource::Kpmr => "kpmr",
            PriceSource::Project => "project",
        }
    }
}

/// What a request's prices are and where they come from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceOrigin {
    pub source: PriceSource,
    /// The project price version that set them: the model's when it sets anything, else the
    /// provider's.
    pub version: Option<Uuid>,
    /// The share of the catalogue price the project pays for what its own prices leave out,
    /// such as `0.8`; also applied to a cost the provider reports itself.
    pub share: Option<Decimal>,
}

/// `catalogue`, the model's prices in US dollars, with the project's versions in force applied:
/// the model's own prices first, then its percentage, else the provider's percentage, of the
/// catalogue's. `to_usd` converts prices set in another currency.
pub fn apply(
    catalogue: Fields,
    in_force: InForce<'_>,
    to_usd: impl FnOnce(Fields) -> Fields,
) -> (Fields, PriceOrigin) {
    let model = in_force.model;
    let model_percent = model.and_then(|v| v.percent);
    let (percent, percent_from) = match model_percent {
        Some(p) => (Some(p), model),
        None => {
            let provider = in_force.provider.filter(|v| v.percent.is_some());
            (provider.and_then(|v| v.percent), provider)
        }
    };
    let own = model
        .and_then(|v| v.prices.as_ref())
        .filter(|p| p.sets_a_price());
    if percent.is_none() && own.is_none() {
        return (catalogue, PriceOrigin::default());
    }
    let share = percent.map(|p| p / HUNDRED);
    let base = match share {
        Some(s) => catalogue.scaled(s),
        None => catalogue,
    };
    let fields = match own {
        Some(p) => to_usd(p.clone()).over_kpmr(base),
        None => base,
    };
    let version = if own.is_some() || model_percent.is_some() {
        model
    } else {
        percent_from
    };
    (
        fields,
        PriceOrigin {
            source: PriceSource::Project,
            version: version.map(|v| v.id),
            share,
        },
    )
}

/// Checks a project price: only price fields, valid ones, and a percentage of 0 to 1000 with at
/// most four decimals. Either sets something.
pub fn validate(prices: Option<&Fields>, percent: Option<Decimal>) -> Result<(), FieldError> {
    if let Some(p) = prices {
        if let Some(other) = p
            .set_names()
            .into_iter()
            .find(|n| !PRICE_FIELDS.contains(n))
        {
            return Err(FieldError::new(
                other,
                format!("`{other}` is not a price; change it in the model's overrides."),
            ));
        }
        if let Some(code) = &p.currency
            && !crate::currency::is_code(code)
        {
            return Err(FieldError::new(
                "currency",
                "`currency` must be a three-letter ISO 4217 code, such as `EUR`.",
            ));
        }
        p.validate_prices()?;
    }
    if let Some(p) = percent
        && (p.is_sign_negative() || p > MAX_PERCENT || p.scale() > 4)
    {
        return Err(FieldError::new(
            "percent",
            "`percent` must be 0 to 1,000, at most 4 decimals.",
        ));
    }
    if percent.is_none() && !prices.is_some_and(Fields::sets_a_price) {
        return Err(FieldError::new(
            "prices",
            "Set at least one price or a `percent`.",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "prices_tests.rs"]
mod tests;
