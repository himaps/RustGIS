use super::*;

#[test]
fn parse_and_escape() {
    let (m, e) = parse("# c\nOpen\tÖffnen\nA\\nB\tX\\nY\nbad line\n");
    assert_eq!(m.get("Open").map(String::as_str), Some("Öffnen"));
    assert_eq!(m.get("A\nB").map(String::as_str), Some("X\nY"));
    assert_eq!(e.len(), 1);
}

#[test]
fn every_catalog_parses_cleanly_and_keeps_placeholders() {
    for l in &LANGUAGES[1..] {
        let (catalog, errors) = parse_catalog(l.source);
        assert!(errors.is_empty(), "{}: {errors:?}", l.code);
        for (en, tr) in catalog.values().flat_map(|entries| entries.iter()) {
            let names = |s: &str| -> Vec<String> {
                let mut v: Vec<String> = s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|x| x.0.to_string())).collect();
                v.sort();
                v
            };
            assert_eq!(names(en), names(tr), "{}: placeholders differ in {en:?}", l.code);
        }
    }
}

#[test]
fn lookup_fallback_and_tags() {
    assert_eq!(tr(Lang::EN, "Explore"), "Explore");
    assert_eq!(tr(Lang::EN, "no such string"), "no such string");
    // Every Chinese locale uses the Simplified catalog: this fork ships Simplified Chinese only.
    assert_eq!(lang_from_tag("zh-Hans-CN").map(Lang::code), Some("zh"));
    assert_eq!(lang_from_tag("zh_CN.UTF-8").map(Lang::code), Some("zh"));
    assert_eq!(lang_from_tag("zh-TW").map(Lang::code), Some("zh"));
    assert_eq!(lang_from_tag("zh_TW.UTF-8").map(Lang::code), Some("zh"));
    assert_eq!(lang_from_tag("zh-Hant").map(Lang::code), Some("zh"));
    assert_eq!(lang_from_tag("zh-Hant-TW").map(Lang::code), Some("zh"));
    assert_eq!(lang_from_tag("zh-Hans-TW").map(Lang::code), Some("zh"));
    assert_eq!(lang_from_tag("zh-HK").map(Lang::code), Some("zh"));
    assert_eq!(lang_from_tag("zh-MO").map(Lang::code), Some("zh"));
    // Languages the fork doesn't ship have no catalog, so the tag resolves to nothing:
    // `from_pref` and `system_lang` then fall back to English.
    assert_eq!(lang_from_tag("de_DE.UTF-8"), None);
    assert_eq!(lang_from_tag("pt-BR"), None);
    assert_eq!(lang_from_tag("xx-YY"), None);
    // "C" and "POSIX" are the source (English) locale.
    assert_eq!(lang_from_tag("C").map(Lang::code), Some("en"));
    assert_eq!(lang_from_tag("POSIX").map(Lang::code), Some("en"));
    // The first supported language in a preference list: Chinese, or nothing.
    assert_eq!(first_supported(["zh-TW", "de-DE"]).map(Lang::code), Some("zh"));
    assert_eq!(first_supported(["xx", "fr-CA", "de"]), None);
    assert_eq!(fmt("{n} of {total} selected", &[("n", "3"), ("total", "{n}")]), "3 of {n} selected");
}

/// `fmt_raw` fills a message in logical order, for `paragraph` to fit; `fmt` is the same
/// message in display form.
#[test]
fn fmt_raw_keeps_logical_order() {
    let args = [("reason", "سلام abc")];
    assert_eq!(fmt_raw("{reason}", &args), "سلام abc");
    assert_eq!(fmt("{reason}", &args), rtl::visual("سلام abc"));
    assert_ne!(fmt("{reason}", &args), fmt_raw("{reason}", &args));
    assert_eq!(fmt_raw("{reason} {", &args), "سلام abc {");
}

#[test]
fn simplified_chinese_menu_and_settings_labels() {
    let zh = Lang::from_code("zh").unwrap();
    // The AppKit menu uses logical text; the ribbon looks up the complete formatted message.
    assert_eq!(tr_raw(zh, "Settings…"), "设置…");
    assert_eq!(tr_raw(zh, "Close Window"), "关闭窗口");
    // This fork's views are built in, so the "(download)" worldview notice is gone; a
    // parenthetical message stands in for the full-width-parenthesis check.
    assert_eq!(
        fill_placeholders(tr(zh, "Last agent call: {call} ({secs} s ago)"), &[("call", "查询"), ("secs", "3")]),
        "上次智能体调用：查询（3 秒前）"
    );
    assert_eq!(fill_placeholders(tr(zh, "Automatic ({kind})"), &[("kind", zh.name())]), "自动（简体中文）");
}

#[test]
fn start_up_project_strings_have_real_translations() {
    let keys = [
        "Last Project",
        "Choose Project…",
        "No project opened or saved yet",
        "What RustGIS opens with: the World Atlas sample, a blank map, a project you choose, or the last project opened or saved.",
        "RustGIS didn't close properly last time, so it started with the World Atlas instead of your start-up project. Open the project from the Project menu when you're ready.",
        "The start-up project {path} isn't a RustGIS project file.",
        "The start-up project {path} didn't open: {error}",
    ];
    for l in &LANGUAGES[1..] {
        let (catalog, _) = parse(l.source);
        for key in keys {
            let translated = catalog.get(key).unwrap_or_else(|| panic!("{}: missing {key}", l.code));
            assert_ne!(translated, key, "{}: untranslated {key}", l.code);
        }
    }
}

#[test]
fn chatgpt_recovery_and_controls_have_real_translations() {
    use rustgis_assistant::{Error, Recovery};
    let mut keys = vec![
        "Weekly usage",
        "Open browser again",
        "Copy sign-in link",
        "Sign in to choose a model.",
        "Choose an account",
        "Diagnostics",
        "No models are available for this account.",
        "The reply stopped before completion; no actions were run.",
    ];
    let errors: Vec<_> = [
        Recovery::SignIn,
        Recovery::AccountChanged,
        Recovery::Consent,
        Recovery::Timeout,
        Recovery::Cancelled,
        Recovery::Auth,
        Recovery::Configuration,
        Recovery::Unsupported,
        Recovery::Ineligible,
        Recovery::Usage,
        Recovery::Later,
    ]
    .into_iter()
    .map(|r| Error::new(r, ""))
    .collect();
    keys.extend(errors.iter().map(Error::message));
    for l in &LANGUAGES[1..] {
        let (catalog, _) = parse(l.source);
        for key in &keys {
            let translated = catalog.get(*key).unwrap_or_else(|| panic!("{}: missing {key}", l.code));
            assert_ne!(translated, key, "{}: untranslated {key}", l.code);
        }
    }
}

#[test]
fn assistant_note_translations_are_real_when_available() {
    for l in &LANGUAGES[1..] {
        let (m, _) = parse(l.source);
        for template in rustgis_assistant::provider::NOTE_TEMPLATES {
            // AGENTS.md permits English fallback for new keys until the maintainer translates.
            if let Some(tr) = m.get(*template) {
                assert_ne!(tr, template, "{}: {template:?} isn't translated", l.code);
            }
        }
    }
}

/// Provider preset descriptions reach `tl!` as variables, so no literal flags them: when a catalog
/// has one, it is a translation, not the English kept. Labels are left out: most are product
/// names (Google Gemini, OpenRouter), which stay in English.
#[test]
fn assistant_preset_translations_are_real_when_available() {
    for l in &LANGUAGES[1..] {
        let (m, _) = parse(l.source);
        for preset in rustgis_assistant::provider::PRESETS {
            let key = preset.description;
            if let Some(tr) = m.get(key) {
                assert_ne!(tr, key, "{}: {key:?} isn't translated", l.code);
            }
        }
    }
}

#[test]
fn skills_controls_are_in_every_catalog() {
    let keys = [
        "Skills",
        "Built in",
        "Plugin",
        "Yours",
        "Shared",
        "Add skill…",
        "Skill (SKILL.md or .zip)",
        "Add folder…",
        "Added: {names}",
        "Skills for the AI Assistant: {names}",
    ];
    // Sentences, which no language leaves in English.
    let sentences = [
        "Your skills are kept in the skills folder of the app's settings folder. Shared skills (~/.agents/skills) are off until you turn them on.",
        "The assistant follows a skill's instructions when it uses it. Whatever they say, its commands that need your approval still ask.",
        "It has no code: nothing in it runs.",
    ];
    for l in &LANGUAGES[1..] {
        let (m, _) = parse(l.source);
        for key in keys.iter().chain(&sentences) {
            assert!(m.contains_key(*key), "{}: missing {key:?}", l.code);
        }
        for key in sentences {
            assert_ne!(m.get(key).map(String::as_str), Some(key), "{}: {key:?} isn't translated", l.code);
        }
    }
}

#[test]
fn letting_agents_control_rustgis_is_in_every_catalog() {
    let keys = [
        "Let your Agents Control RustGIS",
        "Agents on this computer that connect (Claude Code, Codex, Cursor and others) work on the map open here, with RustGIS's tools: they can open and save files and use the web. Scripts and plugin management stay off.",
        "Add this MCP server to your agent:",
        "Or run, for Claude Code or Codex:",
    ];
    for l in &LANGUAGES[1..] {
        let (m, _) = parse(l.source);
        for key in keys {
            let tr = m.get(key).unwrap_or_else(|| panic!("{}: missing {key:?}", l.code));
            assert_ne!(tr, key, "{}: {key:?} isn't translated", l.code);
        }
    }
}

#[test]
fn agents_on_this_computer_are_in_every_catalog() {
    let keys = [
        "An agent on this computer asks to:",
        "Always allow",
        "Let the assistant hand tasks to agents on this computer",
        "Found: {names}. An agent works on this map through RustGIS's tools and with its own (web, scripts, files) in a folder of its own, kept in Documents › RustGIS › Agent work. It asks you before each action.",
        "Approve agents' actions without asking",
        "Agent threads",
        "Waiting for your answer",
        "Idle",
        "{agent} was stopped by you.",
        "Agents then run commands, change files and use the web on this computer without asking you.",
    ];
    for l in &LANGUAGES[1..] {
        let (m, _) = parse(l.source);
        for key in keys {
            let tr = m.get(key).unwrap_or_else(|| panic!("{}: missing {key:?}", l.code));
            assert_ne!(tr, key, "{}: {key:?} isn't translated", l.code);
        }
    }
}

#[test]
fn plugin_permissions_are_in_every_catalog() {
    use rustgis_plugins::manifest::Permission;
    for l in &LANGUAGES[1..] {
        let (m, _) = parse(l.source);
        for p in [Permission::Edit, Permission::Files, Permission::Network] {
            let key = p.describe();
            let tr = m.get(key).unwrap_or_else(|| panic!("{}: missing {key:?}", l.code));
            assert_ne!(tr, key, "{}: {key:?} isn't translated", l.code);
        }
    }
}

#[test]
fn registry_process_plugin_notes_are_in_every_catalog() {
    for l in &LANGUAGES[1..] {
        let (m, _) = parse(l.source);
        for key in [
            "Not sandboxed",
            "Desktop and command line only",
            "Not available for {platform}",
            "the web app",
            "{name} has no package for {platform}. It is available for: {platforms}.",
            "{name} runs as a program on your computer: it needs the desktop app or rustgis-cli.",
            "Installing it downloads Python {version} and the packages it needs from the internet.",
        ] {
            let tr = m.get(key).unwrap_or_else(|| panic!("{}: missing {key:?}", l.code));
            assert_ne!(tr, key, "{}: {key:?} isn't translated", l.code);
        }
    }
}

#[test]
fn contexts_keep_homographs_separate_and_report_duplicate_lines() {
    let (catalog, errors) = parse_catalog(
        "Open\tDefault\nverb\tOpen\tÖffnen\nstate\tOpen\tOffen\n\tOpen\tDuplicate\nverb\tOpen\tDuplicate\nx\tKey\tValue\textra\n",
    );
    assert_eq!(catalog[""]["Open"], "Default");
    assert_eq!(catalog["verb"]["Open"], "Öffnen");
    assert_eq!(catalog["state"]["Open"], "Offen");
    assert_eq!(errors.len(), 3);
    assert!(errors[0].starts_with("line 4: duplicate"));
    assert!(errors[1].starts_with("line 5: duplicate"));
    assert!(errors[2].starts_with("line 6: expected"));
}

#[test]
fn context_lookup_fallback_macros_and_formatted_values() {
    static INFO: LangInfo = LangInfo {
        code: "test",
        name: "Test",
        english: "Test",
        script: Script::Alphabetic,
        source: "Open\tDefault\nverb\tOpen\tÖffnen\nstate\tOpen\tOffen\ncount\t{n} open\t{n} offen\nrtl\tOpen\tباز RustGIS\n",
        catalog: OnceLock::new(),
        letters: OnceLock::new(),
        visual: OnceLock::new(),
    };
    let lang = Lang(&INFO);
    assert_eq!(tr_context(lang, "verb", "Open"), "Öffnen");
    assert_eq!(tr_context(lang, "state", "Open"), "Offen");
    assert_eq!(tr_context(lang, "unknown", "Open"), "Default");
    assert_eq!(tr_context(lang, "verb", "Missing"), "Missing");
    assert_eq!(tr_context(Lang::EN, "verb", "Open"), "Open");
    let previous = current();
    set_current(lang);
    // Restore the thread-local language even if an assertion panics.
    let result = std::panic::catch_unwind(|| {
        assert_eq!(tl!("Open", context = "verb"), "Öffnen");
        // The brand substitution sits at the display funnel. In the logical order it replaces
        // the project name; in display form, a Latin run inside right-to-left text has already
        // been reversed by the time the substitution runs, so it stays the project name there
        // (the shipped languages are Chinese and English, which this synthetic Persian row
        // does not model).
        assert_eq!(tl_raw!("Open", context = "rtl"), "باز PandaGIS");
        assert_eq!(tl!("Open", context = "rtl"), rtl::visual("باز RustGIS"));
        assert_eq!(fmt_context("count", "{n} open", &[("n", "{literal}")]), "{literal} offen");
    });
    set_current(previous);
    result.unwrap();
}

/// CJK ideographs, punctuation and numerals are required even where the ideographs are
/// alphabetic: the punctuation is picked up through the CJK script, not `is_alphabetic`.
#[test]
fn catalog_coverage_keeps_cjk_punctuation_and_numerals() {
    let zh = Lang::from_code("zh").unwrap();
    for mark in ['设', '。', '，', '？'] {
        assert!(zh.0.source.contains(mark), "{mark}: fixture mark is not in this catalog");
        assert!(zh.letters().contains(&mark), "{mark}: omitted U+{:04X}", u32::from(mark));
    }
}

#[test]
fn fitted_cache_bounds_total_bytes_and_skips_oversized_strings() {
    let mut cache = FittedCache::default();
    let keep_key = ("سلام".to_owned(), 200, 1, 0);
    cache.insert(keep_key.clone(), "سلام".to_owned());
    assert_eq!(cache.map.len(), 1);
    let kept_bytes = cache.bytes;

    // Strings larger than FITTED_MAX_ENTRY_BYTES (up to FITTED_MAX_BYTES total) reuse a single
    // oversized slot without entering or evicting the main map; resizing replaces that one slot.
    let huge = "س".repeat(FITTED_MAX_ENTRY_BYTES + 16);
    cache.insert((huge.clone(), 200, 1, 0), huge.clone());
    assert_eq!(cache.map.len(), 1);
    assert_eq!(cache.bytes, kept_bytes);
    assert!(cache.map.contains_key(&keep_key));
    assert_eq!(cache.get(&huge, 200, 1, 0), Some(&huge));
    cache.insert((huge.clone(), 208, 1, 0), huge.clone());
    assert_eq!(cache.get(&huge, 200, 1, 0), None);
    assert_eq!(cache.get(&huge, 208, 1, 0), Some(&huge));

    // Strings whose key + value exceed FITTED_MAX_BYTES are not cached at all.
    let giant = "س".repeat(FITTED_MAX_BYTES);
    cache.insert((giant.clone(), 200, 1, 0), giant.clone());
    assert_eq!(cache.get(&giant, 200, 1, 0), None);
    assert_eq!(cache.get(&huge, 208, 1, 0), Some(&huge));

    // Repeated width buckets for a large-but-cacheable string stay within FITTED_MAX_BYTES.
    let chunk = "ا".repeat(FITTED_MAX_ENTRY_BYTES / 2);
    for bucket in 0..40u64 {
        cache.insert((chunk.clone(), bucket * 8, 1, 0), chunk.clone());
        assert!(cache.bytes <= FITTED_MAX_BYTES, "cache exceeded byte cap: {}", cache.bytes);
        assert!(cache.map.len() <= FITTED_MAX_ENTRIES, "cache exceeded entry cap: {}", cache.map.len());
    }

    // Overwriting an existing key when at entry capacity updates in place without evicting others.
    cache.clear();
    for i in 0..FITTED_MAX_ENTRIES {
        cache.insert((format!("سلام {i}"), 200, 1, 0), format!("ردیف {i}"));
    }
    assert_eq!(cache.map.len(), FITTED_MAX_ENTRIES);
    let before_bytes = cache.bytes;
    let overwrite_key = ("سلام 0".to_owned(), 200, 1, 0);
    let old_val_len = "ردیف 0".len();
    let new_val = "ردیف به‌روزشده 0".to_owned();
    let new_val_len = new_val.len();
    cache.insert(overwrite_key.clone(), new_val.clone());
    assert_eq!(cache.map.len(), FITTED_MAX_ENTRIES, "overwrite should not evict other entries");
    assert_eq!(cache.map.get(&overwrite_key), Some(&new_val));
    assert_eq!(cache.bytes, before_bytes - old_val_len + new_val_len);
}
