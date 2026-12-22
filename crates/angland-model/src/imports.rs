//! Components brought in from other design files.
//!
//! A design may name other `.frx` files (an [`Import`] each) and use their components as if they
//! were its own. Only the names and the ids this design gave them are saved; the components
//! themselves are read from the other file whenever the design is opened
//! ([`Document::resolve_imports`]), so a change to a shared component reaches every design that
//! uses it. They can't be changed from here (their [`Component::from`] says where they come from).
//!
//! The model reads no files itself: whoever opens the design says how to read one.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::component::{Component, ComponentId, MAX_COMPONENTS};
use crate::document::{Document, Error, Node, NodeId};

/// The most files a design may import.
pub const MAX_IMPORTS: usize = 32;
/// The longest path an import may have.
const MAX_PATH: usize = 1000;

/// One component taken from an imported file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedName {
    /// Its name in the other file, which is how it is found there.
    pub name: String,
    /// The id the uses in this design have for it.
    pub id: ComponentId,
}

/// Another design file whose components this design uses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Import {
    /// Where the file is, as the design says it: a path with `/`, relative to the folder this
    /// design is in (or absolute).
    pub path: String,
    /// The components used from it.
    pub components: Vec<ImportedName>,
}

impl Document {
    /// Reads the design in the file at `path`, and the files it imports (paths in a design are
    /// relative to the folder it is in). Gives the design and what could not be read of its
    /// imports. Not in the browser, which has no files.
    ///
    /// # Errors
    /// A sentence saying what is wrong with the design file itself.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_file(path: &std::path::Path) -> Result<(Document, Vec<String>), String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("could not read {}: {e}", path.display()))?;
        let mut doc = Document::from_ron(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let problems = doc.resolve_imports_beside(path);
        Ok((doc, problems))
    }

    /// Like [`Document::load_file`], but a design whose imports can't all be read is an error:
    /// for code generation and a running program, which would otherwise draw notes in their place.
    ///
    /// # Errors
    /// A sentence saying what is wrong with the file or with an import.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_file_strict(path: &std::path::Path) -> Result<Document, String> {
        let (doc, problems) = Self::load_file(path)?;
        if problems.is_empty() {
            Ok(doc)
        } else {
            Err(format!("{}: {}", path.display(), problems.join("; ")))
        }
    }

    /// Reads the imports of a design that came from the file at `path` (see
    /// [`Document::resolve_imports`]). Not in the browser, which has no files.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn resolve_imports_beside(&mut self, path: &std::path::Path) -> Vec<String> {
        if self.imports.is_empty() {
            return Vec::new();
        }
        let dir = path
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        self.resolve_imports(&mut |import| {
            let file = dir.join(import);
            let len = std::fs::metadata(&file)
                .map_err(|e| format!("{}: {e}", file.display()))?
                .len();
            if len > crate::document::MAX_FILE_BYTES as u64 {
                return Err(format!("{} is too big", file.display()));
            }
            std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))
        })
    }
}

/// Serializes only the components made in this design.
pub(crate) fn own_only<S: serde::Serializer>(
    components: &[Component],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(components.iter().filter(|c| c.from.is_none()))
}

/// Whether no component was made in this design (and so none is saved).
pub(crate) fn none_own(components: &[Component]) -> bool {
    components.iter().all(|c| c.from.is_some())
}

fn renumber(node: &mut Node, next: &mut u64) {
    let mut map = std::collections::HashMap::new();
    renumber_into(node, next, &mut map);
    crate::document::remap_links(node, &map);
}

fn renumber_into(
    node: &mut Node,
    next: &mut u64,
    map: &mut std::collections::HashMap<NodeId, NodeId>,
) {
    let old = node.id;
    node.id = NodeId(*next);
    map.insert(old, node.id);
    *next += 1;
    for child in &mut node.children {
        renumber_into(child, next, map);
    }
}

impl Document {
    /// The files this design imports components from.
    #[must_use]
    pub fn imports(&self) -> &[Import] {
        &self.imports
    }

    /// Whether an import names the component `id`, whether or not it has been read.
    pub(crate) fn names_import(&self, id: ComponentId) -> bool {
        self.imports
            .iter()
            .any(|i| i.components.iter().any(|n| n.id == id))
    }

    /// Checks the imports a file names, on loading.
    pub(crate) fn check_imports(&self) -> Result<(), Error> {
        let bad = |why: String| Err(Error::Invalid(why));
        if self.imports.len() > MAX_IMPORTS {
            return bad(format!("more than {MAX_IMPORTS} imports"));
        }
        let mut ids: HashSet<ComponentId> = self.components.iter().map(|c| c.id).collect();
        let mut names: HashSet<String> = self
            .components
            .iter()
            .map(|c| c.name.to_ascii_lowercase())
            .collect();
        let mut paths = HashSet::new();
        let mut total = self.components.len();
        for import in &self.imports {
            if import.path.trim().is_empty() || import.path.len() > MAX_PATH {
                return bad("an import has no path, or a very long one".into());
            }
            if !paths.insert(import.path.clone()) {
                return bad(format!("\"{}\" is imported twice", import.path));
            }
            for n in &import.components {
                total += 1;
                if n.id.0 == 0 || !ids.insert(n.id) {
                    return bad(format!("the component id {} is used twice", n.id.0));
                }
                if n.name.trim().is_empty() || !names.insert(n.name.to_ascii_lowercase()) {
                    return bad(format!(
                        "the component name \"{}\" is empty or used twice",
                        n.name
                    ));
                }
            }
        }
        if total > MAX_COMPONENTS {
            return bad(format!("more than {MAX_COMPONENTS} components"));
        }
        Ok(())
    }

    /// Brings in `components` of `other`, a design read from the file `path`, as components of
    /// this one: the ones named, or all if `names` is empty. A component of the other design that
    /// uses others of its own is brought in with them put in. The ids are this design's own.
    ///
    /// # Errors
    /// If a name is not in the other design or is taken here, there would be too many components,
    /// or the file is already imported (see [`Document::resolve_imports`] to read it again).
    pub fn add_import(
        &mut self,
        path: &str,
        other: &Document,
        names: &[String],
    ) -> Result<usize, Error> {
        let path = path.trim();
        if path.is_empty() || path.len() > MAX_PATH {
            return Err(Error::NotAllowed("an import needs a path"));
        }
        if self.imports.iter().any(|i| i.path == path) {
            return Err(Error::NotAllowed("that file is already imported"));
        }
        if self.imports.len() >= MAX_IMPORTS {
            return Err(Error::NotAllowed("there are too many imports"));
        }
        let chosen: Vec<&Component> = other
            .components
            .iter()
            .filter(|c| names.is_empty() || names.contains(&c.name))
            .collect();
        if chosen.is_empty() {
            return Err(Error::NotAllowed("that file has no such components"));
        }
        if self.components.len() + chosen.len() > MAX_COMPONENTS {
            return Err(Error::NotAllowed("there are too many components"));
        }
        if chosen
            .iter()
            .any(|c| self.component_name_taken(&c.name, None))
        {
            return Err(Error::NotAllowed(
                "a component here already has the name of one in that file",
            ));
        }
        let mut import = Import {
            path: path.to_owned(),
            components: Vec::new(),
        };
        for c in chosen {
            let id = ComponentId(self.next_component);
            self.next_component += 1;
            import.components.push(ImportedName {
                name: c.name.clone(),
                id,
            });
        }
        self.imports.push(import);
        let problems = self.bring_in(self.imports.len() - 1, other);
        match problems.first() {
            Some(_) => {
                // Nothing is left half done.
                let import = self.imports.pop().unwrap_or_else(|| unreachable!());
                self.components
                    .retain(|c| c.from.as_deref() != Some(&import.path));
                Err(Error::NotAllowed("a component could not be brought in"))
            }
            None => Ok(self.imports.last().map_or(0, |i| i.components.len())),
        }
    }

    /// Reads every imported file again with `read`, which gives the text of the file at a path,
    /// and puts their components in place of what was brought in before. Gives what could not be
    /// done, one problem to a line of text: the design still opens, and a use of a component that
    /// is missing is drawn as a note.
    pub fn resolve_imports(
        &mut self,
        read: &mut dyn FnMut(&str) -> Result<String, String>,
    ) -> Vec<String> {
        self.components.retain(|c| c.from.is_none());
        let mut problems = Vec::new();
        for index in 0..self.imports.len() {
            let path = self.imports[index].path.clone();
            let other = match read(&path)
                .and_then(|text| Document::from_ron(&text).map_err(|e| format!("{path}: {e}")))
            {
                Ok(other) => other,
                Err(why) => {
                    problems.push(format!("could not read the import {path}: {why}"));
                    continue;
                }
            };
            problems.extend(self.bring_in(index, &other));
        }
        problems
    }

    /// Puts the components import `index` names, taken from `other`, into the design.
    fn bring_in(&mut self, index: usize, other: &Document) -> Vec<String> {
        let path = self.imports[index].path.clone();
        let wanted = self.imports[index].components.clone();
        let mut problems = Vec::new();
        for n in wanted {
            let Some(source) = other.components.iter().find(|c| c.name == n.name) else {
                problems.push(format!("{path} has no component called \"{}\"", n.name));
                continue;
            };
            if self.component_name_taken(&n.name, None) {
                problems.push(format!(
                    "the component \"{}\" of {path} has the name of one made here",
                    n.name
                ));
                continue;
            }
            let Some(mut root) = other.expanded_component(source.id) else {
                continue;
            };
            let mut next = self.next_id;
            renumber(&mut root, &mut next);
            self.next_id = next;
            self.components.push(Component {
                id: n.id,
                name: n.name,
                params: source.params.clone(),
                root,
                from: Some(path.clone()),
            });
        }
        problems
    }

    /// Stops importing a file, and takes its components out.
    ///
    /// # Errors
    /// If the file is not imported, or one of its components is still used.
    pub fn remove_import(&mut self, path: &str) -> Result<(), Error> {
        let index = self
            .imports
            .iter()
            .position(|i| i.path == path)
            .ok_or(Error::NoSuchNode)?;
        if self.imports[index]
            .components
            .iter()
            .any(|n| !self.uses_of(n.id).is_empty())
        {
            return Err(Error::NotAllowed("a component of that file is still used"));
        }
        self.imports.remove(index);
        self.components.retain(|c| c.from.as_deref() != Some(path));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::{Kind, Widget};

    /// A design with one component, "Header", whose label says `text`.
    fn parts(text: &str) -> Document {
        let mut doc = Document::new();
        let mut root = doc.create(Kind::Vertical);
        let mut label = doc.create(Kind::Label);
        if let Widget::Label { text: t, .. } = &mut label.widget {
            *t = text.into();
        }
        root.children.push(label);
        doc.add_component("Header", root).unwrap();
        doc
    }

    fn texts(doc: &Document) -> Vec<String> {
        let mut out = Vec::new();
        doc.expanded().walk(|n| {
            if let Widget::Label { text, .. } = &n.widget {
                out.push(text.clone());
            }
        });
        out
    }

    /// A design that imports `parts` and uses its Header once.
    fn user(shared: &Document) -> Document {
        let mut doc = Document::new();
        doc.add_import("parts.frx", shared, &[]).unwrap();
        let id = doc.components()[0].id;
        let used = doc.create_use(id).unwrap();
        let root = doc.root.id;
        doc.insert(root, 0, used).unwrap();
        doc
    }

    #[test]
    fn imported_components_are_not_saved_but_read_again_when_the_design_is_opened() {
        let shared = parts("Welcome");
        let doc = user(&shared);
        assert_eq!(texts(&doc), ["Welcome"]);
        let saved = doc.to_ron().unwrap();
        assert!(
            saved.contains("parts.frx") && !saved.contains("Welcome"),
            "{saved}"
        );

        // Opened without reading the import, the use is a note, and the design still opens.
        let bare = Document::from_ron(&saved).unwrap();
        assert!(bare.components().is_empty() && texts(&bare).is_empty());

        // The shared file changed meanwhile: the new text reaches the design.
        let changed = parts("Welcome back").to_ron().unwrap();
        let mut opened = Document::from_ron(&saved).unwrap();
        let problems = opened.resolve_imports(&mut |path| {
            assert_eq!(path, "parts.frx");
            Ok(changed.clone())
        });
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(texts(&opened), ["Welcome back"]);
        assert_eq!(opened.components()[0].from.as_deref(), Some("parts.frx"));
        // The ids of the uses held, and new ids don't clash with what came in.
        assert_eq!(opened.components()[0].id, doc.components()[0].id);
        let mut again = opened.to_ron().unwrap();
        assert_eq!(again, saved);
        again.clear();
    }

    #[test]
    fn what_cannot_be_read_is_reported_and_the_rest_still_opens() {
        let saved = user(&parts("Hi")).to_ron().unwrap();
        let mut opened = Document::from_ron(&saved).unwrap();
        let problems = opened.resolve_imports(&mut |_| Err("no such file".into()));
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("parts.frx"), "{problems:?}");
        // A file that lost the component says so.
        let other = Document::new().to_ron().unwrap();
        let problems = opened.resolve_imports(&mut |_| Ok(other.clone()));
        assert!(problems[0].contains("Header"), "{problems:?}");
    }

    #[test]
    fn an_imported_component_is_read_only_and_its_import_can_only_go_when_unused() {
        let mut doc = user(&parts("Hi"));
        let id = doc.components()[0].id;
        assert!(doc.remove_component(id).is_err());
        assert!(doc.rename_component(id, "Other").is_err());
        assert!(doc.set_params(id, Vec::new()).is_err());
        assert!(doc.remove_import("parts.frx").is_err(), "it is used");
        let used = doc.uses_of(id)[0];
        doc.remove(used).unwrap();
        doc.remove_import("parts.frx").unwrap();
        assert!(doc.components().is_empty() && doc.imports().is_empty());
        // The same name made here is refused while it is imported.
        let mut doc = user(&parts("Hi"));
        let root = doc.create(Kind::Vertical);
        assert!(doc.add_component("header", root).is_err());
        assert!(
            doc.add_import("parts.frx", &parts("x"), &[]).is_err(),
            "twice"
        );
    }

    #[test]
    fn a_file_with_a_broken_import_is_refused() {
        let mut doc = user(&parts("Hi"));
        let text = doc.to_ron().unwrap();
        let id = doc.components()[0].id.0;
        let broken = text.replace(&format!("id: {id}"), "id: 0");
        assert!(Document::from_ron(&broken).is_err());
        doc.imports.push(doc.imports[0].clone());
        assert!(Document::from_ron(&doc.to_ron().unwrap()).is_err(), "twice");
    }
}
