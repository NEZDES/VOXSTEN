# Security policy

## Reporting a vulnerability

Please report security issues privately via a GitHub security advisory
("Report a vulnerability" on the Security tab) or by contacting the maintainers
directly. Do not open a public issue for a security problem.

## Repository hygiene

- No credentials, API tokens, private keys or service-account files are committed.
  `.gitignore` blocks common secret material (`.env`, `*.pem`, `*.p12`, `*.jks`,
  `key.properties`, `service-account*.json`, signing certificates).
- The Google Drive integration requires an **installed-app OAuth client_id supplied
  at build time** via the `VOXSTEN_GOOGLE_CLIENT_ID` environment variable
  (`src-tauri/src/google_drive.rs`); no client ID is committed to source. Builds
  without the variable keep Google Drive disabled. The matching `client_secret` is
  supplied by the owner at runtime from the OS app-data directory and is never
  committed.
- The application does not send analytics or telemetry. Outbound requests are limited
  to user-initiated Google Drive operations, Hugging Face model downloads, and the
  optional localhost ASR sidecar.
- The Tauri asset protocol is restricted to the app data directories and standard
  user media locations (see `src-tauri/tauri.conf.json`), not the whole filesystem.
