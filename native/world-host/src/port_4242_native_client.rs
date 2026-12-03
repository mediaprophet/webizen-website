use super::*;
use serde_json::json;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

pub struct NativeLoopbackClient {
    base_url: String,
    host_header: String,
    addr: SocketAddr,
    timeout: Duration,
    retries: u8,
}

impl NativeLoopbackClient {
    pub fn new(base_url: &str, timeout_ms: u64, retries: u8) -> Result<Self, String> {
        let clean = validate_loopback_base_url(base_url)?;
        let rest = clean.trim_start_matches("http://");
        let (_, port_s) = rest.rsplit_once(':').ok_or("Missing loopback port")?;
        let port: u16 = port_s.parse().map_err(|_| "Invalid loopback port")?;
        let addr: SocketAddr = ([127, 0, 0, 1], port).into();
        Ok(Self {
            base_url: clean.clone(),
            host_header: rest.to_string(),
            addr,
            timeout: Duration::from_millis(timeout_ms.clamp(100, 10_000)),
            retries: retries.min(4),
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn send_once(
        &self,
        method: &str,
        path: &str,
        body: Option<&str>,
        token: Option<&str>,
    ) -> Result<(u16, String), String> {
        let mut stream = TcpStream::connect_timeout(&self.addr, self.timeout)
            .map_err(|e| format!("Loopback connect failed: {e}"))?;
        let _ = stream.set_read_timeout(Some(self.timeout));
        let _ = stream.set_write_timeout(Some(self.timeout));
        let payload = body.unwrap_or("");
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAccept: application/json\r\n",
            self.host_header
        );
        if let Some(tok) = token.filter(|t| !t.is_empty()) {
            req.push_str(&format!("X-Qualia-Token: {tok}\r\n"));
        }
        if body.is_some() {
            req.push_str("Content-Type: application/json\r\n");
            req.push_str(&format!("Content-Length: {}\r\n", payload.len()));
        }
        req.push_str("\r\n");
        stream
            .write_all(req.as_bytes())
            .and_then(|_| {
                if payload.is_empty() {
                    Ok(())
                } else {
                    stream.write_all(payload.as_bytes())
                }
            })
            .map_err(|e| format!("Loopback write failed: {e}"))?;

        let mut raw = Vec::new();
        stream
            .take((MAX_RESPONSE_BYTES + 1) as u64)
            .read_to_end(&mut raw)
            .map_err(|e| format!("Loopback read failed: {e}"))?;
        if raw.len() > MAX_RESPONSE_BYTES {
            return Err("Loopback response exceeds 1 MiB budget".into());
        }
        let text = String::from_utf8(raw).map_err(|e| format!("Invalid UTF-8 reply: {e}"))?;
        let (head, body_part) = text
            .split_once("\r\n\r\n")
            .ok_or_else(|| "Malformed HTTP response from :4242".to_string())?;
        let status_line = head.lines().next().unwrap_or("");
        let status: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| "Missing HTTP status code".to_string())?;
        Ok((status, body_part.to_string()))
    }

    pub fn request_json(
        &self,
        method: &str,
        path: &str,
        body: Option<&str>,
        token: Option<&str>,
    ) -> Result<(u16, Value), String> {
        let mut last_err = String::new();
        for _ in 0..=self.retries {
            match self.send_once(method, path, body, token) {
                Ok((status, text)) => {
                    let parsed = if text.trim().is_empty() {
                        Value::Null
                    } else {
                        serde_json::from_str(&text)
                            .map_err(|e| format!("Invalid JSON from {path}: {e}"))?
                    };
                    return Ok((status, parsed));
                }
                Err(err) => last_err = err,
            }
        }
        Err(last_err)
    }

    pub fn discover_and_pair(
        &self,
        req: &PairSessionRequest,
        probe_input: &AcceleratorProbeInput,
    ) -> BridgeSessionState {
        let health = match self.request_json("GET", HEALTH_ENDPOINT, None, None) {
            Ok((200, val)) => serde_json::from_value::<DaemonHealthSnapshot>(val).ok(),
            Ok((code, _)) => {
                return reconcile_discovery(
                    &self.base_url,
                    None,
                    None,
                    None,
                    probe_input,
                    Some(format!("health-http-{code}")),
                );
            }
            Err(err) => {
                return reconcile_discovery(
                    &self.base_url,
                    None,
                    None,
                    None,
                    probe_input,
                    Some(err),
                );
            }
        };
        let qdnf = match self.request_json("GET", QDNF_STATUS_ENDPOINT, None, None) {
            Ok((200, val)) => serde_json::from_value::<QdnfStatusSnapshot>(val).ok(),
            _ => None,
        };
        let body = serde_json::to_string(req).unwrap_or_else(|_| "{}".into());
        let (pair, reason) =
            match self.request_json("POST", QDNF_PAIR_SESSION_ENDPOINT, Some(&body), None) {
                Ok((200, val)) => (serde_json::from_value::<PairSessionResponse>(val).ok(), None),
                Ok((code, _)) => (None, Some(format!("pair-http-{code}"))),
                Err(err) => (None, Some(err)),
            };
        reconcile_discovery(&self.base_url, health, qdnf, pair, probe_input, reason)
    }

    pub fn route_q42_query(&self, query: &str, token: Option<&str>) -> Result<Value, String> {
        let body = json!({ "query": query }).to_string();
        let (status, val) = self.request_json("POST", QUERY_ENDPOINT, Some(&body), token)?;
        if status >= 400 {
            return Err(format!(":4242 /query returned HTTP {status}: {val}"));
        }
        Ok(val)
    }

    pub fn route_vibe_eval(
        &self,
        source: &str,
        function: Option<&str>,
        token: Option<&str>,
    ) -> Result<Value, String> {
        let body = json!({ "source": source, "function": function }).to_string();
        let (status, val) = self.request_json("POST", EVAL_ENDPOINT, Some(&body), token)?;
        if status >= 400 {
            return Err(format!(":4242 /eval returned HTTP {status}: {val}"));
        }
        Ok(val)
    }

    pub fn route_scene_handoff(&self, payload: &Value, token: Option<&str>) -> Result<Value, String> {
        let body = payload.to_string();
        let (status, val) = self.request_json("POST", SCENE_HANDOFF_ENDPOINT, Some(&body), token)?;
        if status >= 400 {
            return Err(format!(":4242 scene handoff returned HTTP {status}: {val}"));
        }
        Ok(val)
    }
}
