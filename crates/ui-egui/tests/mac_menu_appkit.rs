//! The macOS menu bar as AppKit sees it, on the main thread (`harness = false`): install it from
//! the app's menu catalog and read NSApp back.

#[cfg(target_os = "macos")]
fn main() {
    use egui_kittest::Harness;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu};
    use objc2_foundation::NSString;
    use texturecraft_ui_egui::TextureCraftApp;

    // nextest lists the tests first (`--list --format terse`, then with `--ignored`).
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--list") {
        if !args.iter().any(|a| a == "--ignored") {
            println!("menu_bar_in_appkit: test");
        }
        return;
    }
    let mtm = MainThreadMarker::new().expect("harness = false runs on the main thread");
    let nsapp = NSApplication::sharedApplication(mtm);
    nsapp.finishLaunching();

    let session = texturecraft_engine::Session::closed().expect("a closed session");
    let mut harness =
        Harness::builder().with_context_setup(texturecraft_ui_egui::framework::install_headless).build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.recent = vec!["/tmp/a.tcraft".into()];
    let ctx = harness.ctx.clone();
    let menu = texturecraft_ui_egui::native_menu::install(&ctx, harness.state());
    assert!(menu.is_some(), "AppKit took the menu bar");
    harness.state_mut().native_menu = menu;
    harness.run_steps(2);

    let bar = nsapp.mainMenu().expect("a main menu");
    let tops: Vec<String> = (0..bar.numberOfItems()).filter_map(|i| bar.itemAtIndex(i)?.submenu()).map(|m| m.title().to_string()).collect();
    for top in ["File", "Edit", "Mode", "Window", "Viewport", "Help"] {
        assert!(tops.iter().any(|t| t == top), "{top} in {tops:?}");
    }
    assert_eq!(nsapp.windowsMenu().map(|m| m.title().to_string()).as_deref(), Some("Window"), "AppKit knows the Window menu");
    let menu = |title: &str| -> objc2::rc::Retained<NSMenu> { bar.itemWithTitle(&NSString::from_str(title)).and_then(|i| i.submenu()).expect(title) };
    let item = |m: &str, title: &str| menu(m).itemWithTitle(&NSString::from_str(title)).unwrap_or_else(|| panic!("{m} › {title}"));

    let save = item("File", "Save As");
    assert_eq!(save.keyEquivalent().to_string().to_lowercase(), "s");
    assert!(save.keyEquivalentModifierMask().contains(NSEventModifierFlags::Command | NSEventModifierFlags::Shift));
    assert!(!item("File", "Save").isEnabled(), "no project to save");
    let recent = item("File", "Recent Projects").submenu().expect("Recent Projects submenu");
    assert!(recent.itemWithTitle(&NSString::from_str("/tmp/a.tcraft")).is_some(), "the recent project is listed");
    // Settings and Quit move to the app menu, as on every Mac app.
    let app_menu = bar.itemAtIndex(0).and_then(|i| i.submenu()).expect("the app menu");
    let in_app_menu = |title: &str| (0..app_menu.numberOfItems()).filter_map(|i| app_menu.itemAtIndex(i)).any(|it| it.title().to_string().starts_with(title));
    assert!(in_app_menu("Settings") && in_app_menu("Quit"), "Settings and Quit in the app menu");
    println!("mac_menu_appkit: ok");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
