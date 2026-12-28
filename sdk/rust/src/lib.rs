//! Blocking session client, independent of the daemon and Everruns Core.
use reqwest::{
    Method, Url,
    blocking::{Client as Http, Response},
    redirect::Policy,
};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::time::Duration;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub struct ApiError {
    pub status: u16,
    pub code: Option<String>,
    pub detail: String,
    pub hint: Option<String>,
}
impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.status, self.detail)?;
        if let Some(hint) = &self.hint {
            write!(f, " ({hint})")?;
        }
        Ok(())
    }
}
impl std::error::Error for ApiError {}

/// A typed view of a streamed event. The payload stays open to new tool types.
#[derive(Debug, serde::Deserialize)]
pub struct Event {
    #[serde(rename = "type")]
    pub kind: String,
    pub sequence: Option<u64>,
    #[serde(default)]
    pub data: Value,
    #[serde(flatten)]
    pub fields: serde_json::Map<String, Value>,
}

pub struct Client {
    http: Http,
    url: Url,
    key: Option<String>,
}

impl Client {
    pub fn new(url: &str, key: Option<String>) -> Result<Self> {
        let http = Http::builder()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(180))
            .build()?;
        Ok(Self {
            http,
            url: Url::parse(url)?,
            key,
        })
    }

    fn request(
        &self,
        path: &[&str],
        body: Option<Value>,
        query: &[(&str, &str)],
    ) -> Result<Response> {
        self.execute(
            if body.is_some() {
                Method::POST
            } else {
                Method::GET
            },
            path,
            body,
            query,
        )
    }

    fn execute(
        &self,
        method: Method,
        path: &[&str],
        body: Option<Value>,
        query: &[(&str, &str)],
    ) -> Result<Response> {
        let mut url = self.url.clone();
        url.path_segments_mut()
            .map_err(|_| "invalid server URL")?
            .pop_if_empty()
            .extend(path);
        let mut req = self.http.request(method, url);
        if let Some(body) = body {
            req = req.json(&body);
        }
        if let Some(key) = &self.key {
            req = req.bearer_auth(key);
        }
        let response = req.query(query).send()?;
        let status = response.status();
        if !status.is_success() {
            let problem = response.json::<Value>().unwrap_or_default();
            let detail = problem["detail"].as_str().unwrap_or("request refused");
            return Err(ApiError {
                status: status.as_u16(),
                detail: detail.into(),
                code: problem["code"].as_str().map(str::to_owned),
                hint: problem["hint"].as_str().map(str::to_owned),
            }
            .into());
        }
        Ok(response)
    }

    fn call(&self, method: Method, path: &[&str], body: Option<Value>) -> Result<Value> {
        let bytes = self.execute(method, path, body, &[])?.bytes()?;
        if bytes.is_empty() {
            Ok(Value::Null)
        } else {
            Ok(serde_json::from_slice(&bytes)?)
        }
    }
    pub fn agents(&self) -> Result<Value> {
        Ok(self.call(Method::GET, &["v1", "agents"], None)?["data"].take())
    }
    pub fn agent(&self, name: &str) -> Result<Value> {
        self.call(Method::GET, &["v1", "agents", segment(name)?], None)
    }
    pub fn push(&self, name: &str, definition: Value) -> Result<Value> {
        self.call(
            Method::PUT,
            &["v1", "agents", segment(name)?],
            Some(definition),
        )
    }
    pub fn delete_agent(&self, name: &str) -> Result<Value> {
        self.call(Method::DELETE, &["v1", "agents", segment(name)?], None)
    }
    pub fn providers(&self) -> Result<Value> {
        Ok(self.call(Method::GET, &["v1", "providers"], None)?["data"].take())
    }
    pub fn put_provider(&self, name: &str, settings: Value) -> Result<Value> {
        self.call(
            Method::PUT,
            &["v1", "providers", segment(name)?],
            Some(settings),
        )
    }
    pub fn put_secret(&self, name: &str, value: Value) -> Result<Value> {
        self.call(
            Method::PUT,
            &["v1", "secrets", segment(name)?],
            Some(json!({"value":value})),
        )
    }
    pub fn delete_provider(&self, name: &str) -> Result<Value> {
        self.call(Method::DELETE, &["v1", "providers", segment(name)?], None)
    }
    pub fn models(&self, name: &str, refresh: bool) -> Result<Value> {
        let mut result = self
            .request(
                &["v1", "providers", segment(name)?, "models"],
                None,
                &[("refresh", &refresh.to_string())],
            )?
            .json::<Value>()?;
        Ok(if result["supported"] == true {
            result["data"].take()
        } else {
            Value::Null
        })
    }
    pub fn start(&self, id: &str, text: &str) -> Result<Value> {
        self.call(
            Method::POST,
            &["v1", "sessions", segment(id)?, "messages"],
            Some(json!({"text":text})),
        )
    }
    pub fn cancel(&self, id: &str) -> Result<Value> {
        self.call(
            Method::POST,
            &["v1", "sessions", segment(id)?, "cancel"],
            Some(json!({})),
        )
    }
    pub fn tool_results(&self, id: &str, results: &[Value]) -> Result<Value> {
        self.call(
            Method::POST,
            &["v1", "sessions", segment(id)?, "tool-results"],
            Some(json!({"tool_results":results})),
        )
    }
    fn file(&self, id: &str, path: &str, method: Method, body: Option<Value>) -> Result<Value> {
        let mut parts = vec!["v1", "sessions", segment(id)?, "fs"];
        for part in path.strip_prefix('/').unwrap_or(path).split('/') {
            parts.push(segment(part)?);
        }
        if parts[4] == "_" {
            return Err("reserved file endpoint".into());
        }
        self.call(method, &parts, body)
    }
    pub fn read_file(&self, id: &str, path: &str) -> Result<Value> {
        self.file(id, path, Method::GET, None)
    }
    pub fn write_file(&self, id: &str, path: &str, content: &str, replace: bool) -> Result<Value> {
        self.file(
            id,
            path,
            if replace { Method::PUT } else { Method::POST },
            Some(json!({"content":content})),
        )
    }
    pub fn delete_file(&self, id: &str, path: &str) -> Result<Value> {
        self.file(id, path, Method::DELETE, None)
    }
    /// Resume reads after a disconnect. Returning false stops without reconnecting.
    pub fn follow(
        &self,
        id: &str,
        mut after: u64,
        retries: u32,
        mut visit: impl FnMut(Event) -> bool,
    ) -> Result<()> {
        for attempt in 0..=retries {
            let mut stopped = false;
            let mut invalid = None;
            let result = self.events(id, after, |event| {
                let event = match serde_json::from_value::<Event>(event) {
                    Ok(event) => event,
                    Err(error) => {
                        invalid = Some(error);
                        return false;
                    }
                };
                let sequence = event.sequence.unwrap_or(0);
                stopped = !visit(event);
                after = after.max(sequence);
                !stopped
            });
            if let Some(error) = invalid {
                return Err(error.into());
            }
            if stopped || attempt == retries {
                return result;
            }
            if let Err(e) = result {
                if !e.is::<std::io::Error>() && !e.is::<reqwest::Error>() {
                    return Err(e);
                }
            }
            std::thread::sleep(Duration::from_millis(250 << attempt.min(4)));
        }
        Ok(())
    }

    pub fn create_session(&self, agent: &str) -> Result<String> {
        let data = self
            .request(&["v1", "sessions"], Some(json!({"agent_id":agent})), &[])?
            .json::<Value>()?;
        Ok(data["id"].as_str().ok_or("missing session id")?.to_owned())
    }

    pub fn send(&self, id: &str, text: &str) -> Result<Value> {
        Ok(self
            .request(
                &["v1", "sessions", segment(id)?, "messages"],
                Some(json!({"text":text})),
                &[("wait", "true")],
            )?
            .json()?)
    }

    pub fn messages(&self, id: &str) -> Result<Vec<Value>> {
        let mut data = self
            .request(&["v1", "sessions", segment(id)?, "messages"], None, &[])?
            .json::<Value>()?;
        Ok(serde_json::from_value(data["data"].take())?)
    }

    /// Follow one connection. Return false from the callback to close it early.
    pub fn events(&self, id: &str, after: u64, mut visit: impl FnMut(Value) -> bool) -> Result<()> {
        let response = self.request(
            &["v1", "sessions", segment(id)?, "sse"],
            None,
            &[("after_sequence", &after.to_string())],
        )?;
        let mut event = String::new();
        let mut data = Vec::new();
        for line in BufReader::new(response).lines() {
            let line = line?;
            if line.is_empty() {
                if event == "disconnecting" {
                    break;
                }
                if !data.is_empty()
                    && event != "connected"
                    && !visit(serde_json::from_str(&data.join("\n"))?)
                {
                    break;
                }
                data.clear();
                event.clear();
            } else if let Some(value) = line.strip_prefix("event:") {
                event = value.trim().to_owned()
            } else if let Some(value) = line.strip_prefix("data:") {
                data.push(value.to_owned())
            }
        }
        Ok(())
    }
}

fn segment(id: &str) -> Result<&str> {
    if matches!(id, "" | "." | "..") {
        return Err("invalid path segment".into());
    }
    Ok(id)
}
