//! The built-in server setup against the real Cloudflare API. Skipped unless a token is given.
//!
//!   $env:AM_CF_LIVE_TOKEN="..."; cargo test --test cloudflare_live -- --nocapture
//!
//! This only reads. It creates or updates the server too when AM_CF_LIVE_SUBDOMAIN names the
//! workers.dev name to use (ignored by accounts that already have one).

use am_backup_lib::cloudflare::{self, Cf, CfAccountIn, DeployRequest, ServerNames, StepEvent};

#[tokio::test]
async fn real_account() {
    let Ok(token) = std::env::var("AM_CF_LIVE_TOKEN") else {
        eprintln!("AM_CF_LIVE_TOKEN not set; skipping");
        return;
    };
    let cf = Cf::new(&token);
    let accounts = cloudflare::list_accounts(&cf).await.expect("accounts");
    let account = &accounts[0];
    let pre = cloudflare::preflight(&cf, account, ServerNames::default()).await.expect("preflight");
    for c in &pre.checks {
        println!("{} {} - {}", if c.ok { "ok " } else { "BAD" }, c.label, c.detail);
    }
    println!("existing address: {:?}; suggestion: {}", pre.subdomain, pre.suggested_subdomain);
    assert!(pre.ready, "the token is accepted for all four checks");

    // A name somebody else owns is refused before anything changes, without blaming the token.
    if pre.subdomain.is_none() {
        let req = DeployRequest { account: CfAccountIn { id: account.id.clone(), name: account.name.clone() }, names: pre.names.clone(), subdomain: Some("test".into()) };
        let err = cloudflare::deploy(&cf, &req, &|_| {}).await.unwrap_err();
        println!("name in use: {err}");
        assert!(err.contains("already used") && !err.contains("token"), "{err}");
    }

    let Ok(subdomain) = std::env::var("AM_CF_LIVE_SUBDOMAIN") else { return };
    let start = std::time::Instant::now();
    let emit = move |e: StepEvent| println!("[{:>5.1}s] {:<9} {:<8} {}", start.elapsed().as_secs_f32(), e.step, e.state, e.detail.unwrap_or_default());
    let req = DeployRequest { account: CfAccountIn { id: account.id.clone(), name: account.name.clone() }, names: pre.names, subdomain: Some(subdomain) };
    let out = cloudflare::deploy(&cf, &req, &emit).await.expect("setup");
    // The setup key is a secret: it is not printed.
    println!("{} online={} needs_setup={} build={} new key={}", out.server_url, out.online, out.needs_setup, out.build, out.setup_key.is_some());
    assert!(out.online);
}
