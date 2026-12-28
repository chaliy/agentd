//! Blocking session client, independent of the daemon and Everruns Core.
use reqwest::{
    Url,
    blocking::{Client as Http, Response},
    redirect::Policy,
};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::time::Duration;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
type Result<T> = std::result::Result<T, Error>;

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
        let mut url = self.url.clone();
        url.path_segments_mut()
            .map_err(|_| "invalid server URL")?
            .pop_if_empty()
            .extend(path);
        let mut req = match body {
            Some(value) => self.http.post(url).json(&value),
            None => self.http.get(url),
        };
        if let Some(key) = &self.key {
            req = req.bearer_auth(key);
        }
        let response = req.query(query).send()?;
        let status = response.status();
        if !status.is_success() {
            let problem = response.json::<Value>().unwrap_or_default();
            let detail = problem["detail"].as_str().unwrap_or("request refused");
            let hint = problem["hint"].as_str().unwrap_or("");
            return Err(format!("{status}: {detail} {hint}").into());
        }
        Ok(response)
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
