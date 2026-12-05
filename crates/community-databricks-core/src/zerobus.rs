//! Zerobus table tokens (the Zerobus SDKs' `DefaultTokenFactory`).
//!
//! Zerobus ingest, by gRPC/Flight or its OTLP endpoint, takes a bearer token
//! minted for one Unity Catalog table: the service principal's
//! client-credentials grant at `/oidc/v1/token` with the workspace's
//! `zerobusDirectWriteApi` resource and table-scoped `authorization_details`.
//! [`ApiClient::zerobus_table_token`](crate::ApiClient::zerobus_table_token)
//! caches one per table and refreshes it ahead of expiry.
//!
//! The principal needs `USE CATALOG`, `USE SCHEMA`, `SELECT` and `MODIFY`
//! granted directly on the objects (not inherited) for the token to be issued.

use std::fmt;

use futures_util::future::BoxFuture;
use secrecy::{ExposeSecret as _, SecretString};

use crate::auth::common::{parse_oauth_token, send_token_request};
use crate::auth::{Token, TokenSource};
use crate::error::{Error, Result};

/// One table Zerobus writes into, in one workspace.
#[derive(Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ZerobusTable {
    /// The numeric workspace id (the token's audience).
    pub workspace_id: String,
    /// `catalog.schema.table`.
    pub table: String,
}

impl ZerobusTable {
    /// `table` (`catalog.schema.table`) in the workspace numbered `workspace_id`.
    #[must_use]
    pub fn new(workspace_id: impl Into<String>, table: impl Into<String>) -> Self {
        Self {
            workspace_id: workspace_id.into(),
            table: table.into(),
        }
    }

    /// The token request's form, less the grant: `scope`, `resource` and the
    /// table's `authorization_details`.
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when `table` is not `catalog.schema.table`.
    pub fn token_form(&self) -> Result<Vec<(&'static str, String)>> {
        let mut parts = self.table.splitn(3, '.');
        let (Some(catalog), Some(schema), Some(name)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(Error::Config(format!(
                "zerobus table {} is not catalog.schema.table",
                self.table
            )));
        };
        let details = serde_json::json!([
            { "type": "unity_catalog_privileges", "privileges": ["USE CATALOG"],
              "object_type": "CATALOG", "object_full_path": catalog },
            { "type": "unity_catalog_privileges", "privileges": ["USE SCHEMA"],
              "object_type": "SCHEMA", "object_full_path": format!("{catalog}.{schema}") },
            { "type": "unity_catalog_privileges", "privileges": ["SELECT", "MODIFY"],
              "object_type": "TABLE", "object_full_path": format!("{catalog}.{schema}.{name}"),
              "operations": ["zerobuswrite"] }
        ]);
        Ok(vec![
            ("scope", "all-apis".to_owned()),
            (
                "resource",
                format!(
                    "api://databricks/workspaces/{}/zerobusDirectWriteApi",
                    self.workspace_id
                ),
            ),
            ("authorization_details", details.to_string()),
        ])
    }
}

impl fmt::Debug for ZerobusTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} in workspace {}", self.table, self.workspace_id)
    }
}

/// The uncached grant for one table; wrapped in a `CachedTokenSource`.
pub(crate) struct TableToken {
    pub http: reqwest::Client,
    pub token_url: String,
    pub client_id: String,
    pub client_secret: SecretString,
    /// The whole form, `grant_type` first ([`ZerobusTable::token_form`] after it).
    pub form: Vec<(&'static str, String)>,
}

impl TableToken {
    pub(crate) fn form(table: &ZerobusTable) -> Result<Vec<(&'static str, String)>> {
        let mut form = vec![("grant_type", "client_credentials".to_owned())];
        form.extend(table.token_form()?);
        Ok(form)
    }
}

impl TokenSource for TableToken {
    fn token(&self) -> BoxFuture<'_, Result<Token>> {
        Box::pin(async move {
            let body = send_token_request(&self.token_url, || {
                self.http
                    .post(&self.token_url)
                    .basic_auth(&self.client_id, Some(self.client_secret.expose_secret()))
                    .form(&self.form)
            })
            .await?;
            parse_oauth_token(&body)
        })
    }
}
