//! Text resources stay text: the project keeps the words and settings, and a change draws the
//! image again for every fill, mask, alpha and decal that uses it, in one undo step

use serde_json::{Value, json};
use texturecraft_engine::{Session, execute};

fn session() -> Session {
    texturecraft_engine::sample_session(128, 16).unwrap()
}

/// A text resource in the built-in Hack font, with `extra` settings
fn add_text(session: &mut Session, words: &str, extra: Value) -> String {
    let mut params = json!({"text": words, "font": "Hack", "size": 32});
    if let (Some(params), Some(extra)) = (params.as_object_mut(), extra.as_object()) {
        params.extend(extra.clone());
    }
    execute(session, "resource.text", &params).unwrap()["name"].as_str().unwrap().to_owned()
}

fn size(session: &Session, name: &str) -> (u32, u32) {
    let image = &session.images[name];
    (image.width, image.height)
}

/// The texel at `x`, `y` as fractions of the image
fn texel(session: &Session, name: &str, x: f32, y: f32) -> [f32; 4] {
    let image = &session.images[name];
    let (column, row) = ((x * image.width as f32) as usize, (y * image.height as f32) as usize);
    image.rgba[row.min(image.height as usize - 1) * image.width as usize + column.min(image.width as usize - 1)]
}

/// The fraction of rows from the top where the first ink is
fn first_ink_row(session: &Session, name: &str) -> f32 {
    let image = &session.images[name];
    let row = image.rgba.iter().position(|texel| texel[3] > 0.5).unwrap() / image.width as usize;
    row as f32 / image.height as f32
}

#[test]
fn new_words_draw_again_for_the_fill_using_them_in_one_undo_step() {
    let mut session = session();
    let name = add_text(&mut session, "AB", json!({}));
    let layer = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": "baseColor", "image": name})).unwrap();
    let before = size(&session, &name);

    execute(&mut session, "resource.text.set", &json!({"name": name, "text": "ABCD"})).unwrap();
    let after = size(&session, &name);
    let step = session.undo_label().map(str::to_owned);
    session.undo().unwrap();

    assert!(after.0 > before.0, "the same resource, the fill's image, now holds four letters");
    assert_eq!(step.as_deref(), Some("Text: Words"));
    assert_eq!(size(&session, &name), before, "undo brings the drawing before back");
    assert_eq!(execute(&mut session, "resource.text.get", &json!({"name": name})).unwrap()["text"], "AB");
}

#[test]
fn letter_spacing_colour_resolution_placement_background_and_size_change_the_drawing() {
    let mut session = session();
    let name = add_text(&mut session, "Hi", json!({}));
    let plain = size(&session, &name);
    let set = |session: &mut Session, settings: Value| {
        let mut params = json!({"name": name});
        params.as_object_mut().unwrap().extend(settings.as_object().unwrap().clone());
        execute(session, "resource.text.set", &params).unwrap();
    };

    set(&mut session, json!({"letterSpacing": -0.2}));
    assert!(size(&session, &name).0 < plain.0, "negative spacing draws the letters closer");
    set(&mut session, json!({"letterSpacing": 0, "color": [1.0, 0.0, 0.0]}));
    let red = session.images[&name].rgba.iter().copied().find(|texel| texel[3] > 0.99).unwrap();
    assert!(red[0] > 0.9 && red[1] < 0.1, "its own colour");

    set(&mut session, json!({"resolution": [200, 100], "valign": "top"}));
    let top = first_ink_row(&session, &name);
    assert_eq!(size(&session, &name), (200, 100), "a chosen resolution");
    set(&mut session, json!({"valign": "bottom"}));
    let bottom = first_ink_row(&session, &name);
    assert!(bottom > top, "the text sits lower");
    set(&mut session, json!({"offset": [0, -20]}));
    assert!(first_ink_row(&session, &name) < bottom, "the offset moves it up");

    assert!(texel(&session, &name, 0.01, 0.01)[3] < 0.01, "no background yet");
    set(&mut session, json!({"background": [0.0, 0.0, 1.0], "backgroundOpacity": 0.5}));
    let corner = texel(&session, &name, 0.01, 0.01);
    assert!((corner[3] - 0.5).abs() < 0.01 && corner[2] > 0.9, "a blue background at half opacity: {corner:?}");

    let ink = |session: &Session| session.images[&name].rgba.iter().filter(|texel| texel[3] > 0.99).count();
    let small = ink(&session);
    set(&mut session, json!({"size": "auto"}));
    assert!(ink(&session) > small * 4, "the letters grow to fill the image");
}

#[test]
fn a_missing_font_keeps_the_drawing_and_settings_before() {
    let mut session = session();
    let name = add_text(&mut session, "Kept", json!({}));
    let (pixels, steps) = (session.doc.resources[&name].clone(), session.history_labels().len());

    let missing = execute(&mut session, "resource.text.set", &json!({"name": name, "font": "No Such Font"}));

    assert!(missing.is_err_and(|error| error.to_string().contains("No Such Font")));
    assert_eq!(session.doc.resources[&name], pixels);
    assert_eq!(execute(&mut session, "resource.text.get", &json!({"name": name})).unwrap()["font"], "Hack");
    assert_eq!(session.history_labels().len(), steps, "no undo step");
}

#[test]
fn a_setting_of_the_wrong_kind_is_refused_not_ignored() {
    let mut session = session();
    let name = add_text(&mut session, "Kept", json!({"align": "right", "valign": "bottom"}));
    let before = execute(&mut session, "resource.text.get", &json!({"name": name})).unwrap();

    for (key, value) in [
        ("align", json!(2)),
        ("valign", json!(true)),
        ("font", json!(7)),
        ("style", json!(["Bold"])),
        ("offset", json!([1, "x", 2])),
        ("resolution", json!([64, "x", 64])),
    ] {
        let refused = execute(&mut session, "resource.text.set", &json!({"name": name, key: value}));

        assert!(refused.is_err_and(|error| error.to_string().contains(key)), "{key}");
    }

    assert_eq!(execute(&mut session, "resource.text.get", &json!({"name": name})).unwrap(), before);
}

#[test]
fn text_and_settings_kept_through_save_rename_and_restore() {
    let mut session = session();
    let name = add_text(&mut session, "Logo", json!({"align": "right", "lineSpacing": -0.25, "resolution": [96, 48]}));

    let mut reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    let renamed = execute(&mut reopened, "resource.rename", &json!({"name": name, "to": "sign"})).unwrap()["name"].as_str().unwrap().to_owned();
    execute(&mut reopened, "resource.remove", &json!({"name": renamed})).unwrap();
    execute(&mut reopened, "resource.restore", &json!({})).unwrap();
    execute(&mut reopened, "resource.text.set", &json!({"name": renamed, "text": "Logo 2"})).unwrap();
    let settings = execute(&mut reopened, "resource.text.get", &json!({"name": renamed})).unwrap();

    assert_eq!(size(&reopened, &renamed), (96, 48), "drawn again at the resolution it was saved with");
    assert_eq!((settings["text"].as_str(), settings["align"].as_str(), settings["lineSpacing"].as_f64()), (Some("Logo 2"), Some("right"), Some(-0.25)));
}

#[test]
fn an_image_without_text_settings_is_not_text() {
    let mut session = session();
    let bytes = texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[0.5; 4]).unwrap();
    let name = session.import_resource_bytes("Text_old.png", bytes).unwrap();

    let set = execute(&mut session, "resource.text.set", &json!({"name": name, "text": "new"}));

    assert!(set.is_err_and(|error| error.to_string().contains("not a text resource")), "an older text image stays as drawn");
}

#[test]
fn lines_of_new_text_keep_the_font_s_own_distance() {
    let mut session = session();
    let name = add_text(&mut session, "A\nB", json!({}));

    let plain = texturecraft_engine::paint::text::render_text(epaint_default_fonts::HACK_REGULAR, 0, "A\nB", 32.0).unwrap();
    assert_eq!(size(&session, &name), (plain.width, plain.height), "drawn as two lines of text always were");
}

#[test]
fn an_offset_out_of_range_read_from_a_project_draws_without_overflowing() {
    let mut session = session();
    let name = add_text(&mut session, "Far", json!({"offset": [2, 0]}));
    if let Some(settings) = session.doc.project.text_resources.get_mut(&name) {
        settings.offset = [-1e30, 1e30];
    }

    let redrawn = execute(&mut session, "resource.text.set", &json!({"name": name, "color": [0.0, 0.0, 1.0]}));

    assert!(redrawn.is_ok(), "{redrawn:?}");
}
