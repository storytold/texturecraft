//! Native OCIO colour conversion never edits the current project

use serde_json::{Value, json};
use texturecraft_engine::{Session, execute, sample_session};

const LINEAR: &str = "Linear Rec.709 (sRGB)";

fn convert(session: &mut Session, rgb: [f32; 3], from: &str, to: &str) -> [f32; 3] {
    let reply = execute(session, "color.convert", &json!({"rgb": rgb, "from": from, "to": to})).unwrap();
    assert_eq!(reply["from"], from);
    assert_eq!(reply["to"], to);
    assert_eq!(reply["config"], "cg-config-v4.0.0_aces-v2.0_ocio-v2.5");
    serde_json::from_value(reply["rgb"].clone()).unwrap()
}

fn close(got: [f32; 3], expected: [f32; 3]) {
    assert!(got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.0002), "{got:?} expected {expected:?}");
}

#[test]
fn ocio_matches_aces_primaries_and_log_middle_gray() {
    let mut s = sample_session(128, 64).unwrap();
    let red = [1.0, 0.0, 0.0];
    close(convert(&mut s, red, LINEAR, "ACEScg"), [0.6131, 0.0702, 0.0206]);
    close(convert(&mut s, red, LINEAR, "ACES2065-1"), [0.4397, 0.0897, 0.0175]);
    close(convert(&mut s, [0.18; 3], "ACEScg", "ACEScct"), [0.4135884; 3]);
    close(convert(&mut s, [0.5; 3], "sRGB Encoded Rec.709 (sRGB)", LINEAR), [0.21404; 3]);
}

#[test]
fn ocio_round_trips_scene_values_without_clamping_or_changing_the_project() {
    let mut s = sample_session(128, 64).unwrap();
    let project = s.doc.project.clone();
    let edits = s.history_labels();
    for space in ["ACEScg", "ACES2065-1", "ACEScct"] {
        let rgb = [3.0, 0.1, -0.5];
        let encoded = convert(&mut s, rgb, LINEAR, space);
        close(convert(&mut s, encoded, space, LINEAR), rgb);
    }
    assert_eq!(s.doc.project, project);
    assert_eq!(s.history_labels(), edits);
}

#[test]
fn ocio_refuses_unknown_spaces_and_invalid_triplets() {
    let mut s = sample_session(128, 64).unwrap();
    for invalid in [Value::Null, json!([1, 2]), json!([1, 2, 3, 4]), json!([1e100, 0, 0]), json!(["1", 0, 0])] {
        assert!(execute(&mut s, "color.convert", &json!({"rgb": invalid, "from": LINEAR, "to":"ACEScg"})).is_err());
    }
    for key in ["to", "from"] {
        let mut args = json!({"rgb": [1, 0, 0], "from": LINEAR, "to":"ACEScg"});
        args[key] = json!("not a space");
        assert!(execute(&mut s, "color.convert", &args).is_err());
    }
}

#[test]
fn ocio_conversion_works_without_an_open_project() {
    let mut s = Session::closed().unwrap();
    close(convert(&mut s, [0.18; 3], "ACEScg", "ACEScct"), [0.4135884; 3]);
    assert!(!s.project_open);
}
