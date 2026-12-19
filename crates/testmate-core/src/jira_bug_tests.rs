//! Unit tests of the K4 rules (test plan K4-3, K4-4, K4-5 and the K-R1 shapes).

use super::*;

#[test]
fn keys_follow_the_one_rule_u8() {
    assert_eq!(clean_key(" qa-12 ").as_deref(), Some("QA-12"));
    assert_eq!(clean_key("MY_PROJ-7").as_deref(), Some("MY_PROJ-7"));
    for bad in [
        "qa-0", "QA-012", "Q-1", "1QA-1", "QA-", "QA", "QA-1a", "QA 1", "_QA-1", "",
    ] {
        assert_eq!(clean_key(bad), None, "{bad}");
    }
    assert_eq!(project_of("MY_PROJ-7"), "MY_PROJ");
    assert!(is_project_key("QA") && !is_project_key("Q") && !is_project_key("qa"));
}

#[test]
fn k4_4_search_text_is_cleaned_quoted_and_capped() {
    let nasty = format!("a \" b \\ c ( d ) e : f {}", "x".repeat(300));
    let t = search_text(&nasty);
    assert!(t.chars().count() <= SEARCH_MAX);
    assert!(!t.contains(['"', '\\', '(', ')', ':']), "{t}");
    assert!(t.starts_with("a b c d e f x"));
    let jql = text_search_jql(&nasty, "QA").unwrap();
    assert!(jql.starts_with("text ~ \""), "{jql}");
    assert!(jql.ends_with(" AND project = \"QA\" ORDER BY updated DESC"), "{jql}");
    // The quoted part holds no unescaped quote: exactly 4 quotes in all.
    assert_eq!(jql.matches('"').count(), 4, "{jql}");
    // Every special character goes.
    assert_eq!(search_text("+-&|!(){}[]^~*?\\:\""), "");
    assert_eq!(text_search_jql("  ()  ", "QA"), None);
    assert_eq!(search_text("login\nfails\ttoday"), "login fails today");
    assert_eq!(jql_quote("a\"b\\c"), "\"a\\\"b\\\\c\"");
}

#[test]
fn label_search_is_quoted() {
    let u = Uuid::nil();
    assert_eq!(
        label_jql("QA", u),
        format!("project = \"QA\" AND labels = \"testmate-{u}\"")
    );
    assert_eq!(bug_label(u), format!("testmate-{u}"));
}

#[test]
fn summary_prefill_collapses_and_cuts_on_a_grapheme() {
    let s = summary_prefill("TC-1", 3, "Click\n  Pay   now", None);
    assert_eq!(s, "TC-1 step 3 failed: Click Pay now");
    // F19-13 ★: the first line of the actual result describes the defect.
    let s = summary_prefill(
        "TC-1",
        3,
        "Click Pay now",
        Some("\n  Coupon   WELCOME10 refused\nsecond line"),
    );
    assert_eq!(s, "TC-1 step 3: Coupon WELCOME10 refused");
    assert_eq!(summary_prefill("", 2, "Open", Some("  ")), "Step 2 failed: Open");
    // 300 emoji with a skin tone (4 UTF-16 units each): the cut keeps whole emoji.
    let text = "👍🏽".repeat(300);
    let s = summary_prefill("TC-1", 1, &text, None);
    assert!(utf16_len(&s) <= SUMMARY_MAX, "{}", utf16_len(&s));
    assert!(s.ends_with('…'));
    let body = s.trim_end_matches('…').trim_start_matches("TC-1 step 1 failed: ");
    assert_eq!(body.chars().count() % 2, 0, "no half emoji");
    assert!(body.chars().all(|c| c == '👍' || c == '🏽'));
    // A flag is never split.
    let flags = "🇮🇳".repeat(200);
    let cut = cut_utf16(&flags, 10);
    assert_eq!(cut.trim_end_matches('…').chars().count() % 2, 0);
    // Combining accent stays with its letter.
    let e = "e\u{301}".repeat(10);
    let cut = cut_utf16(&e, 6);
    assert!(!cut.trim_end_matches('…').ends_with('e'), "{cut:?}");
    assert_eq!(cut_utf16("short", 255), "short");
}

/// F19-1 ★: the result names what happened, never "linked" without a link.
#[test]
fn bug_result_text_is_honest() {
    assert_eq!(
        bug_done("QA-2", Some("QA-1"), false),
        "Bug QA-2 created and linked to QA-1."
    );
    assert_eq!(
        bug_done("QA-2", None, false),
        "Bug QA-2 created. This run has no Jira issue, so it is not linked."
    );
    assert_eq!(
        bug_done("QA-2", Some("QA-1"), true),
        "Found bug QA-2 from the last try and linked to QA-1."
    );
    let p = bug_partial("QA-2", "Issue linking is turned off on this Jira site.");
    assert!(p.starts_with("Bug QA-2 was created, but"), "{p}");
    assert!(p.contains("turned off on this Jira site. Retry now"), "{p}");
    assert!(!p.contains("linked to"));
}

#[test]
fn typed_summary_is_refused_not_cut() {
    assert_eq!(check_summary("  a \n b ").unwrap(), "a b");
    assert_eq!(check_summary("  \n ").unwrap_err(), B_SUMMARY_EMPTY);
    let long = "😀".repeat(128); // 256 UTF-16 units
    assert_eq!(check_summary(&long).unwrap_err(), "Summary is too long (256 / 255).");
    assert!(check_summary(&"😀".repeat(127)).is_ok());
    assert!(check_bug_text(&"a".repeat(5_001)).is_err());
    assert_eq!(check_bug_text("  x ").unwrap(), "x");
}

#[test]
fn issue_and_link_type_picks() {
    let t = |v: &[&str]| -> Vec<(String, String)> {
        v.iter()
            .enumerate()
            .map(|(i, n)| (i.to_string(), n.to_string()))
            .collect()
    };
    assert_eq!(pick_issue_type(&t(&["Task", "bug"]), "").unwrap().1, "bug");
    assert_eq!(pick_issue_type(&t(&["Task", "Defect"]), "").unwrap().1, "Defect");
    assert_eq!(
        pick_issue_type(&t(&["Task", "Problem"]), "Problem").unwrap().1,
        "Problem"
    );
    assert!(pick_issue_type(&t(&["Task", "Story"]), "").is_none());
    // F19-9 ★: the type set in Settings wins over Bug when the project has it.
    assert_eq!(pick_issue_type(&t(&["Bug", "Task"]), "task").unwrap().1, "Task");
    assert_eq!(pick_issue_type(&t(&["Bug", "Task"]), "Gone").unwrap().1, "Bug");
    let names: Vec<String> = ["Blocks", "Relates", "Cloners"].iter().map(|s| s.to_string()).collect();
    assert_eq!(pick_link_type(&names, ""), Some("Relates"));
    assert_eq!(pick_link_type(&names, "blocks"), Some("Blocks"));
    assert_eq!(pick_link_type(&names, "Gone"), Some("Relates"));
    let no_relates: Vec<String> = vec!["Blocks".into()];
    assert_eq!(pick_link_type(&no_relates, ""), Some("Blocks"));
    assert_eq!(pick_link_type(&[], ""), None);
}

#[test]
fn k4_5_link_direction_and_dedupe() {
    let body = link_body("Relates", "BUG-7", "QA-1");
    assert_eq!(body["outwardIssue"]["key"], "BUG-7", "the bug is outward");
    assert_eq!(body["inwardIssue"]["key"], "QA-1");
    let links = json!([
        {"type": {"name": "Blocks"}, "inwardIssue": {"key": "QA-1"}},
        {"type": {"name": "Relates"}, "outwardIssue": {"key": "QA-1"}},
    ]);
    assert!(
        !link_exists(&links, "Relates", "QA-1"),
        "other direction is not the same link"
    );
    assert!(link_exists(&links, "Blocks", "QA-1"));
    assert!(!link_exists(&links, "Blocks", "QA-2"));
    assert!(!link_exists(&Value::Null, "Blocks", "QA-1"));
}

fn meta(id: &str, name: &str, required: bool, schema: Value) -> Value {
    json!({"fieldId": id, "name": name, "required": required, "schema": schema})
}

#[test]
fn field_shapes_follow_k_r1_item_3() {
    let k = |s: Value| field_kind(&s);
    assert_eq!(k(json!({"type": "string", "system": "summary"})), FieldKind::Text);
    assert_eq!(
        k(json!({"type": "string", "system": "description"})),
        FieldKind::Textarea
    );
    assert_eq!(
        k(json!({"type": "string", "custom": "com.atlassian.jira.plugin.system.customfieldtypes:textarea"})),
        FieldKind::Textarea
    );
    assert_eq!(k(json!({"type": "number"})), FieldKind::Number);
    assert_eq!(k(json!({"type": "option"})), FieldKind::Select);
    assert_eq!(k(json!({"type": "priority"})), FieldKind::Select);
    assert_eq!(k(json!({"type": "array", "items": "option"})), FieldKind::Multiselect);
    assert_eq!(k(json!({"type": "array", "items": "version"})), FieldKind::Multiselect);
    assert_eq!(
        k(json!({"type": "array", "items": "component"})),
        FieldKind::Multiselect
    );
    assert_eq!(k(json!({"type": "date"})), FieldKind::Date);
    for unsupported in [
        json!({"type": "user"}),
        json!({"type": "option-with-child"}),
        json!({"type": "datetime"}),
        json!({"type": "array", "items": "user"}),
        json!({"type": "array", "items": "string"}),
    ] {
        assert_eq!(k(unsupported.clone()), FieldKind::Unsupported, "{unsupported}");
    }

    let sel = parse_create_field(&json!({
        "fieldId": "customfield_1", "name": "Severity", "required": true,
        "schema": {"type": "option"},
        "allowedValues": [{"id": "10", "value": "High"}, {"id": 11, "value": "Low"}]
    }));
    assert_eq!(
        sel.options[1],
        FieldOption {
            id: "11".into(),
            label: "Low".into()
        }
    );
    assert_eq!(
        field_value(&sel, Some(&json!("10"))).unwrap(),
        Some(json!({"id": "10"}))
    );
    assert!(field_value(&sel, Some(&json!("99"))).is_err(), "only allowed values");
    assert_eq!(field_value(&sel, None).unwrap_err(), "Severity is required.");

    let mut multi = sel.clone();
    multi.kind = FieldKind::Multiselect;
    assert_eq!(
        field_value(&multi, Some(&json!(["10", "11", "10"]))).unwrap(),
        Some(json!([{"id": "10"}, {"id": "11"}]))
    );
    let num = parse_create_field(&meta("customfield_2", "Points", false, json!({"type": "number"})));
    assert_eq!(field_value(&num, Some(&json!("3.5"))).unwrap(), Some(json!(3.5)));
    assert_eq!(field_value(&num, None).unwrap(), None, "optional and empty: left out");
    let date = parse_create_field(&meta("customfield_3", "Due", true, json!({"type": "date"})));
    assert_eq!(
        field_value(&date, Some(&json!("2027-02-28"))).unwrap(),
        Some(json!("2027-02-28"))
    );
    assert!(field_value(&date, Some(&json!("2027-02-30"))).is_err());
    assert!(field_value(&date, Some(&json!("27-2-1"))).is_err());
    let area = parse_create_field(&meta(
        "customfield_4",
        "Notes",
        true,
        json!({"type": "string", "custom": "x:textarea"}),
    ));
    let v = field_value(&area, Some(&json!("a\nb"))).unwrap().unwrap();
    assert_eq!(v["type"], "doc", "textarea takes ADF");
    assert_eq!(v["content"].as_array().unwrap().len(), 2);
    let text = parse_create_field(&meta("customfield_5", "Ref", true, json!({"type": "string"})));
    assert_eq!(
        field_value(&text, Some(&json!("x".repeat(256)))).unwrap_err(),
        "Ref is too long (256 / 255)."
    );
}

fn screen(extra: Vec<Value>) -> Vec<CreateField> {
    let mut v = vec![
        meta(
            "summary",
            "Summary",
            true,
            json!({"type": "string", "system": "summary"}),
        ),
        meta("issuetype", "Issue Type", true, json!({"type": "issuetype"})),
        meta("project", "Project", true, json!({"type": "project"})),
        meta(
            "labels",
            "Labels",
            false,
            json!({"type": "array", "items": "string", "system": "labels"}),
        ),
        meta(
            "description",
            "Description",
            false,
            json!({"type": "string", "system": "description"}),
        ),
        json!({"fieldId": "reporter", "name": "Reporter", "required": true, "hasDefaultValue": true, "schema": {"type": "user"}}),
        json!({"fieldId": "priority", "name": "Priority", "required": false, "schema": {"type": "priority"},
               "allowedValues": [{"id": "1", "name": "Highest"}]}),
        meta("customfield_9", "Optional user", false, json!({"type": "user"})),
    ];
    v.extend(extra);
    v.iter().map(parse_create_field).collect()
}

#[test]
fn k4_3_screen_plan_refuses_what_it_cannot_fill() {
    let plan = plan_screen("QA", &screen(vec![])).unwrap();
    assert!(plan.has_description && !plan.has_environment);
    let ids: Vec<&str> = plan.fields.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["priority"], "priority shown; optional unsupported fields ignored");
    // A required cascading select: can't fill, named.
    let err = plan_screen(
        "QA",
        &screen(vec![meta(
            "customfield_7",
            "Area",
            true,
            json!({"type": "option-with-child"}),
        )]),
    )
    .unwrap_err();
    assert_eq!(err, cant_fill("QA", "Area"));
    // A required user picker is deferred (K-R3): can't fill.
    let err = plan_screen(
        "QA",
        &screen(vec![meta("assignee", "Assignee", true, json!({"type": "user"}))]),
    )
    .unwrap_err();
    assert!(err.contains("Assignee"));
    // A required field with a default is not asked.
    let mut f = screen(vec![]);
    f.push(parse_create_field(
        &json!({"fieldId": "customfield_8", "name": "Team", "required": true,
        "hasDefaultValue": true, "schema": {"type": "user"}}),
    ));
    assert!(plan_screen("QA", &f).is_ok());
    // No Labels on the screen.
    let no_labels: Vec<CreateField> = screen(vec![]).into_iter().filter(|f| f.id != "labels").collect();
    assert_eq!(plan_screen("QA", &no_labels).unwrap_err(), labels_missing("QA"));
    // A required select with no allowed values can't be filled either.
    let err = plan_screen(
        "QA",
        &screen(vec![meta("customfield_6", "Sev", true, json!({"type": "option"}))]),
    )
    .unwrap_err();
    assert_eq!(err, cant_fill("QA", "Sev"));
}

#[test]
fn create_body_always_carries_both_labels() {
    let u = Uuid::nil();
    let mut extra = Map::new();
    extra.insert("customfield_1".into(), json!({"id": "10"}));
    extra.insert("labels".into(), json!(["sneaky"]));
    let body = create_body(&CreateInput {
        project: "QA",
        issue_type_id: "10004",
        summary: "S",
        uuid: u,
        description: Some(plain_adf("d")),
        environment: Some("macOS".into()),
        extra,
    });
    let f = &body["fields"];
    assert_eq!(
        f["labels"],
        json!(["testmate", bug_label(u)]),
        "labels can't be replaced"
    );
    assert_eq!(f["project"]["key"], "QA");
    assert_eq!(f["issuetype"]["id"], "10004");
    assert_eq!(f["environment"]["type"], "doc");
    assert_eq!(f["customfield_1"]["id"], "10");
}

#[test]
fn description_has_every_part_and_caps_the_steps() {
    let d = BugDescription {
        steps: vec![
            BugStep {
                text: "Open\ncart".into(),
                test_data: Some("user=a".into()),
                data: vec![("order".into(), "42".into())],
            },
            BugStep {
                text: "Pay".into(),
                ..BugStep::default()
            },
        ],
        expected: "Paid".into(),
        actual: "Error 500".into(),
        severity: Some(crate::model::Severity::Major),
        environment: vec!["OS: macOS 15".into(), "Browser: Chrome 131".into()],
        first_seen: "2026-12-19 10:00".into(),
        reproduced: Some((2, 3)),
        correlation_ids: vec!["abc-1".into()],
        marker: "testmate-run:x v1".into(),
    };
    let p = d.preview("My notes");
    for part in [
        "My notes",
        "1. Open cart (test data: user=a) [order=42]",
        "2. Pay",
        "Expected\nPaid",
        "Actual\nError 500\nSeverity: Major",
        "Browser: Chrome 131",
        "First seen: 2026-12-19 10:00 UTC",
        "Reproduced 2 of 3 attempts",
        "Correlation IDs: abc-1",
        "testmate-run:x v1",
    ] {
        assert!(p.contains(part), "{part} in {p}");
    }
    let adf = d.adf("My notes");
    assert_eq!(adf["type"], "doc");
    let text = crate::jira::adf_text(&adf);
    assert!(text.contains("Open cart") && text.contains("Error 500"), "{text}");
    assert!(text.contains("Severity: Major"), "F10-16: {text}");
    fn no_empty(v: &Value) {
        if let Some(t) = v.get("text") {
            assert!(!t.as_str().unwrap().trim().is_empty());
        }
        if let Some(c) = v.get("content").and_then(Value::as_array) {
            c.iter().for_each(no_empty);
        }
    }
    no_empty(&adf);
    // 40 steps of 1,000 characters: 30 fit, 10 are named as more.
    let many = BugDescription {
        steps: (0..40)
            .map(|_| BugStep {
                text: "s".repeat(1_000),
                ..BugStep::default()
            })
            .collect(),
        ..BugDescription::default()
    };
    let (lines, left) = steps_part(&many.steps);
    assert_eq!((lines.len(), left), (30, 10));
    assert!(many.preview("").contains("… (10 more steps in the attached report)"));
    // One huge step is cut with a visible "…".
    let (lines, left) = steps_part(&[BugStep {
        text: "w ".repeat(20_000),
        ..BugStep::default()
    }]);
    assert_eq!(left, 0);
    assert!(lines[0].ends_with('…') && lines[0].chars().count() <= STEPS_PART_MAX);
}

#[test]
fn correlation_ids_come_from_kept_headers() {
    let call = json!({
        "request": {"headers": [{"name": "X-Request-Id", "value": "r-1"}, {"name": "Cookie", "value": "x"}]},
        "response": {"headers": {"traceparent": "00-ab-cd-01", "content-type": "json"}},
        "again": {"x-request-id": "r-1"}
    });
    let ids = correlation_ids(&call);
    assert!(ids.contains(&"x-request-id: r-1".to_string()), "{ids:?}");
    assert!(ids.contains(&"traceparent: 00-ab-cd-01".to_string()), "{ids:?}");
    assert_eq!(ids.len(), 2, "deduplicated, no other headers");
}

/// F10-16 / F19-14 ★: severity → priority by name, for the default scheme,
/// a custom scheme and a scheme with no match (Jira default).
#[test]
fn priority_for_matches_by_name_f10_16() {
    use crate::model::Severity as S;
    let opts = |names: &[&str]| -> Vec<FieldOption> {
        names
            .iter()
            .enumerate()
            .map(|(i, n)| FieldOption {
                id: format!("{}", i + 1),
                label: (*n).into(),
            })
            .collect()
    };
    let default = opts(&["Highest", "High", "Medium", "Low", "Lowest"]);
    let pick = |s, o: &[FieldOption]| priority_for(s, o).map(|o| o.label.clone());
    assert_eq!(pick(S::Critical, &default).as_deref(), Some("Highest"));
    assert_eq!(pick(S::Major, &default).as_deref(), Some("High"));
    assert_eq!(pick(S::Minor, &default).as_deref(), Some("Low"));
    assert_eq!(pick(S::Trivial, &default).as_deref(), Some("Lowest"));
    let custom = opts(&["Blocker", " critical ", "Major", "Minor", "Trivial"]);
    assert_eq!(pick(S::Critical, &custom).as_deref(), Some(" critical "));
    assert_eq!(pick(S::Major, &custom).as_deref(), Some("Major"));
    assert_eq!(pick(S::Trivial, &custom).as_deref(), Some("Trivial"));
    let odd = opts(&["P1", "P2", "P3"]);
    assert_eq!(pick(S::Major, &odd), None);
    assert_eq!(pick(S::Minor, &[]), None);
}

/// F10-16 ★: the bug form sends a select as `{id}` (and a multiselect as
/// `[{id}]`); both shapes and a bare id are taken, an unknown id refused.
#[test]
fn select_values_in_the_form_shape_are_taken_f10_16() {
    let f = parse_create_field(&json!({"fieldId": "priority", "name": "Priority", "required": false,
        "schema": {"type": "priority"}, "allowedValues": [{"id": "2", "name": "High"}]}));
    assert_eq!(
        field_value(&f, Some(&json!({"id": "2"}))).unwrap(),
        Some(json!({"id": "2"}))
    );
    assert_eq!(field_value(&f, Some(&json!("2"))).unwrap(), Some(json!({"id": "2"})));
    assert!(field_value(&f, Some(&json!({"id": "9"}))).is_err());
    let m = parse_create_field(
        &json!({"fieldId": "components", "name": "Components", "required": false,
        "schema": {"type": "array", "items": "component"}, "allowedValues": [{"id": "5", "name": "Web"}]}),
    );
    assert_eq!(
        field_value(&m, Some(&json!([{"id": "5"}]))).unwrap(),
        Some(json!([{"id": "5"}]))
    );
}
