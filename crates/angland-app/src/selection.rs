//! Which widgets are selected. One is the *primary* (`App::selected`: the one the inspector shows
//! and a click on the palette adds beside); the others are in `App::more`.
//!
//! A selection never holds a widget and something inside it (what is done to the outer one does
//! it to the inner one too), and never holds the top layout along with others.

use angland_model::NodeId;

use crate::app::App;

impl App {
    /// The selected widgets, in the order they come in the document.
    pub(crate) fn selection(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        self.top().walk(&mut |n| {
            if self.is_selected(n.id) {
                out.push(n.id);
            }
        });
        out
    }

    /// Whether `id` is one of the selected widgets.
    pub(crate) fn is_selected(&self, id: NodeId) -> bool {
        self.selected == Some(id) || self.more.contains(&id)
    }

    /// Selects `id` and nothing else (or nothing).
    pub(crate) fn select_only(&mut self, id: Option<NodeId>) {
        self.selected = id;
        self.more.clear();
    }

    /// Selects exactly `ids`; the last is the primary.
    pub(crate) fn select_all_of(&mut self, ids: &[NodeId]) {
        self.selected = ids.last().copied();
        self.more = ids[..ids.len().saturating_sub(1)].to_vec();
        self.tidy_selection();
    }

    /// Adds `id` to the selection, or takes it out if it is there (Ctrl+click).
    pub(crate) fn toggle_selected(&mut self, id: NodeId) {
        if self.selected == Some(id) {
            self.selected = if self.more.is_empty() {
                None
            } else {
                Some(self.more.remove(0))
            };
        } else if let Some(at) = self.more.iter().position(|m| *m == id) {
            self.more.remove(at);
        } else {
            if let Some(old) = self.selected {
                self.more.push(old);
            }
            self.selected = Some(id);
        }
        self.tidy_selection();
    }

    /// Selects everything between the primary and `to` in `order` (the widget list as it is
    /// shown), `to` becoming the primary (Shift+click).
    pub(crate) fn select_range(&mut self, to: NodeId, order: &[NodeId]) {
        let (Some(from), Some(b)) = (self.selected, order.iter().position(|i| *i == to)) else {
            return self.select_only(Some(to));
        };
        let Some(a) = order.iter().position(|i| *i == from) else {
            return self.select_only(Some(to));
        };
        let (lo, hi) = (a.min(b), a.max(b));
        let mut ids: Vec<NodeId> = order[lo..=hi]
            .iter()
            .copied()
            .filter(|i| *i != to)
            .collect();
        ids.push(to);
        self.select_all_of(&ids);
    }

    /// Takes out what is gone from the document, what is inside another selected widget, and the
    /// top layout when there are others.
    pub(crate) fn tidy_selection(&mut self) {
        let mut all: Vec<NodeId> = Vec::new();
        for id in self.selected.into_iter().chain(self.more.drain(..)) {
            if self.doc.get(id).is_some() && !all.contains(&id) {
                all.push(id);
            }
        }
        // The top layout holds everything, so with others it would swallow them: it goes instead.
        if all.len() > 1 {
            all.retain(|id| *id != self.top_id());
        }
        let kept: Vec<NodeId> = all
            .iter()
            .copied()
            .filter(|id| {
                !all.iter()
                    .any(|other| other != id && self.doc.contains(*other, *id))
            })
            .collect();
        // The primary stays the primary if it is still there.
        let primary = self
            .selected
            .filter(|p| kept.contains(p))
            .or_else(|| kept.first().copied());
        self.more = kept.into_iter().filter(|id| Some(*id) != primary).collect();
        self.selected = primary;
    }
}

#[cfg(test)]
mod tests {
    use angland_model::Kind;

    use super::*;

    /// An app with a root holding a group and two labels (group first), and a label in the group.
    /// Returns the app and the ids: group, inner label, first label, second label.
    fn app() -> (App, NodeId, NodeId, NodeId, NodeId) {
        let mut app = App::blank();
        let root = app.doc.root.id;
        let group = app.doc.create(Kind::Vertical);
        let group_id = group.id;
        app.doc.insert(root, 0, group).unwrap();
        let mut ids = Vec::new();
        for (parent, at) in [(group_id, 0), (root, 1), (root, 2)] {
            let label = app.doc.create(Kind::Label);
            ids.push(label.id);
            app.doc.insert(parent, at, label).unwrap();
        }
        (app, group_id, ids[0], ids[1], ids[2])
    }

    #[test]
    fn toggling_adds_and_removes_and_the_last_added_is_the_primary() {
        let (mut app, _, inner, a, b) = app();
        app.select_only(Some(a));
        app.toggle_selected(b);
        assert_eq!((app.selected, app.selection()), (Some(b), vec![a, b]));
        app.toggle_selected(inner);
        assert_eq!(app.selection(), vec![inner, a, b], "in document order");
        app.toggle_selected(b);
        assert_eq!(app.selected, Some(inner), "the primary is passed on");
        app.toggle_selected(inner);
        app.toggle_selected(a);
        assert_eq!(app.selection(), Vec::<NodeId>::new());
    }

    #[test]
    fn a_selection_never_holds_a_widget_and_what_is_in_it_nor_the_top_layout_with_others() {
        let (mut app, group, inner, a, _) = app();
        app.select_only(Some(inner));
        app.toggle_selected(group);
        assert_eq!(
            app.selection(),
            vec![group],
            "the outer one holds the inner"
        );
        app.toggle_selected(inner);
        assert_eq!(
            app.selection(),
            vec![group],
            "and the inner can't be added to it"
        );
        // Clicking the top layout with Ctrl (the empty canvas) leaves the selection as it was.
        let root = app.doc.root.id;
        app.toggle_selected(a);
        app.toggle_selected(root);
        assert_eq!(app.selection(), vec![group, a]);
        // Alone it can be selected, and adding something replaces it.
        app.select_only(Some(root));
        assert_eq!(app.selection(), vec![root]);
        app.toggle_selected(a);
        assert_eq!(app.selection(), vec![a]);
    }

    #[test]
    fn a_range_runs_from_the_primary_to_the_one_clicked_in_the_lists_order() {
        let (mut app, group, inner, a, b) = app();
        let order = [app.doc.root.id, group, inner, a, b];
        app.select_only(Some(a));
        app.select_range(group, &order);
        // The group holds the inner label, so the inner one is not kept as well.
        assert_eq!(app.selection(), vec![group, a]);
        assert_eq!(app.selected, Some(group));
        app.select_range(b, &order);
        assert_eq!(app.selection(), vec![group, a, b]);
    }

    #[test]
    fn delete_and_duplicate_act_on_all_of_them_and_each_is_one_step_to_undo() {
        let (mut app, _, _, a, b) = app();
        let before = app.doc.clone();
        app.select_all_of(&[a, b]);
        app.duplicate_selected();
        assert_eq!(app.selection().len(), 2);
        assert!(app.selection().iter().all(|id| *id != a && *id != b));
        assert_eq!(app.doc.root.children.len(), before.root.children.len() + 2);
        app.select_all_of(&[a, b]);
        app.delete_selected();
        assert!(app.doc.get(a).is_none() && app.doc.get(b).is_none());
        assert_eq!(app.selection(), Vec::<NodeId>::new());
        assert_eq!(app.doc.root.children.len(), before.root.children.len());
    }
}
