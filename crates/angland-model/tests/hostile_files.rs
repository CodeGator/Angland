//! Files that were not made by Angland: they must be refused or loaded, never crash the program.

use angland_model::{Document, Kind, MAX_DEPTH};

/// A document of groups inside groups, `depth` of them, written by hand as a file would be.
fn nested(depth: usize) -> String {
    let mut text = String::from(
        "Document(version: 1, root: Node(id: 0, name: \"Root\", widget: Vertical(spacing: None), children: [",
    );
    for i in 1..=depth {
        text.push_str(&format!(
            "Node(id: {i}, name: \"g\", widget: Group(spacing: None), children: ["
        ));
    }
    for _ in 0..depth {
        text.push_str("]),");
    }
    text.push_str("]))");
    text
}

/// Runs `work` on a thread with the smallest stack a program's main thread gets (Windows': 1 MB),
/// so a recursion that is too deep is found here and not by a user.
fn on_a_small_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(work)
        .expect("a thread")
        .join()
        .expect("it did not panic")
}

#[test]
fn a_file_nested_far_too_deep_is_refused_and_does_not_overflow_the_stack() {
    let text = nested(10_000);
    let result = on_a_small_stack(move || Document::from_ron(&text).map(|_| ()));
    assert!(result.is_err(), "10,000 levels of layouts was accepted");
}

#[test]
fn the_deepest_nesting_allowed_loads_and_one_more_is_refused() {
    let (ok, too_deep) = (nested(MAX_DEPTH), nested(MAX_DEPTH + 1));
    on_a_small_stack(move || {
        let doc = Document::from_ron(&ok).expect("the deepest allowed loads");
        // Everything that walks the tree copes with it.
        assert_eq!(doc.clone(), doc);
        assert!(doc.to_ron().is_ok());
        let mut count = 0;
        doc.walk(|_| count += 1);
        assert_eq!(count, MAX_DEPTH + 1);
        let err = Document::from_ron(&too_deep).unwrap_err();
        assert!(err.to_string().contains("nested more than"), "{err}");
    });
}

#[test]
fn the_designer_stops_nesting_where_a_file_could_no_longer_be_opened() {
    on_a_small_stack(|| {
        let mut doc = Document::new();
        let mut parent = doc.root.id;
        // The top layout is level 0, so this fills every level there is room for.
        for _ in 0..MAX_DEPTH {
            let group = doc.create(Kind::Group);
            let id = group.id;
            doc.insert(parent, 0, group).expect("room for it");
            parent = id;
        }
        let one_more = doc.create(Kind::Group);
        assert!(doc.insert(parent, 0, one_more).is_err(), "no room left");
        // A subtree that would reach too far is refused whole, and so is moving one.
        let label = doc.create(Kind::Label);
        let label_id = label.id;
        doc.insert(doc.root.id, 0, label).unwrap();
        assert!(doc.move_node(label_id, parent, 0).is_err());
        // What the designer made reopens.
        let back = Document::from_ron(&doc.to_ron().unwrap()).expect("it reopens");
        assert_eq!(back, doc);
    });
}
