use super::{parse, unescape};

fn one(text: &str) -> super::Prop {
    let mut props = parse(text.as_bytes());
    assert_eq!(props.len(), 1, "one property in {text:?}");
    props.remove(0)
}

#[test]
fn folded_lines_join_without_their_break_and_one_space() {
    // One whitespace character after the break is the fold, the rest is the value.
    let p = one("SUMMARY:Team\r\n  call\r\n\tnow\r\n");
    assert_eq!(p.name, "SUMMARY");
    assert_eq!(p.value, "Team callnow");
    assert_eq!(one("UID:Ab\r\n cd").value, "Abcd");
}

#[test]
fn lf_and_crlf_both_end_a_line() {
    let props = parse(b"UID:a\nUID:b\r\nUID:c");
    let values: Vec<&str> = props.iter().map(|p| p.value.as_str()).collect();
    assert_eq!(values, ["a", "b", "c"]);
}

#[test]
fn names_and_parameter_names_are_upper_case() {
    let p = one("dtstart;tzid=Europe/Berlin:20260315T090000");
    assert_eq!(p.name, "DTSTART");
    assert_eq!(p.param("TZID"), Some("Europe/Berlin"));
    assert_eq!(p.value, "20260315T090000");
}

#[test]
fn quoted_parameter_may_hold_colon_semicolon_and_comma() {
    let p = one("DTSTART;TZID=\"America/New_York\";X-NOTE=\"a:b;c,d\":20260101T090000");
    assert_eq!(p.param("TZID"), Some("America/New_York"));
    assert_eq!(p.param("X-NOTE"), Some("a:b;c,d"));
    assert_eq!(p.value, "20260101T090000");
}

#[test]
fn a_parameter_with_several_values_keeps_the_first() {
    let p = one("ATTENDEE;MEMBER=\"x@example.test\",\"y@example.test\":mailto:z@example.test");
    assert_eq!(p.param("MEMBER"), Some("x@example.test"));
    assert_eq!(p.value, "mailto:z@example.test");
}

#[test]
fn the_value_keeps_its_colons() {
    let p = one("URL:https://calendar.example.test/a:b");
    assert_eq!(p.value, "https://calendar.example.test/a:b");
}

#[test]
fn broken_utf8_is_replaced_and_the_rest_is_kept() {
    let props = parse(b"SUMMARY:Caf\xC3\xA9 \xFF end\r\nUID:ok\r\n");
    assert_eq!(props.len(), 2);
    assert_eq!(props[0].value, "Caf\u{e9} \u{fffd} end");
    assert_eq!(props[1].value, "ok");
}

#[test]
fn lines_without_a_name_or_a_colon_are_skipped() {
    let props = parse(b"no colon here\r\n:nameless\r\nOK:1\r\n");
    assert_eq!(props.len(), 1);
    assert_eq!(props[0].name, "OK");
}

#[test]
fn an_unclosed_quote_drops_the_line() {
    let props = parse(b"DTSTART;TZID=\"Europe/Berlin:20260315T090000\r\nUID:1\r\n");
    assert_eq!(props.len(), 1);
    assert_eq!(props[0].name, "UID");
}

#[test]
fn empty_text_gives_nothing() {
    assert!(parse(b"").is_empty());
    assert!(parse(b"\r\n\r\n").is_empty());
}

#[test]
fn text_escapes_are_undone() {
    assert_eq!(unescape(r"a\,b\;c\\d"), "a,b;c\\d");
    assert_eq!(unescape(r"one\ntwo\Nthree"), "one\ntwo\nthree");
    assert_eq!(unescape(r"keep \x and end\"), "keep \\x and end\\");
}
