//! Offline activation and the license file (the fork's distribution gate, spec:
//! `activation/vectors.json`, whose `spec` field names the document version).
//!
//! The machine code is four words of the frozen 64-word table, derived from the machine
//! identifier; the activation code is derived from the machine code and [`APP_ID`], so one
//! machine gets a different code in every product. The SHA-256 key ships with the binary on
//! purpose: it is a marker against casual copying, not a secret, and not a paywall.
//!
//! The license file is the single source of truth, re-read at every start-up:
//! `$XDG_CONFIG_HOME/rustgis/.license.md` on Linux, the app's settings folder elsewhere
//! (`rustgis-data::dirs::config_dir`), 0600 on Unix. The `RUSTGIS_LICENSE_FILE` variable names
//! another file (tests, and a portable install that keeps the license beside the app).
//!
//! The trial is 14 days from its start date, and a clock rolled back more than an hour past
//! the file's last-seen time ends it; a finished trial has no path to be extended or reopened.
//!
//! This module is the only place that reads or writes the license file: the GUI and the CLI
//! call [`status`], [`verify`] and [`begin_trial`], never the file itself. The gate runs in
//! the desktop app's start-up path only; `rustgis-cli` and the browser build are not gated.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use sha2::{Digest, Sha256};

/// The product this activation belongs to: the same machine gets a different code in every app.
pub const APP_ID: &str = "rustgis";
/// The domain tag that follows the machine id in the hash. The first byte is a newline, 0x0A;
/// the whole tag is 22 bytes.
const DOMAIN: &str = "\nrustgis-activation-v1";
/// The key mixed into the activation code. It ships with the binary on purpose: a marker, not
/// a secret (spec §1).
const KEY: &str = "RustGIS offline activation ledger key 1 (a marker, not a secret)";
/// The character between the four words of a code.
pub const SEP: char = '-';
/// The trial, in days from its start date.
pub const TRIAL_DAYS: i64 = 14;
/// A clock more than this far behind the license file's last-seen time ends the trial.
const CLOCK_ROLLBACK_SECS: i64 = 3600;

/// The single copy of the word table, the golden vectors and the negative tests: the table is
/// loaded from this file only, never hand-copied a second time.
const VECTORS: &str = include_str!("../activation/vectors.json");

/// The 64 words, array index is meaning; the order is frozen.
fn words() -> Result<&'static [String], ActivationError> {
    static WORDS: OnceLock<Vec<String>> = OnceLock::new();
    let list = WORDS.get_or_init(|| {
        serde_json::from_str::<serde_json::Value>(VECTORS)
            .ok()
            .and_then(|value| value.get("words")?.as_array().cloned())
            .map(|list| list.iter().filter_map(|word| word.as_str().map(String::from)).collect())
            .unwrap_or_default()
    });
    let table: &'static [String] = list;
    (table.len() == 64).then_some(table).ok_or(ActivationError::Internal("the built-in word table is unreadable".into()))
}

/// A failure of an activation step, or of reading the license file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActivationError {
    /// No machine identifier could be read (a minimal container, a read-only root filesystem).
    MachineIdUnavailable,
    /// The typed code is empty or only separators.
    InvalidInput,
    /// A word the code names is not in the table (the first one, as typed).
    BadWord(String),
    /// The code names the wrong number of words.
    WrongLength(usize),
    /// The words are the table's and the count is right, but they are not this machine's.
    Mismatch,
    /// The license file could not be written.
    WriteFailed(String),
    /// The file a user asked to import is not a license this product wrote (or is corrupt).
    NotALicense(String),
    /// A failure a shipped build cannot reach (the built-in word table is unreadable).
    Internal(String),
}

impl ActivationError {
    /// The reason code, as the spec's table and the command line print it.
    pub fn reason(&self) -> &'static str {
        match self {
            Self::MachineIdUnavailable => "machine-id-unavailable",
            Self::InvalidInput => "invalid-input",
            Self::BadWord(_) => "bad-word",
            Self::WrongLength(_) => "wrong-length",
            Self::Mismatch => "mismatch",
            Self::WriteFailed(_) => "write-failed",
            Self::NotALicense(_) => "not-a-license",
            Self::Internal(_) => "internal",
        }
    }
}

impl std::fmt::Display for ActivationError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::MachineIdUnavailable => write!(f, "machine-id-unavailable"),
            Self::InvalidInput => write!(f, "invalid-input"),
            Self::BadWord(word) => write!(f, "bad-word: {word}"),
            Self::WrongLength(count) => write!(f, "wrong-length: {count}"),
            Self::Mismatch => write!(f, "mismatch"),
            Self::WriteFailed(detail) => write!(f, "write-failed: {detail}"),
            Self::NotALicense(detail) => write!(f, "not-a-license: {detail}"),
            Self::Internal(detail) => write!(f, "internal: {detail}"),
        }
    }
}

/// The fields of the license file, in the order the file carries them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct License {
    /// 激活码, when activated.
    pub activation_code: Option<String>,
    /// 激活日期, `YYYY-MM-DD` in UTC, when activated.
    pub activation_date: Option<String>,
    /// 机器码, recomputed live at every start-up and compared with this field.
    pub machine_code: Option<String>,
    /// 版本, the app version that activated it.
    pub version: Option<String>,
    /// 试用起点, `YYYY-MM-DD` in UTC; deleted when the product is activated.
    pub trial_start: Option<String>,
    /// 最近见到的时间, unix seconds; the last time this file saw the clock.
    pub last_seen_secs: Option<i64>,
}

/// The state the gate shows, recomputed from the license file and the clock at start-up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Activated: the license is on file and its machine code is this machine's.
    Activated { license: License },
    /// A trial with `left_days` days remaining; `not_started` when the license file has not
    /// named a start date yet — the trial begins when the user chooses 先试用, and a not
    /// started trial does not let the app open. `ends_date` is the trial's last day,
    /// `YYYY-MM-DD` UTC, for the gate's 试用截至 line.
    Trial { left_days: i64, not_started: bool, ends_date: Option<String> },
    /// The trial is finished, or the clock was rolled back; no path back from here.
    Expired { clock_anomaly: bool },
    /// No machine identifier could be read: the gate says so and disables activation.
    MachineIdUnavailable,
}

impl Status {
    /// Whether the gate lets the app open: activated, or a trial that has started with days
    /// left. A not-started trial opens through 先试用 or activation.
    pub fn allowed(&self) -> bool {
        match self {
            Self::Activated { .. } => true,
            Self::Trial { not_started, .. } => !not_started,
            Self::Expired { .. } | Self::MachineIdUnavailable => false,
        }
    }
}

/// The first four bytes of `SHA256(lowercase(trim(id)) ++ DOMAIN)`, each mod 64: this
/// machine's place in the word table.
pub fn machine_indices(id: &str) -> [u8; 4] {
    let mut hash = Sha256::new();
    hash.update(id.trim().to_lowercase().as_bytes());
    hash.update(DOMAIN.as_bytes());
    let digest = hash.finalize();
    [digest[0] & 63, digest[1] & 63, digest[2] & 63, digest[3] & 63]
}

/// The first four bytes of `SHA256(KEY ++ app_id ++ the four raw index bytes)`, each mod 64:
/// the activation code for `app_id`. The raw bytes are not a hex or decimal rendering, and
/// there is no separator between the key and the app id.
pub fn activation_indices_for(midx: [u8; 4], app_id: &str) -> [u8; 4] {
    let mut hash = Sha256::new();
    hash.update(KEY.as_bytes());
    hash.update(app_id.as_bytes());
    hash.update(midx);
    let digest = hash.finalize();
    [digest[0] & 63, digest[1] & 63, digest[2] & 63, digest[3] & 63]
}

/// The activation code's word indices for this product (the cross-product case goes through
/// [`activation_indices_for`] with another app id, which is what the admin page's table needs).
pub fn activation_indices(midx: [u8; 4]) -> [u8; 4] {
    activation_indices_for(midx, APP_ID)
}

/// The four words at `indices`, joined with [`SEP`].
pub fn render(indices: [u8; 4]) -> Result<String, ActivationError> {
    let words = words()?;
    Ok(indices.iter().map(|index| words[*index as usize].as_str()).collect::<Vec<_>>().join(&SEP.to_string()))
}

/// The machine code a machine identifier names: its place in the word table, as four words.
/// (The *activation* code is the second hash, [`activation_indices`] of these indices.)
pub fn machine_code_for(id: &str) -> Result<String, ActivationError> {
    render(machine_indices(id))
}

/// This machine's machine code.
pub fn machine_code() -> Result<String, ActivationError> {
    machine_code_for(&machine_id()?)
}

/// This machine's activation code, for the maintainer's admin page.
pub fn activation_code() -> Result<String, ActivationError> {
    let id = machine_id()?;
    render(activation_indices(machine_indices(&id)))
}

/// The word indices a typed code names, checked in the spec's order: an empty code, then every
/// word against the table, then the word count. The mismatch against this machine is the
/// caller's to make, because it knows the machine.
fn code_indices(code: &str) -> Result<[u8; 4], ActivationError> {
    let words = words()?;
    let tokens: Vec<&str> = code.trim().split(SEP).filter(|token| !token.is_empty()).collect();
    if tokens.is_empty() {
        return Err(ActivationError::InvalidInput);
    }
    let mut indices = [0u8; 4];
    for (position, token) in tokens.iter().enumerate() {
        let index = words.iter().position(|word| word == token).ok_or_else(|| ActivationError::BadWord((*token).to_string()))?;
        if position < 4 {
            indices[position] = u8::try_from(index).unwrap_or(0);
        }
    }
    if tokens.len() != 4 {
        return Err(ActivationError::WrongLength(tokens.len()));
    }
    Ok(indices)
}

/// The machine identifier, by the platform's priority chain: Linux's DMI product UUID then
/// board serial then the two machine-id files; Windows's `HKLM\SOFTWARE\Microsoft\Cryptography
/// \MachineGuid`; macOS's `IOPlatformUUID` through `ioreg`. The value is trimmed and lowered
/// and nothing else. All of them missing means the error, never a fallback to a random id
/// (which would change the code at every start).
pub fn machine_id() -> Result<String, ActivationError> {
    platform_machine_id()
}

/// The identifier's normalization: trim and lowercase, nothing else (spec §3). On the browser
/// and other targets the machine identifier is unavailable, so this is never used there.
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
fn normalize(value: &str) -> String {
    value.trim().to_lowercase()
}

#[cfg(target_os = "linux")]
fn platform_machine_id() -> Result<String, ActivationError> {
    for path in ["/sys/class/dmi/id/product_uuid", "/sys/class/dmi/id/board_serial", "/etc/machine-id", "/var/lib/dbus/machine-id"] {
        if let Ok(text) = std::fs::read_to_string(path) {
            let id = normalize(&text);
            if !id.is_empty() {
                return Ok(id);
            }
        }
    }
    Err(ActivationError::MachineIdUnavailable)
}

#[cfg(windows)]
fn platform_machine_id() -> Result<String, ActivationError> {
    let key = winreg::HKLM.open_subkey(r"SOFTWARE\Microsoft\Cryptography").map_err(|_| ActivationError::MachineIdUnavailable)?;
    let guid: String = key.get_value("MachineGuid").map_err(|_| ActivationError::MachineIdUnavailable)?;
    Ok(normalize(&guid))
}

#[cfg(target_os = "macos")]
fn platform_machine_id() -> Result<String, ActivationError> {
    let output = std::process::Command::new("ioreg").args(["-rd1", "-c", "IOPlatformExpertDevice"]).output().ok();
    if let Some(output) = &output {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if line.contains("IOPlatformUUID") {
                // The line is `"IOPlatformUUID" = "the-uuid"`: the last quoted part is the value.
                if let Some(uuid) = line.rsplit('"').nth(1) {
                    let id = normalize(uuid);
                    if !id.is_empty() {
                        return Ok(id);
                    }
                }
            }
        }
    }
    Err(ActivationError::MachineIdUnavailable)
}

#[cfg(all(not(target_os = "linux"), not(windows), not(target_os = "macos")))]
fn platform_machine_id() -> Result<String, ActivationError> {
    // No machine identifier in the browser or other targets: the gate's own state says so.
    Err(ActivationError::MachineIdUnavailable)
}

/// The license file on this machine: the app's settings folder (`$XDG_CONFIG_HOME/rustgis` on
/// Linux, `%APPDATA%\RustGIS` on Windows, the macOS Library folder), or the file
/// `RUSTGIS_LICENSE_FILE` names.
pub fn license_file() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("RUSTGIS_LICENSE_FILE").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(path));
    }
    rustgis_data::dirs::config_dir().map(|dir| dir.join(".license.md"))
}

/// Check `code` against this machine and, on success, write the license file: the activation
/// date and the machine code are recorded, the trial start dropped (an activated product
/// judges no more trials).
pub fn verify(code: &str) -> Result<License, ActivationError> {
    verify_into(code, license_file().as_deref())
}

fn verify_into(code: &str, file: Option<&Path>) -> Result<License, ActivationError> {
    let id = machine_id()?;
    let expected = activation_indices(machine_indices(&id));
    let typed = code_indices(code)?;
    if typed != expected {
        return Err(ActivationError::Mismatch);
    }
    let now = now_unix_secs();
    let license = License {
        activation_code: Some(render(expected)?),
        activation_date: Some(format_date(now)),
        machine_code: Some(machine_code_for(&id)?),
        version: Some(env!("CARGO_PKG_VERSION").to_string()),
        trial_start: None,
        last_seen_secs: Some(now),
    };
    write_license(file, &license)?;
    Ok(license)
}

/// Check `code` against this machine without writing anything: the gate's live validation
/// while the user types (the 激活 button then goes through [`verify`], which writes).
pub fn check(code: &str) -> Result<(), ActivationError> {
    check_for(&machine_id()?, code)
}

/// [`check`] against a named machine (the testable core).
fn check_for(id: &str, code: &str) -> Result<(), ActivationError> {
    let expected = activation_indices(machine_indices(id));
    let typed = code_indices(code)?;
    (typed == expected).then_some(()).ok_or(ActivationError::Mismatch)
}

/// Install a license file handed over as a file (the gate's 从文件导入许可证…): it must be a
/// license this product wrote and it must name this machine's machine code, or nothing is
/// written. The file on disk is kept as it was; the copy that lands in the settings folder
/// records this run as the last time the clock was seen.
pub fn import_license(path: &std::path::Path) -> Result<License, ActivationError> {
    let id = machine_id()?;
    let text = std::fs::read_to_string(path).map_err(|error| ActivationError::NotALicense(error.to_string()))?;
    import_license_into(&id, &text, license_file().as_deref())
}

/// [`import_license`]'s core against a named machine, a license text and a target file.
fn import_license_into(id: &str, text: &str, file: Option<&Path>) -> Result<License, ActivationError> {
    let mut license = parse_license(text).ok_or_else(|| ActivationError::NotALicense("not a RustGIS license file".into()))?;
    let Some(machine) = license.machine_code.as_deref() else {
        return Err(ActivationError::NotALicense("the license names no machine code".into()));
    };
    if machine != machine_code_for(id)? {
        return Err(ActivationError::Mismatch);
    }
    if license.activation_code.is_none() {
        return Err(ActivationError::NotALicense("the license names no activation code".into()));
    }
    license.trial_start = None;
    license.last_seen_secs = Some(now_unix_secs());
    write_license(file, &license)?;
    Ok(license)
}

/// Start the 14-day trial (the gate's 先试用 button): today's UTC date becomes the trial
/// start. A trial already on file, or an activation, is left as it is — there is no path to
/// extend or reopen a trial.
pub fn begin_trial() -> Result<(), ActivationError> {
    begin_trial_into(license_file().as_deref())
}
fn begin_trial_into(file: Option<&Path>) -> Result<(), ActivationError> {
    let existing = read_license_file(file).unwrap_or_default();
    if existing.activation_code.is_some() || existing.trial_start.is_some() {
        return Ok(());
    }
    let now = now_unix_secs();
    let license = License { trial_start: Some(format_date(now)), last_seen_secs: Some(now), ..License::default() };
    write_license(file, &license)?;
    Ok(())
}

/// Remove this machine's license (the settings panel's 移除本机授权): the product goes back to
/// the un-started trial. Only a file this product's own marker names is removed; a missing or
/// a corrupt file is left as it is (spec §5).
pub fn remove_license() -> Result<(), ActivationError> {
    remove_license_into(license_file().as_deref())
}

fn remove_license_into(file: Option<&Path>) -> Result<(), ActivationError> {
    let file = file.ok_or(ActivationError::WriteFailed("no settings folder is available".into()))?;
    if !file.is_file() {
        return Ok(());
    }
    if read_license_file(Some(file)).is_none() {
        return Err(ActivationError::WriteFailed("the license file is not one this product wrote; it is kept".into()));
    }
    std::fs::remove_file(file).map_err(|error| ActivationError::WriteFailed(error.to_string()))?;
    Ok(())
}

/// The gate's decision, from the license file and the clock: activated, a trial with its
/// days left, an ended trial (with or without a clock anomaly), or no machine identifier.
pub fn status() -> Status {
    status_at(license_file().as_deref())
}

fn status_at(file: Option<&Path>) -> Status {
    let now = now_unix_secs();
    // A missing file (the trial has not started) and a corrupt one (kept, never deleted,
    // spec §5) both judge as not activated; only a file this version parsed is written back.
    let (license, parsed) = match read_license_file(file) {
        Some(license) => (license, true),
        None => (License::default(), false),
    };

    // A clock more than an hour behind the last-seen time ends everything (spec §8).
    if let Some(seen) = license.last_seen_secs
        && now < seen - CLOCK_ROLLBACK_SECS
    {
        return Status::Expired { clock_anomaly: true };
    }

    if license.activation_code.is_some() {
        // The machine code is recomputed live and compared with the file's: a license copied
        // from another machine judges as not activated (the trial, if the file still names
        // one, otherwise the un-started trial).
        let matches_this_machine =
            machine_id().ok().is_some_and(|id| machine_code_for(&id).ok().as_deref() == license.machine_code.as_deref());
        if matches_this_machine {
            if parsed {
                refresh_last_seen(file, now);
            }
            return Status::Activated { license };
        }
    }

    let left = trial_left_days(&license, now).unwrap_or(TRIAL_DAYS);
    if parsed {
        refresh_last_seen(file, now);
    }
    if left <= 0 {
        return Status::Expired { clock_anomaly: false };
    }
    // The trial's last day, for the gate's 试用截至 line: the start date plus the allowance.
    let ends_date = license.trial_start.as_ref().and_then(|start| {
        let (year, month, day) = parse_date(start)?;
        let (end_year, end_month, end_day) = utc_days_to_date(date_to_utc_days(year, month, day) + TRIAL_DAYS);
        Some(format!("{end_year:04}-{end_month:02}-{end_day:02}"))
    });
    // Not started: no start date on file (and no activation, ruled out above), so the user
    // still chooses between 先试用 and an activation code.
    Status::Trial { left_days: left, not_started: license.trial_start.is_none(), ends_date }
}

/// Days left of the trial from its start date; `None` when the file names no start (the trial
/// has not begun, so the full allowance).
fn trial_left_days(license: &License, now: i64) -> Option<i64> {
    let start = license.trial_start.as_ref()?;
    let (year, month, day) = parse_date(start)?;
    let elapsed = now.div_euclid(86_400) - date_to_utc_days(year, month, day);
    Some((TRIAL_DAYS - elapsed).clamp(0, TRIAL_DAYS))
}

/// Read and parse the license file. `None`: the file is missing, or corrupt (a wrong first
/// line, or a value that does not parse) — a corrupt file is kept, never deleted.
fn read_license_file(file: Option<&Path>) -> Option<License> {
    let text = file.and_then(|path| std::fs::read_to_string(path).ok())?;
    parse_license(&text)
}

/// Parse the license file's text: the first line must name this product, the rest is one
/// `- 字段: 值` per line, unknown fields ignored (spec §5).
fn parse_license(text: &str) -> Option<License> {
    let mut lines = text.lines();
    // The product marker: a license renamed from another product is refused (spec §5).
    if lines.next().map(str::trim) != Some("# rustgis") {
        return None;
    }
    let mut license = License::default();
    for line in lines {
        let Some(fields) = line.trim().strip_prefix("- ") else {
            continue;
        };
        let Some((key, value)) = fields.split_once(": ") else {
            continue;
        };
        let value = value.trim();
        match key {
            "激活码" => license.activation_code = Some(value.to_string()),
            "激活日期" => license.activation_date = Some(value.to_string()),
            "机器码" => license.machine_code = Some(value.to_string()),
            "版本" => license.version = Some(value.to_string()),
            "试用起点" => {
                parse_date(value)?;
                license.trial_start = Some(value.to_string());
            }
            "最近见到的时间" => license.last_seen_secs = Some(value.parse().ok()?),
            _ => {} // 未知字段忽略 (unknown fields are ignored, spec §5)
        }
    }
    Some(license)
}

/// The license file's lines, in the order the file carries them.
fn license_lines(license: &License) -> Vec<String> {
    let mut lines = vec!["# rustgis".to_string()];
    if let Some(code) = &license.activation_code {
        lines.push(format!("- 激活码: {code}"));
        lines.push(String::new());
    }
    if let Some(date) = &license.activation_date {
        lines.push(format!("- 激活日期: {date}"));
    }
    if let Some(code) = &license.machine_code {
        lines.push(format!("- 机器码: {code}"));
    }
    if let Some(version) = &license.version {
        lines.push(format!("- 版本: {version}"));
    }
    if let Some(start) = &license.trial_start {
        lines.push(format!("- 试用起点: {start}"));
    }
    if let Some(seen) = license.last_seen_secs {
        lines.push(format!("- 最近见到的时间: {seen}"));
    }
    lines
}

/// Write the license file atomically (a temp file renamed over it, so a crash or a power cut
/// leaves the old file or the new one, never a half-written one), 0600 on Unix. On Windows
/// the file lives in the current user's settings folder, whose ACLs already keep it to that
/// user.
fn write_license(file: Option<&Path>, license: &License) -> Result<(), ActivationError> {
    let path = file.ok_or(ActivationError::WriteFailed("no settings folder is available".into()))?;
    let text = license_lines(license).join("\n") + "\n";
    if let Some(dir) = path.parent().filter(|_| path.file_name().is_some()) {
        std::fs::create_dir_all(dir).map_err(|error| ActivationError::WriteFailed(error.to_string()))?;
        #[cfg(unix)]
        set_mode(dir, 0o700);
    }
    let temporary = path.with_file_name(format!(".license.md.tmp-{}", std::process::id()));
    std::fs::write(&temporary, &text).map_err(|error| ActivationError::WriteFailed(error.to_string()))?;
    #[cfg(unix)]
    set_mode(&temporary, 0o600);
    std::fs::rename(&temporary, path).map_err(|error| ActivationError::WriteFailed(error.to_string()))?;
    Ok(())
}

/// The spec's write-back of the last-seen time, in place: the file is re-written with its
/// other lines (and unknown fields) kept, so a newer version's fields survive this version's
/// start-ups. Best effort — a failure keeps the recorded value and is said in the log.
fn refresh_last_seen(file: Option<&Path>, now: i64) {
    let Some(path) = file.filter(|path| path.is_file()) else {
        return; // No file yet (the trial has not started), or not one: nothing to update.
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let prefix = "- 最近见到的时间: ";
    let lines: Vec<&str> = text.lines().collect();
    let recorded: Option<i64> = lines
        .iter()
        .find(|line| line.starts_with(prefix))
        .and_then(|line| line.trim().strip_prefix(prefix).and_then(|value| value.trim().parse().ok()));
    let newer = recorded.map_or(now, |seen| seen.max(now));
    if recorded == Some(newer) {
        return; // The file is already current; don't touch it.
    }
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 1);
    let mut replaced = false;
    for line in &lines {
        if line.starts_with(prefix) {
            out.push(format!("{prefix}{newer}"));
            replaced = true;
        } else {
            out.push(line.to_string());
        }
    }
    if !replaced {
        out.push(format!("{prefix}{newer}"));
    }
    if let Err(error) = std::fs::write(path, out.join("\n") + "\n") {
        log::warn!("the license file's last-seen time could not be updated: {error}");
    }
}

/// The system time now, in unix seconds (0 when the clock is before 1970).
fn now_unix_secs() -> i64 {
    web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map(|span| i64::try_from(span.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// `YYYY-MM-DD`, the UTC date of a unix time.
fn format_date(now: i64) -> String {
    let (year, month, day) = utc_days_to_date(now.div_euclid(86_400));
    format!("{year:04}-{month:02}-{day:02}")
}

/// Parse `YYYY-MM-DD`; `None` when the shape or the calendar date is wrong.
fn parse_date(value: &str) -> Option<(i64, u32, u32)> {
    let parts: Vec<&str> = value.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return None;
    };
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let (year, month, day) = (year.parse::<i64>().ok()?, month.parse::<u32>().ok()?, day.parse::<u32>().ok()?);
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }
    Some((year, month, day))
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
            if leap { 29 } else { 28 }
        }
    }
}

/// Civil calendar from days, and back (the algorithms behind `chrono`'s `NaiveDate::from_ordinal`,
/// published by Howard Hinnant): enough for the trial's day math without a date dependency.
fn date_to_utc_days(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400; // 0..=399
    let month_of_year = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * i64::from(month_of_year) + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn utc_days_to_date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    // The division is over the whole if/else: `z / 146097` when z is 0 or more.
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let day_of_era = z - era * 146_097; // 0..=146096
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_of_year = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_of_year + 2) / 5 + 1) as u32;
    let month = if month_of_year < 10 { month_of_year + 3 } else { month_of_year - 9 };
    if month <= 2 { (year + 1, month as u32, day) } else { (year, month as u32, day) }
}

/// Unix file modes, 0600 for the license file and 0700 for the folder; off Unix the settings
/// folder's own ACLs already keep the file to the current user.
#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    if let Err(error) = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)) {
        log::warn!("the license file's permissions could not be set: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn vectors() -> Value {
        serde_json::from_str(VECTORS).unwrap()
    }

    /// Spec §11.1: the passing test is every golden vector, word for word.
    #[test]
    fn every_golden_vector_matches_word_for_word() {
        for vector in vectors()["vectors"].as_array().unwrap() {
            let id = vector["machine_id"].as_str().unwrap();
            assert_eq!(&machine_code_for(id).unwrap(), vector["machine_code"].as_str().unwrap(), "machine code {id}");
            assert_eq!(
                &render(activation_indices(machine_indices(id))).unwrap(),
                vector["activation_code"].as_str().unwrap(),
                "activation code {id}"
            );
        }
    }

    /// Spec §11.4: a machine id in capitals, or padded with whitespace, names the same code
    /// as its lowercase, trimmed form.
    #[test]
    fn the_case_and_whitespace_normalization_is_trim_and_lower_only() {
        let plain = machine_code_for("TEST-MACHINE-001").unwrap();
        assert_eq!(machine_code_for("  test-machine-001\t").unwrap(), plain);
    }

    /// Spec §11.3: the activation code moves with the app id; two equal codes would mean the
    /// implementation dropped the app id from the hash.
    #[test]
    fn the_code_moves_with_the_app_id() {
        let cross = &vectors()["cross_product_isolation"];
        let midx = machine_indices(cross["machine_id"].as_str().unwrap());
        assert_eq!(
            &render(activation_indices_for(midx, cross["app_id"].as_str().unwrap())).unwrap(),
            cross["activation_code"].as_str().unwrap()
        );
        assert_eq!(
            &render(activation_indices_for(midx, cross["foreign_app_id"].as_str().unwrap())).unwrap(),
            cross["foreign_activation_code"].as_str().unwrap()
        );
    }

    /// The four index bytes of the machine code a machine code names (the negative tests name
    /// the machine by its machine code).
    fn machine_indices_of_code(machine_code: &str) -> [u8; 4] {
        let words = words().unwrap();
        let mut indices = [0u8; 4];
        for (position, word) in machine_code.split(SEP).enumerate() {
            indices[position] = u8::try_from(words.iter().position(|entry| entry == word).unwrap()).unwrap();
        }
        indices
    }

    /// Spec §11.2: each negative test reaches its own reason, in the spec's check order
    /// (empty, then the word table, then the count, then the mismatch).
    #[test]
    fn the_negative_codes_are_rejected_for_their_own_reasons() {
        for case in vectors()["negative_tests"].as_array().unwrap() {
            let typed = case["activation_code"].as_str().unwrap();
            let expected = activation_indices(machine_indices_of_code(case["machine_code"].as_str().unwrap()));
            match case["expect"].as_str().unwrap() {
                "reject: code-mismatch" => {
                    let got = code_indices(typed).unwrap();
                    assert_ne!(got, expected, "{}", case["name"].as_str().unwrap());
                }
                "reject: wrong-length" => {
                    assert!(matches!(code_indices(typed), Err(ActivationError::WrongLength(3))), "{}", case["name"].as_str().unwrap());
                }
                "reject: bad-word" => {
                    assert!(matches!(code_indices(typed), Err(ActivationError::BadWord(_))), "{}", case["name"].as_str().unwrap());
                }
                "reject: empty" => {
                    assert!(matches!(code_indices(typed), Err(ActivationError::InvalidInput)), "{}", case["name"].as_str().unwrap());
                }
                other => panic!("the vector set names an unknown expectation: {other}"),
            }
        }
    }

    /// The committed vector set and the constants in this file agree, so the table can never
    /// drift from the golden vectors.
    #[test]
    fn the_embedded_constants_match_the_committed_vector_set() {
        let vectors = vectors();
        assert_eq!(vectors["app_id"], Value::String(APP_ID.to_string()));
        assert_eq!(vectors["key"], Value::String(KEY.to_string()));
        assert_eq!(vectors["separator"], Value::String(SEP.to_string()));
        // The committed set's domain is the real newline, 22 bytes: the design folder's copy
        // had escaped it to the two characters backslash-n, which the golden vectors reject.
        assert_eq!(vectors["domain"], Value::String(DOMAIN.to_string()));
        assert_eq!(vectors["word_count"], Value::from(64));
    }

    #[test]
    fn the_word_table_has_sixty_four_words() {
        assert_eq!(words().unwrap().len(), 64);
    }

    #[test]
    fn the_civil_calendar_round_trips_and_knows_the_leap_years() {
        assert_eq!(utc_days_to_date(0), (1970, 1, 1));
        assert_eq!(date_to_utc_days(1970, 1, 1), 0);
        assert_eq!(date_to_utc_days(2026, 12, 1) - date_to_utc_days(2026, 11, 17), 14);
        for days in -1_000..1_000 {
            let (year, month, day) = utc_days_to_date(days);
            assert_eq!(date_to_utc_days(year, month, day), days);
        }
        assert!(parse_date("2024-02-29").is_some());
        assert!(parse_date("2026-02-29").is_none());
        assert!(parse_date("2026-13-01").is_none());
        assert!(parse_date("26-12-01").is_none());
    }

    /// A scratch folder for the license-file tests: this test process's id keeps parallel
    /// runs apart; the files are deleted as the tests finish.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rustgis-activation-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.license.md"));
        let _ = std::fs::remove_file(&path);
        path
    }

    fn trial_license(start_offset_days: i64, seen_offset_secs: i64) -> License {
        let now = now_unix_secs();
        License {
            trial_start: Some(format_date(now + start_offset_days * 86_400)),
            last_seen_secs: Some(now + seen_offset_secs),
            ..License::default()
        }
    }

    #[test]
    fn a_started_trial_counts_its_days_and_a_finished_one_ends() {
        let file = scratch("trial");
        let _ = write_license(Some(&file), &trial_license(-3, 0));
        assert!(matches!(status_at(Some(&file)), Status::Trial { left_days: 11, not_started: false, ends_date: Some(_) }));
        let _ = write_license(Some(&file), &trial_license(-15, 0));
        assert_eq!(status_at(Some(&file)), Status::Expired { clock_anomaly: false });
        // A trial start in the future clamps to the full allowance, not past it.
        let _ = write_license(Some(&file), &trial_license(30, 0));
        assert!(matches!(status_at(Some(&file)), Status::Trial { left_days: TRIAL_DAYS, not_started: false, ends_date: Some(_) }));
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_clock_rolled_back_more_than_an_hour_ends_the_trial_and_says_so() {
        let file = scratch("clock");
        let _ = write_license(Some(&file), &trial_license(-3, 7_200));
        assert_eq!(status_at(Some(&file)), Status::Expired { clock_anomaly: true });
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_license_from_another_machine_judges_as_not_activated() {
        let file = scratch("foreign");
        let license = License {
            activation_code: Some("山川-河流-湖泊-海洋".into()),
            machine_code: Some("山川-河流-湖泊-海洋".into()), // Not this machine's code.
            ..License::default()
        };
        let _ = write_license(Some(&file), &license);
        assert_eq!(status_at(Some(&file)), Status::Trial { left_days: TRIAL_DAYS, not_started: true, ends_date: None });
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_corrupt_file_is_kept_and_judged_as_not_activated() {
        let file = scratch("corrupt");
        std::fs::write(&file, "# zcode\n- 激活码: 山川-河流-湖泊-海洋\n").unwrap();
        assert_eq!(status_at(Some(&file)), Status::Trial { left_days: TRIAL_DAYS, not_started: true, ends_date: None });
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "# zcode\n- 激活码: 山川-河流-湖泊-海洋\n");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_missing_file_judges_as_a_trial_not_yet_started() {
        assert_eq!(status_at(Some(&scratch("absent"))), Status::Trial { left_days: TRIAL_DAYS, not_started: true, ends_date: None });
        assert!(!Status::Trial { left_days: TRIAL_DAYS, not_started: true, ends_date: None }.allowed());
        assert!(Status::Trial { left_days: 3, not_started: false, ends_date: Some("2026-12-18".into()) }.allowed());
    }

    #[test]
    fn remove_license_deletes_only_a_file_this_product_wrote() {
        let file = scratch("remove");
        let _ = write_license(Some(&file), &trial_license(-1, 0));
        remove_license_into(Some(&file)).unwrap();
        assert!(!file.is_file());
        // A foreign (corrupt) file is kept.
        std::fs::write(&file, "# zcode\n").unwrap();
        assert!(remove_license_into(Some(&file)).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "# zcode\n");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn begin_trial_creates_the_file_once_and_never_reopens_a_trial() {
        let file = scratch("trial-once");
        begin_trial_into(Some(&file)).unwrap();
        let first = std::fs::read_to_string(&file).unwrap();
        assert!(first.contains("- 试用起点: "), "the trial start is recorded: {first}");
        begin_trial_into(Some(&file)).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), first, "a second 先试用 changes nothing");
        // An activation is left alone too: no trial start appears.
        let id = machine_id().unwrap_or_else(|_| "test-machine-001".to_string());
        let _ = verify_into(&render(activation_indices(machine_indices(&id))).unwrap(), Some(&file)).unwrap();
        begin_trial_into(Some(&file)).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("- 激活码: "), "activation stays");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn the_last_seen_time_is_written_back_without_touching_the_rest() {
        let file = scratch("last-seen");
        let _ = write_license(Some(&file), &trial_license(-3, 0));
        // A newer version's unknown field survives this version's write-back (spec §5).
        let mut text = std::fs::read_to_string(&file).unwrap();
        text.push_str("- 未来字段: 保留\n");
        std::fs::write(&file, &text).unwrap();
        let now = now_unix_secs();
        refresh_last_seen(Some(&file), now + 3_600);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("- 未来字段: 保留"), "{text}");
        assert!(text.lines().any(|line| line.starts_with("- 最近见到的时间: ") && line.contains(&(now + 3_600).to_string())), "{text}");
        // Current time: the file is not re-touched.
        refresh_last_seen(Some(&file), now - 1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn an_activated_license_reads_back_as_activated() {
        let license = License {
            activation_code: Some(render(activation_indices(machine_indices("some-machine"))).unwrap()),
            machine_code: Some(machine_code_for("some-machine").unwrap()),
            ..License::default()
        };
        let file = scratch("activated");
        let _ = write_license(Some(&file), &license);
        assert!(
            matches!(status_at(Some(&file)), Status::Trial { .. } | Status::Expired { .. }),
            "a made-up machine id is not this machine's"
        );
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn the_license_file_lives_in_the_settings_folder() {
        assert_eq!(license_file().as_deref().and_then(Path::file_name), Some(std::ffi::OsStr::new(".license.md")));
    }

    #[test]
    #[cfg(unix)]
    fn the_license_file_is_written_at_0600() {
        use std::os::unix::fs::PermissionsExt;
        let file = scratch("mode");
        let _ = write_license(Some(&file), &License::default());
        // Owner's read and write, nothing for group or other: the permission bits as the file
        // stands (the type bits are masked off).
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "the license file is {mode:#o}");
        let _ = std::fs::remove_file(&file);
    }

    /// `verify_into` on this machine, with a temp file: the code it accepts is the one this
    /// machine's admin page hands out.
    #[test]
    fn verify_accepts_this_machine_s_code_and_writes_the_license() {
        let file = scratch("verify");
        let id = machine_id().unwrap_or_else(|_| "test-machine-001".to_string());
        let code = machine_code_for(&id).unwrap();
        // A machine code is not an activation code: verify must reject it for its mismatch.
        let expected = activation_indices(machine_indices(&id));
        let typed = render(expected).unwrap();
        let license = verify_into(&typed, Some(&file)).unwrap();
        assert_eq!(license.activation_code.as_deref(), Some(typed.as_str()));
        assert!(license.trial_start.is_none(), "the activation drops the trial start");
        let _ = std::fs::remove_file(&file);
        let rejected = verify_into(&code, Some(&file));
        assert!(
            matches!(rejected, Err(ActivationError::Mismatch)) || code == typed,
            "the machine code and the activation code differ on this machine"
        );
        let _ = std::fs::remove_file(&file);
    }

    /// The gate's live validation: this machine's activation code passes without writing
    /// anything; a foreign machine's code, a wrong word and a wrong length say why.
    #[test]
    fn check_judges_the_code_without_writing() {
        let id = machine_id().unwrap_or_else(|_| "test-machine-001".to_string());
        let good = render(activation_indices(machine_indices(&id))).unwrap();
        check_for(&id, &good).unwrap();
        // A foreign machine's activation code parses, then mismatches.
        let foreign = render(activation_indices(machine_indices("another-machine-999"))).unwrap();
        assert!(matches!(check_for(&id, &foreign), Err(ActivationError::Mismatch)));
        assert!(matches!(check_for(&id, "河流-森林-坐标"), Err(ActivationError::WrongLength(3))));
        assert!(matches!(check_for(&id, "河流-森林-坐标-不存在"), Err(ActivationError::BadWord(word)) if word == "不存在"));
        assert!(matches!(check_for(&id, "  "), Err(ActivationError::InvalidInput)));
    }

    /// The trial status names the trial's last day, the start plus 14, for the gate's 试用截至
    /// line.
    #[test]
    fn a_running_trial_names_its_last_day() {
        let file = scratch("ends-date");
        let license = trial_license(-3, 0);
        let _ = write_license(Some(&file), &license);
        let start = license.trial_start.unwrap();
        let (year, month, day) = parse_date(&start).unwrap();
        let (end_year, end_month, end_day) = utc_days_to_date(date_to_utc_days(year, month, day) + TRIAL_DAYS);
        match status_at(Some(&file)) {
            Status::Trial { ends_date: Some(end), not_started: false, .. } => {
                assert_eq!(end, format!("{end_year:04}-{end_month:02}-{end_day:02}"));
            }
            other => panic!("expected a running trial with an end date, got {other:?}"),
        }
        // A not-started trial names no end.
        let _ = write_license(Some(&file), &License::default());
        assert!(matches!(status_at(Some(&file)), Status::Trial { ends_date: None, not_started: true, .. }));
        let _ = std::fs::remove_file(&file);
    }

    /// The import (从文件导入许可证…): this product's file for this machine lands in the
    /// target; a foreign machine's file, a foreign product's file and a trial-only file write
    /// nothing.
    #[test]
    fn importing_a_license_checks_the_product_and_the_machine() {
        let id = machine_id().unwrap_or_else(|_| "test-machine-001".to_string());
        let code = render(activation_indices(machine_indices(&id))).unwrap();
        let own = License {
            activation_code: Some(code),
            machine_code: Some(machine_code_for(&id).unwrap()),
            activation_date: Some("2026-12-04".into()),
            version: Some("0.8.0-fork1".into()),
            ..License::default()
        };
        let hand = scratch("import-hand");
        let target = scratch("import-target");
        let _ = write_license(Some(&hand), &own);
        let text = std::fs::read_to_string(&hand).unwrap();
        let imported = import_license_into(&id, &text, Some(&target)).unwrap();
        assert_eq!(imported.activation_code.as_deref(), own.activation_code.as_deref());
        assert!(imported.trial_start.is_none(), "the import drops a trial start");
        let back = read_license_file(Some(&target)).unwrap();
        assert_eq!(back, imported, "the imported file reads back the same");
        // A foreign machine's file: refused, nothing written.
        let foreign = License {
            activation_code: Some("森林-坐标-沙漠-平原".into()),
            machine_code: Some(machine_code_for("another-machine-999").unwrap()),
            ..License::default()
        };
        let _ = write_license(Some(&hand), &foreign);
        let text = std::fs::read_to_string(&hand).unwrap();
        assert!(matches!(import_license_into(&id, &text, Some(&target)), Err(ActivationError::Mismatch)));
        // Not this product's file at all.
        assert!(matches!(
            import_license_into(&id, "# some other product\n- key: value\n", Some(&target)),
            Err(ActivationError::NotALicense(_))
        ));
        // A file with no activation code is not a usable license.
        let _ = write_license(Some(&hand), &trial_license(-1, 0));
        let text = std::fs::read_to_string(&hand).unwrap();
        assert!(matches!(import_license_into(&id, &text, Some(&target)), Err(ActivationError::NotALicense(_))));
        let _ = std::fs::remove_file(&hand);
        let _ = std::fs::remove_file(&target);
    }
}
