//! Reading one desktop entry, by the Desktop Entry Specification: the keys of
//! its `[Desktop Entry]` group, the values in the language of the PC, and the
//! words of its `Exec` line. Nothing here is ever given to a shell.

use std::collections::HashMap;

/// The keys of the `[Desktop Entry]` group, each with the value as written.
#[derive(Debug, Default)]
pub struct Entry(HashMap<String, String>);

/// The longest desktop entry that is read.
pub const ENTRY_BYTES: u64 = 256 * 1024;
/// The longest `Exec` line, and the most words in it, that are taken.
const EXEC_BYTES: usize = 4096;
const EXEC_WORDS: usize = 64;

impl Entry {
    /// The `[Desktop Entry]` group of `text`. A line that is not `key=value` is
    /// passed over, and of a key written twice the first counts.
    pub fn parse(text: &str) -> Self {
        let mut keys = HashMap::new();
        let mut inside = false;
        for line in text.lines() {
            let line = line.trim_start_matches('\u{feff}').trim();
            if line.starts_with('[') {
                inside = line == "[Desktop Entry]";
                continue;
            }
            if !inside || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                keys.entry(key.trim_end().to_string())
                    .or_insert_with(|| value.trim_start().to_string());
            }
        }
        Self(keys)
    }

    /// The value of `key` with its escapes read.
    pub fn string(&self, key: &str) -> Option<String> {
        self.0.get(key).map(|value| unescaped(value))
    }

    /// The value of `key` in the first of the `languages` it is written in,
    /// else the one without a language.
    pub fn local(&self, key: &str, languages: &[String]) -> Option<String> {
        languages
            .iter()
            .find_map(|language| self.string(&format!("{key}[{language}]")))
            .or_else(|| self.string(key))
    }

    /// The `;` list of `key` in the first of the `languages` it is written in,
    /// else the one without a language. Only the Linux desktop entries use it.
    #[cfg(target_os = "linux")]
    pub fn local_list(&self, key: &str, languages: &[String]) -> Vec<String> {
        languages
            .iter()
            .map(|language| self.list(&format!("{key}[{language}]")))
            .find(|list| !list.is_empty())
            .unwrap_or_else(|| self.list(key))
    }

    /// Only the Linux desktop entries read flags.
    #[cfg(target_os = "linux")]
    pub fn flag(&self, key: &str) -> bool {
        self.0.get(key).is_some_and(|value| value.trim() == "true")
    }

    /// The parts of a `;` list.
    pub fn list(&self, key: &str) -> Vec<String> {
        let Some(value) = self.0.get(key) else {
            return Vec::new();
        };
        let mut parts = vec![String::new()];
        let mut chars = value.chars();
        while let Some(c) = chars.next() {
            match c {
                ';' => parts.push(String::new()),
                '\\' => {
                    let next = chars.next();
                    let part = parts.last_mut().expect("never empty");
                    match next {
                        Some(';') => part.push(';'),
                        Some(other) => {
                            part.push('\\');
                            part.push(other);
                        }
                        None => part.push('\\'),
                    }
                }
                other => parts.last_mut().expect("never empty").push(other),
            }
        }
        parts
            .into_iter()
            .map(|part| unescaped(&part))
            .filter(|part| !part.is_empty())
            .collect()
    }
}

/// `\s`, `\n`, `\t`, `\r` and `\\`; any other backslash stays.
fn unescaped(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// The names a value may be written under for the language settings of this
/// PC, the best first. `language` is the `LANGUAGE` list, `locale` the locale
/// that is set for messages, such as `de_DE.UTF-8@euro`.
pub fn languages(language: Option<&str>, locale: Option<&str>) -> Vec<String> {
    let locale = locale.unwrap_or_default();
    if matches!(locale.split('.').next(), Some("" | "C" | "POSIX")) {
        return Vec::new();
    }
    let preferred = language.unwrap_or_default().split(':');
    let mut names: Vec<String> = Vec::new();
    for one in preferred.chain([locale]) {
        let (rest, modifier) = one
            .split_once('@')
            .map_or((one, None), |(a, b)| (a, Some(b)));
        let rest = rest.split('.').next().unwrap_or_default();
        let (lang, country) = rest
            .split_once('_')
            .map_or((rest, None), |(a, b)| (a, Some(b)));
        if lang.is_empty() || lang == "C" || lang == "POSIX" {
            continue;
        }
        let with_country = country.map(|c| format!("{lang}_{c}"));
        let candidates = [
            with_country
                .as_ref()
                .zip(modifier)
                .map(|(l, m)| format!("{l}@{m}")),
            with_country.clone(),
            modifier.map(|m| format!("{lang}@{m}")),
            Some(lang.to_string()),
        ];
        for name in candidates.into_iter().flatten() {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// The words of an `Exec` value (its string escapes already read), with the
/// field codes taken out. Double quotes and, as desktops read them, single
/// quotes group words. None: the line cannot be taken as it is.
pub fn exec_words(exec: &str) -> Option<Vec<String>> {
    if exec.len() > EXEC_BYTES || exec.contains('\0') {
        return None;
    }
    let mut words: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | '\n' | '\r' => words.extend(word.take()),
            '"' => {
                let word = word.get_or_insert_with(String::new);
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            escaped @ ('"' | '`' | '$' | '\\') => word.push(escaped),
                            other => {
                                word.push('\\');
                                word.push(other);
                            }
                        },
                        other => word.push(other),
                    }
                }
            }
            '\'' => {
                let word = word.get_or_insert_with(String::new);
                loop {
                    match chars.next()? {
                        '\'' => break,
                        other => word.push(other),
                    }
                }
            }
            '\\' => word.get_or_insert_with(String::new).push(chars.next()?),
            other => word.get_or_insert_with(String::new).push(other),
        }
    }
    words.extend(word);
    let mut taken = Vec::with_capacity(words.len());
    for word in words {
        let (stripped, had_code) = without_field_codes(&word)?;
        // A word that was only a field code stands for nothing.
        if !(had_code && stripped.is_empty()) {
            taken.push(stripped);
        }
    }
    let program = taken.first()?;
    (taken.len() <= EXEC_WORDS && !program.is_empty() && !program.contains('=')).then_some(taken)
}

/// `word` without its field codes, and whether it had one. `%%` is a percent
/// sign; a code the specification does not know makes the line unusable.
fn without_field_codes(word: &str) -> Option<(String, bool)> {
    let mut out = String::with_capacity(word.len());
    let mut had = false;
    let mut chars = word.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            '%' => out.push('%'),
            'f' | 'F' | 'u' | 'U' | 'i' | 'c' | 'k' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm' => {
                had = true;
            }
            _ => return None,
        }
    }
    Some((out, had))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(exec: &str) -> Vec<String> {
        exec_words(exec).expect("a usable line")
    }

    #[test]
    fn only_the_desktop_entry_group_counts_and_the_first_of_a_key() {
        let entry = Entry::parse(
            "# a comment\nName=Before\n[Desktop Entry]\nName = Right\nName=Second\n\
             Comment=a=b\n#Exec=no\n[Desktop Action new]\nName=Other\nExec=other\n",
        );
        assert_eq!(entry.string("Name").as_deref(), Some("Right"));
        assert_eq!(entry.string("Comment").as_deref(), Some("a=b"));
        assert_eq!(entry.string("Exec"), None);
    }

    #[test]
    fn escapes_and_lists_are_read() {
        let entry = Entry::parse(
            "[Desktop Entry]\nName=a\\sb\\tc\\\\d\\x\nCategories=Game;Action\\;Fun;;\n",
        );
        assert_eq!(entry.string("Name").as_deref(), Some("a b\tc\\d\\x"));
        assert_eq!(entry.list("Categories"), ["Game", "Action;Fun"]);
        assert!(entry.list("Keywords").is_empty());
    }

    #[test]
    fn a_name_comes_in_the_language_of_the_pc() {
        let entry = Entry::parse(
            "[Desktop Entry]\nName=Files\nName[de]=Dateien\nName[pt_BR]=Arquivos\nName[sr@latin]=Datoteke\n",
        );
        let name = |language, locale| entry.local("Name", &languages(language, locale)).unwrap();
        assert_eq!(name(None, Some("de_DE.UTF-8")), "Dateien");
        assert_eq!(name(None, Some("pt_BR.utf8")), "Arquivos");
        assert_eq!(name(None, Some("sr_RS@latin")), "Datoteke");
        assert_eq!(name(None, Some("fr_FR.UTF-8")), "Files");
        assert_eq!(name(Some("fr:de"), Some("en_US.UTF-8")), "Dateien");
        // The plain C locale means no translation, whatever LANGUAGE says.
        assert_eq!(name(Some("de"), Some("C.UTF-8")), "Files");
        assert_eq!(name(Some("de"), None), "Files");
    }

    #[test]
    fn exec_is_split_into_words_as_the_specification_quotes_them() {
        assert_eq!(words("firefox %u"), ["firefox"]);
        assert_eq!(
            words("\"/opt/My App/run\" --new \"\" %F"),
            ["/opt/My App/run", "--new", ""]
        );
        // As read from the file: \" \` \$ and \\ inside quotes.
        assert_eq!(
            words(r#"app "say \"hi\"" "\$HOME \` \\""#),
            ["app", "say \"hi\"", "$HOME ` \\"]
        );
        assert_eq!(words("sh -c 'echo \"a b\"'"), ["sh", "-c", "echo \"a b\""]);
        assert_eq!(
            words(r"wine C:\\games\\x\ y.lnk"),
            ["wine", r"C:\games\x y.lnk"]
        );
        assert_eq!(words("a  \t b"), ["a", "b"]);
    }

    #[test]
    fn nothing_that_looks_like_a_shell_is_run_as_one() {
        assert_eq!(
            words("app ; rm -rf ~ | cat > x && $(boom)"),
            [
                "app", ";", "rm", "-rf", "~", "|", "cat", ">", "x", "&&", "$(boom)"
            ]
        );
    }

    #[test]
    fn field_codes_are_taken_out_and_a_double_percent_is_one() {
        assert_eq!(words("app %i %c %k %d %D %n %N %v %m %f"), ["app"]);
        assert_eq!(
            words("app --url=%u 100%% @@u %U @@"),
            ["app", "--url=", "100%", "@@u", "@@"]
        );
        assert_eq!(words("app %%u"), ["app", "%u"]);
    }

    #[test]
    fn a_line_that_cannot_be_taken_is_refused() {
        for exec in [
            "",
            "   ",
            "%U",
            "\"open",
            "a 'open",
            "a \\",
            "app %q",
            "app 50%",
            "VAR=1 app",
            "a\0b",
        ] {
            assert_eq!(exec_words(exec), None, "{exec:?}");
        }
        assert_eq!(exec_words(&"a ".repeat(100)), None, "too many words");
        assert_eq!(exec_words(&"a".repeat(5000)), None, "too long");
    }
}
