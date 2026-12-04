use openbeats_app::clap::{
    bundled_registry, insert_value, parse_release, parse_scan, pattern_matches, ClapParameter,
    Descriptor,
};
use openbeats_app::model::ProjectFile;
use serde_json::json;
use std::collections::HashMap;

fn param(id: u32, value: f64, readonly: bool) -> ClapParameter {
    ClapParameter {
        id,
        name: format!("P{id}"),
        module: String::new(),
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.5,
        value,
        readonly,
        hidden: false,
        stepped: false,
    }
}

#[test]
fn scan_reply_parses_and_reports_errors() {
    let got = parse_scan("SCAN 2\na.b\tAlpha\tAcme\nc.d\tDelta\t\n").unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].vendor, "Acme");
    assert_eq!(got[1].name, "Delta");
    assert_eq!(parse_scan("ERROR no paths").unwrap_err(), "no paths");
    assert!(parse_scan("HELLO").is_err());
}

#[test]
fn asset_patterns_match_like_the_registry_expects() {
    let p = r"^OpenBeatsGain-.*-linux-x86_64\.tar\.gz$";
    assert!(pattern_matches(
        p,
        "OpenBeatsGain-0.1.0-linux-x86_64.tar.gz"
    ));
    assert!(!pattern_matches(
        p,
        "OpenBeatsGain-0.1.0-linux-x86_64.tar.gz.sig"
    ));
    assert!(!pattern_matches(
        p,
        "OpenBeatsGain-0.1.0-linux-x86_64Xtar.gz"
    ));
    assert!(pattern_matches("gain", "my-gain.zip"));
    assert!(pattern_matches("^a+b?c$", "aac"));
}

#[test]
fn release_json_keeps_matching_assets() {
    let registry = bundled_registry();
    let gain = &registry.plugins[0];
    let release = parse_release(
        gain,
        &json!({
            "tag_name": "openbeats-gain-v0.1.0",
            "html_url": "https://example.invalid/r",
            "published_at": "2026-11-10T00:00:00Z",
            "assets": [
                {"name": "OpenBeatsGain-0.1.0-linux-x86_64.tar.gz", "size": 2048, "browser_download_url": "u1"},
                {"name": "checksums.txt", "size": 10, "browser_download_url": "u2"}
            ]
        }),
    )
    .unwrap();
    assert_eq!(release.assets.len(), 1);
    assert_eq!(release.name, "openbeats-gain-v0.1.0");
    assert!(parse_release(gain, &json!({"tag_name": "x", "draft": true})).is_err());
}

#[test]
fn inserts_round_trip_through_the_project() {
    let mut project = ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .expect("demo loads")
        .project;
    let strip = project.strips[1].id;
    let plugin = Descriptor {
        id: "org.example.verb".into(),
        name: "Verb".into(),
        vendor: "Example".into(),
    };
    project.set_strip_plugin(
        strip,
        insert_value(&plugin, &[param(1, 0.25, false), param(2, 0.9, true)]),
    );
    let v = project.strip_plugin(strip).unwrap().clone();
    assert_eq!(v["parameters"]["1"], 0.25);
    assert!(v["parameters"].get("2").is_none());

    project.set_plugin_parameter(strip, "org.example.verb", 1, 0.75);
    project.merge_plugin_states(vec![(
        strip as usize,
        "org.example.verb".into(),
        Some(vec![1, 2, 3]),
        HashMap::from([(1, 0.1), (3, 0.3)]),
    )]);
    let v = project.strip_plugin(strip).unwrap();
    assert_eq!(v["state"], json!([1, 2, 3]));
    assert_eq!(v["parameters"]["1"], 0.75, "the project's own value wins");
    assert_eq!(v["parameters"]["3"], 0.3);

    // The engine reads the saved insert as its ClapPluginInsert.
    let snap = openbeats_app::playback::song_playback(&project, 0).unwrap();
    let insert = snap
        .mixer
        .strips
        .iter()
        .find(|s| s.id == strip as usize)
        .and_then(|s| s.clap_plugin.clone())
        .expect("insert reaches the engine");
    assert_eq!(insert.parameters.get(&1), Some(&0.75));
    assert_eq!(insert.state, Some(vec![1, 2, 3]));
}

/// Runs against a real helper and plugin when they are available:
/// `OPENBEATS_CLAP_HELPER=… HOME=<home with .clap/> cargo test --test clap -- --ignored`.
#[test]
#[ignore]
fn real_helper_scans_probes_and_inserts() {
    let found = openbeats_app::clap::scan().expect("scan");
    let plugin = found.first().expect("a CLAP plugin is installed").clone();
    let params = openbeats_app::clap::probe(&plugin.id).expect("probe");
    assert!(!params.is_empty());
    let mut project = ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .expect("demo loads")
        .project;
    let strip = project.strips[1].id;
    project.set_strip_plugin(strip, insert_value(&plugin, &params));
    let snap = openbeats_app::playback::song_playback(&project, 0).unwrap();
    assert!(snap.plugin_helper.is_some());
    eprintln!(
        "{} by {}: {} parameters",
        plugin.name,
        plugin.vendor,
        params.len()
    );
}

/// An export hears a CLAP insert even though it renders faster than real
/// time (same setup as above; needs Synthra Gain installed).
#[test]
#[ignore]
fn real_plugin_is_heard_in_an_offline_render() {
    let found = openbeats_app::clap::scan().expect("scan");
    let plugin = found
        .iter()
        .find(|p| p.id == "studio.openbeats.gain")
        .expect("Synthra Gain is installed")
        .clone();
    let params = openbeats_app::clap::probe(&plugin.id).expect("probe");
    let gain = params.iter().find(|p| p.name == "Gain").expect("Gain");
    let mut project = ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .expect("demo loads")
        .project;
    let rms = |pcm: &[f32]| (pcm.iter().map(|v| v * v).sum::<f32>() / pcm.len() as f32).sqrt();
    let range = openbeats_app::render::Range::Pattern;
    let dry = openbeats_app::render::render(&project, range, |_| true).unwrap();
    let mut insert = insert_value(&plugin, &params);
    insert["parameters"][gain.id.to_string()] = 0.25.into();
    project.set_strip_plugin(0, insert);
    let wet = openbeats_app::render::render(&project, range, |_| true).unwrap();
    let (d, w) = (rms(&dry), rms(&wet));
    eprintln!("dry {d:.4} wet {w:.4}");
    assert!(w > 0.0 && w < d * 0.5, "dry {d} wet {w}");
}
