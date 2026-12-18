use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::layout::{self, Entry, Slot};

pub const SECTIONS_FILE: &str = "guise.sections.json";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OnClose {
    #[default]
    Kill,
    Keep,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Run {
    pub command: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    // Absent or "new" opens a new tab; any other value names an existing tab.
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub on_close: OnClose,
    // Starts with no terminal or tab. Only buttons may set this.
    #[serde(default)]
    pub background: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Condition {
    pub command: String,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub stdout_equals: Option<String>,
    #[serde(default)]
    pub stdout_contains: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ButtonOption {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub when: Option<Condition>,
    pub run: Run,
}

// Edit and Refresh default to enabled. false, 0, or "none" disables them; any other string is a label override.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MenuDefault {
    pub enabled: bool,
    pub label: Option<String>,
}

impl Default for MenuDefault {
    fn default() -> Self {
        Self { enabled: true, label: None }
    }
}

impl<'de> Deserialize<'de> for MenuDefault {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let disabled = Self { enabled: false, label: None };
        match Value::deserialize(deserializer)? {
            Value::Bool(true) => Ok(Self::default()),
            Value::Bool(false) => Ok(disabled),
            Value::Number(n) if n.as_f64() == Some(0.0) => Ok(disabled),
            Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                "none" | "false" | "0" => Ok(disabled),
                "" => Err(D::Error::custom("menu label must not be empty")),
                _ => Ok(Self { enabled: true, label: Some(s.trim().to_string()) }),
            },
            _ => Err(D::Error::custom("expected false, 0, none, or a label")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MenuItem {
    pub name: String,
    pub action: String,
    #[serde(default)]
    pub target: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContextMenu {
    #[serde(default)]
    pub edit: MenuDefault,
    #[serde(default)]
    pub refresh: MenuDefault,
    #[serde(default)]
    pub items: Vec<MenuItem>,
}

// Fields shared by every button and tab config.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Common {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub section: Option<String>,
    #[serde(default)]
    pub priority: Option<i64>,
    #[serde(default)]
    pub row: Option<u32>,
    #[serde(default)]
    pub col: Option<u32>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub context_menu: ContextMenu,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ButtonAction {
    Run(Run),
    Options(Vec<ButtonOption>),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Button {
    pub name: String,
    #[serde(flatten)]
    pub common: Common,
    pub action: ButtonAction,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum SubtabNode {
    Ref {
        #[serde(rename = "ref")]
        reference: String,
    },
    Inline(Run),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TabContent {
    Terminal(Run),
    Subtabs(Vec<SubtabNode>),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    pub name: String,
    #[serde(flatten)]
    pub common: Common,
    pub content: TabContent,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
    #[default]
    Text,
    Number,
    Toggle,
    Select,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SaveScope {
    Field,
    Section,
    Global,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsField {
    pub name: String,
    pub get: String,
    pub set: String,
    #[serde(default)]
    pub save: Option<SaveScope>,
    #[serde(rename = "type", default)]
    pub kind: FieldKind,
    #[serde(default)]
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSection {
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub fields: Vec<SettingsField>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsTab {
    pub name: String,
    #[serde(default)]
    pub sections: Vec<SettingsSection>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsConfig {
    pub tabs: Vec<SettingsTab>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum ConfigKind {
    Button(Button),
    Tab(Tab),
    Settings(SettingsConfig),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigEntry {
    pub id: String,
    pub path: String,
    pub file: PathBuf,
    pub kind: ConfigKind,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionSpec {
    pub name: String,
    pub equal_spacing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConfigError {
    pub path: String,
    pub message: String,
}

impl ConfigError {
    fn new(path: &Path, message: impl Into<String>) -> Self {
        Self { path: path.display().to_string(), message: message.into() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigSet {
    pub root: PathBuf,
    pub sections: Vec<SectionSpec>,
    pub configs: Vec<ConfigEntry>,
    pub errors: Vec<ConfigError>,
    pub dashboard: Vec<layout::DashSection>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawButton {
    name: String,
    #[serde(default)]
    run: Option<Run>,
    #[serde(default)]
    options: Option<Vec<ButtonOption>>,
    #[serde(flatten)]
    common: Common,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTab {
    name: String,
    #[serde(default)]
    terminal: Option<Run>,
    #[serde(default)]
    subtabs: Option<Vec<Value>>,
    #[serde(flatten)]
    common: Common,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSection {
    name: String,
    #[serde(default)]
    equal_spacing: bool,
}

struct Candidate {
    id: String,
    rel: String,
    file: PathBuf,
    kind: ConfigKind,
}

// Loads every JSON config under `root` (recursively) and the root's sections file.
// Invalid files are skipped and reported in `errors`; the rest still load.
pub fn load_folder(root: &Path) -> ConfigSet {
    let mut set = ConfigSet { root: root.to_path_buf(), ..Default::default() };

    match load_sections(root) {
        Ok(sections) => set.sections = sections,
        Err(error) => set.errors.push(error),
    }

    let mut files = Vec::new();
    collect_json(root, root, &mut files, &mut set.errors);
    files.sort();

    let mut candidates: Vec<Candidate> = Vec::new();
    let mut id_owner: HashMap<String, String> = HashMap::new();
    for file in files {
        let rel = relative_key(root, &file);
        let (explicit_id, kind) = match parse_file(&file) {
            Ok(parsed) => parsed,
            Err(message) => {
                set.errors.push(ConfigError::new(&file, message));
                continue;
            }
        };
        let id = explicit_id.unwrap_or_else(|| rel.clone());
        if let Some(owner) = id_owner.get(&id) {
            set.errors.push(ConfigError::new(
                &file,
                format!("duplicate id '{id}' (already defined by '{owner}')"),
            ));
            continue;
        }
        id_owner.insert(id.clone(), rel.clone());
        candidates.push(Candidate { id, rel, file, kind });
    }

    let mut rejected = vec![false; candidates.len()];
    {
        let index = ref_index(&candidates);
        for (i, candidate) in candidates.iter().enumerate() {
            let ConfigKind::Tab(tab) = &candidate.kind else { continue };
            let TabContent::Subtabs(nodes) = &tab.content else { continue };
            for node in nodes {
                if let SubtabNode::Ref { reference } = node {
                    if let Err(message) = check_ref(reference, &index, &candidates) {
                        set.errors.push(ConfigError::new(&candidate.file, message));
                        rejected[i] = true;
                    }
                }
            }
        }
    }

    for (candidate, is_rejected) in candidates.into_iter().zip(rejected) {
        if !is_rejected {
            set.configs.push(ConfigEntry {
                id: candidate.id,
                path: candidate.rel,
                file: candidate.file,
                kind: candidate.kind,
            });
        }
    }

    set
}

// Fills `set.dashboard` from the buttons and tabs. Settings configs are not shown.
pub fn add_layout(set: &mut ConfigSet, max_columns: u32) {
    let mut entries = Vec::new();
    for config in &set.configs {
        let common = match &config.kind {
            ConfigKind::Button(button) => &button.common,
            ConfigKind::Tab(tab) => &tab.common,
            ConfigKind::Settings(_) => continue,
        };
        entries.push(Entry {
            id: &config.id,
            section: common.section.as_deref(),
            slot: Slot { priority: common.priority, row: common.row, col: common.col },
        });
    }
    let listed: Vec<(&str, bool)> = set.sections.iter().map(|s| (s.name.as_str(), s.equal_spacing)).collect();
    let dashboard = layout::dashboard(&listed, &entries, max_columns);
    set.dashboard = dashboard;
}

fn collect_json(root: &Path, dir: &Path, files: &mut Vec<PathBuf>, errors: &mut Vec<ConfigError>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            errors.push(ConfigError::new(dir, format!("cannot read folder: {e}")));
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_json(root, &path, files, errors);
        } else if path.extension().is_some_and(|ext| ext == "json") && path != root.join(SECTIONS_FILE) {
            files.push(path);
        }
    }
}

fn relative_key(root: &Path, file: &Path) -> String {
    let rel = file.strip_prefix(root).unwrap_or(file);
    let joined = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    strip_json(&joined).to_string()
}

fn strip_json(s: &str) -> &str {
    s.strip_suffix(".json").unwrap_or(s)
}

// Maps each config's id and relative path to its position. A key that two configs share maps to None.
fn ref_index(candidates: &[Candidate]) -> HashMap<&str, Option<usize>> {
    let mut index: HashMap<&str, Option<usize>> = HashMap::new();
    for (i, candidate) in candidates.iter().enumerate() {
        let mut keys = vec![candidate.id.as_str()];
        if candidate.rel != candidate.id {
            keys.push(candidate.rel.as_str());
        }
        for key in keys {
            index.entry(key).and_modify(|slot| *slot = None).or_insert(Some(i));
        }
    }
    index
}

// Tries the reference as written, then without ".json". Errors when nothing or more than one config matches.
fn resolve_ref(reference: &str, index: &HashMap<&str, Option<usize>>) -> Result<usize, String> {
    let normalized = reference.trim().replace('\\', "/");
    let normalized = normalized.trim_start_matches("./");
    let found = index
        .get(normalized)
        .or_else(|| index.get(strip_json(normalized)))
        .copied();
    let slot = found.ok_or_else(|| format!("subtab ref '{reference}' does not match any config id or path"))?;
    slot.ok_or_else(|| format!("subtab ref '{reference}' matches more than one config"))
}

fn check_ref(reference: &str, index: &HashMap<&str, Option<usize>>, candidates: &[Candidate]) -> Result<(), String> {
    let i = resolve_ref(reference, index)?;
    match &candidates[i].kind {
        ConfigKind::Button(Button { action: ButtonAction::Run(run), .. }) if !run.background => Ok(()),
        _ => Err(format!(
            "subtab ref '{reference}' must point to a button with a single run that opens a terminal"
        )),
    }
}

fn load_sections(root: &Path) -> Result<Vec<SectionSpec>, ConfigError> {
    let file = root.join(SECTIONS_FILE);
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(ConfigError::new(&file, format!("cannot read file: {e}"))),
    };
    parse_sections(&text).map_err(|message| ConfigError::new(&file, message))
}

pub fn parse_sections(text: &str) -> Result<Vec<SectionSpec>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}"))?;
    let entries = value
        .get("sections")
        .and_then(Value::as_array)
        .ok_or("expected an object with a \"sections\" array")?;

    let mut sections: Vec<SectionSpec> = Vec::new();
    for entry in entries {
        let spec = match entry {
            Value::String(name) => SectionSpec { name: name.clone(), equal_spacing: false },
            Value::Object(_) => {
                let raw: RawSection =
                    serde_json::from_value(entry.clone()).map_err(|e| format!("invalid section: {e}"))?;
                SectionSpec { name: raw.name, equal_spacing: raw.equal_spacing }
            }
            _ => return Err("section must be a string or an object".into()),
        };
        require_text(&spec.name, "section name")?;
        if sections.iter().any(|s| s.name == spec.name) {
            return Err(format!("duplicate section '{}'", spec.name));
        }
        sections.push(spec);
    }
    Ok(sections)
}

fn parse_file(file: &Path) -> Result<(Option<String>, ConfigKind), String> {
    let text = fs::read_to_string(file).map_err(|e| format!("cannot read file: {e}"))?;
    parse_config(&text)
}

// Returns the explicit `id` (if any) and the parsed config kind.
pub fn parse_config(text: &str) -> Result<(Option<String>, ConfigKind), String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}"))?;
    let object = value.as_object().ok_or("config must be a JSON object")?;
    let is_settings = object.get("type").and_then(Value::as_str) == Some("settings");
    let is_button = object.contains_key("run") || object.contains_key("options");
    let is_tab = object.contains_key("terminal") || object.contains_key("subtabs");

    if is_settings {
        let cfg: SettingsConfig = serde_json::from_value(value).map_err(|e| format!("settings: {e}"))?;
        validate_settings(&cfg)?;
        return Ok((None, ConfigKind::Settings(cfg)));
    }
    if is_button && is_tab {
        return Err("config mixes button fields (run, options) with tab fields (terminal, subtabs)".into());
    }
    if is_button {
        return parse_button(value);
    }
    if is_tab {
        return parse_tab(value);
    }
    Err("unknown config: expected run or options (button), terminal or subtabs (tab), or type \"settings\"".into())
}

// Whether the config sets this `contextMenu` key itself rather than taking the default.
fn sets_menu_key(value: &Value, key: &str) -> bool {
    value.get("contextMenu").and_then(|menu| menu.get(key)).is_some()
}

fn parse_button(value: Value) -> Result<(Option<String>, ConfigKind), String> {
    let explicit_refresh = sets_menu_key(&value, "refresh");
    let raw: RawButton = serde_json::from_value(value).map_err(|e| format!("button: {e}"))?;
    require_text(&raw.name, "button name")?;
    validate_common(&raw.common)?;
    let explicit_id = raw.common.id.clone();
    let action = match (raw.run, raw.options) {
        (Some(run), None) => {
            validate_run(&run)?;
            ButtonAction::Run(run)
        }
        (None, Some(options)) => {
            validate_options(&options)?;
            ButtonAction::Options(options)
        }
        _ => return Err("button must have exactly one of run or options".into()),
    };
    let mut common = raw.common;
    if !explicit_refresh {
        common.context_menu.refresh.enabled = matches!(action, ButtonAction::Options(_));
    }
    let button = Button { name: raw.name, common, action };
    Ok((explicit_id, ConfigKind::Button(button)))
}

fn parse_tab(value: Value) -> Result<(Option<String>, ConfigKind), String> {
    let explicit_refresh = sets_menu_key(&value, "refresh");
    let raw: RawTab = serde_json::from_value(value).map_err(|e| format!("tab: {e}"))?;
    require_text(&raw.name, "tab name")?;
    validate_common(&raw.common)?;
    let explicit_id = raw.common.id.clone();
    let content = match (raw.terminal, raw.subtabs) {
        (Some(run), None) => {
            validate_run(&run)?;
            reject_background(&run)?;
            TabContent::Terminal(run)
        }
        (None, Some(nodes)) => {
            if nodes.is_empty() {
                return Err("subtabs must not be empty".into());
            }
            let parsed = nodes
                .into_iter()
                .map(parse_subtab)
                .collect::<Result<Vec<SubtabNode>, String>>()?;
            TabContent::Subtabs(parsed)
        }
        _ => return Err("tab must have exactly one of terminal or subtabs".into()),
    };
    let mut common = raw.common;
    if !explicit_refresh {
        common.context_menu.refresh.enabled = false;
    }
    let tab = Tab { name: raw.name, common, content };
    Ok((explicit_id, ConfigKind::Tab(tab)))
}

fn parse_subtab(value: Value) -> Result<SubtabNode, String> {
    if let Some(object) = value.as_object() {
        if let Some(reference) = object.get("ref") {
            if object.len() != 1 {
                return Err("a ref node may only contain \"ref\"".into());
            }
            let reference = reference.as_str().ok_or("ref must be a string")?.trim().to_string();
            require_text(&reference, "ref")?;
            return Ok(SubtabNode::Ref { reference });
        }
    }
    let run: Run = serde_json::from_value(value).map_err(|e| format!("subtab terminal: {e}"))?;
    validate_run(&run)?;
    reject_background(&run)?;
    Ok(SubtabNode::Inline(run))
}

fn require_text(value: &str, what: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        Err(format!("{what} must not be empty"))
    } else {
        Ok(())
    }
}

fn validate_common(common: &Common) -> Result<(), String> {
    if let Some(id) = &common.id {
        require_text(id, "id")?;
    }
    if common.row == Some(0) {
        return Err("row must be 1 or greater".into());
    }
    if common.col == Some(0) {
        return Err("col must be 1 or greater".into());
    }
    for item in &common.context_menu.items {
        require_text(&item.name, "menu item name")?;
        require_text(&item.action, "menu item action")?;
    }
    Ok(())
}

fn validate_run(run: &Run) -> Result<(), String> {
    require_text(&run.command, "command")?;
    if let Some(target) = &run.target {
        require_text(target, "target")?;
    }
    Ok(())
}

fn reject_background(run: &Run) -> Result<(), String> {
    if run.background {
        Err("background is only valid for buttons".into())
    } else {
        Ok(())
    }
}

fn validate_condition(when: &Condition) -> Result<(), String> {
    require_text(&when.command, "when command")?;
    let matchers = [
        when.exit_code.is_some(),
        when.stdout_equals.is_some(),
        when.stdout_contains.is_some(),
    ]
    .into_iter()
    .filter(|set| *set)
    .count();
    if matchers != 1 {
        return Err("when needs exactly one of exitCode, stdoutEquals, or stdoutContains".into());
    }
    Ok(())
}

fn validate_options(options: &[ButtonOption]) -> Result<(), String> {
    if options.is_empty() {
        return Err("options must not be empty".into());
    }
    let last = options.len() - 1;
    for (i, option) in options.iter().enumerate() {
        validate_run(&option.run)?;
        match (i == last, &option.when) {
            (false, None) => {
                return Err(format!(
                    "option {} needs a when condition (only the last option may omit it)",
                    i + 1
                ));
            }
            (false, Some(when)) => validate_condition(when)?,
            (true, Some(_)) => {
                return Err("the last option is the fallback and must not have a when condition".into());
            }
            (true, None) => {}
        }
    }
    Ok(())
}

fn validate_settings(cfg: &SettingsConfig) -> Result<(), String> {
    if cfg.tabs.is_empty() {
        return Err("settings needs at least one tab".into());
    }
    for tab in &cfg.tabs {
        require_text(&tab.name, "settings tab name")?;
        for section in &tab.sections {
            require_text(&section.name, "settings section name")?;
            for field in &section.fields {
                require_text(&field.name, "settings field name")?;
                require_text(&field.get, "settings field get")?;
                require_text(&field.set, "settings field set")?;
                if field.kind == FieldKind::Select && field.options.is_empty() {
                    return Err(format!("select field '{}' needs options", field.name));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir().join(format!("guise-config-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn write(&self, rel: &str, content: &str) {
            let path = self.0.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }

        fn load(&self) -> ConfigSet {
            load_folder(&self.0)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn find<'a>(set: &'a ConfigSet, id: &str) -> Option<&'a ConfigEntry> {
        set.configs.iter().find(|c| c.id == id)
    }

    fn parse_button(text: &str) -> Button {
        match parse_config(text).expect("config should parse").1 {
            ConfigKind::Button(button) => button,
            other => panic!("expected button, got {other:?}"),
        }
    }

    #[test]
    fn button_id_defaults_to_relative_path() {
        let dir = TestDir::new();
        dir.write(
            "servers/web.json",
            r#"{ "name": "Web", "section": "Servers", "run": { "command": "npm run dev" } }"#,
        );
        let set = dir.load();
        assert!(set.errors.is_empty(), "{:?}", set.errors);
        let entry = find(&set, "servers/web").expect("loaded under its path id");
        assert_eq!(entry.path, "servers/web");
        match &entry.kind {
            ConfigKind::Button(b) => {
                assert_eq!(b.name, "Web");
                assert_eq!(b.common.section.as_deref(), Some("Servers"));
            }
            other => panic!("expected button, got {other:?}"),
        }
    }

    #[test]
    fn explicit_id_overrides_path() {
        let button = parse_button(r#"{ "id": "web", "name": "Web", "run": { "command": "x" } }"#);
        assert_eq!(button.name, "Web");
        let (id, _) = parse_config(r#"{ "id": "web", "name": "Web", "run": { "command": "x" } }"#).unwrap();
        assert_eq!(id.as_deref(), Some("web"));
    }

    #[test]
    fn multi_option_button_parses() {
        let text = r#"{
            "name": "Mode",
            "options": [
                { "name": "On", "when": { "command": "svc status", "exitCode": 0 }, "run": { "command": "svc stop" } },
                { "name": "Off", "when": { "command": "svc mode", "stdoutEquals": "off" }, "run": { "command": "svc start" } },
                { "name": "Unknown", "when": { "command": "svc mode", "stdoutContains": "err" }, "run": { "command": "svc help" } },
                { "name": "Fallback", "run": { "command": "svc help" } }
            ]
        }"#;
        let button = parse_button(text);
        match button.action {
            ButtonAction::Options(options) => assert_eq!(options.len(), 4),
            other => panic!("expected options, got {other:?}"),
        }
    }

    #[test]
    fn background_is_limited_to_buttons() {
        let button = parse_button(r#"{ "name": "Ping", "run": { "command": "x", "background": true } }"#);
        match button.action {
            ButtonAction::Run(run) => assert!(run.background),
            other => panic!("expected run, got {other:?}"),
        }
        let plain = parse_button(r#"{ "name": "Plain", "run": { "command": "x" } }"#);
        match plain.action {
            ButtonAction::Run(run) => assert!(!run.background),
            other => panic!("expected run, got {other:?}"),
        }
        assert!(parse_config(r#"{ "name": "T", "terminal": { "command": "a", "background": true } }"#).is_err());
        assert!(parse_config(r#"{ "name": "T", "subtabs": [ { "command": "a", "background": true } ] }"#).is_err());
    }

    #[test]
    fn subtab_ref_to_background_button_is_rejected() {
        let dir = TestDir::new();
        dir.write("bg.json", r#"{ "id": "bg", "name": "BG", "run": { "command": "a", "background": true } }"#);
        dir.write("tab.json", r#"{ "name": "T", "subtabs": [ { "ref": "bg" } ] }"#);
        let set = dir.load();
        assert!(set.errors.iter().any(|e| e.message.contains("subtab ref 'bg'")), "{:?}", set.errors);
    }

    #[test]
    fn invalid_button_shapes_are_rejected() {
        let cases = [
            // non-last option without a condition
            r#"{ "name": "M", "options": [ { "run": { "command": "a" } }, { "run": { "command": "b" } } ] }"#,
            // last option with a condition
            r#"{ "name": "M", "options": [ { "when": { "command": "c", "exitCode": 0 }, "run": { "command": "a" } }, { "when": { "command": "c", "exitCode": 1 }, "run": { "command": "b" } } ] }"#,
            // condition with two matchers
            r#"{ "name": "M", "options": [ { "when": { "command": "c", "exitCode": 0, "stdoutEquals": "x" }, "run": { "command": "a" } }, { "run": { "command": "b" } } ] }"#,
            // condition with no matcher
            r#"{ "name": "M", "options": [ { "when": { "command": "c" }, "run": { "command": "a" } }, { "run": { "command": "b" } } ] }"#,
            // empty options
            r#"{ "name": "M", "options": [] }"#,
            // both run and options
            r#"{ "name": "M", "run": { "command": "a" }, "options": [ { "run": { "command": "b" } } ] }"#,
            // empty command
            r#"{ "name": "M", "run": { "command": "  " } }"#,
            // row must be 1-based
            r#"{ "name": "M", "row": 0, "run": { "command": "a" } }"#,
            // unknown on-close value
            r#"{ "name": "M", "run": { "command": "a", "onClose": "later" } }"#,
        ];
        for case in cases {
            assert!(parse_config(case).is_err(), "should be rejected: {case}");
        }
    }

    #[test]
    fn context_menu_defaults_and_overrides() {
        let default = parse_button(r#"{ "name": "A", "run": { "command": "a" } }"#);
        assert!(default.common.context_menu.edit.enabled);
        assert!(!default.common.context_menu.refresh.enabled);

        let options = parse_button(
            r#"{ "name": "M", "options": [ { "run": { "command": "a" } } ] }"#,
        );
        assert!(options.common.context_menu.refresh.enabled);

        let forced = parse_button(
            r#"{ "name": "A", "run": { "command": "a" }, "contextMenu": { "refresh": true } }"#,
        );
        assert!(forced.common.context_menu.refresh.enabled);

        let tab = match parse_config(r#"{ "name": "T", "terminal": { "command": "a" } }"#).unwrap().1 {
            ConfigKind::Tab(tab) => tab,
            other => panic!("expected tab, got {other:?}"),
        };
        assert!(tab.common.context_menu.edit.enabled);
        assert!(!tab.common.context_menu.refresh.enabled);

        let disabled = parse_button(
            r#"{ "name": "A", "run": { "command": "a" }, "contextMenu": { "edit": false, "refresh": "none" } }"#,
        );
        assert!(!disabled.common.context_menu.edit.enabled);
        assert!(!disabled.common.context_menu.refresh.enabled);

        let zero = parse_button(r#"{ "name": "A", "run": { "command": "a" }, "contextMenu": { "edit": 0 } }"#);
        assert!(!zero.common.context_menu.edit.enabled);

        let labelled = parse_button(
            r#"{ "name": "A", "run": { "command": "a" }, "contextMenu": { "edit": "Open config", "items": [ { "name": "Logs", "action": "tail log.txt", "target": "new" } ] } }"#,
        );
        assert_eq!(labelled.common.context_menu.edit.label.as_deref(), Some("Open config"));
        assert_eq!(labelled.common.context_menu.items.len(), 1);
    }

    #[test]
    fn tab_refs_resolve_by_id_and_path() {
        let dir = TestDir::new();
        dir.write("build.json", r#"{ "id": "build", "name": "Build", "run": { "command": "make" } }"#);
        dir.write("servers/web.json", r#"{ "name": "Web", "run": { "command": "npm run dev" } }"#);
        dir.write(
            "tabs/dev.json",
            r#"{
                "name": "Dev",
                "subtabs": [
                    { "ref": "build" },
                    { "ref": "servers/web.json" },
                    { "ref": "servers\\web" },
                    { "ref": "./servers/web" },
                    { "name": "Monitor", "command": "htop" }
                ]
            }"#,
        );
        let set = dir.load();
        assert!(set.errors.is_empty(), "{:?}", set.errors);
        let tab = find(&set, "tabs/dev").expect("tab loaded");
        match &tab.kind {
            ConfigKind::Tab(t) => match &t.content {
                TabContent::Subtabs(nodes) => assert_eq!(nodes.len(), 5),
                other => panic!("expected subtabs, got {other:?}"),
            },
            other => panic!("expected tab, got {other:?}"),
        }
    }

    #[test]
    fn ref_by_path_works_for_config_with_explicit_id() {
        let dir = TestDir::new();
        dir.write("servers/web.json", r#"{ "id": "web", "name": "Web", "run": { "command": "npm run dev" } }"#);
        dir.write("tab.json", r#"{ "name": "T", "subtabs": [ { "ref": "servers/web" }, { "ref": "web" } ] }"#);
        let set = dir.load();
        assert!(set.errors.is_empty(), "{:?}", set.errors);
        assert!(find(&set, "tab").is_some());
    }

    #[test]
    fn ambiguous_ref_rejects_tab() {
        let dir = TestDir::new();
        dir.write("a.json", r#"{ "id": "shared", "name": "A", "run": { "command": "a" } }"#);
        dir.write("shared.json", r#"{ "id": "other", "name": "B", "run": { "command": "b" } }"#);
        dir.write("tab.json", r#"{ "name": "T", "subtabs": [ { "ref": "shared" } ] }"#);
        let set = dir.load();
        assert!(find(&set, "tab").is_none());
        assert!(set.errors.iter().any(|e| e.message.contains("more than one config")), "{:?}", set.errors);
    }

    #[test]
    fn missing_or_invalid_ref_rejects_tab() {
        let dir = TestDir::new();
        dir.write("options.json", r#"{ "name": "Opt", "options": [ { "run": { "command": "a" } } ] }"#);
        dir.write("missing.json", r#"{ "name": "Missing", "subtabs": [ { "ref": "nope" } ] }"#);
        dir.write("wrong.json", r#"{ "name": "Wrong", "subtabs": [ { "ref": "options" } ] }"#);
        let set = dir.load();
        assert!(find(&set, "missing").is_none());
        assert!(find(&set, "wrong").is_none());
        assert_eq!(set.errors.len(), 2, "{:?}", set.errors);
        assert!(set.errors.iter().any(|e| e.message.contains("does not match")));
        assert!(set.errors.iter().any(|e| e.message.contains("single run")));
    }

    #[test]
    fn duplicate_id_keeps_first_file() {
        let dir = TestDir::new();
        dir.write("a.json", r#"{ "id": "x", "name": "A", "run": { "command": "a" } }"#);
        dir.write("b.json", r#"{ "id": "x", "name": "B", "run": { "command": "b" } }"#);
        let set = dir.load();
        assert_eq!(set.configs.len(), 1);
        assert_eq!(set.configs[0].path, "a");
        assert_eq!(set.errors.len(), 1);
        assert!(set.errors[0].message.contains("duplicate id 'x'"));
    }

    #[test]
    fn invalid_file_does_not_block_others() {
        let dir = TestDir::new();
        dir.write("broken.json", "{ nope");
        dir.write("ok.json", r#"{ "name": "Ok", "run": { "command": "ok" } }"#);
        let set = dir.load();
        assert_eq!(set.configs.len(), 1);
        assert_eq!(set.errors.len(), 1);
        assert!(set.errors[0].path.ends_with("broken.json"));
    }

    #[test]
    fn sections_file_accepts_strings_and_objects() {
        let sections = parse_sections(
            r#"{ "sections": [ "Servers", { "name": "Tools", "equalSpacing": true } ] }"#,
        )
        .unwrap();
        assert_eq!(
            sections,
            vec![
                SectionSpec { name: "Servers".into(), equal_spacing: false },
                SectionSpec { name: "Tools".into(), equal_spacing: true },
            ]
        );
    }

    #[test]
    fn sections_file_rejects_bad_entries() {
        assert!(parse_sections(r#"{ "sections": [ "A", "A" ] }"#).is_err());
        assert!(parse_sections(r#"{ "sections": [ "  " ] }"#).is_err());
        assert!(parse_sections(r#"{ "sections": [ 3 ] }"#).is_err());
        assert!(parse_sections(r#"[ "A" ]"#).is_err());
    }

    #[test]
    fn missing_sections_file_is_not_an_error() {
        let dir = TestDir::new();
        let set = dir.load();
        assert!(set.sections.is_empty());
        assert!(set.errors.is_empty());
    }

    #[test]
    fn settings_config_parses_and_validates_selects() {
        let (id, kind) = parse_config(
            r#"{ "type": "settings", "tabs": [ { "name": "Look", "sections": [ { "name": "Theme", "fields": [
                { "name": "Accent", "get": "theme get accent", "set": "theme set accent", "type": "text", "save": "section" },
                { "name": "Mode", "get": "theme get mode", "set": "theme set mode", "type": "select", "options": ["light", "dark"] }
            ] } ] } ] }"#,
        )
        .unwrap();
        assert_eq!(id, None);
        assert!(matches!(kind, ConfigKind::Settings(_)));

        assert!(parse_config(
            r#"{ "type": "settings", "tabs": [ { "name": "Look", "sections": [ { "name": "Theme", "fields": [
                { "name": "Mode", "get": "g", "set": "s", "type": "select" }
            ] } ] } ] }"#,
        )
        .is_err());
    }
}
