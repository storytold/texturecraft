//! SVG files import as image resources drawn at a chosen resolution, crop and element; the project
//! keeps the file, so a new setting draws it again

use serde_json::{Value, json};
use texturecraft_engine::{Session, execute};

/// A 100 × 50 page: a red square on the left half, a blue one on the right, both inside a margin
const TWO_SQUARES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50">
  <defs><style>.b { fill: #0000ff }</style></defs>
  <rect class="r" x="10" y="10" width="30" height="30" fill="#ff0000"/>
  <rect class="b" x="60" y="10" width="30" height="30"/>
</svg>"##;

fn svg_file(tag: &str, text: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("tc-svg-{tag}-{}.svg", std::process::id()));
    std::fs::write(&path, text).unwrap();
    path
}

fn import(session: &mut Session, tag: &str, text: &str, extra: Value) -> Result<Value, String> {
    let path = svg_file(tag, text);
    let mut params = json!({"path": path.to_str().unwrap()});
    if let (Some(params), Some(extra)) = (params.as_object_mut(), extra.as_object()) {
        params.extend(extra.clone());
    }
    let result = execute(session, "resource.svg", &params).map_err(|error| error.to_string());
    std::fs::remove_file(&path).unwrap();
    result
}

fn size(session: &Session, name: &str) -> (u32, u32) {
    let image = &session.images[name];
    (image.width, image.height)
}

/// The pixel at `x`, `y` as fractions of the image
fn pixel_at(session: &Session, name: &str, x: f32, y: f32) -> [f32; 4] {
    let image = &session.images[name];
    let (column, row) = ((x * image.width as f32) as usize, (y * image.height as f32) as usize);
    image.rgba[row * image.width as usize + column]
}

/// Alpha of the pixel at `x`, `y` as fractions of the image
fn alpha_at(session: &Session, name: &str, x: f32, y: f32) -> f32 {
    pixel_at(session, name, x, y)[3]
}

/// The index `resource.svg.parts` gives the top-level part of SVG resource `name` with `class`
fn part_index(session: &mut Session, name: &str, class: &str) -> usize {
    let parts = execute(session, "resource.svg.parts", &json!({"name": name})).unwrap();
    let part = parts["parts"].as_array().unwrap().iter().find(|part| part["class"] == class).unwrap();
    part["index"].as_u64().unwrap() as usize
}

fn session() -> Session {
    texturecraft_engine::sample_session(128, 16).unwrap()
}

#[test]
fn import_draws_at_the_chosen_resolution() {
    let mut session = session();

    let result = import(&mut session, "resolution", TWO_SQUARES, json!({"resolution": 64})).unwrap();
    let name = result["name"].as_str().unwrap();

    assert_eq!(size(&session, name), (64, 32), "the longer side is the resolution and the page keeps its shape");
    assert!(alpha_at(&session, name, 0.25, 0.5) > 0.9, "the red square is drawn");
    assert!(alpha_at(&session, name, 0.02, 0.02) < 0.1, "the margin stays clear");
}

#[test]
fn file_resolution_is_the_page_size_and_auto_the_largest_texture_set() {
    let mut session = session();

    let file = import(&mut session, "file", TWO_SQUARES, json!({"resolution": "file"})).unwrap();
    let auto = import(&mut session, "auto", TWO_SQUARES, json!({})).unwrap();

    assert_eq!(size(&session, file["name"].as_str().unwrap()), (100, 50));
    let largest = session.doc.project.texture_sets.iter().map(|set| set.size().0).max().unwrap();
    assert_eq!(size(&session, auto["name"].as_str().unwrap()).0, largest);
}

#[test]
fn new_resolution_draws_again_in_one_undo_step() {
    let mut session = session();
    let name = import(&mut session, "redraw", TWO_SQUARES, json!({"resolution": 64})).unwrap()["name"].as_str().unwrap().to_owned();

    execute(&mut session, "resource.svg.set", &json!({"name": name, "resolution": 200})).unwrap();
    let after = size(&session, &name);
    session.undo().unwrap();

    assert_eq!(after, (200, 100), "the kept file is drawn again, sharp at the new size");
    assert_eq!(size(&session, &name), (64, 32), "undo brings the drawing before back");
}

#[test]
fn bounds_crop_keeps_only_what_is_drawn() {
    let mut session = session();

    let name = import(&mut session, "bounds", TWO_SQUARES, json!({"resolution": 80, "crop": "bounds"})).unwrap()["name"].as_str().unwrap().to_owned();
    let square = import(&mut session, "square", TWO_SQUARES, json!({"resolution": 80, "crop": "square"})).unwrap()["name"].as_str().unwrap().to_owned();

    assert_eq!(size(&session, &name), (80, 30), "80 × 30 units of squares, from 10 to 90 across and 10 to 40 down");
    assert!(alpha_at(&session, &name, 0.01, 0.01) > 0.9, "the corner of the crop is the red square's corner");
    let (width, height) = size(&session, &square);
    assert_eq!(width, height, "a square crop is square");
}

#[test]
fn one_element_draws_alone_with_the_shared_style() {
    let mut session = session();

    let whole = import(&mut session, "parts", TWO_SQUARES, json!({"resolution": 64})).unwrap()["name"].as_str().unwrap().to_owned();
    let blue_index = part_index(&mut session, &whole, "b");
    let name = import(&mut session, "element", TWO_SQUARES, json!({"resolution": 64, "element": {"index": blue_index, "class": "b"}})).unwrap()["name"]
        .as_str()
        .unwrap()
        .to_owned();

    assert!(alpha_at(&session, &name, 0.25, 0.5) < 0.1, "the red square is left out");
    let blue_pixel = pixel_at(&session, &name, 0.75, 0.5);
    assert!(blue_pixel[3] > 0.9 && blue_pixel[2] > 0.9 && blue_pixel[0] < 0.1, "the blue square keeps the colour its shared style gives it");
}

#[test]
fn a_part_preview_draws_that_part_alone_cropped_to_it() {
    let mut session = session();
    let name = import(&mut session, "preview", TWO_SQUARES, json!({"resolution": 64})).unwrap()["name"].as_str().unwrap().to_owned();
    let blue = texturecraft_engine::core::SvgElement { index: part_index(&mut session, &name, "b"), class: Some("b".into()) };

    let parts = texturecraft_engine::svg_cmds::draw_part_preview(TWO_SQUARES.as_bytes(), blue, 16);
    let (width, height, rgba) = parts.expect("the blue square draws");
    assert_eq!((width, height), (16, 16), "cropped to the square part, at the asked side");
    let red = rgba.as_chunks::<4>().0.iter().filter(|pixel| pixel[0] > 128).count();
    let blue = rgba.as_chunks::<4>().0.iter().filter(|pixel| pixel[2] > 128 && pixel[3] > 128).count();
    assert!(red == 0 && blue > rgba.len() / 8, "only the blue part, in its shared style's colour");
}

#[test]
fn element_that_changed_draws_the_whole_drawing_with_a_warning() {
    let mut session = session();

    let result = import(&mut session, "stale", TWO_SQUARES, json!({"resolution": 64, "element": {"index": 1, "class": "gone"}})).unwrap();

    assert!(alpha_at(&session, result["name"].as_str().unwrap(), 0.25, 0.5) > 0.9);
    assert!(result["warnings"].to_string().contains("whole drawing"), "{result}");
}

#[test]
fn text_and_pictures_inside_are_left_out_with_a_warning_and_never_read() {
    let mut session = session();
    let picture = std::env::temp_dir().join(format!("tc-svg-linked-{}.png", std::process::id()));
    std::fs::write(&picture, texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[1.0; 4]).unwrap()).unwrap();
    let text = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text x="1" y="8">Hi</text><image href="{}" width="10" height="10"/></svg>"#,
        picture.display()
    );

    let result = import(&mut session, "left-out", &text, json!({"resolution": 16})).unwrap();
    std::fs::remove_file(&picture).unwrap();

    let warnings = result["warnings"].to_string();
    assert!(warnings.contains("<text>") && warnings.contains("<image>"), "{warnings}");
    assert!(alpha_at(&session, result["name"].as_str().unwrap(), 0.5, 0.5) < 0.1, "the linked picture is not drawn");
}

#[test]
fn broken_or_too_large_svg_refused_with_a_message() {
    let mut session = session();
    let before = session.doc.resources.len();

    let broken = import(&mut session, "broken", "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect", json!({}));
    let huge = import(&mut session, "huge", TWO_SQUARES, json!({"resolution": 100_000}));

    assert!(broken.is_err_and(|error| error.contains("SVG")));
    assert!(huge.is_err_and(|error| error.contains("resolution")));
    assert_eq!(session.doc.resources.len(), before, "nothing is imported");
}

#[test]
fn svg_file_and_settings_kept_through_save_rename_and_restore() {
    let mut session = session();
    let name = import(&mut session, "kept", TWO_SQUARES, json!({"resolution": 64, "crop": "bounds"})).unwrap()["name"].as_str().unwrap().to_owned();

    let mut reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    let renamed = execute(&mut reopened, "resource.rename", &json!({"name": name, "to": "logo"})).unwrap()["name"].as_str().unwrap().to_owned();
    execute(&mut reopened, "resource.remove", &json!({"name": renamed})).unwrap();
    execute(&mut reopened, "resource.restore", &json!({})).unwrap();
    execute(&mut reopened, "resource.svg.set", &json!({"name": renamed, "resolution": 160})).unwrap();

    assert_eq!(renamed, "logo.svg");
    assert_eq!(size(&reopened, &renamed), (160, 60), "the file came along: drawn again with the crop it was saved with");
    let exported = std::env::temp_dir().join(format!("tc-svg-export-{}.svg", std::process::id()));
    execute(&mut reopened, "resource.export", &json!({"name": renamed, "path": exported.to_str().unwrap()})).unwrap();
    assert_eq!(std::fs::read_to_string(&exported).unwrap(), TWO_SQUARES, "export writes the SVG file as imported");
    std::fs::remove_file(&exported).unwrap();
}

#[test]
fn an_element_given_by_index_alone_draws_alone() {
    let mut session = session();
    let whole = import(&mut session, "index-only", TWO_SQUARES, json!({"resolution": 64})).unwrap()["name"].as_str().unwrap().to_owned();
    let blue_index = part_index(&mut session, &whole, "b");

    let result = import(&mut session, "index-only-element", TWO_SQUARES, json!({"resolution": 64, "element": {"index": blue_index}})).unwrap();

    let name = result["name"].as_str().unwrap();
    assert!(alpha_at(&session, name, 0.25, 0.5) < 0.1, "the red square is left out: {result}");
    assert!(!result["warnings"].to_string().contains("whole drawing"), "{result}");
}

#[test]
fn a_relinked_svg_resource_is_the_plain_image_it_was_relinked_to() {
    let mut session = session();
    let name = import(&mut session, "relink", TWO_SQUARES, json!({"resolution": 64})).unwrap()["name"].as_str().unwrap().to_owned();
    let png = std::env::temp_dir().join(format!("tc-svg-relink-{}.png", std::process::id()));
    std::fs::write(&png, texturecraft_engine::formats::rgba8_png(4, 4, [0, 255, 0, 255].repeat(16)).unwrap()).unwrap();

    execute(&mut session, "resource.relink", &json!({"name": name, "path": png.to_str().unwrap()})).unwrap();
    let redraw = execute(&mut session, "resource.svg.set", &json!({"name": name, "resolution": 32}));
    std::fs::remove_file(&png).unwrap();

    assert!(redraw.is_err(), "the SVG drawn before never draws over the relinked picture");
    assert_eq!(size(&session, &name), (4, 4), "the relinked picture stays");
}
