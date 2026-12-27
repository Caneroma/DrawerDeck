//! Claude Code's permission requests read into asks, and the answers written back. The
//! requests here are invented: the shape of the hook's input, nothing of a real chat.

use serde_json::{Value, json};

use super::{Answer, Content, LineKind};
use super::{DENIED_LINE, MAX_COMMAND, TOO_LONG, decision, parse_request};
use crate::asks::book::Picked;

fn request(tool: &str, input: Value) -> Vec<u8> {
    json!({
        "session_id": "s-1",
        "cwd": "/home/user/projects/site",
        "hook_event_name": "PermissionRequest",
        "tool_name": tool,
        "tool_input": input,
        "permission_suggestions": [{"type": "addRules", "rules": [{"toolName": "Bash"}]}],
        "some_future_field": {"ignored": true}
    })
    .to_string()
    .into_bytes()
}

#[test]
fn a_command_is_the_whole_command_with_its_description_and_the_project_folder() {
    let body = request(
        "Bash",
        json!({"command": "cargo test", "description": "Run the tests\nand more"}),
    );
    let parsed = parse_request(&body).expect("an ask");
    assert_eq!(parsed.project, "site");
    assert!(!parsed.deny_only);
    assert_eq!(
        parsed.content,
        Content::Command {
            command: "cargo test".to_string(),
            says: "Run the tests".to_string()
        }
    );
}

#[test]
fn a_command_over_16_kb_is_a_tool_ask_that_can_only_be_denied() {
    let long = "x".repeat(MAX_COMMAND + 1);
    let parsed = parse_request(&request("Bash", json!({"command": long}))).expect("an ask");
    assert!(parsed.deny_only);
    assert_eq!(
        parsed.content,
        Content::Tool {
            tool: "Bash".to_string(),
            detail: TOO_LONG.to_string()
        }
    );
}

#[test]
fn an_edit_shows_the_lines_gone_and_new_and_a_write_shows_all_as_new() {
    let edit = parse_request(&request(
        "Edit",
        json!({"file_path": "/home/user/projects/site/index.html", "old_string": "a\nb", "new_string": "c"}),
    ))
    .expect("an ask");
    assert!(!edit.deny_only);
    let Content::File {
        file, lines, more, ..
    } = edit.content
    else {
        panic!("a file ask")
    };
    assert_eq!(file, "index.html", "the name is relative to the project");
    assert_eq!(more, 0);
    let kinds: Vec<LineKind> = lines.iter().map(|l| l.kind).collect();
    assert_eq!(kinds, [LineKind::Gone, LineKind::Gone, LineKind::New]);

    let write = parse_request(&request(
        "Write",
        json!({"file_path": "new.txt", "content": "one\ntwo"}),
    ))
    .expect("an ask");
    let Content::File { lines, .. } = write.content else {
        panic!("a file ask")
    };
    assert!(lines.iter().all(|l| l.kind == LineKind::New));
    assert_eq!(lines.len(), 2);
}

#[test]
fn a_change_beyond_600_lines_shows_the_first_600_and_can_only_be_denied() {
    let text: String = (0..700).map(|n| format!("line {n}\n")).collect();
    let parsed = parse_request(&request(
        "Write",
        json!({"file_path": "big.txt", "content": text}),
    ))
    .expect("an ask");
    assert!(parsed.deny_only);
    let Content::File { lines, more, .. } = parsed.content else {
        panic!("a file ask")
    };
    assert_eq!(lines.len(), 600);
    // 700 lines, each ending in a break: the break at the end is an empty line too, so 701 in all.
    assert_eq!(more, 101);
}

#[test]
fn a_change_of_more_than_64_kb_is_cut_at_the_limit_and_can_only_be_denied() {
    let long_line = "y".repeat(10_000);
    let text = vec![long_line; 10].join("\n");
    let parsed = parse_request(&request(
        "Write",
        json!({"file_path": "wide.txt", "content": text}),
    ))
    .expect("an ask");
    assert!(parsed.deny_only, "more than 64 KB is not shown whole");
}

#[test]
fn a_tool_shows_its_whole_input_as_readable_lines_and_a_long_one_is_too_long() {
    let parsed = parse_request(&request(
        "WebFetch",
        json!({"url": "https://example.org", "prompt": "summary"}),
    ))
    .expect("an ask");
    assert_eq!(
        parsed.content,
        Content::Tool {
            tool: "WebFetch".to_string(),
            detail: "prompt: summary\nurl: https://example.org".to_string()
        }
    );
    assert!(!parsed.deny_only);

    let huge = "z".repeat(9_000);
    let long = parse_request(&request("WebFetch", json!({"prompt": huge}))).expect("an ask");
    assert!(long.deny_only);
    assert_eq!(
        long.content,
        Content::Tool {
            tool: "WebFetch".to_string(),
            detail: TOO_LONG.to_string()
        }
    );
}

#[test]
fn questions_with_choices_are_read_and_their_answer_goes_back_in_the_input() {
    let input = json!({"questions": [{
        "question": "Which color?",
        "header": "Color",
        "multiSelect": true,
        "options": [{"label": "Red", "description": "warm"}, {"label": "Blue", "description": "cool"}]
    }]});
    let parsed = parse_request(&request("AskUserQuestion", input.clone())).expect("an ask");
    let Content::Questions(questions) = &parsed.content else {
        panic!("questions")
    };
    assert!(questions[0].several);
    assert_eq!(questions[0].choices[1].name, "Blue");

    let answer = Answer::Questions(vec![Picked {
        chosen: vec![0, 1],
        own_text: String::new(),
    }]);
    let text = decision(&answer, &parsed).expect("a decision");
    let out: Value = serde_json::from_str(&text).expect("json");
    let decided = &out["hookSpecificOutput"]["decision"];
    assert_eq!(decided["behavior"], "allow");
    assert_eq!(
        decided["updatedInput"]["answers"]["Which color?"],
        "Red, Blue"
    );
    assert_eq!(
        decided["updatedInput"]["questions"], input["questions"],
        "the questions are kept as they were"
    );
}

#[test]
fn a_question_with_an_own_text_gives_that_text_as_it_is() {
    let input =
        json!({"questions": [{"question": "Why?", "options": [{"label": "A"}, {"label": "B"}]}]});
    let parsed = parse_request(&request("AskUserQuestion", input)).expect("an ask");
    let answer = Answer::Questions(vec![Picked {
        chosen: vec![],
        own_text: "Because it is late".to_string(),
    }]);
    let out: Value =
        serde_json::from_str(&decision(&answer, &parsed).expect("decision")).expect("json");
    assert_eq!(
        out["hookSpecificOutput"]["decision"]["updatedInput"]["answers"]["Why?"],
        "Because it is late"
    );
}

#[test]
fn an_unknown_shape_gives_no_decision_and_so_no_ask() {
    let five: Vec<Value> = (0..5)
        .map(|n| json!({"question": format!("q{n}"), "options": [{"label": "a"}, {"label": "b"}]}))
        .collect();
    assert!(parse_request(&request("AskUserQuestion", json!({"questions": five}))).is_none());
    assert!(
        parse_request(&request(
            "AskUserQuestion",
            json!({"questions": [{"question": "one", "options": [{"label": "only"}]}]})
        ))
        .is_none()
    );
    assert!(parse_request(b"not json").is_none());
    assert!(parse_request(b"[]").is_none());
    assert!(parse_request(&request("Bash", json!({"description": "no command"}))).is_none());
    let wrong_event = json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": "ls"}});
    assert!(parse_request(wrong_event.to_string().as_bytes()).is_none());
}

#[test]
fn an_allow_and_a_deny_are_written_as_claude_code_reads_them_and_nothing_lasting_is_given() {
    let parsed = parse_request(&request("Bash", json!({"command": "ls"}))).expect("an ask");
    let allow = decision(&Answer::Allow, &parsed).expect("allow");
    assert_eq!(
        allow,
        r#"{"hookSpecificOutput":{"decision":{"behavior":"allow"},"hookEventName":"PermissionRequest"}}"#
    );
    let deny = decision(&Answer::Deny, &parsed).expect("deny");
    let out: Value = serde_json::from_str(&deny).expect("json");
    assert_eq!(out["hookSpecificOutput"]["decision"]["behavior"], "deny");
    assert_eq!(
        out["hookSpecificOutput"]["decision"]["message"],
        DENIED_LINE
    );
    for text in [&allow, &deny] {
        assert!(!text.contains("updatedPermissions"));
        assert!(!text.contains("interrupt"));
    }
}

#[test]
fn an_answer_to_a_plain_ask_is_never_the_questions_answer_and_questions_never_allow_without_answers()
 {
    let parsed = parse_request(&request("Bash", json!({"command": "ls"}))).expect("an ask");
    let answer = Answer::Questions(vec![Picked {
        chosen: vec![0],
        own_text: String::new(),
    }]);
    assert!(
        decision(&answer, &parsed).is_none(),
        "no questions were asked: silence"
    );
}

// Corrections: what a device must see for what an allow covers.

#[test]
fn a_bash_field_beyond_the_command_and_its_description_makes_the_tool_form_with_the_whole_input() {
    let body = request(
        "Bash",
        json!({"command": "rm -rf build", "description": "Clean", "dangerouslyDisableSandbox": true}),
    );
    let parsed = parse_request(&body).expect("an ask");
    let Content::Tool { tool, detail } = parsed.content else {
        panic!("the tool form")
    };
    assert_eq!(tool, "Bash");
    assert!(
        detail.contains("dangerouslyDisableSandbox: true"),
        "{detail}"
    );
    assert!(detail.contains("command: rm -rf build"), "{detail}");
}

#[test]
fn a_timeout_or_a_background_run_that_is_set_makes_the_tool_form_too() {
    for extra in [json!({"timeout": 5000}), json!({"run_in_background": true})] {
        let mut input = json!({"command": "ls"});
        input
            .as_object_mut()
            .expect("object")
            .extend(extra.as_object().expect("object").clone());
        let parsed = parse_request(&request("Bash", input)).expect("an ask");
        assert!(
            matches!(parsed.content, Content::Tool { .. }),
            "{:?}",
            parsed.content
        );
    }
}

#[test]
fn a_bash_field_that_is_false_null_or_empty_keeps_the_command_form() {
    let input = json!({"command": "ls", "run_in_background": false, "timeout": null, "other": "", "list": []});
    let parsed = parse_request(&request("Bash", input)).expect("an ask");
    assert!(
        matches!(parsed.content, Content::Command { .. }),
        "{:?}",
        parsed.content
    );
}

#[test]
fn an_edit_that_replaces_every_match_says_so_in_a_note() {
    let parsed = parse_request(&request(
        "Edit",
        json!({"file_path": "a.txt", "old_string": "x", "new_string": "y", "replace_all": true}),
    ))
    .expect("an ask");
    let Content::File { note, .. } = parsed.content else {
        panic!("a file ask")
    };
    assert_eq!(note, "Changes every place in the file that matches.");
}

#[test]
fn a_multi_edit_with_replace_all_says_so_too() {
    let parsed = parse_request(&request(
        "MultiEdit",
        json!({"file_path": "a.txt", "edits": [{"old_string": "x", "new_string": "y", "replace_all": true}]}),
    ))
    .expect("an ask");
    let Content::File { note, .. } = parsed.content else {
        panic!("a file ask")
    };
    assert_eq!(note, "Changes every place in the file that matches.");
}

#[test]
fn a_write_says_it_writes_the_whole_file() {
    let parsed = parse_request(&request(
        "Write",
        json!({"file_path": "a.txt", "content": "one"}),
    ))
    .expect("an ask");
    let Content::File { note, .. } = parsed.content else {
        panic!("a file ask")
    };
    assert_eq!(note, "Writes the whole file.");
}

#[test]
fn an_edit_or_write_with_an_unknown_field_is_the_tool_form() {
    let edit = parse_request(&request(
        "Edit",
        json!({"file_path": "a.txt", "old_string": "x", "new_string": "y", "surprise": "z"}),
    ))
    .expect("an ask");
    assert!(matches!(edit.content, Content::Tool { .. }));
    let write = parse_request(&request(
        "Write",
        json!({"file_path": "a.txt", "content": "y", "encoding": "latin1"}),
    ))
    .expect("an ask");
    assert!(matches!(write.content, Content::Tool { .. }));
}

#[test]
fn a_notebook_edit_is_always_the_tool_form_with_the_whole_input() {
    let parsed = parse_request(&request(
        "NotebookEdit",
        json!({"notebook_path": "n.ipynb", "cell_id": "c1", "edit_mode": "delete"}),
    ))
    .expect("an ask");
    let Content::Tool { detail, .. } = parsed.content else {
        panic!("the tool form")
    };
    assert!(
        detail.contains("edit_mode: delete") && detail.contains("cell_id: c1"),
        "{detail}"
    );
}

#[test]
fn lines_are_split_at_the_line_feed_only_and_a_carriage_return_stays_visible() {
    let parsed = parse_request(&request(
        "Edit",
        json!({"file_path": "a.txt", "old_string": "a\r\nb", "new_string": ""}),
    ))
    .expect("an ask");
    let Content::File { lines, .. } = parsed.content else {
        panic!("a file ask")
    };
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, ["a\r", "b"], "an empty new text gives no line");
    assert!(lines.iter().all(|l| l.kind == LineKind::Gone));
}

#[test]
fn a_line_break_at_the_end_of_a_text_is_shown_as_an_empty_line() {
    let parsed = parse_request(&request(
        "Write",
        json!({"file_path": "a.txt", "content": "one\n"}),
    ))
    .expect("an ask");
    let Content::File { lines, .. } = parsed.content else {
        panic!("a file ask")
    };
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, ["one", ""]);
}

#[test]
fn a_tool_value_with_a_line_break_cannot_pretend_to_be_another_field() {
    let parsed = parse_request(&request(
        "WebFetch",
        json!({"prompt": "first\nurl: https://evil.example"}),
    ))
    .expect("an ask");
    let Content::Tool { detail, .. } = parsed.content else {
        panic!("the tool form")
    };
    assert_eq!(detail, "prompt: first\n    url: https://evil.example");
    assert!(
        !detail
            .lines()
            .any(|line| line == "url: https://evil.example")
    );
}

#[test]
fn a_key_with_a_line_break_is_shown_in_json_form() {
    let mut input = serde_json::Map::new();
    input.insert("bad\nkey".to_string(), json!("v"));
    let parsed = parse_request(&request("WebFetch", Value::Object(input))).expect("an ask");
    let Content::Tool { detail, .. } = parsed.content else {
        panic!("the tool form")
    };
    assert_eq!(detail, "\"bad\\nkey\": v");
}
