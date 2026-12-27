//! OpenCode's requests and questions read into asks, and the answers written back as the
//! program's own commands. Pure: made-up JSON in the shapes OpenCode's interface describes.

use serde_json::{Value, json};

use crate::asks::book::{Answer, Content, LineKind, Picked};
use crate::asks::claude::{MAX_COMMAND, TOO_LONG};

use super::{
    Whole, key_of, message_tool, permission_content, reply_args, waiting_of_form,
    waiting_of_permission,
};

fn shell_request(source: Option<&str>, resources: &[&str]) -> Value {
    let mut request = json!({
        "id": "per_1",
        "sessionID": "ses_1",
        "action": "shell",
        "resources": resources,
    });
    if let Some(part) = source {
        request["source"] = json!({"type": "tool", "messageID": "msg_1", "id": part});
    }
    request
}

/// The message's tool entry `part`, named `name`, with the given input.
fn whole_of(part: &str, name: &str, input: Value) -> Option<Whole> {
    let body = json!({"data": {"content": [
        {"type": "text", "text": "hi"},
        {"type": "tool", "id": part, "name": name, "state": {"input": input}},
    ]}});
    message_tool(&body, part)
}

fn whole(part: &str, command: &str, description: &str) -> Option<Whole> {
    whole_of(
        part,
        "shell",
        json!({"command": command, "description": description}),
    )
}

#[test]
fn a_shell_request_shows_the_whole_command_and_its_description() {
    let request = shell_request(Some("prt_1"), &["cargo test"]);
    let (content, deny_only) = permission_content(
        &request,
        whole("prt_1", "cargo test --workspace", "Run the tests"),
    )
    .expect("an ask");
    assert_eq!(
        content,
        Content::Command {
            command: "cargo test --workspace".to_string(),
            says: "Run the tests".to_string(),
        }
    );
    assert!(!deny_only);
}

#[test]
fn the_request_message_is_shown_after_the_description() {
    let mut request = shell_request(Some("prt_1"), &["ls"]);
    request["message"] = json!("Why it is needed");
    let (content, _) = permission_content(&request, whole("prt_1", "ls", "List")).expect("ask");
    assert_eq!(
        content,
        Content::Command {
            command: "ls".to_string(),
            says: "List — Why it is needed".to_string(),
        }
    );
}

#[test]
fn other_input_fields_such_as_a_working_folder_make_the_whole_input_the_detail() {
    let request = shell_request(Some("prt_1"), &["ls"]);
    let input = json!({"command": "ls", "workdir": "/elsewhere", "timeout": 5});
    let (content, deny_only) =
        permission_content(&request, whole_of("prt_1", "shell", input)).expect("an ask");
    let Content::Tool { tool, detail } = content else {
        panic!("the tool form");
    };
    assert_eq!(tool, "shell");
    assert!(detail.contains("command: ls"), "{detail}");
    assert!(detail.contains("workdir: /elsewhere"), "{detail}");
    assert!(detail.contains("timeout: 5"), "{detail}");
    assert!(!deny_only, "allowed, it is not too long");
}

#[test]
fn a_tool_entry_that_is_not_shell_is_deny_only_with_the_parts() {
    let request = shell_request(Some("prt_1"), &["ls"]);
    let (content, deny_only) = permission_content(
        &request,
        whole_of("prt_1", "read", json!({"command": "ls"})),
    )
    .expect("an ask");
    assert_eq!(
        content,
        Content::Tool {
            tool: "shell".to_string(),
            detail: "ls".to_string(),
        }
    );
    assert!(deny_only);
}

#[test]
fn a_shell_request_whose_parts_are_not_all_in_its_command_shows_the_parts_and_is_deny_only() {
    let request = shell_request(Some("prt_1"), &["rm", "-rf /x"]);
    let (content, deny_only) =
        permission_content(&request, whole("prt_1", "ls -la", "List")).expect("an ask");
    assert_eq!(
        content,
        Content::Tool {
            tool: "shell".to_string(),
            detail: "rm\n-rf /x".to_string(),
        }
    );
    assert!(deny_only);
}

#[test]
fn a_shell_request_whose_message_cannot_be_read_is_deny_only() {
    let request = shell_request(None, &["git push"]);
    let (content, deny_only) = permission_content(&request, None).expect("an ask");
    assert!(matches!(content, Content::Tool { .. }));
    assert!(deny_only);
    // The message's tool entry is prt_1: asked for the request's prt_9, it is not the command.
    let body = json!({"data": {"content": [
        {"type": "tool", "id": "prt_1", "name": "shell", "state": {"input": {"command": "x"}}},
    ]}});
    assert!(message_tool(&body, "prt_9").is_none());
}

#[test]
fn a_command_longer_than_the_limit_can_only_be_denied() {
    let long = "x".repeat(MAX_COMMAND + 1);
    let request = shell_request(Some("prt_1"), &["x"]);
    let (content, deny_only) =
        permission_content(&request, whole("prt_1", &long, "")).expect("an ask");
    assert_eq!(
        content,
        Content::Tool {
            tool: "shell".to_string(),
            detail: TOO_LONG.to_string(),
        }
    );
    assert!(deny_only);
}

/// An edit request with its metadata; `files` is one entry as OpenCode gives it.
fn edit_request(metadata: Value) -> Value {
    json!({
        "id": "per_2",
        "sessionID": "ses_1",
        "action": "edit",
        "resources": ["/p/a.rs"],
        "metadata": metadata,
    })
}

#[test]
fn an_edit_shows_the_lines_of_its_one_file_patch_as_removed_and_added() {
    let patch = "--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n-old\n+new\n same\n";
    let request = edit_request(json!({"files": [
        {"file": "/p/a.rs", "patch": patch, "additions": 1, "deletions": 1, "status": "modified"},
    ]}));
    let (content, deny_only) = permission_content(&request, None).expect("an ask");
    let Content::File {
        file,
        lines,
        more,
        note,
    } = content
    else {
        panic!("a file change");
    };
    assert_eq!(file, "/p/a.rs");
    assert_eq!(more, 0);
    assert_eq!(note, "");
    assert!(!deny_only);
    let kinds: Vec<(LineKind, &str)> = lines
        .iter()
        .map(|line| (line.kind, line.text.as_str()))
        .collect();
    assert_eq!(kinds, vec![(LineKind::Gone, "old"), (LineKind::New, "new")]);
}

#[test]
fn a_file_name_that_differs_from_the_metadata_path_is_deny_only() {
    let request = edit_request(json!({
        "filepath": "/p/other.rs",
        "files": [{"file": "/p/a.rs", "patch": "@@ -1 +1 @@\n-a\n+b\n"}],
    }));
    let (_, deny_only) = permission_content(&request, None).expect("an ask");
    assert!(deny_only);
    let same = edit_request(json!({
        "filepath": "/p/a.rs",
        "files": [{"file": "/p/a.rs", "patch": "@@ -1 +1 @@\n-a\n+b\n"}],
    }));
    let (_, deny_only) = permission_content(&same, None).expect("an ask");
    assert!(!deny_only);
}

#[test]
fn a_patch_that_opencode_cut_is_deny_only_whatever_it_shows() {
    let request = edit_request(json!({"files": [
        {"file": "/p/a.rs", "patch": "@@ -1 +1 @@\n-a\n+b\n", "more": true},
    ]}));
    let (content, deny_only) = permission_content(&request, None).expect("an ask");
    assert!(matches!(content, Content::Tool { .. }) || deny_only);
    assert!(deny_only);
}

#[test]
fn an_edit_with_no_shown_line_or_an_unknown_header_is_deny_only() {
    for patch in [
        "",
        "rename from a.rs\nrename to b.rs\n",
        "old mode 100644\nnew mode 100755\n",
        "Weird header\n@@ -1 +1 @@\n-a\n+b\n",
    ] {
        let request = edit_request(json!({"files": [{"file": "/p/a.rs", "patch": patch}]}));
        let (_, deny_only) = permission_content(&request, None).expect("an ask");
        assert!(deny_only, "patch {patch:?} can only be denied");
    }
}

#[test]
fn the_known_head_lines_before_the_first_hunk_are_allowed() {
    let patch = "diff --git a/x b/x\nindex 1..2 100644\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b\n";
    let request = edit_request(json!({"files": [{"file": "/p/x", "patch": patch}]}));
    let (content, deny_only) = permission_content(&request, None).expect("an ask");
    assert!(!deny_only);
    assert!(matches!(content, Content::File { .. }));
}

#[test]
fn an_added_or_deleted_file_says_so_in_its_note() {
    let patch = "@@ -0,0 +1 @@\n+a\n";
    let added =
        edit_request(json!({"files": [{"file": "/p/n", "patch": patch, "status": "added"}]}));
    let (content, _) = permission_content(&added, None).expect("ask");
    assert!(matches!(content, Content::File { ref note, .. } if note == "New file"));
    let deleted = edit_request(
        json!({"files": [{"file": "/p/n", "patch": "@@ -1 +0,0 @@\n-a\n", "status": "deleted"}]}),
    );
    let (content, _) = permission_content(&deleted, None).expect("ask");
    assert!(matches!(content, Content::File { ref note, .. } if note == "Deletes the file"));
}

#[test]
fn a_removed_line_that_starts_with_two_dashes_is_one_line_and_not_a_second_file() {
    let request = edit_request(json!({"files": [
        {"file": "/p/q.sql", "patch": "@@ -1 +0,0 @@\n--- x\n"},
    ]}));
    let (content, deny_only) = permission_content(&request, None).expect("an ask");
    let Content::File { lines, .. } = content else {
        panic!("a file change");
    };
    assert!(!deny_only);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].kind, LineKind::Gone);
    assert_eq!(lines[0].text, "-- x");
}

#[test]
fn context_lines_of_a_hunk_are_counted_and_a_count_that_does_not_fit_is_deny_only() {
    let fits = edit_request(json!({"files": [
        {"file": "/p/c", "patch": "@@ -1,2 +1,2 @@\n same\n-old\n+new\n"},
    ]}));
    let (content, deny_only) = permission_content(&fits, None).expect("ask");
    assert!(!deny_only);
    let Content::File { lines, .. } = content else {
        panic!("a file change");
    };
    assert_eq!(lines.len(), 2);
    let short = edit_request(json!({"files": [
        {"file": "/p/c", "patch": "@@ -1,3 +1 @@\n-a\n"},
    ]}));
    let (_, deny_only) = permission_content(&short, None).expect("ask");
    assert!(deny_only, "three old lines were counted, one was there");
}

#[test]
fn an_edit_of_several_files_or_without_a_file_can_only_be_denied() {
    let two = edit_request(json!({"files": [
        {"file": "/p/a.rs", "patch": "@@ -1 +0 @@\n-a\n"},
        {"file": "/p/b.rs", "patch": "@@ -1 +0 @@\n-b\n"},
    ]}));
    let none = edit_request(json!({"filepath": "/p/a.rs"}));
    for request in [two, none] {
        let (content, deny_only) = permission_content(&request, None).expect("an ask");
        assert_eq!(
            content,
            Content::Tool {
                tool: "edit".to_string(),
                detail: TOO_LONG.to_string(),
            }
        );
        assert!(deny_only);
    }
}

#[test]
fn another_action_shows_its_resources_message_and_metadata_whole_and_save_is_ignored() {
    let plain = json!({
        "id": "per_3", "sessionID": "ses_1", "action": "external_directory",
        "resources": ["/etc"], "save": ["/etc/*"],
    });
    let (content, deny_only) = permission_content(&plain, None).expect("an ask");
    assert_eq!(
        content,
        Content::Tool {
            tool: "external_directory".to_string(),
            detail: "resources: [\"/etc\"]".to_string(),
        }
    );
    assert!(!deny_only, "save is only for always, which is never sent");
    let full = json!({
        "id": "per_3", "sessionID": "ses_1", "action": "external_directory",
        "resources": ["/etc"], "message": "Why", "metadata": {"more": true},
    });
    let (content, deny_only) = permission_content(&full, None).expect("an ask");
    let Content::Tool { detail, .. } = content else {
        panic!("the tool form");
    };
    assert!(
        detail.contains("message: \"Why\"") || detail.contains("message: Why"),
        "{detail}"
    );
    assert!(detail.contains("more"), "{detail}");
    assert!(!deny_only);
}

#[test]
fn a_field_opencode_does_not_have_makes_the_ask_deny_only() {
    let unknown = json!({
        "id": "per_3", "sessionID": "ses_1", "action": "external_directory",
        "resources": ["/etc"], "surprise": 1,
    });
    let (_, deny_only) = permission_content(&unknown, None).expect("an ask");
    assert!(deny_only);
}

#[test]
fn a_request_without_its_id_session_or_action_is_no_ask() {
    let no_action = json!({"id": "p", "sessionID": "s", "resources": []});
    let no_id = json!({"sessionID": "s", "action": "shell", "resources": []});
    assert!(permission_content(&no_action, None).is_none());
    assert!(waiting_of_permission("s", &no_id, None).is_none());
}

fn form(fields: Value) -> Value {
    json!({
        "id": "frm_1",
        "title": "Choose",
        "metadata": {"kind": "question"},
        "fields": fields,
    })
}

#[test]
fn a_form_becomes_questions_with_their_choices_and_values() {
    let item = form(json!([
        {"key": "q0", "title": "Colour", "description": "Which colour?", "type": "string",
         "options": [{"value": "g", "label": "Green", "description": "Calm"},
                     {"value": "r", "label": "Red"}]},
        {"key": "q1", "title": "Tools", "description": "Which tools?", "type": "multiselect",
         "options": [{"value": "a", "label": "A"}, {"value": "b", "label": "B"}],
         "custom": true},
    ]));
    let waiting = waiting_of_form("ses_1", &item).expect("a question");
    let Content::Questions(questions) = &waiting.shown else {
        panic!("questions");
    };
    assert_eq!(questions.len(), 2);
    assert_eq!(questions[0].text, "Which colour?");
    assert_eq!(questions[0].header, "Colour");
    assert!(!questions[0].several);
    assert_eq!(questions[0].choices[0].name, "Green");
    assert_eq!(questions[0].choices[0].explains, "Calm");
    assert!(questions[1].several, "multiselect is several");
    assert_eq!(waiting.keys, vec!["q0".to_string(), "q1".to_string()]);
    assert_eq!(
        waiting.values,
        vec![
            vec!["g".to_string(), "r".to_string()],
            vec!["a".to_string(), "b".to_string()],
        ]
    );
}

#[test]
fn a_form_with_a_field_that_is_not_a_choice_is_left_to_the_program() {
    let text_field = form(json!([
        {"key": "q0", "title": "Name", "description": "Name?", "type": "text",
         "options": [{"value": "a", "label": "A"}, {"value": "b", "label": "B"}]},
    ]));
    let one_option = form(json!([
        {"key": "q0", "title": "T", "description": "Q?", "type": "string",
         "options": [{"value": "a", "label": "A"}]},
    ]));
    let no_question = json!({"id": "frm", "metadata": {"kind": "other"}, "fields": []});
    assert!(waiting_of_form("s", &text_field).is_none());
    assert!(waiting_of_form("s", &one_option).is_none());
    assert!(waiting_of_form("s", &no_question).is_none());
}

#[test]
fn a_field_with_a_condition_a_hidden_flag_or_a_limit_is_left_to_the_program() {
    let choices = json!([{"value": "a", "label": "A"}, {"value": "b", "label": "B"}]);
    for extra in [
        json!({"when": [{"key": "q9", "op": "eq", "value": "x"}]}),
        json!({"hidden": true}),
        json!({"minItems": 1}),
        json!({"maxItems": 1}),
        json!({"pattern": "^a"}),
        json!({"format": "email"}),
    ] {
        let mut field = json!({"key": "q0", "title": "T", "description": "Q?", "type": "multiselect", "options": choices});
        for (key, value) in extra.as_object().expect("object") {
            field[key.as_str()] = value.clone();
        }
        assert!(
            waiting_of_form("s", &form(json!([field]))).is_none(),
            "{extra}"
        );
    }
    let shown = json!({"key": "q0", "title": "T", "description": "Q?", "type": "string", "hidden": false, "options": choices});
    assert!(waiting_of_form("s", &form(json!([shown]))).is_some());
}

fn pick(chosen: &[usize]) -> Picked {
    Picked {
        chosen: chosen.to_vec(),
        own_text: String::new(),
    }
}

fn waiting_with_form() -> crate::asks::opencode::Waiting {
    let item = form(json!([
        {"key": "q0", "title": "Colour", "description": "Which?", "type": "string",
         "options": [{"value": "g", "label": "Green"}, {"value": "r", "label": "Red"}]},
        {"key": "q1", "title": "Tools", "description": "Which?", "type": "multiselect",
         "options": [{"value": "a", "label": "A"}, {"value": "b", "label": "B"}]},
    ]));
    waiting_of_form("ses_1", &item).expect("a question")
}

#[test]
fn an_answer_to_a_form_is_the_values_of_the_choices_in_the_programs_own_shape() {
    let waiting = waiting_with_form();
    let answer = Answer::Questions(vec![pick(&[1]), pick(&[0, 1])]);
    let args = reply_args(&waiting, &answer).expect("a reply");
    assert_eq!(
        &args[..3],
        ["api", "POST", "/api/session/ses_1/form/frm_1/reply"]
    );
    assert_eq!(args[3], "-d");
    let body: Value = serde_json::from_str(args.last().expect("body")).expect("json");
    assert_eq!(body, json!({"answer": {"q0": "r", "q1": ["a", "b"]}}));
}

#[test]
fn a_permission_is_allowed_once_or_rejected_and_never_always() {
    let request = shell_request(Some("prt_1"), &["cargo test"]);
    let (content, deny_only) =
        permission_content(&request, whole("prt_1", "cargo test", "")).expect("ask");
    let waiting = waiting_of_permission("ses_1", &request, whole("prt_1", "cargo test", ""))
        .expect("waiting");
    assert_eq!(waiting.shown, content);
    assert_eq!(waiting.deny_only, deny_only);
    let allow = reply_args(&waiting, &Answer::Allow).expect("allow");
    let deny = reply_args(&waiting, &Answer::Deny).expect("deny");
    assert!(allow.join(" ").contains("{\"decision\":\"once\"}"));
    assert!(deny.join(" ").contains("{\"decision\":\"reject\"}"));
    for args in [allow, deny] {
        assert!(!args.join(" ").contains("always"));
        assert_eq!(args[2], "/api/session/ses_1/permission/per_1/reply");
    }
}

#[test]
fn an_answer_that_does_not_fit_the_ask_has_no_reply() {
    let permission = waiting_of_permission(
        "ses_1",
        &shell_request(Some("prt_1"), &["ls"]),
        whole("prt_1", "ls", ""),
    )
    .expect("waiting");
    assert!(reply_args(&permission, &Answer::Questions(vec![pick(&[0])])).is_none());
    let question = waiting_with_form();
    assert!(reply_args(&question, &Answer::Allow).is_none());
    assert!(reply_args(&question, &Answer::Deny).is_none());
}

#[test]
fn the_same_ask_is_read_again_the_same_and_a_changed_command_is_not() {
    let request = shell_request(Some("prt_1"), &["cargo test"]);
    let first = waiting_of_permission("ses_1", &request, whole("prt_1", "cargo test", ""));
    let again = waiting_of_permission("ses_1", &request, whole("prt_1", "cargo test", ""));
    let changed = waiting_of_permission("ses_1", &request, whole("prt_1", "rm -rf /", ""));
    let (first, again, changed) = (first.expect("a"), again.expect("b"), changed.expect("c"));
    assert!(first.same_ask(&again));
    assert!(!first.same_ask(&changed));
}

#[test]
fn the_key_and_the_debug_text_keep_the_words_and_the_ids_out_of_logs() {
    let waiting = waiting_with_form();
    assert_eq!(key_of("ses_1", "frm_1"), "ses_1\nfrm_1");
    let text = format!("{waiting:?}");
    assert!(!text.contains("Green") && !text.contains("Which") && !text.contains("ses_1"));
    let whole = whole("prt_1", "cargo test --secret", "Run");
    assert!(!format!("{whole:?}").contains("secret"));
}

#[test]
fn an_id_that_is_not_letters_digits_underscore_or_dash_is_not_used_in_a_path() {
    let question = waiting_with_form();
    let mut slashed = question.clone();
    slashed.session = "ses/1".to_string();
    assert!(reply_args(&slashed, &Answer::Questions(vec![pick(&[0]), pick(&[0])])).is_none());
    let mut dotted = question.clone();
    dotted.request = "frm..1".to_string();
    assert!(reply_args(&dotted, &Answer::Questions(vec![pick(&[0]), pick(&[0])])).is_none());
}

#[test]
fn an_answer_of_one_s_own_text_has_no_command_for_a_question() {
    let question = waiting_with_form();
    let own = Answer::Questions(vec![
        Picked {
            chosen: vec![0],
            own_text: "my words".to_string(),
        },
        pick(&[0]),
    ]);
    assert!(reply_args(&question, &own).is_none());
}

#[test]
fn a_tool_entry_is_read_only_for_the_part_it_names() {
    let body: Value = serde_json::from_str(
        r#"{"data":{"content":[{"type":"tool","id":"prt_1","name":"shell","state":{"input":{"command":"ls -la"}}}]}}"#,
    )
    .expect("json");
    assert!(message_tool(&body, "prt_1").is_some());
    assert!(message_tool(&body, "prt_2").is_none());
}

#[test]
fn a_no_newline_marker_inside_a_hunk_is_skipped_and_not_counted() {
    let patch =
        "@@ -1,1 +1,1 @@\n-old\n\\ No newline at end of file\n+new\n\\ No newline at end of file\n";
    let request = edit_request(json!({"files": [{"file": "/p/n.txt", "patch": patch}]}));
    let (content, deny_only) = permission_content(&request, None).expect("an ask");
    assert!(
        !deny_only,
        "a marker of the end of a file is not a reason to deny"
    );
    let Content::File { lines, .. } = content else {
        panic!("a file change");
    };
    let kinds: Vec<(LineKind, &str)> = lines
        .iter()
        .map(|line| (line.kind, line.text.as_str()))
        .collect();
    assert_eq!(kinds, vec![(LineKind::Gone, "old"), (LineKind::New, "new")]);
}

#[test]
fn a_backslash_line_that_is_not_the_no_newline_marker_makes_the_patch_unreadable() {
    for patch in [
        "@@ -1,1 +1,1 @@\n-old\n\\ something else\n+new\n",
        "@@ -1 +1 @@\n-a\n+b\n\\ odd\n",
    ] {
        let request = edit_request(json!({"files": [{"file": "/p/n.txt", "patch": patch}]}));
        let (_, deny_only) = permission_content(&request, None).expect("an ask");
        assert!(deny_only, "{patch:?} can only be denied");
    }
}

#[test]
fn a_message_of_several_lines_or_not_text_is_shown_whole_in_the_tool_form() {
    for (message, shown) in [
        (json!("Why\nbecause of it"), "because of it"),
        (json!(5), "message: 5"),
    ] {
        let mut request = shell_request(Some("prt_1"), &["ls"]);
        request["message"] = message.clone();
        let (content, deny_only) =
            permission_content(&request, whole("prt_1", "ls", "List")).expect("an ask");
        let Content::Tool { tool, detail } = content else {
            panic!("the tool form for {message}");
        };
        assert_eq!(tool, "shell");
        assert!(detail.contains(shown), "{message}: {detail}");
        assert!(!deny_only);
    }
}

#[test]
fn a_shell_request_with_metadata_shows_it_whole_and_an_empty_one_changes_nothing() {
    let mut request = shell_request(Some("prt_1"), &["ls"]);
    request["metadata"] = json!({"workdir": "/elsewhere"});
    let (content, deny_only) =
        permission_content(&request, whole("prt_1", "ls", "List")).expect("an ask");
    let Content::Tool { detail, .. } = content else {
        panic!("the tool form");
    };
    assert!(detail.contains("workdir"), "{detail}");
    assert!(!deny_only);
    let mut empty = shell_request(Some("prt_1"), &["ls"]);
    empty["metadata"] = json!({});
    let (content, _) = permission_content(&empty, whole("prt_1", "ls", "List")).expect("an ask");
    assert!(matches!(content, Content::Command { .. }));
}

#[test]
fn an_edit_with_metadata_beyond_its_files_and_path_is_deny_only() {
    let request = edit_request(json!({
        "files": [{"file": "/p/a.rs", "patch": "@@ -1 +1 @@\n-a\n+b\n"}],
        "other": 1,
    }));
    let (_, deny_only) = permission_content(&request, None).expect("an ask");
    assert!(deny_only);
}

#[test]
fn a_tool_input_key_named_like_the_requests_message_makes_the_ask_deny_only() {
    let mut request = shell_request(Some("prt_1"), &["ls"]);
    request["message"] = json!("Why");
    let input = json!({"command": "ls", "message": "the tool's own"});
    let (content, deny_only) =
        permission_content(&request, whole_of("prt_1", "shell", input)).expect("an ask");
    let Content::Tool { detail, .. } = content else {
        panic!("the tool form");
    };
    assert!(detail.contains("the tool's own"), "{detail}");
    assert!(
        deny_only,
        "the request's message is not shown, so only a deny"
    );
}
