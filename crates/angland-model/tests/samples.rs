//! Every file in `samples/` must load, so the samples can't fall behind the file format.

use angland_model::Document;

#[test]
fn the_samples_load() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples");
    let mut count = 0;
    for entry in std::fs::read_dir(&dir).expect("samples folder") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "ron") {
            let text = std::fs::read_to_string(&path).expect("readable");
            Document::from_ron(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            count += 1;
        }
    }
    assert!(count > 0, "no samples found in {}", dir.display());
}

/// The form sample shows the theme and a style; a misplaced field would be ignored silently, so
/// check they really arrived.
#[test]
fn the_form_sample_carries_its_theme_and_style() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/form.ron");
    let doc = Document::from_ron(&std::fs::read_to_string(path).expect("readable")).expect("loads");
    assert_eq!(doc.theme.rounding, 8.0);
    let mut styled = Vec::new();
    doc.walk(|n| {
        if !n.style.is_default() {
            styled.push((n.name.clone(), n.style));
        }
    });
    assert_eq!(styled.len(), 1, "{styled:?}");
    assert_eq!(
        styled[0].1.fill,
        Some(angland_model::Rgb::new(0x2f, 0x6f, 0xd6))
    );
    assert_eq!(
        doc.get(styled_id(&doc)).unwrap().layout.width,
        angland_model::Size::Fixed(110.0)
    );
}

fn styled_id(doc: &Document) -> angland_model::NodeId {
    let mut id = None;
    doc.walk(|n| {
        if !n.style.is_default() {
            id = Some(n.id);
        }
    });
    id.expect("a styled node")
}
