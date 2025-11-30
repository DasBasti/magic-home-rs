# magic-home-rs

This is a Rust port of the `magic-home` `cli` and `lib`.

How to run

- Run unit tests:

  ```bash
  cd hue-rs && cargo test
  ```

- Run CLI (help):

  ```bash
  cd hue-rs && cargo run -- --help
  ```

- Example discover:

  ```bash
  cd hue-rs && cargo run -- discover
  ```

Notes
- You will need network access to discovery and device operations.
- Unit tests currently validate parsing, building color commands and CLI parsing.
