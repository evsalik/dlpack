//! The shell's answers as the window's model takes them. Both sides describe the same JSON, field by field.
use serde::Serialize;
use serde::de::DeserializeOwned;

pub(crate) fn same<T: DeserializeOwned>(answer: &impl Serialize) -> Result<T, String> {
    serde_json::to_value(answer)
        .and_then(serde_json::from_value)
        .map_err(|e| e.to_string())
}
