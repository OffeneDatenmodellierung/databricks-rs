//! Zerobus table tokens: the grant's form, caching per table, refresh, errors.

use community_databricks_core::auth::DefaultCredentials;
use community_databricks_core::config::HostMetadata;
use community_databricks_core::zerobus::ZerobusTable;
use community_databricks_core::{ApiClient, Config, Error};
use serde_json::json;
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn client(c: Config) -> ApiClient {
    let mut c = c;
    c.host_metadata = Some(HostMetadata::default());
    c.rate_limit = Some(1000);
    let c = c.resolve_with(|_| None, None).await.unwrap();
    ApiClient::from_resolved(c, DefaultCredentials::default()).unwrap()
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

/// The token endpoint issuing `token` for `table`'s grant only.
async fn mount_table(server: &MockServer, table: &str, token: &str, expires_in: u64) {
    Mock::given(method("POST"))
        .and(path("/oidc/v1/token"))
        // HTTP Basic `id:secret`.
        .and(header("authorization", "Basic aWQ6c2VjcmV0"))
        .and(body_string_contains("grant_type=client_credentials"))
        .and(body_string_contains("scope=all-apis"))
        .and(body_string_contains(format!(
            "resource={}",
            enc("api://databricks/workspaces/1234/zerobusDirectWriteApi")
        )))
        .and(body_string_contains(enc(&format!(
            r#""object_full_path":"{table}""#
        ))))
        .and(body_string_contains(enc(r#"["zerobuswrite"]"#)))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": token, "token_type": "Bearer", "expires_in": expires_in,
        })))
        .mount(server)
        .await;
}

fn grants(requests: &[wiremock::Request]) -> usize {
    requests
        .iter()
        .filter(|r| r.url.path() == "/oidc/v1/token")
        .count()
}

#[tokio::test]
async fn mints_a_token_per_table_and_caches_it() {
    let server = MockServer::start().await;
    mount_table(&server, "main.bronze.bets", "bets-token", 3600).await;
    mount_table(&server, "main.obs.spans", "spans-token", 3600).await;
    let api = client(Config::with_host(server.uri()).client_credentials("id", "secret")).await;

    let bets = ZerobusTable::new("1234", "main.bronze.bets");
    assert_eq!(
        api.zerobus_table_token(&bets).await.unwrap().secret(),
        "bets-token"
    );
    assert_eq!(
        api.clone()
            .zerobus_table_token(&bets)
            .await
            .unwrap()
            .secret(),
        "bets-token"
    );
    let spans = ZerobusTable::new("1234", "main.obs.spans");
    assert_eq!(
        api.zerobus_table_token(&spans).await.unwrap().secret(),
        "spans-token"
    );

    assert_eq!(
        grants(&server.received_requests().await.unwrap()),
        2,
        "one grant per table"
    );
    assert_eq!(format!("{bets:?}"), "main.bronze.bets in workspace 1234");
}

#[tokio::test]
async fn an_expired_table_token_is_minted_again() {
    let server = MockServer::start().await;
    mount_table(&server, "main.bronze.bets", "short", 1).await;
    let api = client(Config::with_host(server.uri()).client_credentials("id", "secret")).await;
    let bets = ZerobusTable::new("1234", "main.bronze.bets");
    api.zerobus_table_token(&bets).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    api.zerobus_table_token(&bets).await.unwrap();
    assert_eq!(
        grants(&server.received_requests().await.unwrap()),
        2,
        "a 1 s token is not reused"
    );
}

#[tokio::test]
async fn needs_m2m_credentials_and_a_three_part_name() {
    let server = MockServer::start().await;
    let pat = client(Config::with_host(server.uri()).token("dapi-x")).await;
    let err = pat
        .zerobus_table_token(&ZerobusTable::new("1234", "main.bronze.bets"))
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Auth { .. }), "{err}");

    let m2m = client(Config::with_host(server.uri()).client_credentials("id", "secret")).await;
    let err = m2m
        .zerobus_table_token(&ZerobusTable::new("1234", "bets"))
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Config(_)), "{err}");
    assert_eq!(grants(&server.received_requests().await.unwrap()), 0);
}

#[tokio::test]
async fn an_invalidated_table_token_is_minted_again() {
    let server = MockServer::start().await;
    mount_table(&server, "main.bronze.bets", "tok", 3600).await;
    let api = client(Config::with_host(server.uri()).client_credentials("id", "secret")).await;
    let bets = ZerobusTable::new("1234", "main.bronze.bets");
    api.zerobus_table_token(&bets).await.unwrap();
    api.invalidate_zerobus_table_token(&bets);
    api.zerobus_table_token(&bets).await.unwrap();
    assert_eq!(grants(&server.received_requests().await.unwrap()), 2);
}
