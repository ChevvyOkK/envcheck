# envcheck

![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)

A small CLI that validates environment variables against a `.env.example`-style
schema — so a missing or malformed config value fails loudly on your machine
or in CI, instead of silently in production.

## Why this exists

While deploying [SkillForge](https://github.com/ChevvyOkK/skillforge) (a
separate project in this portfolio), I lost real time to two env-var bugs
that both failed *silently*: the frontend's `NEXT_PUBLIC_API_URL` was never
set on Vercel, so it quietly fell back to `localhost:4000` in production, and
the backend's `WEB_ORIGIN` was never set on Render, so CORS silently rejected
every request from the real frontend domain. Nothing crashed — the app just
didn't work, and the failure mode gave no hint why.

`envcheck` is the tool I wanted at that moment: run it once against a schema
and it tells you exactly which required variables are missing or malformed,
before you spend an hour staring at a blank page wondering why login doesn't
work.

## Usage

```bash
# Check a .env file against a schema
envcheck --schema .env.example --env .env

# Check the actual process environment instead (e.g. in a CI job or a
# pre-deploy step, right before the values matter)
envcheck --schema .env.example

# Also fail if the target has variables the schema doesn't know about
envcheck --schema .env.example --env .env --strict
```

Exit code is `0` if everything required is present and valid, `1` if not —
so it plugs straight into a CI step or a pre-deploy hook.

## Schema format

Reuses the `.env.example` convention most projects already have, with two
small extensions read from a comment on the line directly above an entry:

```bash
# A blank value is required by default.
DATABASE_URL=

# A non-empty value is treated as a default, making the variable optional.
LOG_LEVEL=info

# `# optional` marks a variable optional even with a blank value.
# optional
FEATURE_FLAG=

# `# type:url` / `# type:number` / `# type:bool` validates the shape of
# whatever value is actually set, not just its presence. `url` accepts any
# `scheme://...` (postgres://, redis://, https://, ...), not just http(s).
# type:url
WEB_ORIGIN=
```

See [`examples/.env.example`](examples/.env.example) for a complete one.

## What it deliberately doesn't do

No `.env` interpolation, no multiline values, no secret-store integration.
The parsing is intentionally minimal — the point is catching "this variable
is missing or obviously wrong" before deploy, not being a full `.env`
runtime. Silent, clever parsing is exactly the kind of thing that caused the
bug this tool exists to catch.

## Building from source

```bash
cargo build --release
```

Needs Rust 2024 edition (stable). No non-Rust dependencies.

> On Windows with MinGW, if your checkout path contains non-ASCII
> characters, the linker may fail. Work around it locally (not committed —
> it's a machine-specific path) with a `.cargo/config.toml`:
> ```toml
> [build]
> target-dir = "C:/some/ascii/only/path"
> ```

## Tests

```bash
cargo test
```
