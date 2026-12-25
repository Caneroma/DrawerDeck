use super::*;

#[test]
fn a_word_is_found_only_from_its_beginning() {
    // "mute" must not find "commute", and "car" not "scarf".
    assert_eq!(rank("mute", "commute", "", "", ""), None);
    assert_eq!(rank("car", "scarf", "", "", ""), None);
    assert_eq!(rank("mute", "speaker mute", "", "", ""), Some(TIER_NAME));
}

#[test]
fn a_second_word_narrows_the_first() {
    assert_eq!(rank("mic call", "microphone", "", "", ""), None);
    assert_eq!(
        rank("mic call", "microphone", "phone call", "", ""),
        Some(TIER_NAME)
    );
}

#[test]
fn a_whole_name_comes_first_then_names_that_begin_with_the_word_then_hand_words_then_the_rest() {
    assert_eq!(rank("bell", "bell", "", "", ""), Some(TIER_WHOLE));
    assert_eq!(rank("bell", "bells", "", "", ""), Some(TIER_NAME));
    assert_eq!(rank("ring", "", "ring", "", ""), Some(TIER_HAND));
    assert_eq!(rank("bell", "", "", "bell", ""), Some(TIER_WORDS));
    assert_eq!(rank("bell", "", "", "", "bell"), Some(TIER_GROUP));
}

/// A whole name is the picture the search means, so it is above a name that
/// only begins with the word; "start" must not put "play" above "star".
#[test]
fn a_whole_name_beats_a_name_that_begins_with_the_word() {
    assert_eq!(rank("star", "star", "", "", ""), Some(TIER_WHOLE));
    assert_eq!(rank("star", "start", "", "", ""), Some(TIER_NAME));
    assert_eq!(
        rank("speaker mute", "speaker mute", "", "", ""),
        Some(TIER_WHOLE)
    );
}

#[test]
fn star_is_the_first_picture_found_for_star() {
    assert_eq!(search("star").first().copied(), Some("star"));
}

/// A name that begins with the word is above the words written by hand for another picture.
#[test]
fn a_name_that_begins_with_the_word_is_above_a_hand_word() {
    assert!(rank("ring", "ringer", "", "", "") < rank("ring", "", "ring", "", ""));
}

#[test]
fn an_empty_query_finds_every_picture_of_the_library_once() {
    let mut all = search("");
    assert_eq!(all.len(), LIBRARY.len());
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), LIBRARY.len());
}

#[test]
fn every_picture_found_has_a_word_that_starts_with_each_word_asked() {
    for query in ["sp", "vol", "speaker", "mic"] {
        for name in search(query) {
            let (_, groups, words) = LIBRARY
                .iter()
                .find(|(of, _, _)| *of == name)
                .copied()
                .expect("found in the library");
            let hand = hand_words(name);
            let all = format!("{} {hand} {words} {groups}", name.replace('-', " "));
            assert!(
                all.split(|c: char| !c.is_alphanumeric())
                    .any(|word| word.to_lowercase().starts_with(query)),
                "{name} found for {query}"
            );
        }
    }
}

#[test]
fn the_words_people_type_for_a_stream_a_call_or_money_find_a_picture() {
    for word in [
        "stream", "talk", "voice", "call", "record", "game", "money", "work", "home",
    ] {
        assert!(!search(word).is_empty(), "{word} finds a picture");
    }
}

#[test]
fn a_picture_is_found_by_the_name_it_has_in_the_library() {
    assert!(search("lock").contains(&"lock-simple"));
}

#[test]
fn the_best_picture_of_a_query_is_the_first_one_found() {
    let best = |query: &str| search(query).first().copied();
    assert_eq!(best("cow"), Some("cow"));
    assert_eq!(best("money"), Some("money"));
    // "mute" is a word written by hand for bell-slash, so that picture ranks first.
    assert_eq!(best("mute"), Some("bell-slash"));
    assert_eq!(best("globe"), Some("globe"));
    assert_eq!(best("internet"), Some("globe"));
    // A name that begins with the word comes before a picture with it written by hand.
    assert_eq!(best("mail"), Some("mailbox"));
    assert_eq!(best("music"), Some("music-notes"));
    assert_eq!(best("zzz"), None);
}

#[test]
fn a_word_written_for_a_picture_finds_it_and_others_with_the_word() {
    assert!(search("stream").contains(&"twitch-logo"));
    assert!(search("stream").contains(&"spotify-logo"));
    assert!(search("mute").contains(&"speaker-slash"));
}

#[test]
fn the_words_written_by_hand_rank_above_the_library_words() {
    // "music" is a hand word of music-notes and a library word of speaker-slash.
    let shown = search("music");
    let hand_at = shown
        .iter()
        .position(|name| *name == "music-notes")
        .expect("found");
    let library_at = shown
        .iter()
        .position(|name| *name == "speaker-slash")
        .expect("found");
    assert!(hand_at < library_at);
}

#[test]
fn every_word_written_by_hand_belongs_to_a_picture_of_the_library() {
    for (name, _) in HAND {
        assert!(LIBRARY.iter().any(|row| row.0 == name), "{name}");
    }
}

#[test]
fn an_empty_search_starts_with_the_mock_up_pictures_in_their_own_order() {
    let all = search("");
    assert_eq!(&all[..FIRST.len()], &FIRST[..]);
}

#[test]
fn every_mock_up_picture_is_a_picture_of_the_library() {
    for name in FIRST {
        assert!(LIBRARY.iter().any(|(known, _, _)| *known == name), "{name}");
    }
}

#[test]
fn after_the_mock_up_pictures_the_rest_come_by_group_and_then_by_name() {
    let all = search("");
    let rest: Vec<(&str, &str)> = all[FIRST.len()..]
        .iter()
        .map(|name| {
            let (_, groups, _) = LIBRARY.iter().find(|(known, _, _)| known == name).unwrap();
            (*groups, *name)
        })
        .collect();
    let mut sorted = rest.clone();
    sorted.sort_unstable();
    assert_eq!(rest, sorted);
    assert_eq!(all.len(), LIBRARY.len());
}

#[test]
fn a_blank_search_is_an_empty_one() {
    assert_eq!(search("   "), search(""));
}
