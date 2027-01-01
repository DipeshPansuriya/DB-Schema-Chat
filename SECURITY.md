# Security policy

## Reporting a vulnerability
Please report privately: open the **Security** tab of this repository and choose **Report a
vulnerability** (GitHub private vulnerability reporting). Do not open a public issue for a
security problem.

Include what you did, what happened, what you expected, and the commit you used. This is a
single-maintainer project: reports are handled on a best-effort basis.

## Supported versions
Only the latest commit on `main`.

## What the project does today
- By default the app serves `http://127.0.0.1` only. Public (hosted) mode, turned on with `PublicHost`,
  serves one host name over plain http and must sit behind a proxy that ends TLS. It is meant for a demo
  with sample data, not for real data.
- Models run on the same computer. No cloud model is offered in this version.
- Generated SQL is checked by the guard crate (`crates/dbsc-guard`) before it runs. The guard is
  not a replacement for a **read-only** database user: always connect with one.

Read the README section on connecting a real database first. It states which databases passed the
project's security checks and which did not. Do not point the app at data you cannot afford to expose.
