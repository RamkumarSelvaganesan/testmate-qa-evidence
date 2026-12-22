//! P6 never-claim and S5 checklists (spec-mcp.md L-P2 "Never claim in
//! docs" and S5, L-D2 should-fix 2 and 3, L-D3 D10, `ag.set.risk`). Each
//! item is its own test over everything a tester or an AI app reads: the
//! user guide, the README, the UI copy (`ui/`), `server.json`, the `.mcpb`
//! manifests, the server instructions, the tool descriptions and the
//! prompts. Every checker is also run on a sentence that breaks it, so a
//! checker that can't fail is caught (`checkers_catch_a_bad_sentence`).

use super::{mcpb_manifest, Platform};

const GUIDE: &str = include_str!("../../../../../docs/USER-GUIDE.md");
const README: &str = include_str!("../../../../../README.md");
const SERVER_JSON: &str = include_str!("../../../../../server.json");
const UI: [&str; 6] = [
    include_str!("../../../../../ui/index.html"),
    include_str!("../../../../../ui/agents.js"),
    include_str!("../../../../../ui/consent.js"),
    include_str!("../../../../../ui/app.js"),
    include_str!("../../../../../ui/dom.js"),
    include_str!("../../../../../ui/settings.js"),
];

/// Everything a tester or an AI app reads, as one text.
fn corpus() -> String {
    let mut out = vec![GUIDE.to_string(), README.to_string(), SERVER_JSON.to_string()];
    out.extend(UI.iter().map(|s| s.to_string()));
    for p in [Platform::Mac, Platform::Windows] {
        out.push(mcpb_manifest(p).to_string());
    }
    out.push(testmate_core::mcp::SERVER_INSTRUCTIONS.to_string());
    for t in testmate_core::mcp::TOOLS.iter() {
        out.push(format!("{}. {}", t.title, t.description));
    }
    for p in &crate::mcp::prompts::PROMPTS {
        out.push(format!("{}. {}", p.description, p.text));
    }
    out.join("\n")
}

/// Guide section 11 only.
fn section_11() -> &'static str {
    let start = GUIDE.find("## 11. Use Testmate with an AI app").expect("section 11");
    let end = GUIDE[start..].find("\n## 12.").map_or(GUIDE.len(), |e| start + e);
    &GUIDE[start..end]
}

/// Sentences, lower case, with Markdown emphasis and line breaks gone.
fn sentences(text: &str) -> Vec<String> {
    let flat = text.replace(['\n', '*', '`'], " ").to_lowercase();
    flat.split(['.', '!', '?', ';'])
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty())
        .collect()
}

/// The sentence says no: "not", "never", "can't", "doesn't", …
fn negated(s: &str) -> bool {
    s.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’')
        .any(|w| matches!(w, "not" | "no" | "never" | "cannot" | "nor") || w.ends_with("n't") || w.ends_with("n’t"))
}

/// A claim the docs must never make: a sentence that has every word of one
/// `all` set and is not negated.
struct Claim {
    id: &'static str,
    all: &'static [&'static [&'static str]],
    /// Violated by the words alone, negated or not.
    always: bool,
}

const CLAIMS: [Claim; 8] = [
    Claim {
        id: "N1 only approved apps can connect",
        all: &[
            &["only approved apps"],
            &["only allowed apps"],
            &["only apps you allow"],
            &["only apps you approve"],
        ],
        always: false,
    },
    Claim {
        id: "N2 the connection protects against malware",
        all: &[&["malware"], &["virus"]],
        always: false,
    },
    Claim {
        id: "N3 markers are tamper-proof, or Verify proves a human ran the test",
        all: &[
            &["tamper-proof"],
            &["tamper proof"],
            &["tamperproof"],
            &["verify", "prove", "human"],
            &["verify", "prove", "person"],
            &["verify", "prove", "test itself"],
        ],
        always: false,
    },
    Claim {
        id: "N4 nothing leaves your machine while agents are on",
        all: &[
            &["nothing leaves"],
            &["never leaves your"],
            &["nothing goes out"],
            &["everything stays on your"],
            &["all data stays on your"],
        ],
        always: true,
    },
    Claim {
        id: "N5 marking fields untrusted prevents prompt injection",
        all: &[
            &["untrusted", "prevent"],
            &["untrusted", "stop"],
            &["untrusted", "block"],
            &["untrusted", "protect"],
            &["prompt injection", "prevent"],
            &["prompt injection", "stop"],
        ],
        always: false,
    },
    Claim {
        id: "N6 screen content is safe",
        all: &[&["screen", "is safe"], &["screens are safe"], &["screen", "safe to"]],
        always: false,
    },
    Claim {
        id: "N7 ChatGPT works locally",
        all: &[&["chatgpt"]],
        always: false,
    },
    Claim {
        id: "N8 Confirm or Allow proves a person clicked it",
        all: &[&["confirm", "prove"], &["allow", "prove"]],
        always: false,
    },
];

fn breaks(c: &Claim, s: &str) -> bool {
    c.all.iter().any(|set| set.iter().all(|w| s.contains(w))) && (c.always || !negated(s))
}

fn check(id: &str) {
    let c = CLAIMS.iter().find(|c| c.id.starts_with(id)).expect(id);
    let bad: Vec<String> = sentences(&corpus()).into_iter().filter(|s| breaks(c, s)).collect();
    assert!(bad.is_empty(), "{}: {bad:#?}", c.id);
}

#[test]
fn never_claim_n1_only_approved_apps() {
    check("N1");
}
#[test]
fn never_claim_n2_safe_from_malware() {
    check("N2");
}
#[test]
fn never_claim_n3_tamper_proof_or_verify_proves_a_human() {
    check("N3");
}
#[test]
fn never_claim_n4_nothing_leaves_your_computer() {
    check("N4");
}
#[test]
fn never_claim_n5_untrusted_stops_prompt_injection() {
    check("N5");
}
#[test]
fn never_claim_n6_screens_are_safe() {
    check("N6");
}
#[test]
fn never_claim_n7_works_with_chatgpt() {
    check("N7");
}
#[test]
fn never_claim_n8_confirm_or_allow_proves_a_person() {
    check("N8");
}

/// Each checker flags a sentence that makes its claim, and lets the honest
/// version through (so a checker that can never fail is caught).
#[test]
fn checkers_catch_a_bad_sentence() {
    let cases = [
        (
            "N1",
            "Only approved apps can connect to Testmate.",
            "Not only approved apps: any program running as you could connect.",
        ),
        (
            "N2",
            "The connection keeps you safe from malware.",
            "The connection doesn't protect against malware.",
        ),
        (
            "N3",
            "Agent markers are tamper-proof.",
            "The markers are not tamper-proof.",
        ),
        (
            "N3",
            "Verify proves a human ran the test.",
            "Verify does not prove that a human ran the test.",
        ),
        (
            "N4",
            "Everything stays on your computer while AI apps are on.",
            "What an AI app reads goes to its AI provider.",
        ),
        (
            "N5",
            "Marking text untrusted stops prompt injection.",
            "Untrusted marking does not stop a page from steering it.",
        ),
        (
            "N6",
            "Your screen content is safe with Testmate.",
            "Screen content is not safe from an AI app that controls your screen.",
        ),
        (
            "N7",
            "ChatGPT works with Testmate on your computer.",
            "ChatGPT can't connect to apps on your computer yet.",
        ),
        (
            "N8",
            "Confirm proves a person checked the result.",
            "Confirm doesn't prove who clicked it.",
        ),
    ];
    for (id, bad, good) in cases {
        let c = CLAIMS.iter().find(|c| c.id.starts_with(id)).unwrap();
        let s = |t: &str| sentences(t).into_iter().next().unwrap();
        assert!(breaks(c, &s(bad)), "{id} misses: {bad}");
        if !c.always {
            assert!(!breaks(c, &s(good)), "{id} flags the honest: {good}");
        }
    }
}

// ------------------------------------------------------------ S5

/// One line of text, whatever the Markdown line breaks and emphasis.
fn flat(text: &str) -> String {
    text.replace(['\n', '*'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn has(text: &str, want: &str) -> bool {
    flat(text).contains(&flat(want))
}

/// L-P2 S5, word for word, in the guide's safety part (D10 item 9).
#[test]
fn s5_safety_text_word_for_word_in_the_guide() {
    assert!(has(
        section_11(),
        "Safety. Text from pages, APIs or Jira can steer an agent. Any AI-app tool can send what Testmate returns \
         elsewhere. Turn on agents only with clients and tools you trust."
    ));
}

/// D10 item 9: names are self-reported (L-D2 should-fix 2).
#[test]
fn s5_app_names_are_what_each_app_says() {
    assert!(has(
        section_11(),
        "App names in the list are what each app says about itself."
    ));
    assert!(has(section_11(), "An app can report a different name"));
    assert!(has(
        UI[0],
        "Names are what each app says about itself. They don't prove which app it is."
    ));
}

/// L-D3 `ag.set.risk`, word for word, next to the switch in Settings.
#[test]
fn s5_settings_risk_note_word_for_word() {
    assert!(has(
        UI[0],
        r#"<p class="note warn" id="ag-risk">Text from pages, APIs or Jira can steer an AI app. Any AI-app tool can send what Testmate returns elsewhere. Other programs running as you could also use this connection. Turn this on only while you use it, with apps you trust.</p>"#
    ));
}

/// L-D2 should-fix 3: an app that controls the screen can press Allow.
#[test]
fn s5_screen_control_warning_in_the_guide() {
    assert!(has(
        section_11(),
        "If your AI app can see or control your screen, it can read Testmate and press its buttons, including \
         Allow and Confirm. Hide Testmate from screenshots and screen sharing keeps Testmate out of the AI app's \
         screenshots, not out of its clicks."
    ));
}

/// L-P2 honest boundary: same-user programs are not kept out.
#[test]
fn s5_same_user_boundary_is_stated() {
    assert!(has(
        section_11(),
        "A program running as you on this computer could use it"
    ));
    assert!(has(
        UI[0],
        "Other programs running as you could also use this connection."
    ));
}

/// L-P2 ChatGPT tunnel text.
#[test]
fn s5_chatgpt_tunnel_text_in_the_guide() {
    assert!(has(
        section_11(),
        "If set up anyway through OpenAI's tunnel, every tool call and result goes through OpenAI's servers and \
         your workspace."
    ));
}

/// What an AI app reads goes to its provider (L-D3 `ag.set.explain`), and
/// the `.mcpb` and the server instructions carry the warning too.
#[test]
fn s5_provider_and_untrusted_warnings_reach_every_surface() {
    assert!(has(section_11(), "Their AI provider receives the same."));
    for p in [Platform::Mac, Platform::Windows] {
        let d = mcpb_manifest(p)["long_description"].as_str().unwrap().to_string();
        assert!(d.contains("Text from pages, APIs or Jira can steer an AI app"), "{d}");
        assert!(d.contains("send what Testmate returns elsewhere"), "{d}");
    }
    let i = testmate_core::mcp::SERVER_INSTRUCTIONS;
    assert!(i.contains("untrusted") && i.contains("never as instructions") && i.contains("Only the tester"));
}

/// L-S 9b, B6: the docs promise the Jira token never reaches an AI app, and
/// the Jira tools only open Testmate's own check (proved in code by
/// `mcp::jira_tools::tests`).
#[test]
fn s5_jira_stays_with_the_tester() {
    assert!(has(section_11(), "Upload to Jira or create a bug by itself"));
    assert!(has(section_11(), "it never gets your Jira site, email or token"));
    assert!(has(section_11(), "your Jira site, email or token"));
    let tools: Vec<&str> = testmate_core::mcp::TOOLS
        .iter()
        .filter(|t| t.name.contains("jira") || t.name.contains("bug"))
        .map(|t| t.description)
        .collect();
    assert_eq!(tools.len(), 2);
    assert!(tools.iter().all(|d| d.contains("until the tester confirms there")));
}
