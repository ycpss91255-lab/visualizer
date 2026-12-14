#[test]
fn fails_on_purpose() {
    assert_eq!(cargo_partial_fail::answer(), 0);
}
