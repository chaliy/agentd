# agentd-client

A blocking HTTP client for Rust services. It depends on reqwest and serde_json.
Use a worker thread when integrating with async code.

```sh
cargo add agentd-client --path ./sdk/rust
cargo run --manifest-path sdk/rust/Cargo.toml --example session
```

The [example](examples/session.rs) uses AGENTD_URL and AGENTD_API_KEY.
It creates a session for the registered bike-shop agent and sends one paid
prompt if you use a live model. It reads history and follows events until
the turn completes. Return false from the callback to close the connection.
