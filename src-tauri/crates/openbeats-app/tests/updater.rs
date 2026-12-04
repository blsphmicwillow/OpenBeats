use base64::Engine as _;
use openbeats_app::updater::{install_at, parse_feed, verify, PUBLIC_KEY};

const URL: &str = "https://github.com/blsphmicwillow/OpenBeats/releases/download/updates/b9-synthra-linux-x86_64.gz";

fn feed(version: &str, url: &str) -> String {
    format!(
        r#"{{"version":"{version}","notes":"n","platforms":{{"linux-x86_64":{{"url":"{url}","signature":"c2ln"}}}}}}"#
    )
}

#[test]
fn offers_only_newer_builds_for_this_platform() {
    let f = feed("1.1.2+build.9", URL);
    let o = parse_feed(&f, "1.1.2", 8, "linux-x86_64").expect("newer build");
    assert_eq!(
        (o.version.as_str(), o.build, o.url.as_str()),
        ("1.1.2", 9, URL)
    );
    assert!(parse_feed(&f, "1.1.2", 9, "linux-x86_64").is_none());
    assert!(parse_feed(&f, "1.2.0", 1, "linux-x86_64").is_none());
    assert!(parse_feed(&f, "1.1.2", 0, "windows-x86_64").is_none());
    assert!(parse_feed(&feed("1.2.0+build.1", URL), "1.1.2", 99, "linux-x86_64").is_some());
    assert!(parse_feed(
        &feed("1.3.0-rc.1+build.99", URL),
        "1.1.2",
        1,
        "linux-x86_64"
    )
    .is_none());
    assert!(parse_feed(
        &feed("1.2.0+build.1", "https://example.com/x.gz"),
        "1.1.2",
        1,
        "linux-x86_64"
    )
    .is_none());
    assert!(parse_feed("not json", "1.1.2", 1, "linux-x86_64").is_none());
}

#[test]
fn public_key_matches_the_tauri_config() {
    let conf: serde_json::Value =
        serde_json::from_str(include_str!("../../../tauri.conf.json")).unwrap();
    assert_eq!(
        conf["plugins"]["updater"]["pubkey"].as_str(),
        Some(PUBLIC_KEY)
    );
}

/// The published minisign test vector (from the minisign-verify crate),
/// wrapped in base64 the way Tauri's signer writes `.sig` files.
#[test]
fn checks_signatures() {
    let b64 = |s: &str| base64::engine::general_purpose::STANDARD.encode(s);
    let key = b64("untrusted comment: minisign public key E7620F1842B4E81F\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3\n");
    let sig = b64("untrusted comment: signature from minisign secret key\nRWQf6LRCGA9i59SLOFxz6NxvASXDJeRtuZykwQepbDEGt87ig1BNpWaVWuNrm73YiIiJbq71Wi+dP9eKL8OC351vwIasSSbXxwA=\ntrusted comment: timestamp:1555779966\tfile:test\nQtKMXWyYcwdpZAlPF7tE2ENJkRd1ujvKjlj1m9RtHTBnZPa5WKU5uWRs5GoP5M/VqE81QFuMKI5k/SfNQUaOAA==\n");
    assert!(verify(b"test", &sig, &key).is_ok());
    assert!(verify(b"Test", &sig, &key).is_err());
    // Signed by another key than the app's.
    assert!(verify(b"test", &sig, PUBLIC_KEY).is_err());
    assert!(verify(b"test", "garbage", PUBLIC_KEY).is_err());
}

#[test]
fn install_swaps_the_executable_and_keeps_the_old_one_aside() {
    let dir = std::env::temp_dir().join(format!("ob-upd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("synthra");
    std::fs::write(&exe, b"old build").unwrap();
    install_at(&exe, b"new build").unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"new build");
    assert_eq!(
        std::fs::read(dir.join("synthra.old")).unwrap(),
        b"old build"
    );
    assert!(!dir.join("synthra.new").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
