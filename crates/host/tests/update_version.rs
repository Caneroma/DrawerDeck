use deck_host::update::Version;

#[test]
fn parses_tags_with_and_without_v_prefix() {
    assert_eq!(Version::parse("v1.2.3"), Some(Version::new(1, 2, 3)));
    assert_eq!(Version::parse("1.2.3"), Some(Version::new(1, 2, 3)));
    assert_eq!(Version::parse("v0.10.0").unwrap().to_string(), "0.10.0");
}

#[test]
fn rejects_malformed_versions() {
    for text in [
        "", "v", "v1", "v1.2", "v1.2.3.4", "v1.x.3", "v01.2.3", "vv1.2.3", " v1.2.3", "v-1.2.3",
        "v1.2.3 ",
    ] {
        assert_eq!(Version::parse(text), None, "{text:?} should be rejected");
    }
}

#[test]
fn pre_release_and_build_suffixes_are_not_versions() {
    assert_eq!(Version::parse("v1.2.3-rc1"), None);
    assert_eq!(Version::parse("v1.2.3-beta.2"), None);
    assert_eq!(Version::parse("v1.2.3+build7"), None);
}

#[test]
fn compares_numerically_not_as_text() {
    assert!(Version::new(0, 10, 0) > Version::new(0, 9, 9));
    assert!(Version::new(1, 0, 0) > Version::new(0, 99, 99));
    assert!(Version::new(1, 2, 10) > Version::new(1, 2, 9));
    assert!(Version::new(1, 2, 3) == Version::new(1, 2, 3));
    assert!(Version::new(1, 2, 3) < Version::new(1, 3, 0));
}

#[test]
fn current_version_matches_the_crate_version() {
    assert_eq!(Version::current().to_string(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn a_version_below_one_is_read_as_alpha_and_one_and_up_as_the_plain_number() {
    assert_eq!(Version::new(0, 2, 0).label(), "0.2.0 alpha");
    assert_eq!(Version::new(0, 3, 0).label(), "0.3.0 alpha");
    assert_eq!(Version::new(1, 0, 0).label(), "1.0.0");
    assert_eq!(Version::new(1, 4, 2).label(), "1.4.2");
}

#[test]
fn the_label_of_this_build_says_alpha_while_it_is_below_one() {
    assert_eq!(
        Version::current().label(),
        format!("{} alpha", env!("CARGO_PKG_VERSION"))
    );
}
