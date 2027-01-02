use kaeso_core::calendar::Zone;
use kaeso_core::text::hidden;

use super::error::{ApiError, ApiResult};
use super::projects::limits::instance_zone;
use crate::state::AppState;

pub(crate) fn validate_name(param: &str, name: &str) -> ApiResult<String> {
    validate_label(param, name, 100)
}

pub(crate) fn validate_label(param: &str, name: &str, max: usize) -> ApiResult<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > max {
        return Err(ApiError::invalid(
            param,
            format!("`{param}` must be 1 to {max} characters."),
        ));
    }
    if name.chars().any(hidden) {
        return Err(ApiError::invalid(
            param,
            format!("`{param}` can't contain line breaks or invisible characters."),
        ));
    }
    Ok(name.to_owned())
}

pub(crate) fn display_name(name: &str) -> Option<String> {
    validate_name("name", name).ok()
}

/// The name an identity provider or a directory gives a person. Some send the address where they
/// have no name.
pub(crate) fn supplied_name(name: &str) -> Option<String> {
    display_name(name).filter(|n| kaeso_core::email::normalize(n).is_err())
}

pub(crate) fn validate_email(param: &str, email: &str) -> ApiResult<String> {
    kaeso_core::email::normalize(email).map_err(|e| ApiError::invalid(param, format!("{e}.")))
}

pub(crate) fn validate_time_zone(param: &str, zone: &str) -> ApiResult<String> {
    let zone = zone.trim();
    crate::time_zone::parse(zone)
        .map(|_| zone.to_owned())
        .ok_or_else(|| {
            ApiError::invalid(
                param,
                format!("`{param}` isn't a known time zone; choose one such as `Europe/Berlin`."),
            )
        })
}

/// The zone days are asked for in: UTC when nothing is said, or the instance's. Days are counted in
/// no other.
pub(crate) async fn asked_zone(state: &AppState, asked: Option<&str>) -> ApiResult<Zone> {
    let asked = match asked {
        None | Some("UTC") => return Ok(Zone::default()),
        Some(asked) => asked,
    };
    let own = instance_zone(state).await?;
    if asked == "instance" || asked == own {
        return Ok(Zone::new(&own));
    }
    Err(ApiError::invalid(
        "time_zone",
        format!("Use `UTC`, or `instance` for the instance's time zone, `{own}`."),
    ))
}

#[cfg(test)]
mod tests {
    use super::{display_name, validate_label, validate_name, validate_time_zone};

    #[test]
    fn time_zones_are_iana_names() {
        assert_eq!(
            validate_time_zone("timezone", " Europe/Berlin ").unwrap(),
            "Europe/Berlin"
        );
        assert_eq!(validate_time_zone("timezone", "UTC").unwrap(), "UTC");
        assert_eq!(
            validate_time_zone("timezone", "Berlin")
                .unwrap_err()
                .to_string(),
            "`timezone` isn't a known time zone; choose one such as `Europe/Berlin`."
        );
    }

    #[test]
    fn names_are_one_visible_line() {
        assert_eq!(
            validate_name("name", "  Ada Lovelace ").unwrap(),
            "Ada Lovelace"
        );
        assert_eq!(validate_name("name", "Bücher GmbH").unwrap(), "Bücher GmbH");
        assert_eq!(validate_name("name", "数据平台").unwrap(), "数据平台");
        for bad in [
            "Acme\nReset your password at https://evil.example",
            "Acme\r\nBcc: x",
            "Acme\u{202E}gnp.exe",
            "Ac\u{200B}me",
            "Acme\u{2066}x",
            "Acme\u{0007}",
            "Acme\u{FEFF}",
        ] {
            let e = validate_name("name", bad).unwrap_err();
            assert_eq!(
                e.to_string(),
                "`name` can't contain line breaks or invisible characters.",
                "{bad:?}"
            );
            assert_eq!(display_name(bad), None);
        }
    }

    #[test]
    fn a_label_has_its_own_length() {
        assert_eq!(validate_label("name", " Acme ID ", 50).unwrap(), "Acme ID");
        assert_eq!(
            validate_label("name", &"x".repeat(51), 50)
                .unwrap_err()
                .to_string(),
            "`name` must be 1 to 50 characters."
        );
    }
}
