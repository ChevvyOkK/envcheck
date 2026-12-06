use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarType {
    String,
    Url,
    Number,
    Bool,
}

impl VarType {
    fn from_annotation(s: &str) -> Option<VarType> {
        match s {
            "url" => Some(VarType::Url),
            "number" => Some(VarType::Number),
            "bool" => Some(VarType::Bool),
            "string" => Some(VarType::String),
            _ => None,
        }
    }

    pub fn matches(self, value: &str) -> bool {
        match self {
            VarType::String => true,
            // Accepts any `scheme://...` — not just http(s), since plenty of
            // "url" env vars are actually postgres://, redis://, amqp://, etc.
            VarType::Url => match value.split_once("://") {
                Some((scheme, _)) => {
                    !scheme.is_empty()
                        && scheme
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
                }
                None => false,
            },
            // "NaN" and "inf" parse as f64 but are not config numbers.
            VarType::Number => value.parse::<f64>().is_ok_and(f64::is_finite),
            VarType::Bool => matches!(
                value.to_ascii_lowercase().as_str(),
                "true" | "false" | "1" | "0" | "yes" | "no"
            ),
        }
    }
}

impl fmt::Display for VarType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            VarType::String => "string",
            VarType::Url => "url",
            VarType::Number => "number",
            VarType::Bool => "bool",
        };
        write!(f, "{s}")
    }
}

#[derive(Debug, Clone)]
pub struct SchemaVar {
    pub name: String,
    pub required: bool,
    pub var_type: VarType,
    pub default: Option<String>,
}

#[derive(Debug, Default)]
pub struct Schema {
    pub vars: BTreeMap<String, SchemaVar>,
}

/// Parses a `.env.example`-style schema file.
///
/// Plain `KEY=` lines are required by default; `KEY=value` with a non-empty
/// value is treated as having a default (and so optional). A comment line
/// directly above an entry can override this with `# optional`, or declare
/// an expected shape with `# type:url` / `# type:number` / `# type:bool`.
/// Multiple annotations can share one comment line, comma-separated.
pub fn parse(path: &Path) -> Result<Schema, String> {
    let content =
        fs::read_to_string(path).map_err(|e| format!("не удалось прочитать {path:?}: {e}"))?;

    let content = content.strip_prefix('\u{feff}').unwrap_or(&content);

    let mut schema = Schema::default();
    let mut pending_optional = false;
    let mut pending_type = VarType::String;

    for raw_line in content.lines() {
        let line = raw_line.trim();

        if line.is_empty() {
            pending_optional = false;
            pending_type = VarType::String;
            continue;
        }

        if let Some(comment) = line.strip_prefix('#') {
            for token in comment.split(',') {
                let token = token.trim();
                if token.eq_ignore_ascii_case("optional") {
                    pending_optional = true;
                } else if let Some(ty) = token
                    .strip_prefix("type:")
                    .and_then(|t| VarType::from_annotation(t.trim()))
                {
                    pending_type = ty;
                }
            }
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            pending_optional = false;
            pending_type = VarType::String;
            continue;
        };

        let key = key.trim().to_string();
        let value = value.trim().to_string();
        let has_default = !value.is_empty();

        schema.vars.insert(
            key.clone(),
            SchemaVar {
                name: key,
                required: !pending_optional && !has_default,
                var_type: pending_type,
                default: has_default.then_some(value),
            },
        );

        pending_optional = false;
        pending_type = VarType::String;
    }

    Ok(schema)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_temp(contents: &str) -> tempfile::NamedTempFile {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(contents.as_bytes()).unwrap();
        file
    }

    #[test]
    fn schema_with_bom_keeps_first_key() {
        let file = write_temp("\u{feff}DATABASE_URL=\n");
        assert!(
            parse(file.path())
                .unwrap()
                .vars
                .contains_key("DATABASE_URL")
        );
    }

    #[test]
    fn blank_value_is_required() {
        let file = write_temp("DATABASE_URL=\n");
        let schema = parse(file.path()).unwrap();
        let var = &schema.vars["DATABASE_URL"];
        assert!(var.required);
        assert_eq!(var.var_type, VarType::String);
        assert_eq!(var.default, None);
    }

    #[test]
    fn value_with_default_is_optional() {
        let file = write_temp("LOG_LEVEL=info\n");
        let schema = parse(file.path()).unwrap();
        let var = &schema.vars["LOG_LEVEL"];
        assert!(!var.required);
        assert_eq!(var.default.as_deref(), Some("info"));
    }

    #[test]
    fn optional_annotation_overrides_blank_value() {
        let file = write_temp("# optional\nFEATURE_FLAG=\n");
        let schema = parse(file.path()).unwrap();
        assert!(!schema.vars["FEATURE_FLAG"].required);
    }

    #[test]
    fn type_annotation_is_parsed() {
        let file = write_temp("# type:url\nWEB_ORIGIN=\n");
        let schema = parse(file.path()).unwrap();
        assert_eq!(schema.vars["WEB_ORIGIN"].var_type, VarType::Url);
    }

    #[test]
    fn combined_annotations_on_one_line() {
        let file = write_temp("# optional, type:number\nPORT=\n");
        let schema = parse(file.path()).unwrap();
        let var = &schema.vars["PORT"];
        assert!(!var.required);
        assert_eq!(var.var_type, VarType::Number);
    }

    #[test]
    fn comments_and_blank_lines_reset_pending_state() {
        let file = write_temp("# optional\n\nSTRICT_VAR=\n");
        let schema = parse(file.path()).unwrap();
        assert!(schema.vars["STRICT_VAR"].required);
    }

    #[test]
    fn url_type_validation() {
        assert!(VarType::Url.matches("https://example.com"));
        assert!(!VarType::Url.matches("example.com"));
    }

    #[test]
    fn url_type_accepts_non_http_schemes() {
        assert!(VarType::Url.matches("postgres://user:pass@host/db"));
        assert!(VarType::Url.matches("redis://localhost:6379"));
        assert!(!VarType::Url.matches("://missing-scheme"));
    }

    #[test]
    fn number_type_validation() {
        assert!(VarType::Number.matches("42"));
        assert!(VarType::Number.matches("3.14"));
        assert!(!VarType::Number.matches("not-a-number"));
        assert!(!VarType::Number.matches("NaN"));
        assert!(!VarType::Number.matches("inf"));
    }

    #[test]
    fn bool_type_validation() {
        assert!(VarType::Bool.matches("true"));
        assert!(VarType::Bool.matches("0"));
        assert!(!VarType::Bool.matches("maybe"));
    }
}
