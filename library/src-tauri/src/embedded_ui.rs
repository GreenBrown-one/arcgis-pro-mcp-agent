//! Validate the actual decompressed executable assets before a candidate can ship.
#[derive(Debug, serde::Serialize)]
pub struct AssetSummary {
    pub status: &'static str,
    pub files: usize,
    pub scripts: usize,
    pub styles: usize,
}

pub fn validate(
    keys: &[String],
    get: impl Fn(&str) -> Option<Vec<u8>>,
) -> Result<AssetSummary, &'static str> {
    let index = get("/index.html").ok_or("ui_index_missing")?;
    let html = std::str::from_utf8(&index).map_err(|_| "ui_index_invalid")?;
    if !html.contains("id=\"root\"") {
        return Err("ui_root_missing");
    }
    for key in keys {
        let bytes = get(key).ok_or("ui_asset_decompression_failed")?;
        if bytes.is_empty() || bytes.iter().all(|b| *b == 0) {
            return Err("ui_asset_empty");
        }
    }
    let mut scripts = 0;
    let mut styles = 0;
    for attribute in ["src=\"", "href=\""] {
        for part in html.split(attribute).skip(1) {
            let path = part.split('"').next().ok_or("ui_reference_invalid")?;
            if !path.ends_with(".js") && !path.ends_with(".css") {
                continue;
            }
            if !path.starts_with('/') || !keys.iter().any(|key| key == path) {
                return Err("ui_reference_missing");
            }
            let bytes = get(path).ok_or("ui_asset_decompression_failed")?;
            let text = std::str::from_utf8(&bytes).map_err(|_| "ui_asset_invalid_utf8")?;
            if text.trim_start().starts_with('<') || text.contains('\0') {
                return Err("ui_asset_invalid_content");
            }
            if path.ends_with(".js") {
                scripts += 1;
            } else {
                styles += 1;
            }
        }
    }
    if scripts == 0 || styles == 0 {
        return Err("ui_entry_assets_missing");
    }
    Ok(AssetSummary {
        status: "ok",
        files: keys.len(),
        scripts,
        styles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> std::collections::BTreeMap<String, Vec<u8>> {
        [
            ("/index.html", b"<div id=\"root\"></div><script src=\"/assets/app.js\"></script><link href=\"/assets/app.css\">".to_vec()),
            ("/assets/app.js", b"document.title='ready'".to_vec()),
            ("/assets/app.css", b"body{color:black}".to_vec()),
        ].into_iter().map(|(key, value)| (key.to_owned(), value)).collect()
    }
    #[test]
    fn complete_embedded_ui_passes() {
        let files = fixture();
        let result = validate(&files.keys().cloned().collect::<Vec<_>>(), |key| {
            files.get(key).cloned()
        })
        .unwrap();
        assert_eq!((result.files, result.scripts, result.styles), (3, 1, 1));
    }
    #[test]
    fn corrupt_compression_or_missing_hashed_asset_blocks_delivery() {
        let files = fixture();
        let keys = files.keys().cloned().collect::<Vec<_>>();
        assert!(
            validate(&keys, |key| if key.ends_with(".js") {
                None
            } else {
                files.get(key).cloned()
            })
            .is_err()
        );
        assert!(validate(&keys[1..], |key| files.get(key).cloned()).is_err());
    }
    #[test]
    fn zero_filled_assets_and_html_fallback_are_not_a_success() {
        for replacement in [vec![0; 100], b"<!doctype html>fallback".to_vec()] {
            let mut files = fixture();
            files.insert("/assets/app.js".to_owned(), replacement);
            assert!(
                validate(&files.keys().cloned().collect::<Vec<_>>(), |key| files
                    .get(key)
                    .cloned())
                .is_err()
            );
        }
    }
}
