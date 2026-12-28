//! The words and choices that the window and the backend both show. The window imports the same file.
use serde_json::Value;
use std::sync::LazyLock;

pub static CHOICES: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../../src/choices.json")).unwrap_or_default());

/// The text at `path` (`/words/notSynced`).
pub fn word(path: &str) -> &'static str {
    CHOICES.pointer(path).and_then(Value::as_str).unwrap_or_default()
}
