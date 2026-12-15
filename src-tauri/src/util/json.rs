use serde_json::Value;

pub fn json_value_as_id_string(v: &Value) -> Option<String> {
    v.as_i64()
        .map(|n| n.to_string())
        .or_else(|| v.as_str().map(String::from))
}

pub fn json_value_as_i64(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
}

pub fn non_empty_str(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

pub fn bool_at(value: &Value, pointer: &str) -> bool {
    value
        .pointer(pointer)
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_ids_written_as_numbers_or_strings() {
        assert_eq!(json_value_as_id_string(&json!(42)).as_deref(), Some("42"));
        assert_eq!(
            json_value_as_id_string(&json!("ch1")).as_deref(),
            Some("ch1")
        );
        assert_eq!(json_value_as_id_string(&Value::Null), None);

        assert_eq!(json_value_as_i64(&json!(42)), Some(42));
        assert_eq!(json_value_as_i64(&json!("42")), Some(42));
        assert_eq!(json_value_as_i64(&json!("ch42")), None);
        assert_eq!(json_value_as_i64(&Value::Null), None);
    }

    #[test]
    fn non_empty_str_trims_and_drops_blank_values() {
        assert_eq!(non_empty_str(Some(&json!("  a "))).as_deref(), Some("a"));
        assert_eq!(non_empty_str(Some(&json!("   "))), None);
        assert_eq!(non_empty_str(Some(&json!(1))), None);
        assert_eq!(non_empty_str(None), None);
    }

    #[test]
    fn bool_at_defaults_to_false() {
        let v = json!({ "a": { "b": true, "c": "true" } });
        assert!(bool_at(&v, "/a/b"));
        assert!(!bool_at(&v, "/a/c"));
        assert!(!bool_at(&v, "/missing"));
    }
}
