//! A font file imported into a fonts folder: copied under a free name and listed by `text.fonts` at once

use serde_json::json;
use texturecraft_engine::{Session, execute};

#[test]
fn an_imported_font_is_copied_and_listed_at_once() {
    let root = std::env::temp_dir().join(format!("tc-font-import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (picked, fonts) = (root.join("picked"), root.join("fonts"));
    std::fs::create_dir_all(&picked).unwrap();
    let source = picked.join("Mono.ttf");
    std::fs::write(&source, epaint_default_fonts::HACK_REGULAR).unwrap();
    let mut session = Session::closed().unwrap();

    let params = json!({ "path": source.display().to_string(), "dir": fonts.display().to_string() });
    let first = execute(&mut session, "text.font.import", &params).unwrap();
    let second = execute(&mut session, "text.font.import", &params).unwrap();

    let copies: Vec<_> = [&first, &second].iter().map(|result| std::path::PathBuf::from(result["path"].as_str().unwrap())).collect();
    assert!(copies.iter().all(|copy| copy.starts_with(&fonts) && copy.is_file()), "copied into the fonts folder");
    assert_ne!(copies[0], copies[1], "a second import does not overwrite the first");
    let family = first["families"][0].as_str().expect("the font's family").to_owned();

    let listed = execute(&mut session, "text.fonts", &json!({})).unwrap();
    assert!(listed["installed"].as_array().unwrap().iter().any(|font| font["family"] == family.as_str()), "{family} is listed without a restart");

    let not_a_font = picked.join("notes.ttf");
    std::fs::write(&not_a_font, b"not a font").unwrap();
    assert!(execute(&mut session, "text.font.import", &json!({ "path": not_a_font.display().to_string(), "dir": fonts.display().to_string() })).is_err());
    let _ = std::fs::remove_dir_all(&root);
}
