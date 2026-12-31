//! An info tile (`kind = "info"`): the table `[macros.info]` says what it shows. It
//! only shows, it is never run. Which fields a kind takes is `Shows::fields`; a
//! path, a date, a provider and a zone stay on the PC (see `MacroDefinition::metadata`:
//! a device learns only the kind of the value, `info_of`).

use std::path::Path;

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::script::{Interpreter, MAX_SCRIPT_BYTES};
use crate::connections::calendar::civil;
use crate::connections::handle::valid_project;
use crate::usage;

/// What a button of the info tile says when it is run.
pub const INFO_NOT_RUN: &str = "An info tile only shows, it is not run";
/// The most characters of a time zone name.
const MAX_ZONE_CHARS: usize = 64;
/// The most parts of a time zone name, joined by `/`: `America/Argentina/Buenos_Aires`.
const MAX_ZONE_PARTS: usize = 3;
/// The most whole numbers a script's `warn_over` may be: 0 to this.
const MAX_SCRIPT_WARN: u32 = 1_000_000;
/// The seconds a script's `every` may be: 10, 60 or 300; none: 60.
const EVERY_SECS: [u32; 3] = [10, 60, 300];
/// The fields a table `[macros.info]` may have, for any kind of info.
const SPEC_FIELDS: [&str; 12] = [
    "shows",
    "path",
    "provider",
    "project",
    "workflow",
    "period",
    "date",
    "zone",
    "warn_over",
    "interpreter",
    "script",
    "every",
];
/// The most characters of a workflow file's name.
const MAX_WORKFLOW_CHARS: usize = 100;

/// What an info tile shows. A new kind is a variant here, a word in `as_str` and
/// `parse`, and its fields in `fields`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shows {
    /// The free space of a disk.
    Disk,
    /// One of a provider's AI limits.
    Limit,
    /// The days until (or since) a date.
    Days,
    /// The time in another city.
    City,
    /// How many pull requests wait for a review in the chosen GitHub projects.
    Reviews,
    /// The state of the builds of my open pull requests.
    Build,
    /// The next meeting of the calendar.
    Meeting,
    /// The last line a script of the person's prints.
    Script,
    /// My open pull requests in the chosen projects, and their checks.
    Pulls,
    /// The newest release of a project, or the run that makes it.
    Release,
    /// The newest run of a workflow of a project.
    Workflow,
    /// The unread issues and mentions of GitHub.
    Inbox,
    /// How many meetings are left today.
    Today,
    /// How many AI chats of a program work and wait.
    Chats,
    /// The newest AI chat of a program.
    NewestChat,
    /// The last alert of the person's own scripts.
    Alert,
    /// Whether the internet of this PC answers, and how fast.
    Internet,
}

impl Shows {
    /// Every kind, in the order the words are listed in.
    pub const ALL: [Shows; 17] = [
        Self::Disk,
        Self::Limit,
        Self::Days,
        Self::City,
        Self::Reviews,
        Self::Build,
        Self::Meeting,
        Self::Script,
        Self::Pulls,
        Self::Release,
        Self::Workflow,
        Self::Inbox,
        Self::Today,
        Self::Chats,
        Self::NewestChat,
        Self::Alert,
        Self::Internet,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Disk => "disk",
            Self::Limit => "limit",
            Self::Days => "days",
            Self::City => "city",
            Self::Reviews => "reviews",
            Self::Build => "build",
            Self::Meeting => "meeting",
            Self::Script => "script",
            Self::Pulls => "pulls",
            Self::Release => "release",
            Self::Workflow => "workflow",
            Self::Inbox => "inbox",
            Self::Today => "today",
            Self::Chats => "chats",
            Self::NewestChat => "newest_chat",
            Self::Alert => "alert",
            Self::Internet => "internet",
        }
    }

    /// The kind a word of the file names; none for a word no kind has.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|shows| shows.as_str() == value)
    }

    /// The fields of `[macros.info]` that belong to this kind, `shows` included.
    fn fields(self) -> &'static [&'static str] {
        match self {
            Self::Disk => &["shows", "path", "warn_over"],
            Self::Limit => &["shows", "provider", "period", "warn_over"],
            Self::Days => &["shows", "date"],
            Self::City => &["shows", "zone"],
            Self::Reviews | Self::Build | Self::Meeting => &["shows"],
            Self::Script => &["shows", "interpreter", "script", "every", "warn_over"],
            Self::Pulls | Self::Inbox | Self::Today | Self::Alert | Self::Internet => &["shows"],
            Self::Release => &["shows", "project"],
            Self::Workflow => &["shows", "project", "workflow"],
            Self::Chats | Self::NewestChat => &["shows", "provider"],
        }
    }
}

/// The words of `shows`, as the message lists them: `disk, limit, ...`.
fn shows_words() -> String {
    Shows::ALL.map(Shows::as_str).join(", ")
}

/// The window of an AI limit: the five hours, the week or the month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Period {
    FiveHours,
    Week,
    Month,
}

impl Period {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FiveHours => "five_hours",
            Self::Week => "week",
            Self::Month => "month",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "five_hours" => Some(Self::FiveHours),
            "week" => Some(Self::Week),
            "month" => Some(Self::Month),
            _ => None,
        }
    }
}

/// The table `[macros.info]` of an info tile. A field that its `shows` does not take is
/// never set (see `check`).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InfoSpec {
    pub shows: Shows,
    /// An absolute path of a disk; none: the system's disk.
    pub path: Option<String>,
    /// The provider of an AI limit or of AI chats: `claude`, `opencode` or `antigravity`.
    pub provider: Option<String>,
    /// A GitHub project, `owner/name`, for a release or a workflow.
    pub project: Option<String>,
    /// The file name of a workflow, such as `ci.yml`; none: every workflow of the project.
    pub workflow: Option<String>,
    pub period: Option<Period>,
    /// A date, `YYYY-MM-DD`, that exists.
    pub date: Option<String>,
    /// A time zone name, such as `Europe/Paris`.
    pub zone: Option<String>,
    /// The shown percent above which the tile needs a look: 1 to 100; for a script, the
    /// first number of its line above which it needs a look: 0 to 1000000.
    pub warn_over: Option<u32>,
    /// The words a script takes, as for a script button.
    pub interpreter: Option<Interpreter>,
    /// The text of a script. Never in a Debug output, an error or a log.
    pub script: Option<String>,
    /// The seconds between two runs of a script: 10, 60 or 300; none: 60.
    pub every: Option<u32>,
}

impl InfoSpec {
    /// The seconds between two runs of a script.
    pub fn every_secs(&self) -> u64 {
        u64::from(self.every.unwrap_or(60))
    }
}

/// The text of a script is never shown, not even in a Debug output.
impl std::fmt::Debug for InfoSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InfoSpec")
            .field("shows", &self.shows)
            .field("path", &self.path)
            .field("provider", &self.provider)
            .field("project", &self.project)
            .field("workflow", &self.workflow)
            .field("period", &self.period)
            .field("date", &self.date)
            .field("zone", &self.zone)
            .field("warn_over", &self.warn_over)
            .field("interpreter", &self.interpreter)
            .field("script", &self.script.as_ref().map(|_| "<hidden>"))
            .field("every", &self.every)
            .finish()
    }
}

/// The range of `warn_over` for a kind: 0 to a million for a script, 1 to 100 otherwise.
fn warn_range(shows: Shows) -> std::ops::RangeInclusive<u32> {
    match shows {
        Shows::Script => 0..=MAX_SCRIPT_WARN,
        _ => 1..=100,
    }
}

/// The table `[macros.info]` as the file has it.
pub(super) fn parse(table: &Table) -> Result<InfoSpec, String> {
    if let Some(key) = table
        .keys()
        .find(|key| !SPEC_FIELDS.contains(&key.as_str()))
    {
        return Err(format!("unknown field 'info.{key}'"));
    }
    let shows = match table.get("shows") {
        None => return Err("field 'info.shows' is required".to_string()),
        Some(Value::String(value)) => Shows::parse(value)
            .ok_or_else(|| format!("field 'info.shows' must be one of {}", shows_words()))?,
        Some(_) => return Err("field 'info.shows' must be a string".to_string()),
    };
    if let Some(key) = table
        .keys()
        .find(|key| !shows.fields().contains(&key.as_str()))
    {
        return Err(format!(
            "field 'info.{key}' is not valid for shows '{}'",
            shows.as_str()
        ));
    }
    let text = |key: &str| -> Result<Option<String>, String> {
        match table.get(key) {
            None => Ok(None),
            Some(Value::String(value)) => Ok(Some(value.clone())),
            Some(_) => Err(format!("field 'info.{key}' must be a string")),
        }
    };
    let period =
        match text("period")? {
            None => None,
            Some(value) => Some(Period::parse(&value).ok_or_else(|| {
                "field 'info.period' must be five_hours, week, or month".to_string()
            })?),
        };
    let warn_over = match table.get("warn_over") {
        None => None,
        Some(Value::Integer(value)) => match u32::try_from(*value) {
            Ok(warn) if warn_range(shows).contains(&warn) => Some(warn),
            _ => return Err(warn_message(shows)),
        },
        Some(_) => return Err(warn_message(shows)),
    };
    let interpreter = match text("interpreter")? {
        None => None,
        Some(value) => Some(Interpreter::parse(&value).ok_or_else(|| {
            "field 'info.interpreter' must be sh, bash, python, powershell, cmd, autohotkey, or node"
                .to_string()
        })?),
    };
    let every = match table.get("every") {
        None => None,
        Some(Value::Integer(value)) if EVERY_SECS.iter().any(|secs| i64::from(*secs) == *value) => {
            Some(*value as u32)
        }
        Some(_) => return Err("field 'info.every' must be 10, 60, or 300 seconds".to_string()),
    };
    let spec = InfoSpec {
        shows,
        path: text("path")?,
        provider: text("provider")?,
        project: text("project")?,
        workflow: text("workflow")?,
        period,
        date: text("date")?,
        zone: text("zone")?,
        warn_over,
        interpreter,
        script: text("script")?,
        every,
    };
    check(&spec)?;
    Ok(spec)
}

/// The rules an info table keeps: only the fields of its kind, the ones it needs,
/// and a valid value for each. Checked again for a definition made in code.
pub(super) fn check(spec: &InfoSpec) -> Result<(), String> {
    let set = [
        ("path", spec.path.is_some()),
        ("provider", spec.provider.is_some()),
        ("project", spec.project.is_some()),
        ("workflow", spec.workflow.is_some()),
        ("period", spec.period.is_some()),
        ("date", spec.date.is_some()),
        ("zone", spec.zone.is_some()),
        ("warn_over", spec.warn_over.is_some()),
        ("interpreter", spec.interpreter.is_some()),
        ("script", spec.script.is_some()),
        ("every", spec.every.is_some()),
    ];
    for (key, is_set) in set {
        if is_set && !spec.shows.fields().contains(&key) {
            return Err(format!(
                "field 'info.{key}' is not valid for shows '{}'",
                spec.shows.as_str()
            ));
        }
    }
    match spec.shows {
        Shows::Disk => {
            if let Some(path) = &spec.path {
                check_path(path)?;
            }
        }
        Shows::Limit => {
            check_provider(spec)?;
            if spec.period.is_none() {
                return Err("field 'info.period' is required".to_string());
            }
        }
        Shows::Chats | Shows::NewestChat => check_provider(spec)?,
        Shows::Release => check_project(spec)?,
        Shows::Workflow => {
            check_project(spec)?;
            if let Some(file) = &spec.workflow {
                check_workflow_file(file)?;
            }
        }
        Shows::Pulls | Shows::Inbox | Shows::Today | Shows::Alert | Shows::Internet => {}
        Shows::Days => {
            let date = spec
                .date
                .as_deref()
                .ok_or_else(|| "field 'info.date' is required".to_string())?;
            if parse_date(date).is_none() {
                return Err("field 'info.date' must be a real date as YYYY-MM-DD".to_string());
            }
        }
        Shows::City => {
            let zone = spec
                .zone
                .as_deref()
                .ok_or_else(|| "field 'info.zone' is required".to_string())?;
            check_zone(zone)?;
        }
        Shows::Reviews | Shows::Build | Shows::Meeting => {}
        Shows::Script => {
            if spec.interpreter.is_none() {
                return Err("field 'info.interpreter' is required".to_string());
            }
            check_script(spec.script.as_deref().unwrap_or_default())?;
            if spec.every.is_some_and(|every| !EVERY_SECS.contains(&every)) {
                return Err("field 'info.every' must be 10, 60, or 300 seconds".to_string());
            }
        }
    }
    if spec
        .warn_over
        .is_some_and(|warn| !warn_range(spec.shows).contains(&warn))
    {
        return Err(warn_message(spec.shows));
    }
    Ok(())
}

/// The provider of an AI limit or of AI chats: one of `usage::PROVIDER_IDS`.
fn check_provider(spec: &InfoSpec) -> Result<(), String> {
    let provider = spec
        .provider
        .as_deref()
        .ok_or_else(|| "field 'info.provider' is required".to_string())?;
    if !usage::PROVIDER_IDS.contains(&provider) {
        return Err(format!(
            "field 'info.provider' must be a provider: {}",
            usage::PROVIDER_IDS.join(", ")
        ));
    }
    Ok(())
}

/// The GitHub project of a release or a workflow: `owner/name`, as the Connections page checks it.
fn check_project(spec: &InfoSpec) -> Result<(), String> {
    let project = spec
        .project
        .as_deref()
        .ok_or_else(|| "field 'info.project' is required".to_string())?;
    if !valid_project(project) {
        return Err("field 'info.project' must be owner/name, such as river-dev/notes".to_string());
    }
    Ok(())
}

/// A workflow's file name: 1 to 100 of letters, digits, `.`, `_` and `-`, ending in `.yml` or `.yaml`.
fn check_workflow_file(file: &str) -> Result<(), String> {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-');
    let ends = file.ends_with(".yml") || file.ends_with(".yaml");
    if file.is_empty() || file.len() > MAX_WORKFLOW_CHARS || !file.bytes().all(plain) || !ends {
        return Err(
            "field 'info.workflow' must be a workflow file name: 1 to 100 letters, digits, '.', '_' or '-', ending in .yml or .yaml"
                .to_string(),
        );
    }
    Ok(())
}

/// The message for a `warn_over` out of its range; it names no value of the script.
fn warn_message(shows: Shows) -> String {
    match shows {
        Shows::Script => {
            format!("field 'info.warn_over' must be a whole number from 0 to {MAX_SCRIPT_WARN}")
        }
        _ => "field 'info.warn_over' must be a whole number from 1 to 100".to_string(),
    }
}

/// A script's text: the checks of a script button, with the field's name in the words.
fn check_script(script: &str) -> Result<(), String> {
    if script.trim().is_empty() {
        return Err("field 'info.script' is required".to_string());
    }
    if script.len() > MAX_SCRIPT_BYTES {
        return Err(format!(
            "field 'info.script' must be at most {MAX_SCRIPT_BYTES} bytes"
        ));
    }
    Ok(())
}

fn check_path(path: &str) -> Result<(), String> {
    if path.is_empty() || !Path::new(path).is_absolute() || path.chars().any(char::is_control) {
        return Err("field 'info.path' must be an absolute path".to_string());
    }
    Ok(())
}

/// A time zone name: 1 to 3 parts of letters, digits, `_`, `+` and `-`, joined by `/`.
/// Only its form is checked; the zone itself is looked up where it is used.
fn check_zone(zone: &str) -> Result<(), String> {
    let parts: Vec<&str> = zone.split('/').collect();
    let plain = |part: &&str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'+' | b'-'))
    };
    if zone.chars().count() > MAX_ZONE_CHARS
        || parts.len() > MAX_ZONE_PARTS
        || !parts.iter().all(plain)
    {
        return Err(format!(
            "field 'info.zone' must be a time zone name such as Europe/Paris (1 to {MAX_ZONE_PARTS} parts, at most {MAX_ZONE_CHARS} characters)"
        ));
    }
    Ok(())
}

/// A date written `YYYY-MM-DD` that exists: its year, month and day.
pub fn parse_date(value: &str) -> Option<(i64, i64, i64)> {
    if value.len() != 10 || value.get(4..5) != Some("-") || value.get(7..8) != Some("-") {
        return None;
    }
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let text = value.get(range)?;
        text.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| text.parse().ok())
            .flatten()
    };
    let year = number(0..4)?;
    let month = number(5..7)?;
    let day = number(8..10)?;
    if !(1..=12).contains(&month) || !(1..=civil::days_in_month(year, month)).contains(&day) {
        return None;
    }
    Some((year, month, day))
}

/// The lines of `[macros.info]` as the file is written, in order.
pub(super) fn lines(spec: &InfoSpec) -> Vec<(&'static str, String)> {
    let mut lines = vec![("shows", quote(spec.shows.as_str()))];
    for (key, value) in [
        ("path", &spec.path),
        ("provider", &spec.provider),
        ("project", &spec.project),
        ("workflow", &spec.workflow),
        ("date", &spec.date),
        ("zone", &spec.zone),
    ] {
        if let Some(value) = value {
            lines.push((key, quote(value)));
        }
    }
    if let Some(period) = spec.period {
        lines.push(("period", quote(period.as_str())));
    }
    if let Some(interpreter) = spec.interpreter {
        lines.push(("interpreter", quote(interpreter.as_str())));
    }
    if let Some(script) = &spec.script {
        lines.push(("script", quote(script)));
    }
    if let Some(every) = spec.every {
        lines.push(("every", every.to_string()));
    }
    if let Some(warn) = spec.warn_over {
        lines.push(("warn_over", warn.to_string()));
    }
    lines
}

fn quote(value: &str) -> String {
    Value::String(value.to_string()).to_string()
}

#[cfg(test)]
#[path = "info_tests.rs"]
mod tests;
