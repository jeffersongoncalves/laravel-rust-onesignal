![Laravel Rust OneSignal](banners/laravel-rust-onesignal.png)

# Laravel Rust OneSignal

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-onesignal?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-onesignal/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-onesignal/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-onesignal/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-onesignal?style=flat-square)](LICENSE.md)

[OneSignal](https://onesignal.com/) API client for [Laravel for Rust](https://laravel.com/rust): push, email and SMS notifications, segments, users, templates and app info.

Rust port of [jeffersongoncalves/laravel-onesignal](https://github.com/jeffersongoncalves/laravel-onesignal). `send` takes a `Notification` whose `Audience` replaces the PHP package's mutually exclusive segment/email/player/alias arguments.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-onesignal = { git = "https://github.com/jeffersongoncalves/laravel-rust-onesignal" }
```

```rust
providers.add(laravel_rust_onesignal::OneSignalServiceProvider);
```

| Env | Default | |
|---|---|---|
| `ONESIGNAL_APP_ID` | empty | |
| `ONESIGNAL_REST_API_KEY` | empty | Sent as `Authorization: Basic <key>` |
| `ONESIGNAL_API_URL` | `https://api.onesignal.com` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_onesignal::{Audience, Notification, OneSignal};
use serde_json::json;

async fn notify(onesignal: Inject<OneSignal>) -> laravel::Result<()> {
    // everyone subscribed
    onesignal.send(&Notification { message: "New release out!".into(), ..Notification::default() }).await?;
    // one user, by external id
    onesignal
        .send(&Notification {
            message: "Your order shipped".into(),
            heading: Some("Acme".into()),
            url: Some("https://acme.com/orders/42".into()),
            audience: Audience::Aliases { aliases: json!({ "external_id": ["user-42"] }), channel: "push".into() },
            ..Notification::default()
        })
        .await?;
    onesignal.create_user(Some("user-42"), Some("ann@acme.com"), Some(json!({ "plan": "pro" }))).await?;
    Ok(())
}
```

| Call | |
|---|---|
| `send(&Notification)`, `notifications(limit, offset)`, `notification(id)`, `cancel(id)` | |
| `segments(limit, offset)`, `create_segment(name, filters)`, `delete_segment(id)` | |
| `user(alias, label)`, `create_user(external_id, email, tags)`, `delete_user(alias, label)` | |
| `templates(limit, offset)`, `template(id)`, `create_template(name, message, heading)` | |
| `app_info()` | |

`Audience`: `Segments` (default `["Subscribed Users"]`), `Emails`, `PlayerIds`, `Aliases { aliases, channel }`. Every call returns the API's JSON as `serde_json::Value`; `get/post/delete` reach any other endpoint.

## Errors

`Result<Value, OneSignalError>`: `Api { status, message, body }` with OneSignal's first error, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
