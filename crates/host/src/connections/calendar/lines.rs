//! The lines of a calendar file: folded lines joined, CRLF or LF, parameters with
//! quotes, and the escapes of a text value. Bytes that are not UTF-8 become U+FFFD.
//! Pure: text in, properties out.

/// One property: its name in capitals, its parameters (names in capitals) and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prop {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub value: String,
}

impl Prop {
    /// The value of a parameter, the first one when it has several.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// Every property of the text, in order. Lines that do not have a name and a colon are
/// left out.
pub fn parse(bytes: &[u8]) -> Vec<Prop> {
    let text = String::from_utf8_lossy(bytes);
    let mut logical: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        match line.strip_prefix([' ', '\t']) {
            Some(rest) => {
                if let Some(last) = logical.last_mut() {
                    last.push_str(rest);
                }
            }
            None => logical.push(line.to_string()),
        }
    }
    logical.iter().filter_map(|line| parse_line(line)).collect()
}

fn parse_line(line: &str) -> Option<Prop> {
    let name_end = line.find([';', ':'])?;
    let name = line[..name_end].trim().to_ascii_uppercase();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let mut rest = &line[name_end..];
    let mut params = Vec::new();
    while let Some(after_semi) = rest.strip_prefix(';') {
        let key_end = after_semi.find(['=', ':', ';'])?;
        if !after_semi[key_end..].starts_with('=') {
            return None;
        }
        let key = after_semi[..key_end].to_ascii_uppercase();
        let (first, mut tail) = take_param_value(&after_semi[key_end + 1..])?;
        while let Some(more) = tail.strip_prefix(',') {
            let (_, after) = take_param_value(more)?;
            tail = after;
        }
        params.push((key, first.to_string()));
        rest = tail;
    }
    let value = rest.strip_prefix(':')?;
    Some(Prop {
        name,
        params,
        value: value.to_string(),
    })
}

/// One parameter value, quoted or not, and what follows it.
fn take_param_value(text: &str) -> Option<(&str, &str)> {
    if let Some(quoted) = text.strip_prefix('"') {
        let end = quoted.find('"')?;
        Some((&quoted[..end], &quoted[end + 1..]))
    } else {
        let end = text.find([',', ';', ':']).unwrap_or(text.len());
        Some((&text[..end], &text[end..]))
    }
}

/// A text value with its escapes undone: `\n` and `\N` are new lines, `\,` `\;` `\\`
/// are the character itself; any other backslash stays as it is.
pub fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') | Some('N') => out.push('\n'),
            Some(c @ (',' | ';' | '\\')) => out.push(c),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
#[path = "lines_tests.rs"]
mod tests;
