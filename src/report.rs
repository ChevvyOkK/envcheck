use owo_colors::OwoColorize;

use crate::check::{Finding, Report};

pub fn print(report: &Report, strict: bool) {
    for finding in &report.findings {
        match finding {
            Finding::Missing { name } => {
                println!(
                    "  {} {name} — обязательная переменная не задана",
                    "✗".red().bold()
                );
            }
            Finding::InvalidRequired {
                name,
                expected_type,
                value,
            } => {
                println!(
                    "  {} {name} = \"{value}\" — не похоже на {expected_type}",
                    "✗".red().bold()
                );
            }
            Finding::InvalidOptional {
                name,
                expected_type,
                value,
            } => {
                println!(
                    "  {} {name} = \"{value}\" — не похоже на {expected_type}",
                    "!".yellow().bold()
                );
            }
            Finding::UsingDefault { name, default } => {
                println!(
                    "  {} {name} — не задана, будет использовано значение по умолчанию \"{default}\"",
                    "·".dimmed()
                );
            }
            Finding::Undeclared { name } => {
                let marker = if strict {
                    "!".yellow().bold().to_string()
                } else {
                    "·".dimmed().to_string()
                };
                println!("  {marker} {name} — есть в окружении, но не описана в схеме");
            }
        }
    }

    println!();
    if report.has_errors() {
        println!("{}", "envcheck: есть ошибки".red().bold());
    } else if strict && report.undeclared().next().is_some() {
        println!(
            "{}",
            "envcheck: есть необъявленные переменные (--strict)"
                .yellow()
                .bold()
        );
    } else {
        println!("{}", "envcheck: всё в порядке".green().bold());
    }
}

pub fn exit_code(report: &Report, strict: bool) -> i32 {
    if report.has_errors() {
        return 1;
    }
    if strict && report.undeclared().next().is_some() {
        return 1;
    }
    0
}
