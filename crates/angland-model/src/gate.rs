//! When a widget is shown, and when it can be used: always, never, or while a value says so.

use serde::{Deserialize, Serialize};

/// What kind of value a binding keeps, which decides the tests that make sense for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueKind {
    /// Text.
    Text,
    /// On or off.
    Flag,
    /// A number.
    Number,
    /// The number of the item chosen in a list, or of the page shown.
    Choice,
}

/// A test of a value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Test {
    /// A flag is on.
    #[default]
    Ticked,
    /// A flag is off.
    NotTicked,
    /// Text has nothing in it.
    Empty,
    /// Text has something in it.
    NotEmpty,
    /// A value is the one given.
    Equals,
    /// A value is not the one given.
    NotEquals,
    /// A number is more than the one given.
    Greater,
    /// A number is less than the one given.
    Less,
}

impl Test {
    /// Every test.
    pub const ALL: [Test; 8] = [
        Test::Ticked,
        Test::NotTicked,
        Test::Empty,
        Test::NotEmpty,
        Test::Equals,
        Test::NotEquals,
        Test::Greater,
        Test::Less,
    ];

    /// How it reads in the inspector.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Test::Ticked => "is ticked",
            Test::NotTicked => "is not ticked",
            Test::Empty => "is empty",
            Test::NotEmpty => "is not empty",
            Test::Equals => "is",
            Test::NotEquals => "is not",
            Test::Greater => "is more than",
            Test::Less => "is less than",
        }
    }

    /// Whether the test compares with a value that is written beside it.
    #[must_use]
    pub fn needs_value(self) -> bool {
        matches!(
            self,
            Test::Equals | Test::NotEquals | Test::Greater | Test::Less
        )
    }

    /// Whether the test can be made of a value of `kind`.
    #[must_use]
    pub fn applies_to(self, kind: ValueKind) -> bool {
        match self {
            Test::Ticked | Test::NotTicked => kind == ValueKind::Flag,
            Test::Empty | Test::NotEmpty => kind == ValueKind::Text,
            Test::Equals | Test::NotEquals => kind != ValueKind::Flag,
            Test::Greater | Test::Less => matches!(kind, ValueKind::Number | ValueKind::Choice),
        }
    }
}

/// A test of the value one widget keeps.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    /// The binding of the widget whose value is tested.
    pub binding: String,
    /// The test.
    pub test: Test,
    /// What a number or text is compared with, when the test compares.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub value: String,
}

impl Condition {
    /// The number to compare with, if the value is one.
    #[must_use]
    pub fn number(&self) -> Option<f64> {
        self.value
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    }

    /// Whether the condition makes sense for a value of `kind`: what is wrong with it, if not.
    ///
    /// # Errors
    /// A sentence saying what is wrong.
    pub fn check(&self, kind: Option<ValueKind>) -> Result<(), String> {
        let Some(kind) = kind else {
            return Err(format!(
                "no widget keeps a value that can be tested under the binding \"{}\"",
                self.binding
            ));
        };
        if !self.test.applies_to(kind) {
            return Err(format!(
                "\"{}\" {} does not make sense for the value of \"{}\"",
                self.binding,
                self.test.name(),
                self.binding
            ));
        }
        let compares_number =
            matches!(kind, ValueKind::Number | ValueKind::Choice) && self.test.needs_value();
        if compares_number && self.number().is_none() {
            return Err(format!("\"{}\" is not a number", self.value));
        }
        Ok(())
    }
}

/// Whether something is on, and when.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Gate {
    /// Always.
    #[default]
    Always,
    /// Never: a widget that is hidden or turned off.
    Never,
    /// While a value passes a test.
    When(Condition),
}

impl Gate {
    /// Whether this is the starting value, which a file leaves out.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Gate::Always
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn when(test: Test, value: &str) -> Condition {
        Condition {
            binding: "x".into(),
            test,
            value: value.into(),
        }
    }

    #[test]
    fn a_test_has_to_suit_the_value_and_a_number_has_to_be_one() {
        use ValueKind::*;
        assert!(when(Test::Ticked, "").check(Some(Flag)).is_ok());
        assert!(when(Test::Ticked, "").check(Some(Text)).is_err());
        assert!(when(Test::NotEmpty, "").check(Some(Text)).is_ok());
        assert!(when(Test::Greater, "3").check(Some(Number)).is_ok());
        assert!(when(Test::Greater, "three").check(Some(Number)).is_err());
        assert!(when(Test::Greater, "3").check(Some(Text)).is_err());
        assert!(when(Test::Equals, "abc").check(Some(Text)).is_ok());
        assert!(when(Test::Equals, "abc").check(None).is_err());
        assert!(when(Test::Equals, "NaN").check(Some(Number)).is_err());
    }

    #[test]
    fn the_starting_gate_is_not_written() {
        assert!(Gate::Always.is_default());
        assert!(!Gate::Never.is_default());
        assert!(!Gate::When(when(Test::Ticked, "")).is_default());
    }
}
