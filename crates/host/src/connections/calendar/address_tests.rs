//! The secret address of a Google calendar: what is accepted, what is refused without
//! the address in the words, its file (owner-only), and that it is never printed. Made-up
//! addresses only; nothing here reaches the internet.

use super::{Address, AddressError, AddressStore, FILE_NAME, parse_address};

const SECRET: &str = "https://calendar.example.test/ical/private-token-7f3a/basic.ics";

#[test]
fn a_secret_address_over_https_is_accepted_and_webcal_is_read_as_https() {
    assert_eq!(parse_address(SECRET, false).unwrap().as_str(), SECRET);
    assert_eq!(
        parse_address(
            "  webcal://calendar.example.test/ical/x/basic.ics \n",
            false
        )
        .unwrap()
        .as_str(),
        "https://calendar.example.test/ical/x/basic.ics"
    );
}

#[test]
fn a_plain_http_address_is_refused_except_on_loopback_in_tests() {
    let error = parse_address("http://calendar.example.test/x.ics", false).unwrap_err();
    assert_eq!(error, AddressError::NotHttps);
    assert!(parse_address("http://127.0.0.1:9/x.ics", false).is_err());
    assert!(parse_address("http://127.0.0.1:9/x.ics", true).is_ok());
    assert!(parse_address("http://example.test@127.0.0.1/x.ics", true).is_err());
}

#[test]
fn an_address_with_a_user_or_a_password_is_refused() {
    for text in [
        "https://user:pass@calendar.example.test/x.ics",
        "https://user@calendar.example.test/x.ics",
    ] {
        assert_eq!(
            parse_address(text, false).unwrap_err(),
            AddressError::HasUser,
            "{text}"
        );
    }
}

#[test]
fn empty_long_and_broken_addresses_are_refused() {
    assert_eq!(
        parse_address("   ", false).unwrap_err(),
        AddressError::Empty
    );
    assert_eq!(
        parse_address("not a url at all", false).unwrap_err(),
        AddressError::Broken
    );
    assert_eq!(
        parse_address("ftp://calendar.example.test/x", false).unwrap_err(),
        AddressError::NotHttps
    );
    let prefix = "https://calendar.example.test/";
    let exact = format!("{prefix}{}", "a".repeat(2000 - prefix.len()));
    assert_eq!(exact.chars().count(), 2000);
    assert!(
        parse_address(&exact, false).is_ok(),
        "2000 characters are taken"
    );
    let long = format!("{exact}a");
    assert_eq!(
        parse_address(&long, false).unwrap_err(),
        AddressError::TooLong
    );
}

#[test]
fn an_error_never_says_the_address_and_neither_does_debug() {
    let token = "private-token-7f3a";
    for text in [
        "",
        "http://x",
        "https://u:p@x/y",
        "nonsense private-token-7f3a",
    ] {
        let error = parse_address(text, false).unwrap_err();
        assert!(!error.line().contains(token), "{}", error.line());
        assert!(!format!("{error:?}").contains(token));
    }
    let address = parse_address(SECRET, false).unwrap();
    assert!(!format!("{address:?}").contains(token));
    assert!(!format!("{:?}", AddressStore::load(None, false)).contains(token));
}

#[test]
fn the_address_is_kept_in_its_own_file_owner_only_and_is_deleted_with_disconnect() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(FILE_NAME);
    let store = AddressStore::load(Some(path.clone()), false);
    assert!(!store.has(), "no address before one is saved");
    store
        .save(&parse_address(SECRET, false).unwrap())
        .expect("saved");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), SECRET);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "owner-only");
    }
    let again = AddressStore::load(Some(path.clone()), false);
    assert!(again.has());
    assert_eq!(again.current().expect("the address").as_str(), SECRET);
    again.delete();
    assert!(!path.exists(), "disconnect deletes the file");
    assert!(!again.has());
}

#[test]
fn a_file_that_holds_no_valid_address_is_no_address() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(FILE_NAME);
    std::fs::write(&path, "http://calendar.example.test/x").unwrap();
    assert!(!AddressStore::load(Some(path), false).has());
}

#[test]
fn a_store_without_a_path_keeps_the_address_in_memory_only() {
    let store = AddressStore::load(None, false);
    store
        .save(&parse_address(SECRET, false).unwrap())
        .expect("kept");
    assert!(store.has());
    store.delete();
    assert!(!store.has());
}

#[test]
fn the_address_type_has_no_display() {
    fn assert_no_display<T>() {}
    assert_no_display::<Address>();
}
