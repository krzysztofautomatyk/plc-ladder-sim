//! The file with the clients.

use super::*;

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

#[test]
fn config_defaults_and_byte_order_mark() {
    let mut bytes = b"\xef\xbb\xbf".to_vec();
    bytes.extend(config().to_string().bytes());
    let config = Config::parse(&bytes).unwrap();
    assert_eq!(config.port, 5031);
    assert_eq!(config.principals.len(), 6);
    assert_eq!(config.revision.len(), 12);
}

#[test]
fn config_with_a_mistake_is_refused() {
    let broken = |change: &dyn Fn(&mut Value)| {
        let mut value = config();
        change(&mut value);
        parse(&value).unwrap_err()
    };
    assert!(matches!(
        broken(&|c| c["port"] = json!(0)),
        ConfigError::Port
    ));
    assert!(matches!(
        broken(&|c| c["principals"] = json!([])),
        ConfigError::PrincipalCount
    ));
    assert!(matches!(
        broken(&|c| c["principals"] = json!(vec![c["principals"][0].clone(); 17])),
        ConfigError::PrincipalCount
    ));
    for id in ["", "Upper", "with space", "x\n", &"a".repeat(33)] {
        assert!(matches!(
            broken(&|c| c["principals"][1]["id"] = json!(id)),
            ConfigError::PrincipalId(1)
        ));
    }
    assert!(matches!(
        broken(&|c| c["principals"][1]["id"] = json!("viewer")),
        ConfigError::Repeated(1)
    ));
    // The same digest in capitals is the same token.
    assert!(matches!(
        broken(&|c| c["principals"][1]["tokenSha256"] = json!(digest(VIEWER).to_uppercase())),
        ConfigError::Repeated(1)
    ));
    for hash in ["", "abc", &"g".repeat(64), &"a".repeat(66)] {
        assert!(matches!(
            broken(&|c| c["principals"][0]["tokenSha256"] = json!(hash)),
            ConfigError::Digest(0)
        ));
    }
    let shapes: [&dyn Fn(&mut Value); 6] = [
        &|c| c["bind"] = json!("0.0.0.0"),
        &|c| c["principals"][0]["token"] = json!(VIEWER),
        &|c| c["principals"][0]["role"] = json!("admin"),
        &|c| c["principals"][0]["expiresAtUtc"] = json!("tomorrow"),
        &|c| {
            drop(
                c["principals"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("expiresAtUtc"),
            )
        },
        &|c| c["port"] = json!(70000),
    ];
    for change in shapes {
        assert!(matches!(broken(change), ConfigError::Json { .. }));
    }
}

#[test]
fn config_error_does_not_quote_the_file() {
    let mut value = config();
    value["principals"][0]["role"] = json!(VIEWER);
    let text = parse(&value).unwrap_err().to_string();
    assert!(!text.contains(VIEWER), "{text}");
}

#[test]
fn token_shorter_than_32_characters_never_passes() {
    let short = "a".repeat(31);
    let config = parse(&json!({"principals": [principal("p", &short, "viewer", &["*"])]}));
    let result = config
        .unwrap()
        .authenticate(Some(&format!("Bearer {short}")), Stamp::now());
    assert_eq!(result.unwrap_err(), AuthError::Unknown);
}

#[test]
fn token_ends_exactly_at_its_expiry() {
    let config = parse(&config()).unwrap();
    let end = Stamp::from_seconds(4_070_908_800).unwrap();
    let header = format!("bearer {VIEWER}");
    let before = end.before(Duration::from_millis(1)).unwrap();
    assert_eq!(
        config.authenticate(Some(&header), before).unwrap().id,
        "viewer"
    );
    assert_eq!(
        config.authenticate(Some(&header), end).unwrap_err(),
        AuthError::Expired
    );
}
