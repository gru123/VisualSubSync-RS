//! External parameter defaults are separate from editable, persisted overrides.
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

pub type Params = BTreeMap<String, BTreeMap<String, Value>>;

pub fn load(path: &Path) -> Params {
    let Some(Value::Object(settings)) = fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    else {
        return Params::new();
    };
    let mut defaults = Params::new();
    for (name, values) in settings {
        if let Value::Object(map) = values {
            for (key, value) in map {
                if key.starts_with("Param") {
                    defaults.entry(name.clone()).or_default().insert(key, value);
                }
            }
        }
    }
    defaults
}

pub fn apply(params: &mut Value, defaults: &Params, overrides: &Params) {
    for source in [defaults, overrides] {
        for (name, values) in source {
            for (key, value) in values {
                params[name][key] = value.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn missing_or_broken_file_keeps_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("params.json");
        assert!(load(&path).is_empty());
        for data in ["{", "null", "[]", r#"{"Speed":42}"#] {
            fs::write(&path, data).unwrap();
            assert!(load(&path).is_empty());
        }
    }

    #[test]
    fn snapshot_preserves_plugin_state_and_gui_precedence() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("params.json");
        fs::write(&path, r#"{"Speed":{"Enabled":true,"ParamMode":2,"ParamTest":false},"User":{"ParamLabel":"x"},"Bad":[]}"#).unwrap();
        let defaults = load(&path);
        drop(dir);
        let mut params = json!({"Speed":{"Enabled":false,"ParamMode":1}});
        let overrides = serde_json::from_value(json!({"Speed":{"ParamMode":3}})).unwrap();
        apply(&mut params, &defaults, &overrides);
        assert_eq!(
            params,
            json!({"Speed":{"Enabled":false,"ParamMode":3,"ParamTest":false},"User":{"ParamLabel":"x"}})
        );
        apply(&mut params, &defaults, &Params::new());
        assert_eq!(params["Speed"]["ParamMode"], 2);
    }
}
