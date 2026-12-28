//! "What should the tile show?": the page of the info tile. Eight ready-made cards
//! (three to a row where the window has the room), and under the chosen one what
//! it asks: which disk, which AI limit and its time, the date, the city, the
//! script and how often it runs, and the warning. "Add to my deck" is dimmed with
//! the reason while something is missing; a press makes the tile, which is then
//! named on its own page. Nothing is stored here, and nothing is read from the
//! disks or the services here: the lists come from `set_disks` and `set_links`,
//! which the window keeps up to date.

use std::sync::{Mutex, MutexGuard, PoisonError};

use deck_host::macros::info::{InfoSpec, Period, Shows, parse_date};
use deck_host::macros::script::Interpreter;
use eframe::egui::{self, Id, Rect, Ui, pos2, vec2};

use super::Way;
use super::cities::{self, City};
use super::connection;
use super::last;
use super::parts::{self, Card, Label, row, scrolled};
use super::results;
use super::sheet::Find;
use super::sheet::Step;
use crate::buttons::choices::Choice;
use crate::buttons::edit_model::{interpreter_name, looks_like};
use crate::buttons::edit_parts::place;
use crate::buttons::edit_script;
use crate::look::chooser;
use crate::look::colors::{SOFT, TEXT};
use crate::look::field;
use crate::look::fonts;
use crate::look::key;
use crate::look::list;
use crate::look::switch;
use crate::macros::model::MacroForm;
use crate::sections::Section;
use deck_host::macros::script::available_interpreters;

pub const TITLE: &str = "What should the tile show?";
const SUB: &str = "Nothing is pressed here. It shows the value and updates by itself.";
const CARDS_HEADING: &str = "Ready-made, or your own";
const WARN_WORDS: &str = "Warn me when it is over";
const EVERY_WORDS: [&str; 3] = ["Every 10 seconds", "1 minute", "5 minutes"];
pub const EVERY_SECS: [u32; 3] = [10, 60, 300];
/// The words of each window.
pub fn period_word(period: Period) -> &'static str {
    match period {
        Period::FiveHours => "5 hours",
        Period::Week => "This week",
        Period::Month => "This month",
    }
}

/// The windows a service reports: Claude and Antigravity the five hours and the week,
/// OpenCode Go the month too.
pub fn periods_of(provider: &str) -> &'static [Period] {
    match provider {
        "opencode" => &[Period::FiveHours, Period::Week, Period::Month],
        _ => &[Period::FiveHours, Period::Week],
    }
}

/// The windows the page shows for a service: its own, and the chosen one when a stored tile
/// has one the service does not report (it is shown and kept until another is chosen).
pub fn period_choices(provider: &str, chosen: Period) -> Vec<Period> {
    let mut list = periods_of(provider).to_vec();
    if !list.contains(&chosen) {
        list.push(chosen);
    }
    list
}
pub(super) const PROVIDER_WORDS: [&str; 4] = ["Claude", "OpenCode Go", "Codex", "Antigravity"];
const PROVIDER_IDS: [&str; 4] = ["claude", "opencode", "codex", "antigravity"];
pub(super) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const CHOOSE_CITY: &str = "Choose a city first.";
const CHOOSE_KIND: &str = "Choose what to show first.";
const CHOOSE_PROJECT: &str = "Choose a project first.";
const WRITE_SOMETHING: &str = "Write something first.";
const WRITE_DATE: &str = "Write the date first.";
const NO_DATE: &str = "This date does not exist.";
const WARN_PERCENT: &str = "Write a number from 1 to 100.";
const WARN_SCRIPT: &str = "Write a number from 0 to 1000000.";
const CONNECTIONS_WORDS: &str = "Connections";
/// The words of the button that stores a change: it stores and closes, as "Add to my deck" does for a new one.
const DONE_WORDS: &str = "Done";
/// A warning row narrower than this stacks its words above the switch; their line is this high.
const WARN_ONE_LINE: f32 = 360.0;
const WARN_WORDS_LINE: f32 = 22.0;
const SUB_SIZE: f32 = 16.0;
const SUB_GAP: f32 = 6.0;
const TITLE_GAP: f32 = 16.0;
const HEADING_HEIGHT: f32 = 20.0;
const HEADING_BELOW: f32 = 8.0;
const GROUP_GAP: f32 = 18.0;
const CARD_HEIGHT: f32 = 62.0;
/// The room over and under a card's words, and the room the "Now" word takes from a title.
const CARD_PAD_Y: f32 = 9.0;
const KEY_ROOM: f32 = 64.0;
const CARD_GAP: f32 = 10.0;
const CARD_MIN_WIDTH: f32 = 170.0;
const ROW_HEIGHT: f32 = 44.0;
const EDITOR_HEIGHT: f32 = 150.0;
const CITY_ROW: f32 = 40.0;
const SALT: &str = "way-info";
const GB: f64 = 1_000_000_000.0;

/// One ready-made kind on the page: its card's words and look.
#[derive(Debug, PartialEq, Eq)]
pub struct Ready {
    pub shows: Shows,
    pub title: &'static str,
    pub line: &'static str,
    pub picture: &'static str,
    pub colour: &'static str,
}

/// The cards of the page, in order.
pub const CARDS: [Ready; 5] = [
    Ready {
        shows: Shows::Disk,
        title: "Disk",
        line: "How full it is",
        picture: "hard-drive",
        colour: results::BLUE,
    },
    Ready {
        shows: Shows::Limit,
        title: "AI limit",
        line: "How much is used",
        picture: "sparkle",
        colour: results::VIOLET,
    },
    Ready {
        shows: Shows::Days,
        title: "Days until",
        line: "A date you choose",
        picture: "clock-countdown",
        colour: results::BLUE,
    },
    Ready {
        shows: Shows::City,
        title: "Time in a city",
        line: "Any city",
        picture: "globe-hemisphere-east",
        colour: results::BLUE,
    },
    Ready {
        shows: Shows::Script,
        title: "Your own script",
        line: "The last line it prints",
        picture: "file-code",
        colour: results::BLUE,
    },
];

/// The card of a kind.
pub fn ready(shows: Shows) -> &'static Ready {
    CARDS
        .iter()
        .find(|card| card.shows == shows)
        .or_else(|| connection::ready_of(shows))
        .expect("every kind has a card")
}

/// A disk the PC has: its path, and its name on the page as "512 GB, /".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskChoice {
    pub mount: String,
    pub name: String,
    /// The PC's system disk: the first one on the page, and the one a tile has by no path.
    pub system: bool,
}

/// The name a disk has on the page: its size in whole GB, then its path.
pub fn disk_name(total_bytes: u64, mount: &str) -> String {
    format!("{} GB, {mount}", (total_bytes as f64 / GB).round() as u64)
}

/// What the person has chosen on the page, until the tile is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub shows: Option<Shows>,
    /// The disk's path; none: the system's disk.
    pub disk: Option<String>,
    pub provider: usize,
    pub period: Period,
    /// The kind of script, when the person chose one; none: the one its text looks like.
    pub interpreter: Option<Interpreter>,
    pub day: String,
    pub month: Option<u32>,
    pub year: String,
    /// The city's name and zone, once chosen.
    pub city: Option<(String, String)>,
    /// The index into `EVERY_SECS` of a script's runs.
    pub every: usize,
    pub warn_on: bool,
    pub warn: String,
    /// The GitHub project, `owner/name`, of a release or a workflow tile.
    pub project: Option<String>,
    /// The workflow's file, `ci.yml`; none: every workflow of the project.
    pub workflow: Option<String>,
}

impl Default for Pick {
    fn default() -> Self {
        Self {
            shows: None,
            disk: None,
            provider: 0,
            period: Period::FiveHours,
            interpreter: None,
            day: String::new(),
            month: None,
            year: String::new(),
            city: None,
            every: 1,
            warn_on: false,
            warn: "90".to_string(),
            project: None,
            workflow: None,
        }
    }
}

impl Pick {
    /// The answers of a stored info tile, as the page shows them when it is changed.
    pub fn of_spec(spec: &InfoSpec) -> Self {
        let mut pick = Self {
            shows: Some(spec.shows),
            ..Self::default()
        };
        pick.disk = spec.path.clone();
        pick.project = spec.project.clone();
        pick.workflow = spec.workflow.clone();
        pick.provider = spec
            .provider
            .as_deref()
            .and_then(|id| PROVIDER_IDS.iter().position(|known| *known == id))
            .unwrap_or(0);
        pick.period = spec.period.unwrap_or(Period::FiveHours);
        pick.interpreter = spec.interpreter;
        if let Some((year, month, day)) = spec.date.as_deref().and_then(parse_date) {
            pick.year = year.to_string();
            pick.month = u32::try_from(month).ok();
            pick.day = day.to_string();
        }
        if let Some(zone) = &spec.zone {
            let name = cities::CITIES
                .iter()
                .find(|city| city.zone == zone)
                .map_or_else(|| zone.clone(), |city| city.name.to_string());
            pick.city = Some((name, zone.clone()));
        }
        pick.every = spec
            .every
            .and_then(|secs| EVERY_SECS.iter().position(|known| *known == secs))
            .unwrap_or(1);
        pick.warn_on = spec.warn_over.is_some();
        pick.warn = spec.warn_over.map_or_else(
            || {
                if spec.shows == Shows::Script {
                    "0"
                } else {
                    "90"
                }
                .to_string()
            },
            |warn| warn.to_string(),
        );
        pick
    }

    /// A kind is chosen. A disk warns at 90 from the start, an AI limit at 90 when
    /// asked, a script at 0 when asked; a change of kind starts that kind's answers
    /// again. Returns true when the kind changed.
    pub fn choose(&mut self, shows: Option<Shows>) -> bool {
        if shows == self.shows {
            return false;
        }
        let (warn_on, warn) = match shows {
            Some(Shows::Disk) => (true, "90"),
            Some(Shows::Script) => (false, "0"),
            _ => (false, "90"),
        };
        self.shows = shows;
        self.warn_on = warn_on;
        self.warn = warn.to_string();
        self.city = None;
        self.interpreter = None;
        true
    }

    /// The AI service is chosen. A window the service does not report goes to 5 hours.
    pub fn set_provider(&mut self, index: usize) {
        self.provider = index;
        let id = PROVIDER_IDS[index];
        if !periods_of(id).contains(&self.period) {
            self.period = Period::FiveHours;
        }
    }

    /// Whether the chosen kind has the warning row: a disk, an AI limit and a script.
    pub fn warns(&self) -> bool {
        matches!(self.shows, Some(Shows::Disk | Shows::Limit | Shows::Script))
    }

    /// The name a tile of the chosen kind has before the person names it.
    pub fn default_name(&self) -> String {
        match self.shows {
            Some(Shows::Disk) => "Disk".to_string(),
            Some(Shows::Limit) => format!("{} limit", PROVIDER_WORDS[self.provider]),
            Some(Shows::Meeting) => "Next meeting".to_string(),
            Some(Shows::Reviews) => "Reviews".to_string(),
            Some(Shows::Build) => "Build".to_string(),
            Some(Shows::Days) => "Days until".to_string(),
            Some(Shows::Release) => self
                .project
                .as_deref()
                .map_or("Release".to_string(), |project| {
                    project.rsplit('/').next().unwrap_or(project).to_string()
                }),
            Some(Shows::Workflow) => "Workflow".to_string(),
            Some(Shows::City) => match &self.city {
                Some((name, _)) => format!("Time in {name}"),
                None => "Time in a city".to_string(),
            },
            Some(Shows::Script) => "My script".to_string(),
            Some(Shows::Pulls) => "Pull requests".to_string(),
            Some(Shows::Inbox) => "Inbox".to_string(),
            Some(Shows::Today) => "Meetings today".to_string(),
            Some(Shows::Chats) => format!("{} chats", PROVIDER_WORDS[self.provider]),
            Some(Shows::NewestChat) => "Newest chat".to_string(),
            Some(Shows::Alert) => "Last alert".to_string(),
            Some(Shows::Internet) => "Internet".to_string(),
            None => "Show something".to_string(),
        }
    }
}

/// The menu of the page that is open: a list of disks, of months or of kinds of script, and
/// where it hangs from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Disk,
    Month,
    Kind,
}

/// What the PC's connections stand at. Nothing is known until the window has asked
/// the host; a kind whose connection is not known is not said to be off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Links {
    pub github: bool,
    pub calendar: bool,
}

static LINKS: Mutex<Option<Links>> = Mutex::new(None);
static DISKS: Mutex<Option<Vec<DiskChoice>>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps what the connections stand at (None: not known yet).
pub fn set_links(links: Option<Links>) {
    *lock(&LINKS) = links;
}

/// What the connections stand at now, when it is known.
pub fn links_now() -> Option<Links> {
    #[cfg(test)]
    if let Some(links) = TEST_LINKS.with(std::cell::Cell::get) {
        return links;
    }
    *lock(&LINKS)
}

/// Keeps the disks the page offers (None: not read yet). Only more than one is offered.
pub fn set_disks(disks: Option<Vec<DiskChoice>>) {
    *lock(&DISKS) = disks;
}

/// The disks the page offers now.
pub fn disks_now() -> Vec<DiskChoice> {
    #[cfg(test)]
    if let Some(disks) = TEST_DISKS.with(|cell| cell.borrow().clone()) {
        return disks;
    }
    lock(&DISKS).clone().unwrap_or_default()
}

#[cfg(test)]
thread_local! {
    static TEST_LINKS: std::cell::Cell<Option<Option<Links>>> = const { std::cell::Cell::new(None) };
    static TEST_DISKS: std::cell::RefCell<Option<Vec<DiskChoice>>> = const { std::cell::RefCell::new(None) };
}

/// For tests: what the connections and the disks stand at, instead of the host's.
#[cfg(test)]
pub fn answer_for_this_test(links: Option<Links>, disks: Vec<DiskChoice>) {
    TEST_LINKS.with(|cell| cell.set(Some(links)));
    TEST_DISKS.with(|cell| *cell.borrow_mut() = Some(disks));
}

/// The line that says a connection is off, for a kind that needs one (none otherwise).
pub fn connection_off(shows: Shows, links: Links) -> Option<&'static str> {
    match shows {
        Shows::Reviews | Shows::Build if !links.github => {
            Some("GitHub is off. Switch it on under Connections.")
        }
        Shows::Meeting if !links.calendar => {
            Some("The calendar is off. Switch it on under Connections.")
        }
        _ => None,
    }
}

/// One disk as the host reads it: its device, its mount point and its size in bytes.
pub type DiskRead = (String, String, u64);

/// The smallest disk the page offers: a disk under this is left out.
const MIN_DISK_BYTES: u64 = 1_000_000_000;

/// The disks the page offers, from the PC's disks as they are read: each device once, at its
/// system's path or else its shortest mount path; nothing under `/boot`; nothing under 1 GB.
/// The system's disk comes first, then the others by path. A disk is the system's because its
/// mount point is `system`, never by where it stands in the list.
pub fn offered_disks(read: &[DiskRead], system: &str) -> Vec<DiskChoice> {
    let mut by_device: std::collections::BTreeMap<String, &DiskRead> =
        std::collections::BTreeMap::new();
    for disk in read {
        let (device, mount, total) = disk;
        if *total < MIN_DISK_BYTES || mount == "/boot" || mount.starts_with("/boot/") {
            continue;
        }
        let key = if device.is_empty() {
            mount.clone()
        } else {
            device.clone()
        };
        let better = match by_device.get(&key) {
            None => true,
            Some((_, kept, _)) => {
                if mount == system {
                    true
                } else if *kept == system {
                    false
                } else {
                    (mount.chars().count(), mount.as_str()) < (kept.chars().count(), kept.as_str())
                }
            }
        };
        if better {
            by_device.insert(key, disk);
        }
    }
    let mut list: Vec<DiskChoice> = by_device
        .values()
        .map(|(_, mount, total)| DiskChoice {
            name: disk_name(*total, mount),
            mount: mount.clone(),
            system: mount == system,
        })
        .collect();
    list.sort_by(|a, b| b.system.cmp(&a.system).then_with(|| a.mount.cmp(&b.mount)));
    list
}

/// The list with a stored disk added when this PC does not have it now: it stays on the list,
/// marked "not here now", and is kept until another disk is chosen.
pub fn offered_with_stored(mut list: Vec<DiskChoice>, stored: Option<&str>) -> Vec<DiskChoice> {
    if let Some(mount) = stored
        && !list.iter().any(|disk| disk.mount == mount)
    {
        list.push(DiskChoice {
            mount: mount.to_string(),
            name: format!("{mount}, not here now"),
            system: false,
        });
    }
    list
}

/// Reads the PC's disks in a thread, once for the window: the page lists them when there is
/// more than one. Nothing is read in a test: the window calls this, not the page.
pub fn read_disks_once() {
    static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ASKED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let read = deck_host::infos::service::disks_now();
        let list = offered_disks(&read, &deck_host::infos::service::system_path());
        set_disks(Some(list));
    });
}

/// The table of the chosen kind, or the words of what is still missing.
pub fn spec(pick: &Pick, script: &str) -> Result<InfoSpec, &'static str> {
    let shows = pick.shows.ok_or(CHOOSE_KIND)?;
    let mut spec = InfoSpec {
        shows,
        path: None,
        provider: None,
        period: None,
        date: None,
        zone: None,
        warn_over: None,
        interpreter: None,
        script: None,
        every: None,
        project: None,
        workflow: None,
    };
    match shows {
        Shows::Disk => {
            spec.path = pick.disk.clone();
            spec.warn_over = warn_over(pick, 1, 100, WARN_PERCENT)?;
        }
        Shows::Limit => {
            spec.provider = Some(PROVIDER_IDS[pick.provider].to_string());
            spec.period = Some(pick.period);
            spec.warn_over = warn_over(pick, 1, 100, WARN_PERCENT)?;
        }
        Shows::Chats | Shows::NewestChat => {
            spec.provider = Some(PROVIDER_IDS[pick.provider].to_string())
        }
        Shows::Release => spec.project = Some(project_of(pick)?),
        Shows::Workflow => {
            spec.project = Some(project_of(pick)?);
            spec.workflow.clone_from(&pick.workflow);
        }
        Shows::Days => spec.date = Some(date_of(pick)?),
        Shows::City => {
            let (_, zone) = pick.city.clone().ok_or(CHOOSE_CITY)?;
            spec.zone = Some(zone);
        }
        Shows::Script => {
            if script.trim().is_empty() {
                return Err(WRITE_SOMETHING);
            }
            spec.interpreter = Some(pick.interpreter.unwrap_or_else(|| looks_like(script)));
            spec.script = Some(script.to_string());
            spec.every = Some(EVERY_SECS[pick.every]);
            spec.warn_over = warn_over(pick, 0, 1_000_000, WARN_SCRIPT)?;
        }
        // The newer kinds take no field from the window yet (their page is not made).
        Shows::Reviews
        | Shows::Build
        | Shows::Meeting
        | Shows::Pulls
        | Shows::Inbox
        | Shows::Today
        | Shows::Alert
        | Shows::Internet => {}
    }
    Ok(spec)
}

/// The date of "Days until", written `YYYY-MM-DD`, when all three parts are there and it exists.
/// The project a release or a workflow tile is for.
fn project_of(pick: &Pick) -> Result<String, &'static str> {
    pick.project.clone().ok_or(CHOOSE_PROJECT)
}

fn date_of(pick: &Pick) -> Result<String, &'static str> {
    let month = pick.month.ok_or(WRITE_DATE)?;
    let day: u32 = pick.day.trim().parse().map_err(|_| WRITE_DATE)?;
    let year: u32 = pick.year.trim().parse().map_err(|_| WRITE_DATE)?;
    if !(1000..=9999).contains(&year) {
        return Err(WRITE_DATE);
    }
    let date = format!("{year:04}-{month:02}-{day:02}");
    parse_date(&date).map(|_| date).ok_or(NO_DATE)
}

/// The warning when it is on: a whole number in `low..=high`, else none.
fn warn_over(
    pick: &Pick,
    low: u32,
    high: u32,
    words: &'static str,
) -> Result<Option<u32>, &'static str> {
    if !pick.warn_on || !pick.warns() {
        return Ok(None);
    }
    match pick.warn.trim().parse::<u32>() {
        Ok(value) if (low..=high).contains(&value) => Ok(Some(value)),
        _ => Err(words),
    }
}

/// The range a warning may be in, and the words said when it is not: a percent for a disk and an
/// AI limit, the first number of a script's line from 0 to a million.
pub fn warn_range(shows: Shows) -> (u32, u32, &'static str) {
    if shows == Shows::Script {
        (0, 1_000_000, WARN_SCRIPT)
    } else {
        (1, 100, WARN_PERCENT)
    }
}

/// The warning a kind starts with when none is stored: 90, and 0 for a script.
pub fn warn_default(shows: Shows) -> u32 {
    if shows == Shows::Script { 0 } else { 90 }
}

/// The tile the page makes: its choice and form, with its default name and look.
pub fn form(pick: &Pick, script: &str) -> Result<MacroForm, &'static str> {
    let spec = spec(pick, script)?;
    let shows = spec.shows;
    let mut form = results::blank_form(Choice::Info);
    form.info = Some(spec);
    results::look(
        &mut form,
        &pick.default_name(),
        ready(shows).picture,
        results::BLUE,
    );
    Ok(form)
}

/// The page, in `ask`, with "Add to my deck" in `foot`. Returns the step of a press:
/// a card or a field changes the pick (nothing is stored), "Add to my deck" takes the
/// tile, and the connection's line goes to Connections.
pub fn show(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way) -> Step {
    let title = parts::title(ui, ask, TITLE);
    let sub = ui
        .painter()
        .layout(SUB.to_owned(), fonts::text(SUB_SIZE), SOFT, ask.width());
    let sub_height = sub.size().y;
    ui.painter()
        .galley(pos2(ask.left(), ask.top() + title + SUB_GAP), sub, SOFT);
    let top = ask.top() + title + SUB_GAP + sub_height + TITLE_GAP;
    let body = Rect::from_min_max(
        pos2(ask.left(), top),
        pos2(ask.right(), foot.top() - 8.0 - parts::ROOM),
    );
    let mut step = scrolled(ui, body, |ui| cards_and_fields(ui, body, way));
    menus(ui, way);
    let waiting = form(&way.info, &way.script).err();
    let add = last::add_rect(ui, foot);
    if let Some(reason) = waiting {
        let painter = ui.painter().clone();
        let words = painter.layout_no_wrap(reason.to_owned(), fonts::text(15.0), SOFT);
        painter.galley(
            pos2(
                add.left() - 16.0 - words.size().x,
                add.center().y - words.size().y / 2.0,
            ),
            words,
            SOFT,
        );
        painter.rect_filled(
            add,
            crate::look::key::corners(14.0),
            crate::look::colors::TRAY,
        );
        painter.text(
            add.center(),
            egui::Align2::CENTER_CENTER,
            last::ADD_WORDS,
            fonts::medium(15.0),
            SOFT,
        );
    } else if last::add_button_as(
        ui,
        add,
        if way.change.is_some() {
            DONE_WORDS
        } else {
            last::ADD_WORDS
        },
    ) && step == Step::Stay
    {
        step = match form(&way.info, &way.script) {
            Ok(made) => Step::Take(Choice::Info, Box::new(made)),
            Err(_) => Step::Stay,
        };
    }
    step
}

/// The cards, then what the chosen kind asks, all in the scrolled body.
fn cards_and_fields(ui: &mut Ui, body: Rect, way: &mut Way) -> Step {
    let mut step = Step::Stay;
    heading(ui, CARDS_HEADING);
    let columns = parts::column_count(body.width(), 3, CARD_MIN_WIDTH, CARD_GAP);
    let cell = (body.width() - CARD_GAP * (columns as f32 - 1.0)) / columns as f32;
    let changing = way.change.is_some();
    // The card the person chose on this frame: its fields are brought into view after them.
    let mut chosen: Option<Rect> = None;
    for chunk in CARDS.chunks(columns) {
        // Every card of a row is as high as the one whose words need the most, so that the row is alike.
        let height = chunk
            .iter()
            .map(|card| {
                let key = (way.info.shows == Some(card.shows) && changing).then_some("Now");
                let words = Label {
                    title: card.title,
                    line: Some(card.line),
                    key,
                };
                let room = Card::Ready.words_width(cell);
                let width = if key.is_some() { room - KEY_ROOM } else { room };
                parts::card_words_height(ui.painter(), Card::Ready, width, &words)
                    + 2.0 * CARD_PAD_Y
            })
            .fold(CARD_HEIGHT, f32::max);
        let cells = row(ui, columns, height, CARD_GAP);
        for (cell, card) in cells.iter().zip(chunk) {
            let words = Label {
                title: card.title,
                line: Some(card.line),
                key: (way.info.shows == Some(card.shows) && changing).then_some("Now"),
            };
            let id = Id::NULL.with(format!("{SALT}-card-{}", card.title));
            if parts::card(
                ui,
                *cell,
                id,
                card.picture,
                card.colour,
                &words,
                Card::Ready,
            ) {
                way.info.choose(Some(card.shows));
                way.info_city.query.clear();
                chosen = Some(*cell);
            }
            // A chosen card has a ring; "Now" is for today's answer of a stored tile being changed.
            if way.info.shows == Some(card.shows) {
                ui.painter().rect_stroke(
                    *cell,
                    key::corners(16.0),
                    egui::Stroke::new(2.0, parts::ENTER_RING),
                    egui::StrokeKind::Outside,
                );
            }
        }
        ui.add_space(CARD_GAP);
    }
    ui.add_space(GROUP_GAP - CARD_GAP);
    if let Some(shows) = way.info.shows {
        let top = ui.cursor().top();
        step = fields(ui, shows, way, body.width());
        let fields_rect = Rect::from_min_max(
            pos2(body.left(), top),
            pos2(body.right(), ui.cursor().top()),
        );
        // A chosen card brings its fields into view, with the card too where both fit in the list.
        if let Some(card) = chosen {
            let both = card.union(fields_rect);
            let target = if both.height() <= body.height() {
                both
            } else {
                fields_rect
            };
            ui.scroll_to_rect(target, None);
        }
        let links = links_now().unwrap_or(Links {
            github: true,
            calendar: true,
        });
        if let Some(line) = connection_off(shows, links) {
            ui.add_space(GROUP_GAP);
            let (at, _) =
                ui.allocate_exact_size(vec2(body.width(), ROW_HEIGHT), egui::Sense::hover());
            let button_width = 150.0;
            let words_at = Rect::from_min_max(
                at.left_top(),
                pos2(at.right() - button_width - 12.0, at.bottom()),
            );
            let mut words = place(ui, words_at);
            words.add(
                egui::Label::new(
                    egui::RichText::new(line)
                        .font(fonts::text(15.0))
                        .color(SOFT),
                )
                .truncate(),
            );
            let button = Rect::from_min_size(
                pos2(at.right() - button_width, at.top()),
                vec2(button_width, ROW_HEIGHT),
            );
            if parts::button(
                ui,
                button,
                Id::NULL.with(format!("{SALT}-connections")),
                CONNECTIONS_WORDS,
                None,
            ) && step == Step::Stay
            {
                step = Step::Section(Section::Connections);
            }
        }
    }
    step
}

/// The disks the page offers now: the PC's, with a stored one that is not here kept on the list.
fn offered_now(way: &Way) -> Vec<DiskChoice> {
    offered_with_stored(disks_now(), way.info.disk.as_deref())
}

/// The place of the chosen disk in the list: the system's when none is stored.
fn disk_index(disks: &[DiskChoice], chosen: Option<&str>) -> usize {
    match chosen {
        None => disks.iter().position(|disk| disk.system).unwrap_or(0),
        Some(mount) => disks
            .iter()
            .position(|disk| disk.mount == mount)
            .unwrap_or(0),
    }
}

/// The fields of the chosen kind, under the cards.
fn fields(ui: &mut Ui, shows: Shows, way: &mut Way, width: f32) -> Step {
    let id = |name: &str| Id::NULL.with(format!("{SALT}-{name}"));
    let mut step = Step::Stay;
    match shows {
        Shows::Disk => {
            let disks = offered_now(way);
            if disks.len() > 1 {
                heading(ui, "Which disk");
                let chosen = disk_index(&disks, way.info.disk.as_deref());
                let value = disks
                    .get(chosen)
                    .map_or(String::new(), |disk| disk.name.clone());
                chooser_row(ui, way, Menu::Disk, id("disk"), "Which disk", &value, width);
            }
        }
        Shows::Limit => {
            heading(ui, "Which one?");
            let chosen = way.info.provider;
            if let Some(index) = tabs_row(ui, width, id("provider"), &PROVIDER_WORDS, chosen) {
                way.info.set_provider(index);
            }
            heading(ui, "Time");
            let windows = period_choices(PROVIDER_IDS[way.info.provider], way.info.period);
            let names: Vec<&str> = windows.iter().map(|period| period_word(*period)).collect();
            let chosen = windows
                .iter()
                .position(|period| *period == way.info.period)
                .unwrap_or(0);
            if let Some(index) = tabs_row(ui, width, id("period"), &names, chosen) {
                way.info.period = windows[index];
            }
        }
        Shows::Days => {
            heading(ui, "Date");
            date_row(ui, way, id("day"), id("month"), id("year"));
        }
        Shows::City => {
            heading(ui, "City");
            city_rows(ui, width, way, id("city"));
        }
        Shows::Script => {
            heading(ui, "What it runs");
            let (at, _) = ui.allocate_exact_size(vec2(width, EDITOR_HEIGHT), egui::Sense::hover());
            edit_script::editor(&mut place(ui, at), &mut way.script, 15.0, 24.0, SALT);
            ui.add_space(8.0);
            step = script_row(ui, way, width, id("kind"), id("file"));
            heading(ui, "How often");
            let chosen = way.info.every;
            if let Some(index) = tabs_row(ui, width, id("every"), &EVERY_WORDS, chosen) {
                way.info.every = index;
            }
        }
        // The newer kinds get their fields when their page is made.
        Shows::Reviews
        | Shows::Build
        | Shows::Meeting
        | Shows::Pulls
        | Shows::Release
        | Shows::Workflow
        | Shows::Inbox
        | Shows::Today
        | Shows::Chats
        | Shows::NewestChat
        | Shows::Alert
        | Shows::Internet => {}
    }
    if way.info.warns() {
        ui.add_space(GROUP_GAP - 8.0);
        let percent = way.info.shows != Some(Shows::Script);
        let mut on = way.info.warn_on;
        let mut text = way.info.warn.clone();
        warn_row_ui(
            ui,
            width,
            &mut on,
            &mut text,
            percent,
            (id("warn"), id("warn-field")),
        );
        way.info.warn_on = on;
        way.info.warn = text;
    }
    step
}

/// A row of the chooser `menu` that shows `value`: a press opens its list.
fn chooser_row(
    ui: &mut Ui,
    way: &mut Way,
    menu: Menu,
    id: Id,
    label: &str,
    value: &str,
    width: f32,
) {
    let (at, _) = ui.allocate_exact_size(vec2(width, chooser::HEIGHT), egui::Sense::hover());
    let open = way.info_menu.is_some_and(|(open, _)| open == menu);
    let hit = chooser::chooser(&mut place(ui, at), id, label, value, width, open);
    if hit.acted {
        way.info_menu = Some((menu, hit.response.rect));
    }
    ui.add_space(GROUP_GAP - 8.0);
}

/// The kind of script (as the script page shows it, "Looks like Python", changeable) and
/// "Choose a file instead", on one row. A file chosen fills the script's text.
fn script_row(ui: &mut Ui, way: &mut Way, width: f32, kind: Id, file: Id) -> Step {
    let effective = way
        .info
        .interpreter
        .unwrap_or_else(|| looks_like(&way.script));
    let name = format!("Looks like {}", interpreter_name(effective));
    let kind_width = chooser::fitted(ui, &name);
    let (row, _) = ui.allocate_exact_size(vec2(width, chooser::HEIGHT), egui::Sense::hover());
    let open = way.info_menu.is_some_and(|(menu, _)| menu == Menu::Kind);
    let at = Rect::from_min_size(row.left_top(), vec2(kind_width, chooser::HEIGHT));
    let hit = chooser::chooser(
        &mut place(ui, at),
        kind,
        "Kind of script",
        &name,
        kind_width,
        open,
    );
    if hit.acted {
        if way.info_kinds.is_empty() {
            way.info_kinds = available_interpreters();
        }
        way.info_menu = Some((Menu::Kind, hit.response.rect));
    }
    let file_width = 200.0;
    let file_at = Rect::from_min_size(
        pos2(row.right() - file_width, row.top()),
        vec2(file_width, chooser::HEIGHT),
    );
    if parts::button(ui, file_at, file, "Choose a file instead", Some("folder")) {
        return Step::Find(Find::Script);
    }
    ui.add_space(GROUP_GAP - 8.0);
    Step::Stay
}

/// The list of the open menu, if one is open: a disk, a month or a kind of script.
fn menus(ui: &mut Ui, way: &mut Way) {
    let Some((menu, anchor)) = way.info_menu else {
        return;
    };
    let event = match menu {
        Menu::Disk => {
            let disks = offered_now(way);
            let chosen = disk_index(&disks, way.info.disk.as_deref());
            let entries: Vec<list::Entry> = disks
                .iter()
                .enumerate()
                .map(|(index, disk)| list::Entry {
                    picture: None,
                    name: disk.name.as_str(),
                    note: None,
                    chosen: index == chosen,
                    enabled: true,
                })
                .collect();
            let event = list::list(
                ui,
                Id::NULL.with(format!("{SALT}-disk-list")),
                anchor,
                &entries,
                true,
                list::Columns::One,
            );
            if let Some(list::Event::Picked(index)) = event {
                way.info.disk = (!disks[index].system).then(|| disks[index].mount.clone());
            }
            event
        }
        Menu::Month => {
            let entries: Vec<list::Entry> = MONTHS
                .iter()
                .enumerate()
                .map(|(index, name)| list::Entry {
                    picture: None,
                    name,
                    note: None,
                    chosen: way.info.month == Some(index as u32 + 1),
                    enabled: true,
                })
                .collect();
            let event = list::list(
                ui,
                Id::NULL.with(format!("{SALT}-month-list")),
                anchor,
                &entries,
                true,
                list::Columns::One,
            );
            if let Some(list::Event::Picked(index)) = event {
                way.info.month = Some(index as u32 + 1);
            }
            event
        }
        Menu::Kind => {
            let effective = way
                .info
                .interpreter
                .unwrap_or_else(|| looks_like(&way.script));
            let names: Vec<&str> = way
                .info_kinds
                .iter()
                .map(|(kind, _)| interpreter_name(*kind))
                .collect();
            let entries: Vec<list::Entry> = way
                .info_kinds
                .iter()
                .zip(&names)
                .map(|((kind, found), name)| list::Entry {
                    picture: None,
                    name,
                    note: (!found).then_some("Not on this PC"),
                    chosen: *kind == effective,
                    enabled: *found,
                })
                .collect();
            let event = list::list(
                ui,
                Id::NULL.with(format!("{SALT}-kind-list")),
                anchor,
                &entries,
                true,
                list::Columns::One,
            );
            if let Some(list::Event::Picked(index)) = event {
                way.info.interpreter = Some(way.info_kinds[index].0);
            }
            event
        }
    };
    match event {
        Some(list::Event::Picked(_) | list::Event::Closed) => way.info_menu = None,
        None => {}
    }
}

fn heading(ui: &mut Ui, words: &str) {
    let (at, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), HEADING_HEIGHT),
        egui::Sense::hover(),
    );
    ui.painter().text(
        at.left_top(),
        egui::Align2::LEFT_TOP,
        words,
        fonts::medium(15.0),
        SOFT,
    );
    ui.add_space(HEADING_BELOW);
}

fn tabs_row(ui: &mut Ui, width: f32, id: Id, names: &[&str], chosen: usize) -> Option<usize> {
    let (at, _) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), egui::Sense::hover());
    let picked = parts::tabs(ui, at, id, names, chosen);
    ui.add_space(GROUP_GAP - 8.0);
    picked.filter(|index| *index != chosen)
}

fn date_row(ui: &mut Ui, way: &mut Way, day: Id, month: Id, year: Id) {
    let width = ui.available_width();
    let (at, _) = ui.allocate_exact_size(vec2(width, chooser::HEIGHT), egui::Sense::hover());
    let mut child = place(ui, at);
    let mut day_text = way.info.day.clone();
    let mut year_text = way.info.year.clone();
    let name = way
        .info
        .month
        .map_or("Month", |month| MONTHS[(month - 1) as usize]);
    let open = way.info_menu.is_some_and(|(menu, _)| menu == Menu::Month);
    let mut opened = None;
    child.horizontal(|ui| {
        field::field(ui, day, &mut day_text, "Day", "Day", 70.0);
        let hit = chooser::chooser(ui, month, "Month", name, 150.0, open);
        if hit.acted {
            opened = Some(hit.response.rect);
        }
        field::field(ui, year, &mut year_text, "Year", "Year", 90.0);
    });
    if let Some(rect) = opened {
        way.info_menu = Some((Menu::Month, rect));
    }
    way.info.day = day_text;
    way.info.year = year_text;
    ui.add_space(GROUP_GAP - 8.0);
}

/// The city field and the cities it finds, at most six, and a zone's own name typed.
fn city_rows(ui: &mut Ui, width: f32, way: &mut Way, id: Id) {
    let (at, _) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), egui::Sense::hover());
    parts::search(ui, at, &mut way.info_city, id, "Write a city");
    let query = way.info_city.query.clone();
    let mut found: Vec<(String, String)> = cities::find(&query)
        .into_iter()
        .map(|City { name, zone }| (name.to_string(), zone.to_string()))
        .collect();
    if let Some(zone) = cities::typed_zone(&query) {
        found.insert(0, (zone.clone(), zone));
    }
    for (name, zone) in found {
        let (at, _) = ui.allocate_exact_size(vec2(width, CITY_ROW), egui::Sense::hover());
        if parts::button(
            ui,
            at,
            Id::NULL.with(format!("{SALT}-city-row-{zone}")),
            &name,
            None,
        ) {
            way.info.city = Some((name, zone));
            way.info_city.query.clear();
        }
    }
    if let Some((name, _)) = &way.info.city {
        let (at, _) = ui.allocate_exact_size(vec2(width, CITY_ROW), egui::Sense::hover());
        ui.painter().text(
            at.left_center(),
            egui::Align2::LEFT_CENTER,
            format!("Chosen: {name}"),
            fonts::medium(15.0),
            TEXT,
        );
    }
    ui.add_space(GROUP_GAP - 8.0);
}

/// The warning row, as the page and the column draw it: its words at the left, the switch and the
/// number at the right ("%" after a disk's and an AI limit's number, nothing after a script's). In a
/// row narrower than `WARN_ONE_LINE` the words stand above the switch. Returns (the switch was
/// pressed, the number was typed).
pub fn warn_row_ui(
    ui: &mut Ui,
    width: f32,
    on: &mut bool,
    text: &mut String,
    percent: bool,
    ids: (Id, Id),
) -> (bool, bool) {
    let stacked = width < WARN_ONE_LINE;
    let height = if stacked {
        WARN_WORDS_LINE + 8.0 + ROW_HEIGHT
    } else {
        ROW_HEIGHT
    };
    let (at, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
    let painter = ui.painter().clone();
    let words = painter.layout(WARN_WORDS.to_owned(), fonts::text(15.0), TEXT, width);
    let controls = if stacked {
        painter.galley(at.left_top(), words, TEXT);
        Rect::from_min_size(
            pos2(at.left(), at.top() + WARN_WORDS_LINE + 8.0),
            vec2(width, ROW_HEIGHT),
        )
    } else {
        let words_top = at.center().y - words.size().y / 2.0;
        painter.galley(pos2(at.left(), words_top), words, TEXT);
        at
    };
    let mut child = place(ui, controls);
    let (mut switched, mut typed) = (false, false);
    child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if percent {
            ui.label(egui::RichText::new("%").font(fonts::text(15.0)).color(SOFT));
        }
        typed = field::field(ui, ids.1, text, "90", WARN_WORDS, 90.0).changed();
        switched = switch::switch(ui, ids.0, WARN_WORDS, on, true);
    });
    (switched, typed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(shows: Shows) -> Pick {
        let mut pick = Pick::default();
        pick.choose(Some(shows));
        pick
    }

    /// The reason "Add to my deck" is dimmed with, or none when the tile can be added.
    fn reason(pick: &Pick, script: &str) -> Option<&'static str> {
        form(pick, script).err()
    }

    #[test]
    fn a_disk_warns_at_90_from_the_start_and_an_ai_limit_and_a_script_do_not() {
        assert!(pick(Shows::Disk).warn_on);
        assert_eq!(pick(Shows::Disk).warn, "90");
        assert!(!pick(Shows::Limit).warn_on);
        assert!(!pick(Shows::Script).warn_on);
        assert_eq!(pick(Shows::Script).warn, "0");
        for shows in [Shows::Days, Shows::City] {
            assert!(!pick(shows).warns(), "{shows:?} has no warning row");
        }
    }

    #[test]
    fn a_disk_with_the_system_disk_is_ready_at_once() {
        let made = form(&pick(Shows::Disk), "").expect("ready");
        let spec = made.info.expect("a table");
        assert_eq!(spec.shows, Shows::Disk);
        assert_eq!(spec.path, None);
        assert_eq!(spec.warn_over, Some(90));
        assert_eq!(made.label, "Disk");
    }

    #[test]
    fn the_warning_is_a_percent_from_1_to_100() {
        let mut disk = pick(Shows::Disk);
        disk.warn = "0".into();
        assert_eq!(reason(&disk, ""), Some(WARN_PERCENT));
        disk.warn = "101".into();
        assert_eq!(reason(&disk, ""), Some(WARN_PERCENT));
        disk.warn = "100".into();
        assert_eq!(form(&disk, "").unwrap().info.unwrap().warn_over, Some(100));
        disk.warn_on = false;
        disk.warn = "nonsense".into();
        assert_eq!(form(&disk, "").unwrap().info.unwrap().warn_over, None);
    }

    #[test]
    fn a_city_is_needed_and_its_zone_is_taken() {
        let mut city = pick(Shows::City);
        assert_eq!(reason(&city, ""), Some(CHOOSE_CITY));
        city.city = Some(("Tokyo".into(), "Asia/Tokyo".into()));
        let made = form(&city, "").expect("ready");
        assert_eq!(made.info.unwrap().zone.as_deref(), Some("Asia/Tokyo"));
        assert_eq!(made.label, "Time in Tokyo");
    }

    #[test]
    fn days_until_needs_a_date_that_exists() {
        let mut days = pick(Shows::Days);
        assert_eq!(reason(&days, ""), Some(WRITE_DATE));
        days.day = "8".into();
        days.month = Some(1);
        days.year = "2027".into();
        assert_eq!(
            form(&days, "").unwrap().info.unwrap().date.as_deref(),
            Some("2027-01-08")
        );
        days.day = "31".into();
        days.month = Some(2);
        assert_eq!(reason(&days, ""), Some(NO_DATE));
        days.day = "29".into();
        days.year = "2027".into();
        assert_eq!(reason(&days, ""), Some(NO_DATE));
        days.year = "2028".into();
        assert!(form(&days, "").is_ok());
    }

    #[test]
    fn a_script_needs_text_and_runs_as_often_as_chosen() {
        let script = pick(Shows::Script);
        assert_eq!(reason(&script, "   "), Some(WRITE_SOMETHING));
        let mut script = pick(Shows::Script);
        script.every = 2;
        let spec = form(&script, "echo 1").unwrap().info.unwrap();
        assert_eq!(spec.every, Some(300));
        assert_eq!(spec.script.as_deref(), Some("echo 1"));
        assert_eq!(
            spec.warn_over, None,
            "the warning of a script is off at first"
        );
    }

    #[test]
    fn a_connection_that_is_off_is_said_for_its_kinds_only() {
        let off = Links {
            github: false,
            calendar: false,
        };
        assert_eq!(
            connection_off(Shows::Reviews, off),
            Some("GitHub is off. Switch it on under Connections.")
        );
        assert_eq!(
            connection_off(Shows::Build, off),
            Some("GitHub is off. Switch it on under Connections.")
        );
        assert_eq!(
            connection_off(Shows::Meeting, off),
            Some("The calendar is off. Switch it on under Connections.")
        );
        assert_eq!(connection_off(Shows::Disk, off), None);
        let on = Links {
            github: true,
            calendar: true,
        };
        assert_eq!(connection_off(Shows::Reviews, on), None);
    }

    #[test]
    fn a_disk_is_named_by_its_size_in_gb_and_its_path() {
        assert_eq!(disk_name(512_000_000_000, "/"), "512 GB, /");
        assert_eq!(disk_name(2_000_000_000_000, "/data"), "2000 GB, /data");
    }

    #[test]
    fn choosing_the_same_kind_again_changes_nothing() {
        let mut disk = pick(Shows::Disk);
        disk.warn = "50".into();
        assert!(!disk.choose(Some(Shows::Disk)));
        assert_eq!(disk.warn, "50");
        assert!(disk.choose(Some(Shows::Limit)));
        assert_eq!(disk.warn, "90");
    }

    #[test]
    fn every_kind_has_one_card_in_the_order_of_the_page() {
        let kinds: Vec<Shows> = CARDS.iter().map(|card| card.shows).collect();
        assert_eq!(
            kinds,
            [
                Shows::Disk,
                Shows::Limit,
                Shows::Days,
                Shows::City,
                Shows::Script
            ]
        );
    }

    #[test]
    fn the_answers_of_a_stored_tile_are_the_pick_it_was_made_with() {
        let mut stored = pick(Shows::Limit);
        stored.provider = 2;
        stored.period = Period::Week;
        stored.warn_on = true;
        stored.warn = "75".into();
        let made = form(&stored, "").expect("ready");
        let back = Pick::of_spec(made.info.as_ref().expect("a table"));
        assert_eq!(back.shows, Some(Shows::Limit));
        assert_eq!(back.provider, 2);
        assert_eq!(back.period, Period::Week);
        assert!(back.warn_on);
        assert_eq!(
            back.warn, "75",
            "the stored warning is the one the form has"
        );
        let mut days = pick(Shows::Days);
        days.day = "8".into();
        days.month = Some(1);
        days.year = "2028".into();
        let back = Pick::of_spec(form(&days, "").unwrap().info.as_ref().unwrap());
        assert_eq!(
            (back.day.as_str(), back.month, back.year.as_str()),
            ("8", Some(1), "2028")
        );
        let mut city = pick(Shows::City);
        city.city = Some(("Tokyo".into(), "Asia/Tokyo".into()));
        let back = Pick::of_spec(form(&city, "").unwrap().info.as_ref().unwrap());
        assert_eq!(back.city, Some(("Tokyo".into(), "Asia/Tokyo".into())));
    }

    /// A warning is a percent for a disk and an AI limit, a script's number from 0 to a million.
    #[test]
    fn the_warning_ranges_are_the_ones_the_host_takes() {
        assert_eq!(warn_range(Shows::Disk), (1, 100, WARN_PERCENT));
        assert_eq!(warn_range(Shows::Limit), (1, 100, WARN_PERCENT));
        assert_eq!(warn_range(Shows::Script), (0, 1_000_000, WARN_SCRIPT));
        assert_eq!(warn_default(Shows::Disk), 90);
        assert_eq!(warn_default(Shows::Script), 0);
    }

    #[test]
    fn a_new_tile_has_the_names_the_page_gives_it() {
        let mut limit = pick(Shows::Limit);
        assert_eq!(limit.default_name(), "Claude limit");
        limit.provider = 1;
        assert_eq!(limit.default_name(), "OpenCode Go limit");
        limit.provider = 2;
        assert_eq!(limit.default_name(), "Codex limit");
        limit.provider = 3;
        assert_eq!(limit.default_name(), "Antigravity limit");
        assert_eq!(pick(Shows::Disk).default_name(), "Disk");
        assert_eq!(pick(Shows::Meeting).default_name(), "Next meeting");
        assert_eq!(pick(Shows::Reviews).default_name(), "Reviews");
        assert_eq!(pick(Shows::Build).default_name(), "Build");
        assert_eq!(pick(Shows::Days).default_name(), "Days until");
        assert_eq!(pick(Shows::Script).default_name(), "My script");
        let mut city = pick(Shows::City);
        city.city = Some(("Tokyo".into(), "Asia/Tokyo".into()));
        assert_eq!(city.default_name(), "Time in Tokyo");
    }

    #[test]
    fn nothing_chosen_says_so_first() {
        assert_eq!(
            reason(&Pick::default(), ""),
            Some("Choose what to show first.")
        );
    }

    /// Each service offers the windows it reports: OpenCode Go a month too; a stored month of
    /// another service stays in the list it is shown with, and changing the service goes to 5 hours.
    #[test]
    fn each_service_offers_only_its_own_windows() {
        assert_eq!(periods_of("claude"), [Period::FiveHours, Period::Week]);
        assert_eq!(periods_of("antigravity"), [Period::FiveHours, Period::Week]);
        assert_eq!(
            periods_of("opencode"),
            [Period::FiveHours, Period::Week, Period::Month]
        );
        assert_eq!(
            period_choices("claude", Period::Month),
            [Period::FiveHours, Period::Week, Period::Month],
            "a stored month is shown and kept"
        );
        assert_eq!(
            period_choices("opencode", Period::Week),
            periods_of("opencode")
        );
    }

    #[test]
    fn changing_the_service_while_an_impossible_time_is_chosen_goes_to_five_hours() {
        let mut limit = pick(Shows::Limit);
        limit.provider = 1;
        limit.period = Period::Month;
        limit.set_provider(0);
        assert_eq!(limit.period, Period::FiveHours);
        limit.set_provider(1);
        assert_eq!(limit.period, Period::FiveHours);
        limit.period = Period::Month;
        limit.set_provider(1);
        assert_eq!(limit.period, Period::Month, "the service still has it");
    }

    /// A stored tile keeps its script kind: a Python script stays Python, though its text looks like shell.
    #[test]
    fn a_stored_script_keeps_its_kind() {
        let mut table = form(&pick(Shows::Script), "echo 1").unwrap().info.unwrap();
        table.interpreter = Some(Interpreter::Python);
        let back = Pick::of_spec(&table);
        assert_eq!(back.interpreter, Some(Interpreter::Python));
        let again = spec(&back, "echo 1").unwrap();
        assert_eq!(again.interpreter, Some(Interpreter::Python));
    }

    /// One disk of this PC: its system's path first, one entry for each device, no `/boot`, nothing under 1 GB.
    #[test]
    fn this_pc_lists_each_disk_once_with_the_system_first() {
        let read = vec![
            (
                "/dev/nvme0n1p2".to_string(),
                "/".to_string(),
                512_000_000_000,
            ),
            (
                "/dev/nvme0n1p2".to_string(),
                "/home".to_string(),
                512_000_000_000,
            ),
            (
                "/dev/nvme0n1p2".to_string(),
                "/var/log".to_string(),
                512_000_000_000,
            ),
            (
                "/dev/nvme0n1p1".to_string(),
                "/boot".to_string(),
                512_000_000,
            ),
            (
                "/dev/nvme0n1p1".to_string(),
                "/boot/efi".to_string(),
                512_000_000,
            ),
            (
                "/dev/sdb1".to_string(),
                "/data".to_string(),
                2_000_000_000_000,
            ),
            ("tmpfs".to_string(), "/dev/shm".to_string(), 500_000_000),
        ];
        let list = offered_disks(&read, "/");
        let shown: Vec<(&str, bool)> = list
            .iter()
            .map(|disk| (disk.mount.as_str(), disk.system))
            .collect();
        assert_eq!(shown, [("/", true), ("/data", false)]);
        assert_eq!(list[0].name, "512 GB, /");
        assert_eq!(list[1].name, "2000 GB, /data");
    }

    /// Where the system's device is not mounted at its own path, the shortest path of a device wins.
    #[test]
    fn a_device_is_listed_once_at_its_shortest_path() {
        let read = vec![
            (
                "/dev/sda1".to_string(),
                "/mnt/a/deep".to_string(),
                300_000_000_000,
            ),
            (
                "/dev/sda1".to_string(),
                "/mnt/a".to_string(),
                300_000_000_000,
            ),
            ("/dev/sdc1".to_string(), "/".to_string(), 500_000_000_000),
        ];
        let shown: Vec<String> = offered_disks(&read, "/")
            .into_iter()
            .map(|disk| disk.mount)
            .collect();
        assert_eq!(shown, ["/", "/mnt/a"]);
    }

    /// Windows: each drive is a disk, the system's drive first.
    #[test]
    fn windows_lists_each_drive_with_the_system_drive_first() {
        let read = vec![
            ("D:".to_string(), "D:\\".to_string(), 1_000_000_000_000),
            ("C:".to_string(), "C:\\".to_string(), 500_000_000_000),
            (String::new(), "E:\\".to_string(), 500_000_000),
        ];
        let list = offered_disks(&read, "C:\\");
        let shown: Vec<&str> = list.iter().map(|disk| disk.mount.as_str()).collect();
        assert_eq!(shown, ["C:\\", "D:\\"]);
        assert_eq!(list[0].name, "500 GB, C:\\");
        assert_eq!(list[1].name, "1000 GB, D:\\");
    }

    /// A stored disk that is not here now stays on the list, marked, and is not replaced by the list.
    #[test]
    fn a_stored_disk_that_is_not_here_now_is_kept_and_marked() {
        let list = offered_disks(&[], "/");
        let kept = offered_with_stored(list, Some("/mnt/old"));
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].mount, "/mnt/old");
        assert_eq!(kept[0].name, "/mnt/old, not here now");
        let here = vec![DiskChoice {
            mount: "/".into(),
            name: "512 GB, /".into(),
            system: true,
        }];
        assert_eq!(offered_with_stored(here.clone(), Some("/")), here);
    }
}
