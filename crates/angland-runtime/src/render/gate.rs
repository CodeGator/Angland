//! Whether a widget is shown or enabled: conditions and shortcuts.

use super::*;

/// Whether the shortcut written as `text` was pressed this frame (and is used up, so that nothing
/// else answers to it). One that can't be read is never pressed.
pub(super) fn shortcut_pressed(ui: &Ui, text: &str) -> bool {
    if text.trim().is_empty() {
        return false;
    }
    let Ok(shortcut) = angland_model::parse_shortcut(text) else {
        return false;
    };
    let Some(key) = egui::Key::ALL
        .iter()
        .find(|k| format!("{k:?}") == shortcut.key)
    else {
        return false;
    };
    let mut modifiers = egui::Modifiers::NONE;
    if shortcut.command {
        modifiers |= egui::Modifiers::COMMAND;
    }
    if shortcut.alt {
        modifiers |= egui::Modifiers::ALT;
    }
    if shortcut.shift {
        modifiers |= egui::Modifiers::SHIFT;
    }
    ui.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(modifiers, *key)))
}

/// Whether a condition holds now. One that makes no sense (no such value, the wrong test for it)
/// holds, so that a mistake never hides anything.
#[allow(clippy::float_cmp)]
pub(super) fn condition_holds(c: &Condition, ctx: &egui::Context, state: &State) -> bool {
    let bound = ctx
        .data(|d| d.get_temp::<std::sync::Arc<Derived>>(derived_id()))
        .and_then(|all| all.bound.get(c.binding.trim()).cloned());
    let Some(bound) = bound else {
        return true;
    };
    if c.check(Some(bound.kind)).is_err() {
        return true;
    }
    let values = &state.values;
    let number = match bound.kind {
        ValueKind::Number => values
            .numbers
            .get(&bound.key)
            .copied()
            .unwrap_or(bound.start),
        ValueKind::Choice => values
            .choices
            .get(&bound.key)
            .map_or(bound.start, |v| *v as f64),
        _ => 0.0,
    };
    let wanted = c.number().unwrap_or(0.0);
    match (bound.kind, c.test) {
        (ValueKind::Flag, test) => {
            let on = values
                .flags
                .get(&bound.key)
                .copied()
                .unwrap_or(bound.start != 0.0);
            on == (test == Test::Ticked)
        }
        (ValueKind::Text, test) => {
            let text = values.text.get(&bound.key).map_or("", String::as_str);
            match test {
                Test::Empty => text.is_empty(),
                Test::NotEmpty => !text.is_empty(),
                Test::Equals => text == c.value,
                _ => text != c.value,
            }
        }
        (_, Test::Equals) => number == wanted,
        (_, Test::NotEquals) => number != wanted,
        (_, Test::Greater) => number > wanted,
        _ => number < wanted,
    }
}

/// Whether a gate is open now.
pub(super) fn gate_holds(gate: &Gate, ctx: &egui::Context, state: &State) -> bool {
    match gate {
        Gate::Always => true,
        Gate::Never => false,
        Gate::When(c) => condition_holds(c, ctx, state),
    }
}
