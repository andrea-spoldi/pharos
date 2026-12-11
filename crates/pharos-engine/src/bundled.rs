//! The platform repo a branded build ships with (`platform.json`, T-013). Depends only on
//! `serde`/`serde_json`/`std`: `src-tauri/build.rs` compiles this file to validate the
//! config at build time, so the build and the app agree on what is valid.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundledPlatform {
    pub url: String,
    #[serde(default = "default_branch")]
    pub branch: String,
}

fn default_branch() -> String {
    "main".into()
}

/// The branch rule `add_source` applies: git would read a leading `-` as an option.
pub fn valid_branch(branch: &str) -> bool {
    !branch.is_empty() && !branch.starts_with('-') && !branch.contains(char::is_whitespace)
}

impl BundledPlatform {
    /// Parses and validates `platform.json`; the url is trimmed.
    pub fn parse(json: &str) -> Result<Self, String> {
        let mut p: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        p.url = p.url.trim().to_owned();
        if p.url.is_empty() {
            return Err("url is empty".into());
        }
        if !valid_branch(&p.branch) {
            return Err(format!("branch `{}` is not a valid branch name", p.branch));
        }
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bp(url: &str, branch: &str) -> BundledPlatform {
        BundledPlatform {
            url: url.into(),
            branch: branch.into(),
        }
    }

    #[test]
    fn parses_url_and_branch() {
        let p = BundledPlatform::parse(
            r#"{"url":" git@gitlab.acme:platform/pharos.git ","branch":"main"}"#,
        );
        assert_eq!(p, Ok(bp("git@gitlab.acme:platform/pharos.git", "main")));
    }

    #[test]
    fn branch_defaults_to_main() {
        assert_eq!(
            BundledPlatform::parse(r#"{"url":"/tmp/x"}"#),
            Ok(bp("/tmp/x", "main"))
        );
    }

    #[test]
    fn rejects_bad_json() {
        assert!(BundledPlatform::parse("{url:").is_err());
    }

    #[test]
    fn rejects_empty_url() {
        let err = BundledPlatform::parse(r#"{"url":"  "}"#).unwrap_err();
        assert!(err.contains("url is empty"), "{err}");
    }

    #[test]
    fn rejects_bad_branch() {
        for b in ["-x", "a b", ""] {
            let err =
                BundledPlatform::parse(&format!(r#"{{"url":"/x","branch":"{b}"}}"#)).unwrap_err();
            assert!(err.contains("not a valid branch name"), "{b}: {err}");
        }
    }

    #[test]
    fn rejects_unknown_fields() {
        assert!(BundledPlatform::parse(r#"{"url":"/x","brnch":"m"}"#).is_err());
    }
}
