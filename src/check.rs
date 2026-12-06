use std::collections::BTreeMap;

use crate::schema::Schema;

#[derive(Debug, PartialEq, Eq)]
pub enum Finding {
    Missing { name: String },
    InvalidRequired { name: String, expected_type: String },
    InvalidOptional { name: String, expected_type: String },
    UsingDefault { name: String, default: String },
    Undeclared { name: String },
}

#[derive(Debug, Default)]
pub struct Report {
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn errors(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .filter(|f| matches!(f, Finding::Missing { .. } | Finding::InvalidRequired { .. }))
    }

    pub fn has_errors(&self) -> bool {
        self.errors().next().is_some()
    }

    pub fn undeclared(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .filter(|f| matches!(f, Finding::Undeclared { .. }))
    }
}

pub fn run(schema: &Schema, actual: &BTreeMap<String, String>) -> Report {
    let mut report = Report::default();

    for var in schema.vars.values() {
        match actual.get(&var.name).filter(|v| !v.is_empty()) {
            None => {
                if var.required {
                    report.findings.push(Finding::Missing {
                        name: var.name.clone(),
                    });
                } else if let Some(default) = &var.default {
                    report.findings.push(Finding::UsingDefault {
                        name: var.name.clone(),
                        default: default.clone(),
                    });
                }
            }
            Some(value) => {
                if !var.var_type.matches(value) {
                    if var.required {
                        report.findings.push(Finding::InvalidRequired {
                            name: var.name.clone(),
                            expected_type: var.var_type.to_string(),
                        });
                    } else {
                        report.findings.push(Finding::InvalidOptional {
                            name: var.name.clone(),
                            expected_type: var.var_type.to_string(),
                        });
                    }
                }
            }
        }
    }

    for name in actual.keys() {
        if !schema.vars.contains_key(name) {
            report
                .findings
                .push(Finding::Undeclared { name: name.clone() });
        }
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{SchemaVar, VarType};

    fn schema_with(vars: Vec<SchemaVar>) -> Schema {
        Schema {
            vars: vars.into_iter().map(|v| (v.name.clone(), v)).collect(),
        }
    }

    #[test]
    fn missing_required_is_an_error() {
        let schema = schema_with(vec![SchemaVar {
            name: "DATABASE_URL".into(),
            required: true,
            var_type: VarType::String,
            default: None,
        }]);
        let report = run(&schema, &BTreeMap::new());
        assert!(report.has_errors());
        assert!(matches!(&report.findings[0], Finding::Missing { name } if name == "DATABASE_URL"));
    }

    #[test]
    fn missing_optional_uses_default_and_is_not_an_error() {
        let schema = schema_with(vec![SchemaVar {
            name: "LOG_LEVEL".into(),
            required: false,
            var_type: VarType::String,
            default: Some("info".into()),
        }]);
        let report = run(&schema, &BTreeMap::new());
        assert!(!report.has_errors());
        assert!(matches!(&report.findings[0], Finding::UsingDefault { .. }));
    }

    #[test]
    fn present_required_with_wrong_type_is_an_error() {
        let schema = schema_with(vec![SchemaVar {
            name: "WEB_ORIGIN".into(),
            required: true,
            var_type: VarType::Url,
            default: None,
        }]);
        let mut actual = BTreeMap::new();
        actual.insert("WEB_ORIGIN".to_string(), "not-a-url".to_string());
        let report = run(&schema, &actual);
        assert!(report.has_errors());
    }

    #[test]
    fn findings_never_carry_the_offending_value() {
        // The value may be a secret (a connection string with a password, a
        // token). Findings must not hold it, so no printer can leak it.
        let schema = schema_with(vec![SchemaVar {
            name: "DATABASE_URL".into(),
            required: true,
            var_type: VarType::Url,
            default: None,
        }]);
        let mut actual = BTreeMap::new();
        actual.insert("DATABASE_URL".to_string(), "hunter2-not-a-url".to_string());
        let report = run(&schema, &actual);
        assert!(report.has_errors());
        assert!(!format!("{:?}", report.findings).contains("hunter2"));
    }

    #[test]
    fn present_and_valid_is_clean() {
        let schema = schema_with(vec![SchemaVar {
            name: "PORT".into(),
            required: true,
            var_type: VarType::Number,
            default: None,
        }]);
        let mut actual = BTreeMap::new();
        actual.insert("PORT".to_string(), "3000".to_string());
        let report = run(&schema, &actual);
        assert!(report.findings.is_empty());
    }

    #[test]
    fn undeclared_var_is_reported_but_not_an_error() {
        let schema = schema_with(vec![]);
        let mut actual = BTreeMap::new();
        actual.insert("MYSTERY_VAR".to_string(), "x".to_string());
        let report = run(&schema, &actual);
        assert!(!report.has_errors());
        assert_eq!(report.undeclared().count(), 1);
    }

    #[test]
    fn empty_string_value_counts_as_missing() {
        let schema = schema_with(vec![SchemaVar {
            name: "API_KEY".into(),
            required: true,
            var_type: VarType::String,
            default: None,
        }]);
        let mut actual = BTreeMap::new();
        actual.insert("API_KEY".to_string(), "".to_string());
        let report = run(&schema, &actual);
        assert!(report.has_errors());
    }
}
