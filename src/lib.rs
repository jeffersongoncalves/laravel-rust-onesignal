//! OneSignal API client for Laravel for Rust: push, email and SMS notifications, segments,
//! users, templates and app info.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

/// Package config, read from `ONESIGNAL_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OneSignalConfig {
    /// `ONESIGNAL_APP_ID`.
    pub app_id: String,
    /// `ONESIGNAL_REST_API_KEY`, sent as `Authorization: Basic <key>`.
    pub rest_api_key: String,
    /// `ONESIGNAL_API_URL`, default `https://api.onesignal.com`.
    pub api_url: String,
}

impl Default for OneSignalConfig {
    fn default() -> Self {
        Self {
            app_id: String::new(),
            rest_api_key: String::new(),
            api_url: "https://api.onesignal.com".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum OneSignalError {
    /// OneSignal refused the call: its first error (or `error`), the HTTP status and the whole body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for OneSignalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "OneSignal request failed: {error}"),
        }
    }
}

impl std::error::Error for OneSignalError {}

pub type Result<T> = std::result::Result<T, OneSignalError>;

/// Who a notification goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Audience {
    Segments(Vec<String>),
    Emails(Vec<String>),
    /// Legacy subscription (player) ids.
    PlayerIds(Vec<String>),
    /// `{"external_id": ["u1"]}` on a channel (`push`, `email`, `sms`).
    Aliases {
        aliases: Value,
        channel: String,
    },
}

impl Default for Audience {
    /// The "Subscribed Users" segment.
    fn default() -> Self {
        Self::Segments(vec!["Subscribed Users".into()])
    }
}

/// A notification for [`OneSignal::send`]; texts are sent as English (`en`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notification {
    pub message: String,
    pub heading: Option<String>,
    pub url: Option<String>,
    pub data: Option<Value>,
    pub audience: Audience,
    /// e.g. `2026-12-24 09:00:00 GMT-0300`.
    pub send_after: Option<String>,
    /// Seconds.
    pub ttl: Option<u32>,
}

/// OneSignal API client.
#[derive(Debug, Clone, Default)]
pub struct OneSignal {
    config: OneSignalConfig,
}

fn paging(limit: u32, offset: u32) -> Vec<(&'static str, String)> {
    vec![("limit", limit.to_string()), ("offset", offset.to_string())]
}

#[allow(clippy::missing_errors_doc)]
impl OneSignal {
    #[must_use]
    pub fn new(config: OneSignalConfig) -> Self {
        Self { config }
    }

    async fn send_request(
        &self,
        request: impl FnOnce(PendingRequest) -> PendingRequest,
    ) -> Result<Value> {
        let pending = PendingRequest::new()
            .base_url(self.config.api_url.trim_end_matches('/'))
            .accept_json()
            .header(
                "Authorization",
                format!("Basic {}", self.config.rest_api_key),
            );
        let response = request(pending)
            .send()
            .await
            .map_err(OneSignalError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["errors"][0]
                .as_str()
                .or_else(|| body["error"].as_str())
                .map_or_else(
                    || format!("OneSignal API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(OneSignalError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, query: Vec<(&str, String)>) -> Result<Value> {
        self.send_request(|r| r.get(path).query(query)).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.send_request(|r| r.post(path).json(body)).await
    }

    pub async fn delete(&self, path: &str, query: Vec<(&str, String)>) -> Result<Value> {
        self.send_request(|r| r.delete(path).query(query)).await
    }

    fn app(&self) -> Vec<(&'static str, String)> {
        vec![("app_id", self.config.app_id.clone())]
    }

    fn app_path(&self, suffix: &str) -> String {
        format!("/api/v1/apps/{}{suffix}", self.config.app_id)
    }

    pub async fn send(&self, notification: &Notification) -> Result<Value> {
        let mut body = json!({
            "app_id": self.config.app_id,
            "contents": { "en": notification.message },
        });
        if let Some(heading) = &notification.heading {
            body["headings"] = json!({ "en": heading });
        }
        if let Some(url) = &notification.url {
            body["url"] = json!(url);
        }
        if let Some(data) = &notification.data {
            body["data"] = data.clone();
        }
        match &notification.audience {
            Audience::Segments(segments) => body["included_segments"] = json!(segments),
            Audience::Emails(emails) => body["include_email_tokens"] = json!(emails),
            Audience::PlayerIds(ids) => body["include_player_ids"] = json!(ids),
            Audience::Aliases { aliases, channel } => {
                body["include_aliases"] = aliases.clone();
                body["target_channel"] = json!(channel);
            }
        }
        if let Some(send_after) = &notification.send_after {
            body["send_after"] = json!(send_after);
        }
        if let Some(ttl) = notification.ttl {
            body["ttl"] = json!(ttl);
        }
        self.post("/api/v1/notifications", body).await
    }

    pub async fn notifications(&self, limit: u32, offset: u32) -> Result<Value> {
        let mut query = self.app();
        query.extend(paging(limit, offset));
        self.get("/api/v1/notifications", query).await
    }

    pub async fn notification(&self, id: &str) -> Result<Value> {
        self.get(&format!("/api/v1/notifications/{id}"), self.app())
            .await
    }

    /// Cancel a scheduled notification.
    pub async fn cancel(&self, id: &str) -> Result<Value> {
        self.delete(&format!("/api/v1/notifications/{id}"), self.app())
            .await
    }

    pub async fn segments(&self, limit: u32, offset: u32) -> Result<Value> {
        self.get(&self.app_path("/segments"), paging(limit, offset))
            .await
    }

    /// `filters` default to everyone with a session (`session_count > 0`).
    pub async fn create_segment(&self, name: &str, filters: Option<Value>) -> Result<Value> {
        let filters = filters.unwrap_or_else(
            || json!([{ "field": "session_count", "relation": ">", "value": "0" }]),
        );
        self.post(
            &self.app_path("/segments"),
            json!({ "name": name, "filters": filters }),
        )
        .await
    }

    pub async fn delete_segment(&self, id: &str) -> Result<Value> {
        self.delete(&self.app_path(&format!("/segments/{id}")), Vec::new())
            .await
    }

    /// A user by alias (`external_id`, `onesignal_id`, or a custom label).
    pub async fn user(&self, alias_id: &str, alias_label: &str) -> Result<Value> {
        self.get(
            &self.app_path(&format!("/users/by/{alias_label}/{alias_id}")),
            Vec::new(),
        )
        .await
    }

    pub async fn create_user(
        &self,
        external_id: Option<&str>,
        email: Option<&str>,
        tags: Option<Value>,
    ) -> Result<Value> {
        let mut body = json!({});
        if let Some(external_id) = external_id {
            body["identity"] = json!({ "external_id": external_id });
        }
        if let Some(email) = email {
            body["subscriptions"] = json!([{ "type": "Email", "token": email }]);
        }
        if let Some(tags) = tags {
            body["tags"] = tags;
        }
        self.post(&self.app_path("/users"), body).await
    }

    pub async fn delete_user(&self, alias_id: &str, alias_label: &str) -> Result<Value> {
        self.delete(
            &self.app_path(&format!("/users/by/{alias_label}/{alias_id}")),
            Vec::new(),
        )
        .await
    }

    pub async fn templates(&self, limit: u32, offset: u32) -> Result<Value> {
        let mut query = self.app();
        query.extend(paging(limit, offset));
        self.get("/api/v1/templates", query).await
    }

    pub async fn template(&self, id: &str) -> Result<Value> {
        self.get(&format!("/api/v1/templates/{id}"), self.app())
            .await
    }

    pub async fn create_template(
        &self,
        name: &str,
        message: Option<&str>,
        heading: Option<&str>,
    ) -> Result<Value> {
        let mut body = json!({ "app_id": self.config.app_id, "name": name });
        if let Some(message) = message {
            body["contents"] = json!({ "en": message });
        }
        if let Some(heading) = heading {
            body["headings"] = json!({ "en": heading });
        }
        self.post("/api/v1/templates", body).await
    }

    /// The configured app.
    pub async fn app_info(&self) -> Result<Value> {
        self.get(&self.app_path(""), Vec::new()).await
    }
}

/// Reads `ONESIGNAL_*` and registers a shared [`OneSignal`] (`Inject<OneSignal>`).
pub struct OneSignalServiceProvider;

impl ServiceProvider for OneSignalServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = OneSignalConfig::default();
        config.set(OneSignalConfig {
            app_id: env.get("ONESIGNAL_APP_ID").unwrap_or_default(),
            rest_api_key: env.get("ONESIGNAL_REST_API_KEY").unwrap_or_default(),
            api_url: env
                .get::<String>("ONESIGNAL_API_URL")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.api_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<OneSignalConfig>().clone();
        app.instance(OneSignal::new(config));
    }
}
