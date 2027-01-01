# Contributing

Issues and pull requests are welcome. For a larger change, open an issue first.

## You need
Rust 1.100 or later with `rustfmt` and `clippy`, and a C compiler.

## Build and check
```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```
Some tests need a sample database server (`docker compose up -d`). Without it they are marked `#[ignore]` or
print `SKIPPED` and pass, so a green run without the servers does not cover the database paths.

## Pull requests
- Keep one change per pull request and describe how you checked it.
- Do not commit secrets, `.env` files, personal data or machine-specific paths.
- Report security problems as described in [SECURITY.md](SECURITY.md), not in a pull request.
- By contributing you agree that your work is released under the [MIT license](LICENSE).
- Follow the [code of conduct](CODE_OF_CONDUCT.md).
