use super::*;

const VALID: &str = r#"{"captured_unix_ms":1,"cpu_percent":{"availability":"Available","value":25.0},"memory_bytes":{"availability":"Available","value":{"used":1,"total":2}}}"#;

#[test]
fn strictly_validates_shape_values_and_budget() {
    assert!(decode(VALID.as_bytes()).is_ok());
    let unavailable = VALID.replace(
        r#""availability":"Available","value":25.0"#,
        r#""availability":"WarmingUp","value":null"#,
    );
    assert!(decode(unavailable.as_bytes()).is_ok());
    for invalid in [
        VALID.replace(r#""captured_unix_ms":1"#, r#""captured_unix_ms":null"#),
        VALID.replace(r#""captured_unix_ms":1"#, r#""captured_unix_ms":0"#),
        VALID.replace(r#""captured_unix_ms":1"#, r#""captured_unix_ms":1,"captured_unix_ms":2"#),
        VALID.replace(r#""value":25.0"#, r#""value":25.0,"value":26.0"#),
        VALID.replace(r#","value":25.0"#, ""),
        VALID.replace(r#""value":25.0"#, r#""value":null"#),
        VALID.replace(r#""value":25.0"#, r#""value":101"#),
        VALID.replace(r#""availability":"Available""#, r#""availability":{"Available":null}"#),
        VALID.replace(r#""availability":"Available""#, r#""availability":"Unknown""#),

        VALID.replace(r#""value":25.0"#, r#""value":-1"#),
        VALID.replace(r#""value":25.0"#, r#""value":1e999"#),
        VALID.replace(r#""availability":"Available","value":25.0"#, r#""availability":"Failed","value":25.0"#),
        VALID.replace(r#"{"availability":"Available","value":25.0}"#, r#"["Available",25.0]"#),
        VALID.replace(r#"{"used":1,"total":2}"#, r#"[1,2]"#),
        VALID.replace(r#""total":2"#, r#""total":0"#),
        VALID.replace(r#""used":1"#, r#""used":3"#),
        VALID.replace(r#""total":2"#, r#""total":2,"total":3"#),
        VALID.replace(r#""total":2"#, r#""total":2,"raw":"secret""#),
        VALID.replace(r#""value":25.0"#, r#""value":25.0,"raw":"secret""#),
        VALID.replace(r#""captured_unix_ms":1"#, r#""captured_unix_ms":1,"processes":[]"#),
        format!("{VALID}{{}}"),
        r#"[1,{"availability":"Available","value":25.0},{"availability":"Available","value":{"used":1,"total":2}}]"#.to_owned(),
    ] {
        assert!(matches!(decode(invalid.as_bytes()), Err(InvocationError::InvalidWorkerResult)));
    }
    let mut padded = VALID.as_bytes().to_vec();
    padded.resize(MAX_RESULT_BYTES, b' ');
    assert!(decode(&padded).is_ok());
    padded.push(b' ');
    assert!(matches!(decode(&padded), Err(InvocationError::OutputLimit)));
}
