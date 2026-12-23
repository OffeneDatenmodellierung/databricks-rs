//! Interactive sign-in in the user's browser (`external-browser`): the
//! OAuth authorization-code grant with PKCE, as `databricks auth login`
//! does it (Go: `credentials/u2m`).
//!
//! The flow has three steps, so a caller can drive it from a CLI or from
//! its own UI:
//!
//! 1. [`BrowserLogin::start`] discovers the endpoints and builds the URL to
//!    open in the browser.
//! 2. The browser comes back to the redirect URI with a `code`. Either
//!    receive it with [`BrowserLogin::wait_for_redirect`], or run your own
//!    listener and compare its `state` with [`BrowserLogin::state`].
//! 3. [`BrowserLogin::finish`] exchanges the code for tokens and returns
//!    [`BrowserCredentials`], which refresh themselves.
//!
//! Tokens are held in memory only. This is not part of
//! [`DefaultCredentials`](super::DefaultCredentials): it needs a person, so
//! it is never tried implicitly.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use futures_util::future::BoxFuture;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::common::{TokenHeaders, parse_oauth_token, send_token_request};
use super::oidc::OAuthEndpoints;
use super::token::{CachedTokenSource, Token, TokenSource};
use super::{CredentialsProvider, CredentialsStrategy, Headers};
use crate::config::Config;
use crate::error::{Error, Result};

const AUTH_TYPE: &str = "external-browser";

/// Databricks' public OAuth client for command-line tools; used when the
/// config names no `client_id`.
pub const DATABRICKS_CLI_CLIENT_ID: &str = "databricks-cli";

/// The redirect URI registered for [`DATABRICKS_CLI_CLIENT_ID`].
pub const DEFAULT_REDIRECT_URI: &str = "http://localhost:8020";

fn auth_err(message: impl Into<String>) -> Error {
    Error::Auth {
        auth_type: AUTH_TYPE.into(),
        message: message.into(),
    }
}

/// 32 bytes from the operating system, URL-safe.
fn random() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| auth_err(format!("no OS randomness: {e}")))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// A browser sign-in that has been started and is waiting for the user.
pub struct BrowserLogin {
    http: reqwest::Client,
    authorize_url: String,
    state: String,
    verifier: SecretString,
    token_url: String,
    client_id: String,
    redirect_uri: String,
}

impl std::fmt::Debug for BrowserLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrowserLogin")
            .field("client_id", &self.client_id)
            .field("redirect_uri", &self.redirect_uri)
            .finish_non_exhaustive()
    }
}

impl BrowserLogin {
    /// Start a sign-in that returns to [`DEFAULT_REDIRECT_URI`].
    pub async fn start(cfg: &Config, http: &reqwest::Client) -> Result<Self> {
        Self::start_with_redirect(cfg, http, DEFAULT_REDIRECT_URI).await
    }

    /// Start a sign-in that returns to `redirect_uri`, which the OAuth
    /// client must allow.
    ///
    /// Uses `cfg.client_id` if set (a public client: no secret is sent),
    /// otherwise [`DATABRICKS_CLI_CLIENT_ID`]. Requests `cfg`'s scopes plus
    /// `offline_access`, so the session can be refreshed.
    pub async fn start_with_redirect(
        cfg: &Config,
        http: &reqwest::Client,
        redirect_uri: &str,
    ) -> Result<Self> {
        let endpoints = OAuthEndpoints::discover(cfg, http)
            .await
            .map_err(|e| auth_err(format!("oidc: {e}")))?;
        let client_id = cfg
            .client_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(DATABRICKS_CLI_CLIENT_ID);
        let mut scopes = cfg.scopes_or_default();
        if !scopes.iter().any(|s| s == "offline_access") {
            scopes.push("offline_access".to_owned());
        }
        let (state, verifier) = (random()?, random()?);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let url = reqwest::Url::parse_with_params(
            &endpoints.authorization_endpoint,
            [
                ("response_type", "code"),
                ("client_id", client_id),
                ("redirect_uri", redirect_uri),
                ("scope", scopes.join(" ").as_str()),
                ("state", state.as_str()),
                ("code_challenge", challenge.as_str()),
                ("code_challenge_method", "S256"),
            ],
        )
        .map_err(|_| auth_err("the host did not advertise an authorization endpoint"))?;
        // A browser is sent here, so it must be a web address and nothing else.
        let loopback = matches!(url.host_str(), Some("127.0.0.1" | "localhost"));
        if url.scheme() != "https" && !(url.scheme() == "http" && loopback) {
            return Err(auth_err("the authorization endpoint is not https"));
        }
        Ok(Self {
            http: http.clone(),
            authorize_url: url.into(),
            state,
            verifier: SecretString::from(verifier),
            token_url: endpoints.token_endpoint,
            client_id: client_id.to_owned(),
            redirect_uri: redirect_uri.to_owned(),
        })
    }

    /// The URL to open in the user's browser.
    #[must_use]
    pub fn authorize_url(&self) -> &str {
        &self.authorize_url
    }

    /// The `state` the redirect must carry. Compare it (in constant time)
    /// before calling [`finish`](Self::finish) if you run your own listener.
    #[must_use]
    pub fn state(&self) -> &str {
        &self.state
    }

    /// Serve the redirect on `listener` until the browser arrives with
    /// this sign-in's `state`, and return the authorization `code`.
    ///
    /// Requests without the right `state` get a 400 and are otherwise
    /// ignored. Nothing from a request is echoed back. There is no timeout:
    /// wrap the call in [`tokio::time::timeout`]. Bind `listener` to a
    /// loopback address only.
    pub async fn wait_for_redirect(&self, listener: &TcpListener) -> Result<String> {
        loop {
            let (mut sock, _) = listener
                .accept()
                .await
                .map_err(|e| auth_err(format!("redirect listener: {e}")))?;
            let mut buf = vec![0u8; 8192];
            let mut n = 0;
            while n < buf.len() && !buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                match sock.read(&mut buf[n..]).await {
                    Ok(0) | Err(_) => break,
                    Ok(read) => n += read,
                }
            }
            let head = String::from_utf8_lossy(&buf[..n]);
            let target = head.split_whitespace().nth(1).unwrap_or("/");
            let query: HashMap<String, String> =
                reqwest::Url::parse(&format!("http://localhost{target}"))
                    .map(|u| u.query_pairs().into_owned().collect())
                    .unwrap_or_default();
            let ours = query
                .get("state")
                .is_some_and(|s| constant_time_eq(s.as_bytes(), self.state.as_bytes()));
            let outcome = match (ours, query.get("code")) {
                (false, _) => None,
                (true, Some(code)) => Some(Ok(code.clone())),
                (true, None) => Some(Err(auth_err(format!(
                    "the sign-in was not completed: {}",
                    query
                        .get("error")
                        .map_or("no code returned", String::as_str)
                )))),
            };
            let (status, text) = match &outcome {
                None => (
                    "400 Bad Request",
                    "This is not the sign-in that is being waited for.",
                ),
                Some(Ok(_)) => ("200 OK", "Signed in. You can close this tab."),
                Some(Err(_)) => (
                    "400 Bad Request",
                    "Sign-in failed. Return to the application.",
                ),
            };
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
            // The answer to the browser is a courtesy; the code is what matters.
            let _ = sock.write_all(reply.as_bytes()).await;
            let _ = sock.shutdown().await;
            if let Some(result) = outcome {
                return result;
            }
        }
    }

    /// Exchange the authorization `code` for tokens.
    pub async fn finish(self, code: &str) -> Result<BrowserCredentials> {
        let body = send_token_request(&self.token_url, || {
            self.http.post(&self.token_url).form(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("code_verifier", self.verifier.expose_secret()),
                ("client_id", self.client_id.as_str()),
                ("redirect_uri", self.redirect_uri.as_str()),
            ])
        })
        .await?;
        let source = RefreshGrant {
            http: self.http,
            token_url: self.token_url,
            client_id: self.client_id,
            initial: Mutex::new(Some(parse_oauth_token(&body)?)),
            refresh: Mutex::new(refresh_token(&body)),
        };
        Ok(BrowserCredentials {
            headers: Arc::new(TokenHeaders::bearer(CachedTokenSource::new(source, true))),
        })
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn refresh_token(body: &[u8]) -> Option<SecretString> {
    #[derive(Deserialize)]
    struct Refresh {
        #[serde(default)]
        refresh_token: Option<String>,
    }
    serde_json::from_slice::<Refresh>(body)
        .ok()?
        .refresh_token
        .filter(|t| !t.is_empty())
        .map(SecretString::from)
}

/// Hands out the token from the code exchange once, then mints new ones
/// with the refresh-token grant.
struct RefreshGrant {
    http: reqwest::Client,
    token_url: String,
    client_id: String,
    initial: Mutex<Option<Token>>,
    refresh: Mutex<Option<SecretString>>,
}

impl TokenSource for RefreshGrant {
    fn token(&self) -> BoxFuture<'_, Result<Token>> {
        Box::pin(async move {
            let first = self
                .initial
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            if let Some(token) = first {
                return Ok(token);
            }
            let refresh = self
                .refresh
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
                .ok_or_else(|| {
                    auth_err("the session has expired and cannot be refreshed; sign in again")
                })?;
            let body = send_token_request(&self.token_url, || {
                self.http.post(&self.token_url).form(&[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", refresh.expose_secret()),
                    ("client_id", self.client_id.as_str()),
                ])
            })
            .await?;
            // Refresh tokens may rotate; a server that does not rotate sends none back.
            if let Some(next) = refresh_token(&body) {
                *self.refresh.lock().unwrap_or_else(PoisonError::into_inner) = Some(next);
            }
            parse_oauth_token(&body)
        })
    }
}

/// Credentials from a finished [`BrowserLogin`]. The access token is
/// cached and refreshed proactively with the refresh token.
///
/// Use as a provider, or as a one-strategy chain:
/// `DefaultCredentials::new(vec![Box::new(credentials)])`.
#[derive(Clone, Debug)]
pub struct BrowserCredentials {
    headers: Arc<TokenHeaders>,
}

impl CredentialsProvider for BrowserCredentials {
    fn headers(&self) -> BoxFuture<'_, Result<Headers>> {
        self.headers.headers()
    }

    fn oauth_token_source(&self) -> Option<Arc<dyn TokenSource>> {
        self.headers.oauth_token_source()
    }
}

impl CredentialsStrategy for BrowserCredentials {
    fn name(&self) -> &'static str {
        AUTH_TYPE
    }

    fn configure<'a>(
        &'a self,
        _cfg: &'a Config,
        _http: &'a reqwest::Client,
    ) -> BoxFuture<'a, Result<Option<Arc<dyn CredentialsProvider>>>> {
        Box::pin(async move { Ok(Some(Arc::new(self.clone()) as Arc<dyn CredentialsProvider>)) })
    }
}
