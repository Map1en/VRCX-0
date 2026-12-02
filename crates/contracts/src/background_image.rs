use serde_json::Value;
use url::Url;

pub const NASA_EPIC_METADATA_URL: &str = "https://epic.gsfc.nasa.gov/api/natural";

#[derive(Debug, thiserror::Error)]
pub enum BackgroundImageProtocolError {
    #[error("{0}")]
    Custom(String),
}

type Result<T> = std::result::Result<T, BackgroundImageProtocolError>;

fn custom(message: impl Into<String>) -> BackgroundImageProtocolError {
    BackgroundImageProtocolError::Custom(message.into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackgroundImageProviderImage {
    pub image_url: String,
    pub title: String,
    pub author: String,
    pub license: String,
    pub source: String,
}

fn normalize_https_url(raw_url: &str) -> Result<String> {
    let parsed =
        Url::parse(raw_url).map_err(|error| custom(format!("invalid image URL: {error}")))?;
    if parsed.scheme() != "https" {
        return Err(custom("Background Image must use HTTPS."));
    }
    Ok(parsed.to_string())
}

fn parse_json(body: &str) -> Result<Value> {
    serde_json::from_str(body)
        .map_err(|error| custom(format!("invalid provider response: {error}")))
}

fn text_field<'a>(value: &'a Value, field: &str) -> &'a str {
    value.get(field).and_then(Value::as_str).unwrap_or_default()
}

pub fn parse_nasa_epic_response(body: &str) -> Result<BackgroundImageProviderImage> {
    let payload = parse_json(body)?;
    let entry = payload
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|entry| {
            !text_field(entry, "image").is_empty() && !text_field(entry, "date").is_empty()
        })
        .max_by(|left, right| text_field(left, "date").cmp(text_field(right, "date")))
        .ok_or_else(|| custom("NASA EPIC did not return image metadata."))?;

    let date = text_field(entry, "date")
        .split(' ')
        .next()
        .unwrap_or_default();
    let mut parts = date.split('-');
    let (Some(yyyy), Some(mm), Some(dd)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(custom("NASA EPIC did not return image metadata."));
    };
    let image = text_field(entry, "image");
    let image_url = normalize_https_url(&format!(
        "https://epic.gsfc.nasa.gov/archive/natural/{yyyy}/{mm}/{dd}/jpg/{image}.jpg"
    ))?;
    let caption = text_field(entry, "caption");

    Ok(BackgroundImageProviderImage {
        image_url,
        title: if caption.is_empty() {
            "Earth from DSCOVR EPIC".into()
        } else {
            caption.into()
        },
        author: "NASA EPIC / DSCOVR".into(),
        license: "NASA media usage guidelines".into(),
        source: "NASA EPIC".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nasa_epic_picks_latest_entry_and_builds_archive_url() {
        let body = r#"[
            {"image": "epic_old", "date": "2026-07-01 00:31:45", "caption": "Old"},
            {"image": "epic_new", "date": "2026-07-02 00:31:45", "caption": "Fresh Earth"}
        ]"#;
        let image = parse_nasa_epic_response(body).unwrap();
        assert_eq!(
            image.image_url,
            "https://epic.gsfc.nasa.gov/archive/natural/2026/07/02/jpg/epic_new.jpg"
        );
        assert_eq!(image.title, "Fresh Earth");
    }

    #[test]
    fn nasa_epic_rejects_empty_metadata() {
        assert!(parse_nasa_epic_response("[]").is_err());
        assert!(parse_nasa_epic_response(r#"[{"image": "", "date": ""}]"#).is_err());
    }
}
