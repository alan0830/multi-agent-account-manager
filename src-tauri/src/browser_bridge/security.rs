//! Local browser-bridge request validation and rate-limits. This module is also
//! testable independently of Tauri; no token, request body or URL is logged.
use futures_util::{
  stream::{SplitSink, SplitStream},
  SinkExt, StreamExt,
};
use hmac::{Hmac, Mac};
use rand::{rngs::OsRng, RngCore};
use serde::Deserialize;
use serde_json::json;
use sha2::Sha256;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_tungstenite::{
  tungstenite::{
    handshake::server::{ErrorResponse, Request, Response},
    http::{header, Response as HttpResponse, StatusCode},
    Message,
  },
  WebSocketStream,
};

use std::collections::VecDeque;
use std::time::{Duration, Instant};

const FAILURE_LIMIT: usize = 8;
const FAILURE_WINDOW: Duration = Duration::from_secs(30);

pub(super) fn valid_extension_origin(origin: Option<&str>) -> bool {
  let Some(origin) = origin else {
    return false;
  };
  let Some(id) = origin
    .strip_prefix("chrome-extension://")
    .or_else(|| origin.strip_prefix("edge-extension://"))
  else {
    return false;
  };
  // Chromium extension origins have exactly 32 lower-case characters a-p,
  // no path, port, credentials, fragment or whitespace.
  id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

pub(super) fn valid_loopback_host(host: Option<&str>, port: u16) -> bool {
  host.is_some_and(|h| h == format!("127.0.0.1:{port}"))
}

pub(super) fn valid_ws_target(path_and_query: Option<&str>) -> bool {
  path_and_query == Some("/ws")
}

pub(super) fn valid_pairing_token(token: &str) -> bool {
  token.len() == 48
    && token
      .bytes()
      .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

pub(super) fn valid_nonce(nonce: &str) -> bool {
  nonce.len() == 64
    && nonce
      .bytes()
      .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

pub(super) fn next_pairing_token(
  old_token: &str,
  enabled: bool,
  regenerate: bool,
  generate: impl FnOnce() -> String,
) -> String {
  if !enabled {
    return String::new();
  }
  if regenerate || !valid_pairing_token(old_token) {
    return generate();
  }
  old_token.to_owned()
}

pub(super) fn accepts_generation(current: u64, expected: u64) -> bool {
  current == expected
}

#[derive(Default)]
pub(super) struct AuthThrottle {
  failures: VecDeque<Instant>,
}

impl AuthThrottle {
  fn prune(&mut self, now: Instant) {
    while self
      .failures
      .front()
      .is_some_and(|t| now.saturating_duration_since(*t) >= FAILURE_WINDOW)
    {
      self.failures.pop_front();
    }
  }

  pub(super) fn allows(&mut self, now: Instant) -> bool {
    self.prune(now);
    self.failures.len() < FAILURE_LIMIT
  }

  // Bounded memory, and do not extend the block indefinitely per rejected
  // attempt. Return true only for recorded failures (used to bound audit volume).
  pub(super) fn record_failure(&mut self, now: Instant) -> bool {
    if !self.allows(now) {
      return false;
    }
    self.failures.push_back(now);
    true
  }
}

fn generate_bridge_nonce() -> String {
  let mut bytes = [0u8; 32];
  OsRng.fill_bytes(&mut bytes);
  bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn bridge_proof(token: &str, role: &str, client_nonce: &str, server_nonce: &str) -> String {
  // Distinct role labels prevent reflection. Fresh client/server nonces prevent
  // replay, and the token is not transmitted to an arbitrary local listener.
  let mut mac =
    Hmac::<Sha256>::new_from_slice(token.as_bytes()).expect("HMAC accepts arbitrary key length");
  mac.update(format!("maam-browser-bridge-v1:{role}:{client_nonce}:{server_nonce}").as_bytes());
  mac
    .finalize()
    .into_bytes()
    .iter()
    .map(|b| format!("{b:02x}"))
    .collect()
}

pub(super) fn constant_time_eq(a: &str, b: &str) -> bool {
  let ab = a.as_bytes();
  let bb = b.as_bytes();
  if ab.len() != bb.len() {
    return false;
  }
  let mut diff = 0u8;
  for i in 0..ab.len() {
    diff |= ab[i] ^ bb[i];
  }
  diff == 0
}

pub(super) fn verify_bridge_handshake(
  req: &Request,
  response: Response,
  port: u16,
) -> Result<Response, ErrorResponse> {
  let exactly_one = |name: header::HeaderName| {
    let mut values = req.headers().get_all(name).iter();
    let first = values.next().and_then(|v| v.to_str().ok());
    if values.next().is_none() {
      first
    } else {
      None
    }
  };
  if valid_extension_origin(exactly_one(header::ORIGIN))
    && valid_loopback_host(exactly_one(header::HOST), port)
    && valid_ws_target(req.uri().path_and_query().map(|p| p.as_str()))
  {
    return Ok(response);
  }
  Err(
    HttpResponse::builder()
      .status(StatusCode::FORBIDDEN)
      .body(Some("Forbidden bridge request".to_string()))
      .unwrap_or_else(|_| ErrorResponse::new(Some("Forbidden".to_string()))),
  )
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum PairingMessage {
  AuthBegin {
    #[serde(rename = "clientNonce")]
    client_nonce: String,
  },
  AuthProof {
    proof: String,
  },
}

pub(super) async fn authenticate_stream<S>(
  ws_sink: &mut SplitSink<WebSocketStream<S>, Message>,
  ws_source: &mut SplitStream<WebSocketStream<S>>,
  expected_token: &str,
) -> bool
where
  S: AsyncRead + AsyncWrite + Unpin,
{
  if !valid_pairing_token(expected_token) {
    return false;
  }
  let authenticate = async {
    let first = ws_source.next().await?.ok()?;
    let Message::Text(txt) = first else {
      return None;
    };
    if txt.len() > 1024 {
      return None;
    }
    let PairingMessage::AuthBegin { client_nonce } =
      serde_json::from_str::<PairingMessage>(&txt).ok()?
    else {
      return None;
    };
    if !valid_nonce(&client_nonce) {
      return None;
    }
    let server_nonce = generate_bridge_nonce();
    ws_sink
      .send(Message::Text(
        json!({
          "type": "auth_challenge",
          "serverNonce": server_nonce,
          "serverProof": bridge_proof(expected_token, "server", &client_nonce, &server_nonce),
        })
        .to_string()
        .into(),
      ))
      .await
      .ok()?;
    let second = ws_source.next().await?.ok()?;
    let Message::Text(txt) = second else {
      return None;
    };
    if txt.len() > 1024 {
      return None;
    }
    let PairingMessage::AuthProof { proof } = serde_json::from_str::<PairingMessage>(&txt).ok()?
    else {
      return None;
    };
    let correct = bridge_proof(expected_token, "client", &client_nonce, &server_nonce);
    if !valid_nonce(&proof) || !constant_time_eq(&proof, &correct) {
      return None;
    }
    Some(())
  };
  tokio::time::timeout(Duration::from_secs(5), authenticate)
    .await
    .ok()
    .flatten()
    .is_some()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn browser_bridge_origin_host_and_path_are_exact() {
    let id = "abcdefghijklmnopabcdefghijklmnop";
    assert!(valid_extension_origin(Some(&format!(
      "chrome-extension://{id}"
    ))));
    assert!(valid_extension_origin(Some(&format!(
      "edge-extension://{id}"
    ))));
    for bad in [
      "",
      "chrome-extension://xyz_123-abc",
      "https://evil.example",
      "chrome-extension://abcdefghijklmnopabcdefghijklmnop/",
      "chrome-extension://abcdefghijklmnopabcdefghijklmnop:443",
      " chrome-extension://abcdefghijklmnopabcdefghijklmnop",
      "chrome-extension://abcdefghijklmnopabcdefghijklmnoz",
    ] {
      assert!(!valid_extension_origin(Some(bad)), "{bad}");
    }
    assert!(!valid_extension_origin(None));
    assert!(valid_loopback_host(Some("127.0.0.1:17865"), 17865));
    for bad in [
      "evil.example:17865",
      "localhost:17865",
      "127.0.0.1:80",
      "[::1]:17865",
    ] {
      assert!(!valid_loopback_host(Some(bad), 17865));
    }
    assert!(valid_ws_target(Some("/ws")));
    assert!(!valid_ws_target(Some("/ws?token=example")));
    assert!(!valid_ws_target(Some("/health")));
  }

  #[test]
  fn browser_bridge_token_rotation_disable_and_generation_revocation() {
    let old = "1a".repeat(24);
    let new = "2b".repeat(24);
    assert_eq!(next_pairing_token(&old, true, false, || new.clone()), old);
    assert_eq!(next_pairing_token(&old, true, true, || new.clone()), new);
    assert_eq!(next_pairing_token(&old, false, true, || new.clone()), "");
    assert_eq!(next_pairing_token("weak", true, false, || new.clone()), new);
    assert!(!valid_pairing_token("weak"));
    assert!(accepts_generation(1, 1));
    assert!(!accepts_generation(2, 1));
  }

  #[test]
  fn browser_bridge_auth_throttle_is_bounded_and_recovers() {
    let now = Instant::now();
    let mut limiter = AuthThrottle::default();
    for _ in 0..FAILURE_LIMIT {
      assert!(limiter.allows(now));
      assert!(limiter.record_failure(now));
    }
    assert!(!limiter.allows(now));
    assert!(!limiter.record_failure(now + Duration::from_secs(29)));
    assert!(limiter.allows(now + FAILURE_WINDOW));
    assert!(limiter.record_failure(now + FAILURE_WINDOW));
  }
  #[test]
  fn browser_bridge_hmac_pairing_challenge_and_rotation() {
    let key = "ab".repeat(24);
    let client_nonce = "01".repeat(32);
    let server_nonce = "02".repeat(32);
    let proof = bridge_proof(&key, "client", &client_nonce, &server_nonce);
    assert_eq!(
      proof,
      "308c565974c7e213f1427b4399c7070a7de984181cfb80023fdca12152ac5a74"
    );
    assert!(!constant_time_eq(
      &proof,
      &bridge_proof(&key, "server", &client_nonce, &server_nonce)
    ));
    assert!(!constant_time_eq(
      &proof,
      &bridge_proof(&"ff".repeat(24), "client", &client_nonce, &server_nonce)
    ));
    assert!(!constant_time_eq(
      &proof,
      &bridge_proof(&key, "client", &client_nonce, &"03".repeat(32))
    ));
  }

  #[tokio::test]
  async fn browser_bridge_live_websocket_requires_valid_origin_and_proof() {
    use tokio::net::TcpListener;
    use tokio_tungstenite::{
      accept_hdr_async, connect_async, tungstenite::client::IntoClientRequest,
    };

    let old_key = "ab".repeat(24);
    let new_key = "ff".repeat(24);
    for (origin, client_key, expected) in [
      ("https://example.invalid", old_key.as_str(), false),
      (
        "chrome-extension://abcdefghijklmnopabcdefghijklmnop",
        old_key.as_str(),
        false,
      ),
      (
        "chrome-extension://abcdefghijklmnopabcdefghijklmnop",
        new_key.as_str(),
        true,
      ),
    ] {
      let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
      let port = listener.local_addr().unwrap().port();
      let key = new_key.clone();
      let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let result = accept_hdr_async(stream, |req: &Request, response: Response| {
          verify_bridge_handshake(req, response, port)
        })
        .await;
        if let Ok(ws) = result {
          let (mut sink, mut source) = ws.split();
          authenticate_stream(&mut sink, &mut source, &key).await
        } else {
          false
        }
      });
      let mut request = format!("ws://127.0.0.1:{port}/ws")
        .into_client_request()
        .unwrap();
      request
        .headers_mut()
        .insert(header::ORIGIN, origin.parse().unwrap());
      if let Ok((mut ws, _)) = connect_async(request).await {
        let nonce = "01".repeat(32);
        ws.send(Message::Text(
          json!({"type":"auth_begin","clientNonce":nonce})
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
        let msg = ws.next().await.unwrap().unwrap();
        let challenge: serde_json::Value = serde_json::from_str(msg.to_text().unwrap()).unwrap();
        let server_nonce = challenge["serverNonce"].as_str().unwrap();
        let server_proof = challenge["serverProof"].as_str().unwrap();
        assert_eq!(
          constant_time_eq(
            server_proof,
            &bridge_proof(client_key, "server", &nonce, server_nonce)
          ),
          expected
        );
        let proof = bridge_proof(client_key, "client", &nonce, server_nonce);
        ws.send(Message::Text(
          json!({"type":"auth_proof","proof":proof})
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
      } else {
        assert!(!expected);
      }
      assert_eq!(server.await.unwrap(), expected);
    }
  }
}
