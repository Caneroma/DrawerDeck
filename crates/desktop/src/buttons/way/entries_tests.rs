//! The answers gathered behind fewer cards still make, byte for byte, the entries of the buttons
//! file that they made before, and no old name or word of the search is lost. The expected entries
//! and words were written down from the code before the pages were gathered.

use super::app_pick::{self, Row};
use super::connection::{self, Card, Connection, Leads, Sub};
use super::find::{self, Lead, Scope};
use super::reach::Reach;
use super::results;
use super::search::Search;
use super::sheet::Step;
use super::sound;
use super::{Page, Way, limit_pick, pc, use_page};
use crate::buttons::overlay::Search as Field;
use crate::macros::model::MacroForm;
use deck_host::apps::Does;
use deck_host::levels::Offers;
use deck_host::levels::few::Offered;
use deck_host::macros::info::Period;
use deck_host::macros::{KeysTo, MacroRegistry, MacroService, MacroStore};

fn way() -> Way {
    Way::open(Field::default(), Search::with_folders(Vec::new()))
}

fn everything() -> Reach {
    Reach {
        keys: true,
        mic: true,
        levels: Offers {
            pc: true,
            mic: true,
            program: true,
            light: true,
            keys: false,
            few: true,
        },
    }
}

/// The entry the store writes for `form` in an empty file.
fn entry(form: &MacroForm) -> String {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("macros.toml");
    std::fs::write(&path, "").expect("written");
    let registry = MacroRegistry::from_toml("").expect("no buttons");
    let service = MacroService::new(registry, Default::default());
    let store = MacroStore::new(path.clone(), service);
    let mut form = crate::buttons::edit_save::stored_form(form);
    form.group = "One".into();
    crate::macros::ops::save(&store, &form, &[]).expect("saved");
    let text = std::fs::read_to_string(path).expect("read");
    text[text.find("[[macros]]").expect("an entry")..]
        .trim_end()
        .to_string()
        + "\n"
}

fn taken(step: Step) -> MacroForm {
    match step {
        Step::Take(_, form) => *form,
        other => panic!("not a button: {other:?}"),
    }
}

/// A press on the card `title` of a page of "Sound and mic".
fn sound_card(page: &Page, title: &str) -> (Step, Way) {
    let mut way = way();
    let answer = sound::cards(page, everything(), None, None)
        .into_iter()
        .find(|spec| spec.title == title)
        .unwrap_or_else(|| panic!("{title} is not on {page:?}"))
        .answer;
    let step = sound::press(&answer, &mut way);
    (step, way)
}

fn sound_form(page: &Page, title: &str) -> MacroForm {
    taken(sound_card(page, title).0)
}

/// The level page behind a card, and a way of using it.
fn used(step: Step, how: super::level::How) -> MacroForm {
    let Step::Forward(Page::Use(pick)) = step else {
        panic!("not the use of a level: {step:?}");
    };
    taken(use_page::take(&mut way(), &pick, how))
}

fn program_page() -> Page {
    let program = deck_host::programs::Program {
        name: "Paint".into(),
        command: "paint".into(),
        ..Default::default()
    };
    Page::Speaker(Some(super::level::program_pick(&program)))
}

fn row(id: &str) -> Row {
    Row {
        id: id.into(),
        name: id.rsplit('/').next().unwrap_or(id).into(),
        line: String::new(),
    }
}

/// Every card of the pages of the connections that does something: the pages of OBS, Discord and
/// Steam, the pages behind their cards, and Docker's one list (its two kinds).
fn reachable() -> Vec<Does> {
    let mut list = vec![Does::Project, Does::Container];
    let pages = [Connection::Obs, Connection::Discord, Connection::Steam]
        .into_iter()
        .flat_map(Connection::entries)
        .chain(Sub::ALL.into_iter().flat_map(Sub::entries));
    for entry in pages {
        if let Leads::Card(Card::App(does)) = entry.leads {
            list.push(does);
        }
    }
    list
}

/// A press on the card of `does`, and, where it lists what to act on, the rows `ids` chosen.
fn app(does: Does, ids: &[&str]) -> MacroForm {
    assert!(reachable().contains(&does), "{does:?} is on no page");
    let mut way = way();
    match app_pick::take(&mut way, does) {
        Step::Forward(Page::App(listed)) => {
            way.apps.open(listed, false);
            way.apps.chosen = ids.iter().map(|id| row(id)).collect();
            app_pick::button_of(listed, &way.apps).expect("a button")
        }
        step => taken(step),
    }
}

/// The answer of the pages that makes what the entry `name` made before.
fn made(name: &str) -> MacroForm {
    use super::level::How;
    let speaker = Page::Speaker(None);
    let surf = || {
        Some(KeysTo {
            command: "surf".into(),
            args: Vec::new(),
        })
    };
    let pc_card = |title: &str| {
        let thing = pc::cards(everything().levels)
            .into_iter()
            .find(|thing| thing.title == title)
            .unwrap_or_else(|| panic!("{title} is not on the page of the PC"));
        super::what::take(&results::thing_found(thing))
    };
    let limit = |provider: &str, one: bool, period: Period| {
        let provider = results::PROVIDERS
            .iter()
            .position(|(id, ..)| *id == provider)
            .expect("a provider");
        let pick = limit_pick::Pick {
            provider,
            one,
            period,
        };
        pick.made().1
    };
    if let Some(rest) = name.strip_prefix("number ") {
        let (provider, period) = rest.split_once(' ').expect("a window");
        let period = match period {
            "FiveHours" => Period::FiveHours,
            "Week" => Period::Week,
            _ => Period::Month,
        };
        return limit(provider, true, period);
    }
    if let Some(provider) = name.strip_prefix("limits ") {
        return limit(provider, false, Period::FiveHours);
    }
    match name {
        "Mute my mic" => sound_form(&Page::Mic, "Mute and open"),
        "Hold to talk" => sound_form(&Page::Mic, "Hold to talk"),
        "Hold to mute" => sound_form(&Page::Mic, "Hold to mute"),
        "Mute my mic one program" | "Hold to talk one program" => {
            let title = if name.starts_with("Mute") {
                "Mute and open"
            } else {
                "Hold to talk"
            };
            let mut form = sound_form(&Page::Mic, title);
            form.of = surf();
            form
        }
        "mic wheel" => used(sound_card(&Page::Mic, "How loud it is").0, How::Wheel),
        "mic slider" => used(sound_card(&Page::Mic, "How loud it is").0, How::Slider),
        "Mute the sound" => sound_form(&speaker, "Mute and open"),
        "PC wheel" => sound_form(&speaker, "A wheel"),
        "PC slider" => sound_form(&speaker, "A slider"),
        "Louder" => sound_form(&speaker, "Two buttons"),
        "Quieter" => {
            let (_, way) = sound_card(&speaker, "Two buttons");
            way.also.expect("the second button").form
        }
        "program wheel" => sound_form(&program_page(), "A wheel"),
        "program slider" => sound_form(&program_page(), "A slider"),
        "light wheel" => used(pc_card("Brightness of the screen"), How::Wheel),
        "light slider" => used(pc_card("Brightness of the screen"), How::Slider),
        "few" => {
            let out = |name: &str| Offered {
                name: name.into(),
                label: name.into(),
                there: true,
                port: None,
                icon: ":speaker-high".into(),
                long: String::new(),
            };
            results::few_form(super::few_pick::first(&[out("speakers"), out("headset")]))
        }
        "Music on your deck" => sound_form(&Page::Media, "The player"),
        "Play and pause" | "Next song" | "Previous song" => sound_form(&Page::Media, name),
        "Lock it" | "Put it to sleep" | "Take a screenshot" => taken(pc_card(name)),
        "timer" => taken(pc_card("Timer")),
        "app Record" => app(Does::Record, &[]),
        "app Live" => app(Does::Live, &[]),
        "app Replay" => app(Does::Replay, &[]),
        "app Mute" => app(Does::Mute, &[]),
        "app Deafen" => app(Does::Deafen, &[]),
        "app Leave" => app(Does::Leave, &[]),
        "app Voice" => app(Does::Voice, &[]),
        "app MicLevel" => app(Does::MicLevel, &[]),
        "app SoundLevel" => app(Does::SoundLevel, &[]),
        "app PushToTalk" => app(Does::PushToTalk, &[]),
        "app Join" => app(Does::Join, &["2001"]),
        "app MicDevice" => app(Does::MicDevice, &["Headset", "Default"]),
        "app SoundDevice" => app(Does::SoundDevice, &["Speakers", "Headphones"]),
        "app Scenes" => app(Does::Scenes, &["Game", "Break"]),
        "app Source" => app(Does::Source, &["Game/Overlay"]),
        "app camera" => app(Does::Source, &["Game/Camera"]),
        "app Sound" => app(Does::Sound, &["Mic in OBS"]),
        "app SourceMute" => app(Does::SourceMute, &["Mic in OBS"]),
        "app Container" => app(Does::Container, &["web-shop-db"]),
        "app Project" => app(Does::Project, &["web-shop"]),
        _ => panic!("no answer makes {name}"),
    }
}

#[test]
fn each_answer_writes_the_entry_it_wrote_before() {
    for (name, expected) in TODAY {
        assert_eq!(entry(&made(name)), expected, "{name}");
    }
}

#[test]
fn every_thing_and_card_is_found_by_its_old_title_and_keeps_its_words() {
    connection::answer_for_this_test(Connection::ALL.to_vec());
    let titles = |query: &str| -> Vec<String> {
        find::find_counted(query, &[], &[], Scope::Everything, everything())
            .0
            .into_iter()
            .map(|found| found.title)
            .collect()
    };
    for (title, words) in THINGS_BEFORE {
        let thing = results::thing(title);
        for word in words.split(' ') {
            assert!(
                thing.words.split(' ').any(|has| has == word),
                "{title}: {word}"
            );
        }
        assert!(titles(title).iter().any(|found| found == title), "{title}");
    }
    for (title, words) in CARDS_BEFORE {
        let card = Connection::ALL
            .into_iter()
            .flat_map(Connection::cards)
            .filter_map(app_pick::look_of_card)
            .find(|card| card.title == title)
            .unwrap_or_else(|| panic!("no card {title}"));
        assert_eq!(card.words, words, "{title}");
        assert!(
            titles(title).iter().any(|found| found.ends_with(title)),
            "{title}: {:?}",
            titles(title)
        );
    }
}

/// The words of the paper's examples, each straight to its answer.
#[test]
fn the_old_words_lead_straight_to_their_answer() {
    connection::answer_for_this_test(Connection::ALL.to_vec());
    let lead = |query: &str, title: &str| -> Lead {
        find::find_counted(query, &[], &[], Scope::Everything, everything())
            .0
            .into_iter()
            .find(|found| found.title == title)
            .unwrap_or_else(|| panic!("{query} does not find {title}"))
            .lead
    };
    assert_eq!(
        lead("camera", "OBS: Show or hide the camera"),
        Lead::Page(Page::Camera)
    );
    assert!(matches!(
        lead("leave channel", "Discord: Leave"),
        Lead::Form(_)
    ));
    assert_eq!(
        lead("input device", "Discord: Input Device"),
        Lead::Page(Page::App(Does::MicDevice))
    );
    assert_eq!(
        lead("run a script", "Run a script"),
        Lead::Page(Page::Script)
    );
    assert!(matches!(lead("one key", "Next song"), Lead::Form(_)));
    assert!(matches!(lead("quieter", "Quieter"), Lead::Form(_)));
    assert_eq!(
        lead("ai limit", "AI limit"),
        Lead::Page(Page::Limits { one: true })
    );
    assert_eq!(
        lead("usage", "AI limits"),
        Lead::Page(Page::Limits { one: false })
    );
    assert!(matches!(lead("music", "Music on your deck"), Lead::Form(_)));
}

/// Today's entries, written down from the code before the pages were gathered.
const TODAY: [(&str, &str); 58] = [
    (
        "Mute my mic",
        r##"[[macros]]
id = "mic"
label = "Mic"
group = "One"
icon = ":microphone"
color = "#4FD69A"
kind = "mic"
"##,
    ),
    (
        "Mute the sound",
        r##"[[macros]]
id = "sound"
label = "Sound"
group = "One"
icon = ":speaker-high"
color = "#74A8FF"
kind = "sound"
"##,
    ),
    (
        "Hold to talk",
        r##"[[macros]]
id = "hold-to-talk"
label = "Hold to talk"
group = "One"
icon = ":microphone-slash"
color = "#D5DDEE"
kind = "talk"
"##,
    ),
    (
        "Play and pause",
        r##"[[macros]]
id = "play-and-pause"
label = "Play and pause"
group = "One"
icon = ":play"
color = "#52CDEB"
kind = "hotkey"
keys = ["play_pause"]
"##,
    ),
    (
        "Next song",
        r##"[[macros]]
id = "next-song"
label = "Next song"
group = "One"
icon = ":skip-forward"
color = "#52CDEB"
kind = "hotkey"
keys = ["next_track"]
"##,
    ),
    (
        "Previous song",
        r##"[[macros]]
id = "previous-song"
label = "Previous song"
group = "One"
icon = ":skip-back"
color = "#52CDEB"
kind = "hotkey"
keys = ["prev_track"]
"##,
    ),
    (
        "Louder",
        r##"[[macros]]
id = "louder"
label = "Louder"
group = "One"
icon = ":speaker-high"
color = "#52CDEB"
kind = "hotkey"
keys = ["volume_up"]
"##,
    ),
    (
        "Quieter",
        r##"[[macros]]
id = "quieter"
label = "Quieter"
group = "One"
icon = ":speaker-high"
color = "#52CDEB"
kind = "hotkey"
keys = ["volume_down"]
"##,
    ),
    (
        "Lock it",
        r##"[[macros]]
id = "lock"
label = "Lock"
group = "One"
icon = ":lock-simple"
color = "#D5DDEE"
kind = "lock"
"##,
    ),
    (
        "Put it to sleep",
        r##"[[macros]]
id = "sleep"
label = "Sleep"
group = "One"
icon = ":moon"
color = "#AC93FF"
confirm = true
kind = "sleep"
"##,
    ),
    (
        "Take a screenshot",
        r##"[[macros]]
id = "screenshot"
label = "Screenshot"
group = "One"
icon = ":monitor-play"
color = "#52CDEB"
kind = "hotkey"
keys = ["print_screen"]
"##,
    ),
    (
        "Music on your deck",
        r##"[[macros]]
id = "music-player"
label = "Music player"
group = "One"
kind = "music"
"##,
    ),
    (
        "Hold to mute",
        r##"[[macros]]
id = "hold-to-mute"
label = "Hold to mute"
group = "One"
icon = ":microphone"
color = "#4FD69A"
kind = "talk"
while_held = "muted"
"##,
    ),
    (
        "Mute my mic one program",
        r##"[[macros]]
id = "mic"
label = "Mic"
group = "One"
icon = ":microphone"
color = "#4FD69A"
kind = "mic"

[macros.of]
command = "surf"
"##,
    ),
    (
        "Hold to talk one program",
        r##"[[macros]]
id = "hold-to-talk"
label = "Hold to talk"
group = "One"
icon = ":microphone-slash"
color = "#D5DDEE"
kind = "talk"

[macros.of]
command = "surf"
"##,
    ),
    (
        "PC wheel",
        r##"[[macros]]
id = "volume"
label = "Volume"
group = "One"
icon = ":speaker-high"
color = "#52CDEB"
kind = "level"

[macros.level]
of = "pc"
how = "wheel"
"##,
    ),
    (
        "PC slider",
        r##"[[macros]]
id = "volume"
label = "Volume"
group = "One"
icon = ":speaker-high"
color = "#52CDEB"
kind = "level"

[macros.level]
of = "pc"
how = "slider"
"##,
    ),
    (
        "mic wheel",
        r##"[[macros]]
id = "mic-level"
label = "Mic level"
group = "One"
icon = ":microphone"
color = "#4FD69A"
kind = "level"

[macros.level]
of = "mic"
how = "wheel"
"##,
    ),
    (
        "mic slider",
        r##"[[macros]]
id = "mic-level"
label = "Mic level"
group = "One"
icon = ":microphone"
color = "#4FD69A"
kind = "level"

[macros.level]
of = "mic"
how = "slider"
"##,
    ),
    (
        "light wheel",
        r##"[[macros]]
id = "brightness"
label = "Brightness"
group = "One"
icon = ":lightbulb"
color = "#FFBE55"
kind = "level"

[macros.level]
of = "light"
how = "wheel"
"##,
    ),
    (
        "light slider",
        r##"[[macros]]
id = "brightness"
label = "Brightness"
group = "One"
icon = ":lightbulb"
color = "#FFBE55"
kind = "level"

[macros.level]
of = "light"
how = "slider"
"##,
    ),
    (
        "program wheel",
        r##"[[macros]]
id = "paint"
label = "Paint"
group = "One"
icon = ":app-window"
color = "#52CDEB"
kind = "level"

[macros.level]
of = "program"
how = "wheel"
command = "paint"
"##,
    ),
    (
        "program slider",
        r##"[[macros]]
id = "paint"
label = "Paint"
group = "One"
icon = ":app-window"
color = "#52CDEB"
kind = "level"

[macros.level]
of = "program"
how = "slider"
command = "paint"
"##,
    ),
    (
        "few",
        r##"[[macros]]
id = "sound-goes-to"
label = "Sound goes to"
group = "One"
icon = ":headphones"
color = "#74A8FF"
kind = "few"

[macros.few]
outputs = [{ icon = ":speaker-high", label = "speakers", name = "speakers" }, { icon = ":speaker-high", label = "headset", name = "headset" }]
"##,
    ),
    (
        "limits claude",
        r##"[[macros]]
id = "claude-limits"
label = "Claude limits"
group = "One"
kind = "limits"
limits = "claude"
"##,
    ),
    (
        "limits opencode",
        r##"[[macros]]
id = "opencode-go-limits"
label = "OpenCode Go limits"
group = "One"
kind = "limits"
limits = "opencode"
"##,
    ),
    (
        "limits codex",
        r##"[[macros]]
id = "codex-limits"
label = "Codex limits"
group = "One"
kind = "limits"
limits = "codex"
"##,
    ),
    (
        "limits antigravity",
        r##"[[macros]]
id = "antigravity-limits"
label = "Antigravity limits"
group = "One"
kind = "limits"
limits = "antigravity"
"##,
    ),
    (
        "number claude FiveHours",
        r##"[[macros]]
id = "claude-limit"
label = "Claude limit"
group = "One"
icon = ":sparkle"
color = "#74A8FF"
kind = "info"

[macros.info]
shows = "limit"
provider = "claude"
period = "five_hours"
"##,
    ),
    (
        "number claude Week",
        r##"[[macros]]
id = "claude-limit"
label = "Claude limit"
group = "One"
icon = ":sparkle"
color = "#74A8FF"
kind = "info"

[macros.info]
shows = "limit"
provider = "claude"
period = "week"
"##,
    ),
    (
        "number opencode FiveHours",
        r##"[[macros]]
id = "opencode-go-limit"
label = "OpenCode Go limit"
group = "One"
icon = ":sparkle"
color = "#74A8FF"
kind = "info"

[macros.info]
shows = "limit"
provider = "opencode"
period = "five_hours"
"##,
    ),
    (
        "number opencode Week",
        r##"[[macros]]
id = "opencode-go-limit"
label = "OpenCode Go limit"
group = "One"
icon = ":sparkle"
color = "#74A8FF"
kind = "info"

[macros.info]
shows = "limit"
provider = "opencode"
period = "week"
"##,
    ),
    (
        "number opencode Month",
        r##"[[macros]]
id = "opencode-go-limit"
label = "OpenCode Go limit"
group = "One"
icon = ":sparkle"
color = "#74A8FF"
kind = "info"

[macros.info]
shows = "limit"
provider = "opencode"
period = "month"
"##,
    ),
    (
        "number codex FiveHours",
        r##"[[macros]]
id = "codex-limit"
label = "Codex limit"
group = "One"
icon = ":sparkle"
color = "#74A8FF"
kind = "info"

[macros.info]
shows = "limit"
provider = "codex"
period = "five_hours"
"##,
    ),
    (
        "number codex Week",
        r##"[[macros]]
id = "codex-limit"
label = "Codex limit"
group = "One"
icon = ":sparkle"
color = "#74A8FF"
kind = "info"

[macros.info]
shows = "limit"
provider = "codex"
period = "week"
"##,
    ),
    (
        "number antigravity FiveHours",
        r##"[[macros]]
id = "antigravity-limit"
label = "Antigravity limit"
group = "One"
icon = ":sparkle"
color = "#74A8FF"
kind = "info"

[macros.info]
shows = "limit"
provider = "antigravity"
period = "five_hours"
"##,
    ),
    (
        "number antigravity Week",
        r##"[[macros]]
id = "antigravity-limit"
label = "Antigravity limit"
group = "One"
icon = ":sparkle"
color = "#74A8FF"
kind = "info"

[macros.info]
shows = "limit"
provider = "antigravity"
period = "week"
"##,
    ),
    (
        "timer",
        r##"[[macros]]
id = "timer"
label = "Timer"
group = "One"
color = "#AC93FF"
kind = "timer"
"##,
    ),
    (
        "app Record",
        r##"[[macros]]
id = "record"
label = "Record"
group = "One"
icon = ":record"
color = "#FF7A66"
kind = "app"
app = "obs"
does = "record"
"##,
    ),
    (
        "app Live",
        r##"[[macros]]
id = "go-live"
label = "Go live"
group = "One"
icon = ":broadcast"
color = "#FF7A66"
kind = "app"
app = "obs"
does = "live"
"##,
    ),
    (
        "app Replay",
        r##"[[macros]]
id = "save-the-last-minute"
label = "Save the last minute"
group = "One"
icon = ":clock-counter-clockwise"
color = "#AC93FF"
kind = "app"
app = "obs"
does = "replay"
"##,
    ),
    (
        "app Mute",
        r##"[[macros]]
id = "mute"
label = "Mute"
group = "One"
icon = ":microphone"
color = "#4FD69A"
kind = "app"
app = "discord"
does = "mute"
"##,
    ),
    (
        "app Deafen",
        r##"[[macros]]
id = "deafen"
label = "Deafen"
group = "One"
icon = ":headphones"
color = "#4FD69A"
kind = "app"
app = "discord"
does = "deafen"
"##,
    ),
    (
        "app Leave",
        r##"[[macros]]
id = "leave"
label = "Leave"
group = "One"
icon = ":phone-disconnect"
color = "#FF7A66"
kind = "app"
app = "discord"
does = "leave"
"##,
    ),
    (
        "app Voice",
        r##"[[macros]]
id = "voice"
label = "Voice"
group = "One"
icon = ":discord-logo"
color = "#AC93FF"
kind = "app"
app = "discord"
does = "voice"
"##,
    ),
    (
        "app MicLevel",
        r##"[[macros]]
id = "input-volume"
label = "Input Volume"
group = "One"
icon = ":microphone"
color = "#D5DDEE"
kind = "app"
app = "discord"
does = "mic_level"
"##,
    ),
    (
        "app SoundLevel",
        r##"[[macros]]
id = "output-volume"
label = "Output Volume"
group = "One"
icon = ":speaker-high"
color = "#52CDEB"
kind = "app"
app = "discord"
does = "sound_level"
"##,
    ),
    (
        "app PushToTalk",
        r##"[[macros]]
id = "push-to-talk"
label = "Push to Talk"
group = "One"
icon = ":hand-palm"
color = "#4FD69A"
kind = "app"
app = "discord"
does = "push_to_talk"
"##,
    ),
    (
        "app Join",
        r##"[[macros]]
id = "2001"
label = "2001"
group = "One"
icon = ":arrow-right"
color = "#74A8FF"
kind = "app"
app = "discord"
does = "join"
target = "2001"
"##,
    ),
    (
        "app MicDevice",
        r##"[[macros]]
id = "input-device"
label = "Input Device"
group = "One"
icon = ":arrow-clockwise"
color = "#74A8FF"
kind = "app"
app = "discord"
does = "mic_device"
target = "Headset"
targets = ["Headset", "Default"]
"##,
    ),
    (
        "app SoundDevice",
        r##"[[macros]]
id = "output-device"
label = "Output Device"
group = "One"
icon = ":headphones"
color = "#D5DDEE"
kind = "app"
app = "discord"
does = "sound_device"
target = "Speakers"
targets = ["Speakers", "Headphones"]
"##,
    ),
    (
        "app Scenes",
        r##"[[macros]]
id = "switch-the-scene"
label = "Switch the scene"
group = "One"
icon = ":squares-four"
color = "#74A8FF"
kind = "app"
app = "obs"
does = "scenes"
target = "Game"
targets = ["Game", "Break"]
"##,
    ),
    (
        "app Source",
        r##"[[macros]]
id = "overlay"
label = "Overlay"
group = "One"
icon = ":app-window"
color = "#74A8FF"
kind = "app"
app = "obs"
does = "source"
target = "Game/Overlay"
"##,
    ),
    (
        "app Sound",
        r##"[[macros]]
id = "mic-in-obs"
label = "Mic in OBS"
group = "One"
icon = ":speaker-high"
color = "#52CDEB"
kind = "app"
app = "obs"
does = "sound"
target = "Mic in OBS"
"##,
    ),
    (
        "app SourceMute",
        r##"[[macros]]
id = "mic-in-obs"
label = "Mic in OBS"
group = "One"
icon = ":microphone"
color = "#4FD69A"
kind = "app"
app = "obs"
does = "source_mute"
target = "Mic in OBS"
"##,
    ),
    (
        "app Container",
        r##"[[macros]]
id = "web-shop-db"
label = "web-shop-db"
group = "One"
icon = ":cube"
color = "#52CDEB"
kind = "app"
app = "docker"
does = "container"
target = "web-shop-db"
"##,
    ),
    (
        "app Project",
        r##"[[macros]]
id = "web-shop"
label = "web-shop"
group = "One"
icon = ":folder-open"
color = "#74A8FF"
kind = "app"
app = "docker"
does = "project"
target = "web-shop"
"##,
    ),
    (
        "app camera",
        r##"[[macros]]
id = "camera"
label = "Camera"
group = "One"
icon = ":video-camera"
color = "#52CDEB"
kind = "app"
app = "obs"
does = "source"
target = "Game/Camera"
"##,
    ),
];

/// Today's things of the search: their titles and words, as they were before the pages were
/// gathered.
const THINGS_BEFORE: [(&str, &str); 26] = [
    (
        "Mute my mic",
        "microphone mute quiet voice one program only call game",
    ),
    ("Mute the sound", "speaker mute silent quiet audio"),
    (
        "Several steps",
        "steps several routine one after another list",
    ),
    (
        "Hold to talk",
        "hold to talk push to talk talk mute while cough",
    ),
    ("Play and pause", "music song video stop"),
    ("Next song", "music skip forward"),
    ("Previous song", "music back"),
    ("Louder", "volume up sound"),
    ("Quieter", "volume down sound"),
    ("Lock it", "lock screen away password"),
    ("Put it to sleep", "sleep standby night"),
    ("Take a screenshot", "print screen picture capture"),
    (
        "Volume of the PC",
        "volume loud louder quiet quieter sound wheel knob slider",
    ),
    (
        "Volume of one program",
        "volume mixer game music chat wheel slider",
    ),
    ("How loud my mic is", "microphone level gain volume"),
    (
        "Brightness of the screen",
        "screen light dim bright brighter darker monitor",
    ),
    (
        "Speakers or headset",
        "speakers headset headphones output device switch",
    ),
    ("Music on your deck", "music song cover player video stop"),
    (
        "AI limits",
        "limit usage claude tokens opencode codex antigravity",
    ),
    ("Timer", "timer tea alarm countdown minutes"),
    (
        "Show something",
        "info show something number text value always up to date",
    ),
    ("Disk", "disk space storage full drive hard"),
    (
        "AI limit",
        "ai limit claude tokens used opencode codex antigravity",
    ),
    ("Days until", "days until countdown date birthday"),
    ("Time in a city", "time city world zone tokyo"),
    ("Your own script", "own output last line printed"),
];

/// The cards of OBS, Docker, Steam and Discord, the camera's first.
const CARDS_BEFORE: [(&str, &str); 21] = [
    ("Show or hide the camera", "camera webcam show hide"),
    ("Switch the scene", "scene scenes switch"),
    ("Start or stop recording", "record recording rec"),
    ("Go live or stop", "go live stream broadcast"),
    ("Mute a source", "mute mic source silent"),
    (
        "Change the volume of a source",
        "volume sound level wheel mic",
    ),
    ("Save the last minute", "replay save minute clip"),
    ("Show or hide a source", "source show hide"),
    ("A container", "container docker start stop"),
    ("A whole project", "project compose all"),
    ("A game", "game play steam"),
    ("Voice", "voice channel discord who speaks people"),
    (
        "Input Volume",
        "mic level volume wheel discord microphone input",
    ),
    (
        "Output Volume",
        "sound level volume wheel discord speakers output",
    ),
    ("Input Device", "mic device microphone input choose discord"),
    (
        "Output Device",
        "sound output device speakers headphones headset choose discord",
    ),
    ("Push to Talk", "push to talk voice activity discord"),
    ("Mute", "mute mic discord microphone"),
    ("Deafen", "deafen sound headphones discord mute"),
    ("Join", "join channel discord voice"),
    ("Leave", "leave hang up channel discord"),
];
