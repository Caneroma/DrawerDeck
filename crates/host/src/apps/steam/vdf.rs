//! Reader for Steam's text files (`libraryfolders.vdf`, `appmanifest_*.acf`): nested
//! `"key" "value"` and `"key" { ... }`, with `//` comments and the escapes `\\ \" \n \t`.
//! It only reads; a file over 4 MB, nested deeper than 16 or not of this form is no answer.

/// The most bytes of one file that are read.
pub const LIMIT: usize = 4 << 20;
const DEPTH: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Text(String),
    Map(Vec<(String, Node)>),
}

/// One entry of a file or of a map: its key and its value, in the order the file has them.
pub type Entries = Vec<(String, Node)>;

enum Token {
    Text(String),
    Open,
    Close,
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close),
            '"' => {
                let mut word = String::new();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => word.push(match chars.next()? {
                            'n' => '\n',
                            't' => '\t',
                            other => other,
                        }),
                        other => word.push(other),
                    }
                }
                out.push(Token::Text(word));
            }
            '/' if chars.peek() == Some(&'/') => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

fn entries(tokens: &[Token], at: &mut usize, depth: usize) -> Option<Entries> {
    let mut out = Entries::new();
    while let Some(Token::Text(key)) = tokens.get(*at) {
        *at += 1;
        let value = match tokens.get(*at)? {
            Token::Text(text) => {
                *at += 1;
                Node::Text(text.clone())
            }
            Token::Open if depth < DEPTH => {
                *at += 1;
                let inner = entries(tokens, at, depth + 1)?;
                if !matches!(tokens.get(*at), Some(Token::Close)) {
                    return None;
                }
                *at += 1;
                Node::Map(inner)
            }
            _ => return None,
        };
        out.push((key.clone(), value));
    }
    Some(out)
}

/// The entries of a whole file, or none when it is not of this form.
pub fn parse(text: &str) -> Option<Entries> {
    if text.len() > LIMIT {
        return None;
    }
    let tokens = tokens(text)?;
    let mut at = 0;
    let top = entries(&tokens, &mut at, 0)?;
    (at == tokens.len()).then_some(top)
}

/// The value of the first entry with this key (keys are not case sensitive).
pub fn get<'a>(entries: &'a [(String, Node)], key: &str) -> Option<&'a Node> {
    entries
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(key))
        .map(|(_, node)| node)
}

/// The text of an entry, when its value is text.
pub fn text<'a>(entries: &'a [(String, Node)], key: &str) -> Option<&'a str> {
    match get(entries, key)? {
        Node::Text(text) => Some(text),
        Node::Map(_) => None,
    }
}

/// The entries of an entry, when its value is a map.
pub fn map<'a>(entries: &'a [(String, Node)], key: &str) -> Option<&'a [(String, Node)]> {
    match get(entries, key)? {
        Node::Map(inner) => Some(inner),
        Node::Text(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_keys_values_escapes_and_comments_are_read() {
        let file = "\"AppState\"\n{\n\t// a note\n\t\"appid\"\t\"100\"\n\t\"name\" \"Moss \\\"Keep\\\"\"\n\t\"Sub\" { \"path\" \"D:\\\\Games\" }\n}\n";
        let top = parse(file).unwrap();
        let app = map(&top, "appstate").unwrap();
        assert_eq!(text(app, "AppID"), Some("100"));
        assert_eq!(text(app, "name"), Some("Moss \"Keep\""));
        assert_eq!(text(map(app, "Sub").unwrap(), "path"), Some("D:\\Games"));
    }

    #[test]
    fn a_file_that_is_not_of_this_form_is_no_answer() {
        assert!(parse("\"a\" \"b").is_none());
        assert!(parse("\"a\" { \"b\" \"c\"").is_none());
        assert!(parse("\"a\" \"b\" }").is_none());
        assert!(parse("a b").is_none());
        let deep = format!("{}\"x\" \"y\"{}", "\"k\" {".repeat(17), "}".repeat(17));
        assert!(parse(&deep).is_none());
        let long = format!("\"a\" \"{}\"", "x".repeat(LIMIT));
        assert!(parse(&long).is_none());
    }
}
