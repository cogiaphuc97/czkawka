//! The list of the popups against the popups of Krokiet, and every translation key the crate
//! uses against the English translation file.

use std::path::PathBuf;

use super::Popup;

/// The keys the crate asks for with `flk!("key"` or through the loader.
fn used_keys() -> Vec<(String, String)> {
    // `i18n.rs` holds the macro that looks a key up, not a key.
    fn visit(folder: &std::path::Path, keys: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(folder).expect("The source folder can be read") {
            let path = entry.expect("A source entry").path();
            if path.is_dir() {
                visit(&path, keys);
            } else if path.extension().is_some_and(|extension| extension == "rs") && !is_this_search(&path) {
                let text = std::fs::read_to_string(&path).expect("A source file can be read");
                for needle in ["flk!(\"", ".get(\""] {
                    let mut rest = text.as_str();
                    while let Some(at) = rest.find(needle) {
                        // The key runs from the quote to the next quote.
                        let after = rest.get(at + needle.len()..).unwrap_or_default();
                        let end = after.find('"').unwrap_or(after.len());
                        keys.push((path.display().to_string(), after.get(..end).unwrap_or_default().to_string()));
                        rest = after.get(end..).unwrap_or_default();
                    }
                }
            }
        }
    }
    let mut keys = Vec::new();
    visit(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"), &mut keys);
    keys
}

#[test]
fn every_key_the_crate_uses_is_translated() {
    let file = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("i18n/en/czkawka_gpui.ftl")).expect("The English translation can be read");
    let defined: Vec<&str> = file.lines().filter_map(|line| line.split_once(" = ").map(|(key, _)| key)).collect();

    let keys = used_keys();
    assert!(keys.len() > 100, "{} keys were found; the search is broken", keys.len());
    for (file, key) in &keys {
        assert!(defined.contains(&key.as_str()), "{file} uses {key}, which i18n/en/czkawka_gpui.ftl does not define");
    }
}

#[test]
fn every_key_the_crate_uses_resolves_through_the_loader() {
    for (file, key) in used_keys() {
        assert_ne!(crate::i18n::LANGUAGE_LOADER.get(&key), key, "{file}: {key} has no text");
    }
}

#[test]
fn every_key_of_the_rules_and_the_popups_is_translated() {
    for rule in super::rules::rules() {
        assert_ne!(crate::i18n::LANGUAGE_LOADER.get(rule.title_key()), rule.title_key(), "{rule:?}");
    }
    for popup in Popup::ALL {
        assert_ne!(crate::i18n::LANGUAGE_LOADER.get(popup.title_key()), popup.title_key(), "{popup:?}");
    }
}

#[test]
fn the_twenty_popups_of_krokiet_each_have_a_counterpart() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../krokiet/ui/popups");
    let mut files: Vec<String> = std::fs::read_dir(&folder)
        .expect("Krokiet is next to this crate")
        .map(|entry| entry.expect("A popup file").file_name().to_string_lossy().trim_end_matches(".slint").to_string())
        .collect();
    files.sort_unstable();

    let mut counterparts: Vec<&str> = Popup::ALL.into_iter().map(Popup::slint_file).collect();
    counterparts.sort_unstable();
    assert_eq!(counterparts.len(), 20, "Krokiet has twenty popups");
    assert_eq!(counterparts, files, "every popup file of Krokiet has one counterpart and no counterpart is invented");

    for popup in Popup::ALL {
        let short = popup.slint_file().trim_start_matches("popup_").to_string();
        assert_eq!(Popup::from_name(&short), Some(popup), "{short} names the popup for a screenshot run");
        assert_eq!(Popup::from_name(popup.slint_file()), Some(popup));
    }
    assert_eq!(Popup::from_name("popup_nothing"), None);
}

#[test]
fn a_filter_is_read_for_every_tool_with_a_table() {
    for tab in crate::tabs::ALL_TABS {
        if crate::columns::table_columns(tab).is_some() {
            let filter = super::rules::parse_filter(tab, "1: *").expect("The first column is asked");
            assert_eq!(filter.column, Some(0), "{tab:?}");
            assert!(super::rules::parse_filter(tab, "no-such-column: x").is_err(), "{tab:?}");
        }
    }
}

/// Whether a file belongs to this search: the macro that looks a key up, and this file that
/// holds the text of the search, use keys that are not keys.
fn is_this_search(path: &std::path::Path) -> bool {
    let name = path.file_name().map_or(String::new(), |name| name.to_string_lossy().to_string());
    name == "i18n.rs" || (name == "tests.rs" && path.parent().is_some_and(|parent| parent.ends_with("dialogs")))
}
