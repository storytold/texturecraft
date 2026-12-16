use serde_json::json;
use texturecraft_engine::{core::DisplaySettings, execute, sample_session};

#[test]
fn old_projects_keep_the_original_view_quality() {
    let old: DisplaySettings = serde_json::from_value(json!({"taa": true})).unwrap();
    let display = serde_json::to_value(old).unwrap();
    for (key, value) in
        [("mip_bias", json!(0.0)), ("anisotropy", json!(16)), ("taa_samples", json!(16)), ("sss_enabled", json!(true)), ("sss_samples", json!(8))]
    {
        assert_eq!(display[key], value, "{key}");
    }
}

#[test]
fn each_quality_control_marks_the_project_and_survives_reopening() {
    let mut session = sample_session(128, 32).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("quality.tcraft");
    let settings = [
        ("mipBias", "mip_bias", json!(-1.5)),
        ("anisotropy", "anisotropy", json!(4)),
        ("taaSamples", "taa_samples", json!(3)),
        ("sssEnabled", "sss_enabled", json!(false)),
        ("sssSamples", "sss_samples", json!(12)),
    ];
    let radius = session.doc.project.display.scatter_radius;
    for (param, key, value) in &settings {
        session.modified = false;
        let display = execute(&mut session, "display.set", &json!({(*param): value})).unwrap();
        assert_eq!(display[*key], *value, "{param}");
        assert!(session.modified, "{param}");
    }
    execute(&mut session, "file.saveAs", &json!({"path": path})).unwrap();
    execute(&mut session, "project.new", &json!({})).unwrap();
    execute(&mut session, "file.open", &json!({"path": path})).unwrap();
    let reopened = serde_json::to_value(&session.doc.project.display).unwrap();
    for (_, key, value) in settings {
        assert_eq!(reopened[key], value, "{key}");
    }
    execute(&mut session, "display.set", &json!({"sssEnabled": true})).unwrap();
    assert_eq!(session.doc.project.display.scatter_radius, radius);
}

#[test]
fn invalid_quality_choices_do_not_partly_change_the_view() {
    let mut session = sample_session(128, 32).unwrap();
    let before = session.doc.project.display.clone();
    for params in [
        json!({"exposure": 2, "anisotropy": 3}),
        json!({"taaSamples": 65}),
        json!({"sssSamples": 0}),
        json!({"taaSamples": 1.5}),
        json!({"sssEnabled": 0}),
        json!({"mipBias": false}),
    ] {
        assert!(execute(&mut session, "display.set", &params).is_err(), "{params}");
        assert_eq!(session.doc.project.display, before);
    }
    let display = execute(&mut session, "display.set", &json!({"mipBias": 100})).unwrap();
    assert_eq!(display["mip_bias"], 4.0);
}
