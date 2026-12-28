//! The voice state the PC keeps from Discord: the person's mute and deafen, the channel they are
//! in and its people, and the channels the devices may pick. Pure: no I/O, so the rules are tested
//! on their own. Discord's ids stay here; a device gets only `wire_id`s.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The most people shown in the channel the person is in.
pub const MAX_PEOPLE: usize = 50;
/// The most letters of a name.
pub const MAX_NAME: usize = 32;
/// The most voice channels kept (all servers' together), the most servers read for them, and the
/// first of them a device gets: the list is sent many times a second.
pub const MAX_CHANNELS: usize = 2000;
pub const MAX_SERVERS: usize = 200;
pub const MAX_SENT: usize = 25;
/// The most channels remembered as last used.
pub const MAX_LAST: usize = 25;
/// The most devices of each kind kept, and the volumes Discord gives: the mic 0 to 100, the sound
/// and a person 0 to 200.
pub const MAX_DEVICES: usize = 32;
pub const MAX_MIC: u32 = 100;
pub const MAX_SOUND: u32 = 200;

/// One person in the channel the person is in. `key` is Discord's user id: it stays here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Person {
    pub key: String,
    pub name: String,
    pub talks: bool,
    pub muted: bool,
    pub me: bool,
    /// The hash of the person's Discord picture; empty when there is none.
    pub avatar: String,
    /// The person's volume for this PC, 0 to 200; 100 when Discord says nothing.
    pub volume: u32,
    /// Muted for this PC only: Discord's `mute` of the person, never the person's own mute.
    pub hushed: bool,
}

/// The channel the person is in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Here {
    pub id: String,
    pub name: String,
    pub server: String,
    pub since_ms: u64,
}

/// One voice channel of the list: Discord's id, its name and server, who is inside.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub server: String,
    pub inside: u32,
}

/// An audio device of the PC: Discord's id, which stays here, and its name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
}

/// The mic and sound of the person's Discord: the levels, the three switches, and the devices.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sound {
    pub mic_level: u32,
    pub sound_level: u32,
    pub push_to_talk: bool,
    pub mic_device: String,
    pub sound_device: String,
    pub mic_devices: Vec<Device>,
    pub sound_devices: Vec<Device>,
}

/// What an event changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    None,
    Changed,
    /// The person joined this channel: the PC subscribes to its people.
    Joined(String),
    /// The person left the channel.
    Left,
}

/// The state of the person's Discord voice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Voice {
    pub muted: bool,
    pub deafened: bool,
    pub me: Option<String>,
    pub here: Option<Here>,
    pub people: Vec<Person>,
    pub rows: Vec<Row>,
    /// None until Discord has said its settings.
    pub sound: Option<Sound>,
}

/// The id a device sees for a channel: the first 16 hex of SHA-256 of the salt and Discord's id.
pub fn wire_id(salt: &str, discord_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(discord_id.as_bytes());
    hex::encode(hasher.finalize())[..16].to_string()
}

/// The id a device sees for a person's picture: the salt with Discord's user id and the picture's hash,
/// so a new picture has a new id.
pub fn picture_id(salt: &str, user: &str, avatar: &str) -> String {
    wire_id(salt, &format!("{user}/{avatar}"))
}

/// A Discord user id: 17 to 20 digits.
pub fn valid_user(text: &str) -> bool {
    (17..=20).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
}

/// A Discord picture hash: 32 lowercase hex digits, with `a_` in front for an animated one.
pub fn valid_hash(text: &str) -> bool {
    let hex = text.strip_prefix("a_").unwrap_or(text);
    hex.len() == 32
        && hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The picture hash of a voice state's user, or empty when the id or the hash is not valid.
fn avatar_of(data: &Value, user: &str) -> String {
    match data["user"]["avatar"].as_str() {
        Some(hash) if valid_user(user) && valid_hash(hash) => hash.to_string(),
        _ => String::new(),
    }
}

/// A name with no control character, cut to `MAX_NAME` letters.
pub fn clean_name(text: &str) -> String {
    clean_to(text, MAX_NAME)
}

/// A text with no control character, cut to `max` letters.
pub fn clean_to(text: &str, max: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The name a person shows: the server nick, else the global name, else the user name.
fn name_of(data: &Value) -> String {
    let user = &data["user"];
    let pick = [&data["nick"], &user["global_name"], &user["username"]]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|text| !text.trim().is_empty())
        .unwrap_or_default();
    clean_name(pick)
}

/// A Discord volume, rounded and kept in 0 to `max`; None when it is not a number.
fn level(value: &Value, max: u32) -> Option<u32> {
    let number = value.as_f64().filter(|n| n.is_finite())?;
    Some(number.clamp(0.0, f64::from(max)).round() as u32)
}

/// The devices of a list from Discord: the first `MAX_DEVICES` with an id and a name.
fn devices_of(list: &Value) -> Vec<Device> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = item["id"].as_str().filter(|id| !id.is_empty())?;
            let name = clean_name(item["name"].as_str()?);
            (!name.is_empty()).then(|| Device {
                id: id.to_string(),
                name,
            })
        })
        .take(MAX_DEVICES)
        .collect()
}

fn person_of(data: &Value, me: Option<&str>) -> Option<Person> {
    let key = data["user"]["id"].as_str()?.to_string();
    let state = &data["voice_state"];
    Some(Person {
        me: me == Some(key.as_str()),
        name: name_of(data),
        muted: state["self_mute"].as_bool().unwrap_or(false)
            || state["mute"].as_bool().unwrap_or(false),
        talks: false,
        avatar: avatar_of(data, &key),
        volume: level(&data["volume"], MAX_SOUND).unwrap_or(100),
        hushed: data["mute"].as_bool().unwrap_or(false),
        key,
    })
}

impl Voice {
    /// Puts the people of a channel in place, in the order given (the order they joined).
    pub fn enter(&mut self, here: Here, states: &[Value]) {
        self.here = Some(here);
        self.people.clear();
        for state in states {
            self.upsert(state);
        }
    }

    /// Takes the pictures of the people from the channel's voice states, as the 30 s round reads them.
    /// True when one changed.
    pub fn refresh_avatars(&mut self, states: &[Value]) -> bool {
        let mut changed = false;
        for state in states {
            let Some(person) = person_of(state, self.me.as_deref()) else {
                continue;
            };
            if let Some(old) = self.people.iter_mut().find(|p| p.key == person.key)
                && old.avatar != person.avatar
            {
                old.avatar = person.avatar;
                changed = true;
            }
        }
        changed
    }

    /// Leaves the channel: nobody is in it any more.
    pub fn leave(&mut self) {
        self.here = None;
        self.people.clear();
    }

    /// Adds or updates a person, keeping the order they joined in. A newcomer past `MAX_PEOPLE`
    /// is not shown. True when the list changed.
    fn upsert(&mut self, data: &Value) -> bool {
        let Some(mut person) = person_of(data, self.me.as_deref()) else {
            return false;
        };
        if let Some(old) = self.people.iter_mut().find(|p| p.key == person.key) {
            person.talks = old.talks;
            if *old == person {
                return false;
            }
            *old = person;
            return true;
        }
        if self.people.len() >= MAX_PEOPLE {
            return false;
        }
        self.people.push(person);
        true
    }

    /// Takes the mic and sound of a settings message: a field it does not have keeps its value.
    /// True when one changed.
    fn take_sound(&mut self, data: &Value) -> bool {
        let known =
            data["input"].is_object() || data["output"].is_object() || data["mode"].is_object();
        if !known {
            return false;
        }
        let before = self.sound.clone().unwrap_or_default();
        let mut next = before.clone();
        if let Some(mic) = level(&data["input"]["volume"], MAX_MIC) {
            next.mic_level = mic;
        }
        if let Some(sound) = level(&data["output"]["volume"], MAX_SOUND) {
            next.sound_level = sound;
        }
        match data["mode"]["type"].as_str() {
            Some("PUSH_TO_TALK") => next.push_to_talk = true,
            Some("VOICE_ACTIVITY") => next.push_to_talk = false,
            _ => {}
        }
        if let Some(id) = data["input"]["device_id"].as_str() {
            next.mic_device = id.to_string();
        }
        if let Some(id) = data["output"]["device_id"].as_str() {
            next.sound_device = id.to_string();
        }
        if data["input"]["available_devices"].is_array() {
            next.mic_devices = devices_of(&data["input"]["available_devices"]);
        }
        if data["output"]["available_devices"].is_array() {
            next.sound_devices = devices_of(&data["output"]["available_devices"]);
        }
        let changed = self.sound.as_ref() != Some(&next);
        self.sound = Some(next);
        changed
    }

    fn remove(&mut self, key: &str) -> bool {
        let before = self.people.len();
        self.people.retain(|p| p.key != key);
        before != self.people.len()
    }

    fn speaking(&mut self, key: &str, talks: bool) -> bool {
        match self.people.iter_mut().find(|p| p.key == key) {
            Some(person) if person.talks != talks => {
                person.talks = talks;
                true
            }
            _ => false,
        }
    }

    /// Applies one event of Discord. `VOICE_CHANNEL_SELECT` and the join's own bookkeeping are
    /// answered by the session; this changes what the events say.
    pub fn apply(&mut self, event: &str, data: &Value) -> Change {
        match event {
            "VOICE_SETTINGS_UPDATE" => {
                let muted = data["mute"].as_bool().unwrap_or(self.muted);
                let deafened = data["deaf"].as_bool().unwrap_or(self.deafened);
                let sound = self.take_sound(data);
                let changed = muted != self.muted || deafened != self.deafened || sound;
                self.muted = muted;
                self.deafened = deafened;
                if changed {
                    Change::Changed
                } else {
                    Change::None
                }
            }
            "VOICE_CHANNEL_SELECT" => match data["channel_id"].as_str() {
                Some(id) => Change::Joined(id.to_string()),
                None => Change::Left,
            },
            "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE" => {
                if self.here.is_some() && self.upsert(data) {
                    Change::Changed
                } else {
                    Change::None
                }
            }
            "VOICE_STATE_DELETE" => {
                let key = data["user"]["id"].as_str().unwrap_or_default().to_string();
                if self.remove(&key) {
                    Change::Changed
                } else {
                    Change::None
                }
            }
            "SPEAKING_START" | "SPEAKING_STOP" => {
                let key = data["user_id"].as_str().unwrap_or_default();
                let talks = event == "SPEAKING_START";
                if self.speaking(key, talks) {
                    Change::Changed
                } else {
                    Change::None
                }
            }
            _ => Change::None,
        }
    }
}

/// A setting Discord is asked for: the key that keeps one request under way at a time, the command
/// and its arguments.
pub type Ask = (String, &'static str, Value);

/// What the mic and sound switches and levels ask of Discord: only the fields given.
pub fn sound_asks(
    mic_level: Option<u32>,
    sound_level: Option<u32>,
    push_to_talk: Option<bool>,
) -> Vec<Ask> {
    const SETTINGS: &str = "SET_VOICE_SETTINGS";
    let mut asks = Vec::new();
    if let Some(mic) = mic_level {
        asks.push((
            "mic".into(),
            SETTINGS,
            json!({"input": {"volume": mic.min(MAX_MIC)}}),
        ));
    }
    if let Some(sound) = sound_level {
        let volume = sound.min(MAX_SOUND);
        asks.push((
            "sound".into(),
            SETTINGS,
            json!({"output": {"volume": volume}}),
        ));
    }
    if let Some(on) = push_to_talk {
        let kind = if on { "PUSH_TO_TALK" } else { "VOICE_ACTIVITY" };
        asks.push(("push".into(), SETTINGS, json!({"mode": {"type": kind}})));
    }
    asks
}

/// What a person's volume and mute for this PC ask of Discord; `user` is Discord's id of the person.
pub fn person_asks(user: &str, volume: Option<u32>, hushed: Option<bool>) -> Vec<Ask> {
    const PERSON: &str = "SET_USER_VOICE_SETTINGS";
    let mut asks = Vec::new();
    if let Some(volume) = volume {
        let args = json!({"user_id": user, "volume": volume.min(MAX_SOUND)});
        asks.push((format!("volume/{user}"), PERSON, args));
    }
    if let Some(on) = hushed {
        asks.push((
            format!("hush/{user}"),
            PERSON,
            json!({"user_id": user, "mute": on}),
        ));
    }
    asks
}

/// The list of channels in the order the devices get it: those with a button first, then the
/// ones last used (most recent first), then the rest by server and name. At most `MAX_CHANNELS`.
pub fn ordered(mut rows: Vec<Row>, buttons: &[String], last: &[String]) -> Vec<Row> {
    rows.sort_by_key(|row| {
        let button = buttons.contains(&row.id);
        let used = last.iter().position(|id| *id == row.id);
        let bucket = if button {
            0
        } else if used.is_some() {
            1
        } else {
            2
        };
        (
            bucket,
            used.unwrap_or(usize::MAX),
            row.server.clone(),
            row.name.clone(),
        )
    });
    rows.truncate(MAX_CHANNELS);
    rows
}

/// The last-used list with `id` put first: the most recent join.
pub fn remember(last: &mut Vec<String>, id: &str) {
    last.retain(|known| known != id);
    last.insert(0, id.to_string());
    last.truncate(MAX_LAST);
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn state(id: &str, nick: &str) -> Value {
        json!({"nick": nick, "user": {"id": id, "username": "fake"}, "voice_state": {"self_mute": false}})
    }

    #[test]
    fn wire_ids_are_sixteen_hex_and_depend_on_the_salt() {
        let a = wire_id("salt-a", "42");
        assert_eq!(a.len(), 16);
        assert!(a.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(a, wire_id("salt-b", "42"));
        assert_ne!(a, "42");
    }

    #[test]
    fn a_picture_needs_a_user_id_and_a_hash_of_the_right_shape() {
        let hash = "0123456789abcdef0123456789abcdef";
        assert!(valid_hash(hash));
        assert!(valid_hash(&format!("a_{hash}")));
        assert!(!valid_hash(&hash.to_uppercase()));
        assert!(!valid_hash(&hash[1..]));
        assert!(!valid_hash("a_a_0123456789abcdef0123456789abcdef"));
        assert!(!valid_hash("../../etc/passwd"));
        assert!(valid_user("12345678901234567"));
        assert!(valid_user("12345678901234567890"));
        assert!(!valid_user("1234567890123456"));
        assert!(!valid_user("123456789012345678901"));
        assert!(!valid_user("1234567890123456x"));
        let good = json!({"user": {"id": "12345678901234567", "avatar": hash}});
        assert_eq!(avatar_of(&good, "12345678901234567"), hash);
        assert_eq!(avatar_of(&good, "1234"), "");
        let bad = json!({"user": {"id": "12345678901234567", "avatar": "https://x/y"}});
        assert_eq!(avatar_of(&bad, "12345678901234567"), "");
    }

    #[test]
    fn a_new_picture_has_a_new_id() {
        let a = picture_id(
            "salt",
            "12345678901234567",
            "0123456789abcdef0123456789abcdef",
        );
        let b = picture_id(
            "salt",
            "12345678901234567",
            "fedcba9876543210fedcba9876543210",
        );
        assert_eq!(a.len(), 16);
        assert_ne!(a, b);
        assert_ne!(a, wire_id("salt", "12345678901234567"));
    }

    #[test]
    fn names_are_cut_and_have_no_control_characters() {
        let long = format!("A\u{7}{}", "b".repeat(40));
        assert_eq!(clean_name(&long).chars().count(), MAX_NAME);
        assert!(!clean_name(&long).contains('\u{7}'));
    }

    #[test]
    fn people_keep_the_order_they_joined_and_talking_does_not_move_them() {
        let mut voice = Voice {
            me: Some("1".into()),
            ..Voice::default()
        };
        voice.enter(Here::default(), &[state("1", "Me"), state("2", "Sam")]);
        assert_eq!(
            voice.apply("SPEAKING_START", &json!({"user_id": "2"})),
            Change::Changed
        );
        assert_eq!(voice.people[1].key, "2");
        assert!(voice.people[1].talks);
        assert!(voice.people[0].me);
        assert_eq!(
            voice.apply("VOICE_STATE_UPDATE", &state("2", "Sam")),
            Change::None
        );
        assert_eq!(voice.people[1].key, "2");
    }

    #[test]
    fn at_most_fifty_people_are_shown() {
        let mut voice = Voice::default();
        let many: Vec<Value> = (0..60).map(|n| state(&n.to_string(), "x")).collect();
        voice.enter(Here::default(), &many);
        assert_eq!(voice.people.len(), MAX_PEOPLE);
    }

    #[test]
    fn leaving_and_deleting_people() {
        let mut voice = Voice::default();
        voice.enter(Here::default(), &[state("2", "Sam")]);
        assert_eq!(
            voice.apply("VOICE_STATE_DELETE", &json!({"user": {"id": "2"}})),
            Change::Changed
        );
        assert!(voice.people.is_empty());
        assert_eq!(
            voice.apply("VOICE_CHANNEL_SELECT", &json!({"channel_id": null})),
            Change::Left
        );
        assert_eq!(
            voice.apply("VOICE_CHANNEL_SELECT", &json!({"channel_id": "9"})),
            Change::Joined("9".into())
        );
    }

    #[test]
    fn settings_update_sets_mute_and_deafen() {
        let mut voice = Voice::default();
        assert_eq!(
            voice.apply(
                "VOICE_SETTINGS_UPDATE",
                &json!({"mute": true, "deaf": false})
            ),
            Change::Changed
        );
        assert!(voice.muted);
        assert_eq!(
            voice.apply(
                "VOICE_SETTINGS_UPDATE",
                &json!({"mute": true, "deaf": false})
            ),
            Change::None
        );
    }

    #[test]
    fn channels_order_buttons_then_last_used_then_the_rest() {
        let row = |id: &str, server: &str| Row {
            id: id.into(),
            name: format!("ch{id}"),
            server: server.into(),
            inside: 0,
        };
        let rows = vec![row("1", "A"), row("2", "B"), row("3", "A"), row("4", "C")];
        let ids: Vec<String> = ordered(rows, &["4".into()], &["3".into()])
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(ids, vec!["4", "3", "1", "2"]);
    }

    #[test]
    fn the_kept_list_is_cut_to_two_thousand() {
        let rows: Vec<Row> = (0..2100)
            .map(|n| Row {
                id: n.to_string(),
                name: String::new(),
                server: String::new(),
                inside: 0,
            })
            .collect();
        assert_eq!(ordered(rows, &[], &[]).len(), MAX_CHANNELS);
    }

    #[test]
    fn last_used_is_most_recent_first_without_repeats() {
        let mut last = vec!["a".to_string(), "b".to_string()];
        remember(&mut last, "b");
        assert_eq!(last, vec!["b", "a"]);
    }

    #[test]
    fn a_person_has_the_volume_discord_gives_and_hushed_only_from_its_mute() {
        let mut voice = Voice::default();
        voice.enter(Here::default(), &[]);
        let sam = json!({"user": {"id": "12345678901234567"}, "nick": "Sam", "volume": 150.0, "mute": true,
            "voice_state": {"self_mute": false, "mute": false}});
        assert_eq!(voice.apply("VOICE_STATE_CREATE", &sam), Change::Changed);
        let person = &voice.people[0];
        assert_eq!(
            (person.volume, person.hushed, person.muted),
            (150, true, false)
        );
        let plain = json!({"user": {"id": "22345678901234567"}, "nick": "Ann", "voice_state": {"self_mute": true}});
        voice.apply("VOICE_STATE_CREATE", &plain);
        let ann = &voice.people[1];
        assert_eq!((ann.volume, ann.hushed, ann.muted), (100, false, true));
    }

    #[test]
    fn sound_settings_keep_what_is_missing_and_clamp_what_is_out_of_range() {
        let mut voice = Voice::default();
        assert_eq!(
            voice.apply("VOICE_SETTINGS_UPDATE", &json!({"mute": false})),
            Change::None
        );
        assert_eq!(
            voice.sound, None,
            "no sound settings in the message: none known"
        );
        let full = json!({"input": {"volume": 250.0, "device_id": "mic-1", "available_devices": [
            {"id": "default", "name": "Default"}, {"id": "mic-1", "name": "Mic"}]},
            "output": {"volume": 49.6, "device_id": "out-1", "available_devices": [{"id": "out-1", "name": "Speakers"}]},
            "mode": {"type": "PUSH_TO_TALK"}});
        assert_eq!(voice.apply("VOICE_SETTINGS_UPDATE", &full), Change::Changed);
        let sound = voice.sound.clone().expect("known");
        assert_eq!((sound.mic_level, sound.sound_level), (100, 50));
        assert!(sound.push_to_talk);
        assert_eq!(
            (sound.mic_device.as_str(), sound.sound_device.as_str()),
            ("mic-1", "out-1")
        );
        assert_eq!(sound.mic_devices.len(), 2);
        let later = json!({"input": {"volume": 12.4}, "mode": {"type": "VOICE_ACTIVITY"}});
        assert_eq!(
            voice.apply("VOICE_SETTINGS_UPDATE", &later),
            Change::Changed
        );
        let sound = voice.sound.expect("known");
        assert_eq!(
            (sound.mic_level, sound.sound_level),
            (12, 50),
            "a missing field keeps its value"
        );
        assert!(!sound.push_to_talk && sound.mic_device == "mic-1");
    }

    #[test]
    fn devices_are_cut_and_cleaned_and_at_most_thirty_two() {
        let many: Vec<Value> = (0..40)
            .map(|n| json!({"id": format!("d{n}"), "name": format!("Device\u{7}{n} {}", "x".repeat(40))}))
            .chain([json!({"id": "blank", "name": "  "}), json!({"name": "no id"})])
            .collect();
        let devices = devices_of(&Value::Array(many));
        assert_eq!(devices.len(), MAX_DEVICES);
        assert!(devices[0].name.starts_with("Device0 "));
        assert!(
            devices
                .iter()
                .all(|d| d.name.chars().count() <= MAX_NAME && !d.name.contains('\u{7}'))
        );
    }

    #[test]
    fn the_asks_are_the_exact_commands_with_only_the_fields_given() {
        assert_eq!(
            sound_asks(Some(62), None, None),
            vec![(
                "mic".into(),
                "SET_VOICE_SETTINGS",
                json!({"input": {"volume": 62}})
            )]
        );
        assert_eq!(
            sound_asks(Some(500), Some(120), Some(true)),
            vec![
                (
                    "mic".into(),
                    "SET_VOICE_SETTINGS",
                    json!({"input": {"volume": 100}})
                ),
                (
                    "sound".into(),
                    "SET_VOICE_SETTINGS",
                    json!({"output": {"volume": 120}})
                ),
                (
                    "push".into(),
                    "SET_VOICE_SETTINGS",
                    json!({"mode": {"type": "PUSH_TO_TALK"}})
                ),
            ]
        );
        assert_eq!(
            sound_asks(None, None, Some(false))[0].2,
            json!({"mode": {"type": "VOICE_ACTIVITY"}})
        );
        assert_eq!(
            person_asks("12345678901234567", Some(900), Some(true)),
            vec![
                (
                    "volume/12345678901234567".into(),
                    "SET_USER_VOICE_SETTINGS",
                    json!({"user_id": "12345678901234567", "volume": 200})
                ),
                (
                    "hush/12345678901234567".into(),
                    "SET_USER_VOICE_SETTINGS",
                    json!({"user_id": "12345678901234567", "mute": true})
                ),
            ]
        );
        assert!(person_asks("1", None, None).is_empty());
    }
}
