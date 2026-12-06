use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Parses simple `KEY=value` lines from a `.env` file. Intentionally does
/// not support export statements, multiline values, or variable
/// interpolation — those all make silent misconfiguration easier, which is
/// exactly what this tool exists to catch.
pub fn parse_env_file(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let content =
        fs::read_to_string(path).map_err(|e| format!("не удалось прочитать {path:?}: {e}"))?;

    // Editors on Windows often save UTF-8 with a BOM; without this the first
    // key would silently become "\u{feff}KEY" and be reported as missing.
    let content = content.strip_prefix('\u{feff}').unwrap_or(&content);

    let mut vars = BTreeMap::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        let unquoted = strip_matching_quotes(value);
        vars.insert(key.trim().to_string(), unquoted.to_string());
    }
    Ok(vars)
}

fn strip_matching_quotes(value: &str) -> &str {
    let bytes = value.as_bytes();
    if bytes.len() >= 2 {
        let (first, last) = (bytes[0], bytes[bytes.len() - 1]);
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return &value[1..value.len() - 1];
        }
    }
    value
}

pub fn from_process_env() -> BTreeMap<String, String> {
    // `std::env::vars()` panics on a non-UTF-8 name or value; a validator
    // must not crash on the environment it is asked to inspect.
    std::env::vars_os()
        .map(|(k, v)| {
            (
                k.to_string_lossy().into_owned(),
                v.to_string_lossy().into_owned(),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_basic_assignment() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        writeln!(file, "FOO=bar").unwrap();
        let vars = parse_env_file(file.path()).unwrap();
        assert_eq!(vars.get("FOO"), Some(&"bar".to_string()));
    }

    #[test]
    fn strips_quotes() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(file, "FOO=\"bar baz\"\nQUX='single'\n").unwrap();
        let vars = parse_env_file(file.path()).unwrap();
        assert_eq!(vars.get("FOO"), Some(&"bar baz".to_string()));
        assert_eq!(vars.get("QUX"), Some(&"single".to_string()));
    }

    #[test]
    fn strips_utf8_bom_and_handles_crlf() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(file, "\u{feff}FOO=bar\r\nBAZ=1\r\n").unwrap();
        let vars = parse_env_file(file.path()).unwrap();
        assert_eq!(vars.get("FOO"), Some(&"bar".to_string()));
        assert_eq!(vars.get("BAZ"), Some(&"1".to_string()));
    }

    #[test]
    fn skips_comments_and_blank_lines() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(file, "# comment\n\nFOO=bar\n").unwrap();
        let vars = parse_env_file(file.path()).unwrap();
        assert_eq!(vars.len(), 1);
    }
}
