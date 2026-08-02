mod check;
mod env_source;
mod report;
mod schema;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

/// envcheck — validates environment variables against a `.env.example`-style
/// schema before you find out the hard way in production.
#[derive(Parser, Debug)]
#[command(name = "envcheck", version, about)]
struct Args {
    /// Path to the schema file describing expected variables.
    #[arg(short, long, default_value = ".env.example")]
    schema: PathBuf,

    /// Path to a .env file to check. If omitted, checks the process
    /// environment instead (useful in CI or right before a deploy).
    #[arg(short, long)]
    env: Option<PathBuf>,

    /// Also fail if the target has variables not declared in the schema.
    #[arg(long)]
    strict: bool,
}

fn main() -> ExitCode {
    let args = Args::parse();

    let schema = match schema::parse(&args.schema) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("envcheck: {e}");
            return ExitCode::from(2);
        }
    };

    let actual = match &args.env {
        Some(path) => match env_source::parse_env_file(path) {
            Ok(vars) => vars,
            Err(e) => {
                eprintln!("envcheck: {e}");
                return ExitCode::from(2);
            }
        },
        None => env_source::from_process_env(),
    };

    let source_label = args
        .env
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "переменные окружения процесса".to_string());
    println!("Схема: {}", args.schema.display());
    println!("Проверяю: {source_label}\n");

    let result = check::run(&schema, &actual);
    report::print(&result, args.strict);

    ExitCode::from(report::exit_code(&result, args.strict) as u8)
}
