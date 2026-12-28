//! The lines of `docker ps -a --format json`: one JSON object per container. Only the fields a
//! button shows are read; a line that is not a container of a plain name is left out.

use serde::Deserialize;

/// The Compose label that names a container's project.
const PROJECT_LABEL: &str = "com.docker.compose.project=";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    pub name: String,
    /// The state as Docker words it: running, paused, restarting, exited, dead, created.
    pub state: String,
    /// The status line, for example "Up 3 hours" or "Exited (1) 2 days ago".
    pub status: String,
    pub project: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Row {
    #[serde(default)]
    names: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    labels: String,
}

impl Container {
    pub fn running(&self) -> bool {
        self.state == "running"
    }

    /// The exit code of a stopped container, from its status line ("Exited (1) 2 days ago").
    pub fn exit_code(&self) -> Option<i32> {
        let inside = self.status.split_once('(')?.1.split_once(')')?.0;
        inside.parse().ok()
    }
}

/// True for a name the link may pass to `docker`: a letter or digit, then letters, digits, `_`, `.`, `-`.
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        && name.len() <= 128
}

/// The containers of the output; a line that is not one is skipped.
pub fn lines(text: &str) -> Vec<Container> {
    text.lines()
        .filter_map(|line| serde_json::from_str::<Row>(line).ok())
        .filter_map(|row| {
            let name = row.names.split(',').next()?.trim().to_string();
            if !valid_name(&name) {
                return None;
            }
            let project = row
                .labels
                .split(',')
                .find_map(|label| label.strip_prefix(PROJECT_LABEL))
                .map(str::to_string);
            Some(Container {
                name,
                state: row.state,
                status: row.status,
                project,
            })
        })
        .collect()
}

/// How long a running container has run, in short words: "Up 3 hours" gives "3 h". Empty when
/// the status is not a running one.
pub fn up_for(status: &str) -> String {
    let Some(rest) = status.strip_prefix("Up ") else {
        return String::new();
    };
    let rest = rest.split(" (").next().unwrap_or_default();
    [
        (" hours", " h"),
        (" hour", " h"),
        (" minutes", " min"),
        (" minute", " min"),
        (" seconds", " s"),
        (" second", " s"),
        (" days", " d"),
        (" day", " d"),
    ]
    .iter()
    .fold(rest.to_string(), |text, (from, to)| text.replace(from, to))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_give_names_states_projects_and_skip_what_is_not_plain() {
        let text = concat!(
            r#"{"Names":"web-shop-db","State":"running","Status":"Up 3 hours","Labels":"com.docker.compose.project=web-shop,x=y"}"#,
            "\n",
            r#"{"Names":"web shop; rm","State":"running","Status":"Up 1 hour","Labels":""}"#,
            "\n",
            "not json\n",
            r#"{"Names":"notes","State":"exited","Status":"Exited (1) 2 days ago","Labels":""}"#,
        );
        let found = lines(text);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "web-shop-db");
        assert_eq!(found[0].project.as_deref(), Some("web-shop"));
        assert!(found[0].running());
        assert_eq!(found[1].project, None);
        assert_eq!(found[1].exit_code(), Some(1));
    }

    #[test]
    fn the_names_are_checked_and_the_uptime_is_short() {
        assert!(valid_name("web-shop_db.1"));
        assert!(!valid_name("-web"));
        assert!(!valid_name("a/b"));
        assert!(!valid_name(""));
        assert_eq!(up_for("Up 3 hours"), "3 h");
        assert_eq!(up_for("Up 2 days (healthy)"), "2 d");
        assert_eq!(up_for("Exited (0) 1 minute ago"), "");
    }
}
