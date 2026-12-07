use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_onesignal::{Audience, Notification, OneSignal, OneSignalConfig, OneSignalError};
use serde_json::{Value, json};

fn onesignal() -> OneSignal {
    OneSignal::new(OneSignalConfig {
        app_id: "app-1".into(),
        rest_api_key: "rest".into(),
        ..OneSignalConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn sends_and_manages() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "id": "n1" }));
            let onesignal = onesignal();
            onesignal
                .send(&Notification {
                    message: "Hello".into(),
                    heading: Some("Hi".into()),
                    ..Notification::default()
                })
                .await?;
            onesignal
                .send(&Notification {
                    message: "Order shipped".into(),
                    audience: Audience::Aliases {
                        aliases: json!({ "external_id": ["u1"] }),
                        channel: "push".into(),
                    },
                    ttl: Some(3600),
                    ..Notification::default()
                })
                .await?;
            onesignal.cancel("n1").await?;
            onesignal.user("u1", "external_id").await?;

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://api.onesignal.com/api/v1/notifications"
            );
            assert_eq!(sent[0].header("authorization"), Some("Basic rest"));
            assert_eq!(
                sent[0].json::<Value>().unwrap(),
                json!({
                    "app_id": "app-1",
                    "contents": { "en": "Hello" },
                    "headings": { "en": "Hi" },
                    "included_segments": ["Subscribed Users"],
                })
            );
            let aliased: Value = sent[1].json().unwrap();
            assert_eq!(aliased["include_aliases"], json!({ "external_id": ["u1"] }));
            assert_eq!(aliased["target_channel"], "push");
            assert_eq!(aliased["ttl"], 3600);
            assert_eq!(sent[2].method(), "DELETE");
            assert_eq!(
                sent[2].url(),
                "https://api.onesignal.com/api/v1/notifications/n1?app_id=app-1"
            );
            assert_eq!(
                sent[3].url(),
                "https://api.onesignal.com/api/v1/apps/app-1/users/by/external_id/u1"
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn reports_errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response().status(400).json(json!({ "errors": ["Message Notifications must have English language content"] })),
            );
            match onesignal().send(&Notification::default()).await {
                Err(OneSignalError::Api { status, message, .. }) => {
                    assert_eq!(status, 400);
                    assert_eq!(message, "Message Notifications must have English language content");
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
