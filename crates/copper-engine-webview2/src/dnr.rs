//! WebKit content-blocker JSON → Chromium Manifest V3 extension
//! (declarativeNetRequest rules + an element-hiding content script).
//!
//! WebView2 has no content-blocker API. Blocking through
//! `AddWebResourceRequestedFilter` costs a UI-thread hop per request and any
//! such filter can wedge service workers (WebView2Feedback #5764, Gmail), so
//! Copper compiles each list into an unpacked MV3 extension instead: network
//! rules run inside the browser process with no host round trip.
//!
//! # Mapping
//!
//! | WebKit | DNR |
//! |---|---|
//! | `url-filter` | the plain-domain shapes (`^https?://([^/]+\.)?host\.tld`, and AdGuard's `^[^:]+://+([^:/]+\.)?host\.tld[/:]`) become `requestDomains`; a pattern made only of literals, `.*`, `[/:&?]`, `^` and `$` (what the converted filter lists are) becomes `urlFilter` (`\|\|`, `*`, `^`, `\|`); anything else `regexFilter` |
//! | `url-filter-is-case-sensitive` | `isUrlFilterCaseSensitive` (WebKit's default, `false`, is set explicitly) |
//! | `load-type` first/third-party | `domainType` |
//! | `resource-type` | `resourceTypes` (absent: every type but `main_frame`, DNR's default) |
//! | `if-domain` / `unless-domain` | `initiatorDomains` / `excludedInitiatorDomains` |
//! | `block` | `block` |
//! | `make-https` | `upgradeScheme` |
//! | `block-cookies` | `modifyHeaders` removing `Cookie` / `Set-Cookie` |
//! | `ignore-previous-rules` | `allow` one priority above every earlier rule; with `if-domain` and a match-all filter, `allowAllRequests` on those top-level sites |
//! | `css-display-none` | `hide.js`, one content script (top frame, document start) carrying every sheet: the generic ones, and the site ones looked up by the page's host |
//!
//! Rules DNR cannot express (`if-top-url`, `unless-top-url`, `if-frame-url`,
//! `redirect`, `notify`, a block or hide held to one `load-context`, …) are
//! skipped and reported in [`Compiled::skipped`] rather than approximated in
//! a way that could block too much; an exception held to one
//! `load-context` applies in every frame (allowing too much is the safe
//! side).
//!
//! # Limits
//!
//! Network rules that differ only in their domains are merged into one rule
//! (a list's 50,000 blocked hosts become a handful of rules). Chromium keeps
//! [`MAX_RULES`] static rules per extension for certain and at most
//! [`MAX_REGEX_RULES`] regex rules: past either, the rules over the line are
//! left out (exceptions first kept) and counted in [`Compiled::skipped`], so
//! the extension always installs.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Deserialize;
use serde_json::{Value, json};

/// The extension's display name starts with this, so stale Copper filters can
/// be told apart from any other extension a profile has.
pub const EXTENSION_NAME_PREFIX: &str = "Copper filter: ";

/// Chromium's `GUARANTEED_MINIMUM_STATIC_RULES`: static rules every
/// extension may enable whatever others use.
pub const MAX_RULES: usize = 30_000;
/// Chromium's `MAX_NUMBER_OF_REGEX_RULES`.
pub const MAX_REGEX_RULES: usize = 1_000;

/// The element-hiding content script; its `__COPPER_SHEETS__` becomes the sheets.
const HIDE_JS: &str = include_str!("js/hide.js");

/// Every DNR resource type except `main_frame` (DNR's own default).
const SUBRESOURCE_TYPES: [&str; 11] = [
    "sub_frame",
    "stylesheet",
    "script",
    "image",
    "font",
    "object",
    "xmlhttprequest",
    "ping",
    "media",
    "websocket",
    "other",
];

/// Why a list could not be compiled at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CompileError {
    #[error("rule list is not valid JSON: {0}")]
    Json(String),
    #[error("rule {index}: {reason}")]
    Rule { index: usize, reason: String },
}

/// A compiled list: the files of one MV3 extension.
#[derive(Debug, Clone, PartialEq)]
pub struct Compiled {
    /// `rules.json`: the static DNR ruleset.
    pub rules: Vec<Value>,
    /// The element-hiding rules, for `hide.js`.
    pub hiding: Hiding,
    /// Rules left out, with the reason (for logs).
    pub skipped: Vec<String>,
}

/// The `css-display-none` rules, as `hide.js` reads them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hiding {
    /// `(generation, css, unless-domains)` for every page.
    pub generic: Vec<(u32, String, Option<Vec<String>>)>,
    /// Site sheets' css, by index.
    pub sheets: Vec<String>,
    /// Domain (no `*`) → `(generation, exact host only, sheet index or -1
    /// for an exemption)`.
    pub sites: BTreeMap<String, Vec<(u32, bool, i64)>>,
}

impl Hiding {
    fn is_empty(&self) -> bool {
        self.generic.is_empty() && self.sheets.is_empty()
    }

    /// `hide.js`, or `None` when there is nothing to hide.
    pub fn script(&self) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let mut sites = String::new();
        for (domain, entries) in &self.sites {
            sites.push('\n');
            sites.push_str(domain);
            sites.push('\t');
            for (i, (g, exact, sheet)) in entries.iter().enumerate() {
                let sep = if i == 0 { "" } else { " " };
                sites.push_str(&format!("{sep}{g},{},{sheet}", u8::from(*exact)));
            }
        }
        let generic: Vec<Value> = self
            .generic
            .iter()
            .map(|(g, css, unless)| json!([g, css, unless.as_ref().map_or(json!(0), |u| json!(u))]))
            .collect();
        let data = json!([generic, sites, self.sheets.join("\u{1}")]);
        Some(HIDE_JS.replacen("__COPPER_SHEETS__", &data.to_string(), 1))
    }
}

#[derive(Deserialize)]
struct RawRule {
    trigger: RawTrigger,
    action: RawAction,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawTrigger {
    url_filter: String,
    #[serde(default)]
    url_filter_is_case_sensitive: bool,
    #[serde(default)]
    load_type: Option<Vec<String>>,
    #[serde(default)]
    load_context: Option<Vec<String>>,
    #[serde(default)]
    resource_type: Option<Vec<String>>,
    #[serde(default)]
    if_domain: Option<Vec<String>>,
    #[serde(default)]
    unless_domain: Option<Vec<String>>,
    #[serde(default)]
    if_top_url: Option<Value>,
    #[serde(default)]
    unless_top_url: Option<Value>,
    #[serde(default)]
    if_frame_url: Option<Value>,
    #[serde(default)]
    unless_frame_url: Option<Value>,
}

#[derive(Deserialize)]
struct RawAction {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    selector: Option<String>,
}

/// A WebKit domain list entry: `*example.com` covers subdomains, a bare
/// `example.com` only that host.
struct DomainEntry {
    host: String,
    subdomains: bool,
}

fn domain_entries(list: &[String]) -> Vec<DomainEntry> {
    list.iter()
        .filter_map(|d| {
            let (subdomains, host) = match d.strip_prefix('*') {
                Some(rest) => (true, rest),
                None => (false, d.as_str()),
            };
            let host = host.trim_matches('.').to_ascii_lowercase();
            (!host.is_empty()).then_some(DomainEntry { host, subdomains })
        })
        .collect()
}

/// `host\.tld` (WebKit escapes) → `host.tld`, if it is only a host.
fn escaped_host(rest: &str) -> Option<String> {
    let mut host = String::new();
    let mut chars = rest.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'.') => {
                chars.next();
                host.push('.');
            }
            c if c.is_ascii_alphanumeric() || c == '-' => host.push(c.to_ascii_lowercase()),
            _ => return None,
        }
    }
    let ok = host.contains('.') && !host.starts_with('.') && !host.ends_with('.');
    ok.then_some(host)
}

/// AdGuard's `||` (any scheme, any subdomain) as the converter writes it.
const ANY_SUBDOMAIN: &str = r"^[^:]+://+([^:/]+\.)?";

/// The plain-domain shapes → `host.tld`: Copper's own
/// `^https?://([^/]+\.)?host\.tld` (WebKit escapes the slashes or not) and
/// AdGuard's `^[^:]+://+([^:/]+\.)?host\.tld[/:]`.
fn domain_shape(filter: &str) -> Option<String> {
    if let Some(rest) = filter.strip_prefix(ANY_SUBDOMAIN) {
        return escaped_host(rest.strip_suffix("[/:]")?);
    }
    let f = filter.replace("\\/", "/");
    escaped_host(f.strip_prefix("^https?://([^/]+\\.)?")?)
}

/// A WebKit pattern as a DNR `urlFilter`, when it is made only of what the
/// filter-list converter writes for an ABP filter: literals (escaped or
/// not), `.*` (`*`), `[/:&?]` / `[/:]` (`^`, a separator), a leading `^`
/// (`|`) or [`ANY_SUBDOMAIN`] (`||`), and a final `$` (`|`).
fn url_filter(filter: &str) -> Option<String> {
    let (mut out, mut rest) = match filter.strip_prefix(ANY_SUBDOMAIN) {
        Some(rest) => ("||".to_string(), rest),
        None => match filter.strip_prefix('^') {
            Some(rest) => ("|".to_string(), rest),
            None => (String::new(), filter),
        },
    };
    let mut end = false;
    while !rest.is_empty() {
        if end {
            return None;
        }
        if let Some(r) = rest.strip_prefix(".*") {
            out.push('*');
            rest = r;
            continue;
        }
        if let Some(r) = rest
            .strip_prefix("[/:&?]")
            .or_else(|| rest.strip_prefix("[/:]"))
        {
            out.push('^');
            rest = r;
            continue;
        }
        let mut chars = rest.chars();
        let c = chars.next()?;
        let literal = match c {
            '$' => {
                out.push('|');
                end = true;
                rest = chars.as_str();
                continue;
            }
            '\\' => {
                let e = chars.next()?;
                if e.is_ascii_alphanumeric() {
                    return None;
                }
                e
            }
            '.' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '^' | '*' => return None,
            c => c,
        };
        // DNR's own specials can't be written literally; urlFilter is ASCII.
        if matches!(literal, '*' | '^' | '|') || !literal.is_ascii() || literal.is_ascii_control() {
            return None;
        }
        out.push(literal);
        rest = chars.as_str();
    }
    let ok = !out.trim_start_matches('|').is_empty() && !out.starts_with("||*");
    ok.then_some(out)
}

/// A host as a literal inside an RE2 pattern.
fn regex_escape(host: &str) -> String {
    let mut out = String::with_capacity(host.len() + 4);
    for c in host.chars() {
        if !c.is_ascii_alphanumeric() && c != '-' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn is_match_all(filter: &str) -> bool {
    matches!(filter, ".*" | "^.*" | "^.*$" | ".*$" | "")
}

fn resource_types(types: &[String], skipped: &mut Vec<String>) -> Vec<&'static str> {
    let mut out = BTreeSet::new();
    for t in types {
        match t.as_str() {
            "document" => {
                out.insert("main_frame");
                out.insert("sub_frame");
            }
            "image" => {
                out.insert("image");
            }
            "style-sheet" => {
                out.insert("stylesheet");
            }
            "script" => {
                out.insert("script");
            }
            "font" => {
                out.insert("font");
            }
            "raw" => {
                out.insert("xmlhttprequest");
                out.insert("websocket");
                out.insert("other");
            }
            "fetch" => {
                out.insert("xmlhttprequest");
            }
            "websocket" => {
                out.insert("websocket");
            }
            "svg-document" => {
                out.insert("sub_frame");
                out.insert("image");
            }
            "media" => {
                out.insert("media");
            }
            "ping" => {
                out.insert("ping");
            }
            "other" => {
                out.insert("other");
                out.insert("object");
            }
            other => skipped.push(format!("resource-type {other:?} has no DNR equivalent")),
        }
    }
    out.into_iter().collect()
}

/// Compile a WebKit content-blocker list. Malformed JSON (or a rule without
/// a trigger/action) is an error; rules DNR cannot express are skipped.
pub fn compile(rules_json: &str) -> Result<Compiled, CompileError> {
    let raw: Vec<Value> =
        serde_json::from_str(rules_json).map_err(|e| CompileError::Json(e.to_string()))?;
    let mut out = Compiled {
        rules: Vec::new(),
        hiding: Hiding::default(),
        skipped: Vec::new(),
    };
    // Every run of `ignore-previous-rules` starts a new generation; a rule's
    // priority grows with its generation so later rules beat earlier ones:
    // generation g's exceptions are 2g, its other rules 2g + 1.
    let mut generation: u32 = 0;
    let mut after_exception = false;
    let mut sheet_ids: HashMap<String, i64> = HashMap::new();
    for (index, value) in raw.into_iter().enumerate() {
        let rule: RawRule = serde_json::from_value(value).map_err(|e| CompileError::Rule {
            index,
            reason: e.to_string(),
        })?;
        let t = &rule.trigger;
        let unsupported = [
            ("if-top-url", t.if_top_url.is_some()),
            ("unless-top-url", t.unless_top_url.is_some()),
            ("if-frame-url", t.if_frame_url.is_some()),
            ("unless-frame-url", t.unless_frame_url.is_some()),
        ];
        if let Some((name, _)) = unsupported.iter().find(|(_, on)| *on) {
            out.skipped.push(format!(
                "rule {index}: trigger {name} has no DNR equivalent"
            ));
            continue;
        }
        if t.if_domain.is_some() && t.unless_domain.is_some() {
            out.skipped.push(format!(
                "rule {index}: if-domain and unless-domain together are invalid"
            ));
            continue;
        }
        let exception = rule.action.kind == "ignore-previous-rules";
        if t.load_context.is_some() && !exception {
            out.skipped
                .push(format!("rule {index}: load-context has no DNR equivalent"));
            continue;
        }
        if exception && !after_exception {
            generation += 1;
        }
        after_exception = exception;
        let if_domains = t.if_domain.as_deref().map(domain_entries);
        let unless_domains = t.unless_domain.as_deref().map(domain_entries);

        if rule.action.kind == "css-display-none" {
            let Some(selector) = rule.action.selector.as_deref().map(str::trim) else {
                return Err(CompileError::Rule {
                    index,
                    reason: "css-display-none without a selector".into(),
                });
            };
            if !is_match_all(&t.url_filter) {
                out.skipped.push(format!(
                    "rule {index}: css-display-none limited by url-filter {:?} is applied on every URL of its sites",
                    t.url_filter
                ));
            }
            let css = format!("{selector} {{ display: none !important; }}\n");
            match &if_domains {
                Some(d) => {
                    let next = out.hiding.sheets.len() as i64;
                    let sheet = *sheet_ids.entry(css.clone()).or_insert(next);
                    if sheet == next {
                        out.hiding.sheets.push(css);
                    }
                    for e in d {
                        out.hiding.sites.entry(e.host.clone()).or_default().push((
                            generation,
                            !e.subdomains,
                            sheet,
                        ));
                    }
                }
                None => {
                    let unless = t.unless_domain.as_ref().map(|u| {
                        u.iter()
                            .map(|d| d.trim_end_matches('.').to_ascii_lowercase())
                            .collect()
                    });
                    out.hiding.generic.push((generation, css, unless));
                }
            }
            continue;
        }

        let mut condition = serde_json::Map::new();
        let domain = domain_shape(&t.url_filter);
        match &domain {
            Some(host) => {
                condition.insert("requestDomains".into(), json!([host]));
            }
            None if is_match_all(&t.url_filter) => {}
            None => match url_filter(&t.url_filter) {
                Some(f) => {
                    condition.insert("urlFilter".into(), json!(f));
                    condition.insert(
                        "isUrlFilterCaseSensitive".into(),
                        json!(t.url_filter_is_case_sensitive),
                    );
                }
                None => {
                    condition.insert("regexFilter".into(), json!(t.url_filter));
                    condition.insert(
                        "isUrlFilterCaseSensitive".into(),
                        json!(t.url_filter_is_case_sensitive),
                    );
                }
            },
        }
        if let Some(load) = &t.load_type {
            match (
                load.iter().any(|l| l == "first-party"),
                load.iter().any(|l| l == "third-party"),
            ) {
                (true, false) => {
                    condition.insert("domainType".into(), json!("firstParty"));
                }
                (false, true) => {
                    condition.insert("domainType".into(), json!("thirdParty"));
                }
                _ => {}
            }
        }
        let types = match &t.resource_type {
            Some(types) => resource_types(types, &mut out.skipped),
            None => SUBRESOURCE_TYPES.to_vec(),
        };
        if types.is_empty() {
            out.skipped
                .push(format!("rule {index}: no resource type DNR can match"));
            continue;
        }
        if let Some(d) = &if_domains {
            let hosts: BTreeSet<&str> = d.iter().map(|e| e.host.as_str()).collect();
            condition.insert("initiatorDomains".into(), json!(hosts));
        }
        if let Some(d) = &unless_domains {
            let hosts: BTreeSet<&str> = d.iter().map(|e| e.host.as_str()).collect();
            condition.insert("excludedInitiatorDomains".into(), json!(hosts));
        }

        let base = 2 * generation + 1;
        let (action, priority) = match rule.action.kind.as_str() {
            "block" => (json!({"type": "block"}), base),
            "make-https" => (json!({"type": "upgradeScheme"}), base),
            "block-cookies" => (
                json!({
                    "type": "modifyHeaders",
                    "requestHeaders": [{"header": "cookie", "operation": "remove"}],
                    "responseHeaders": [{"header": "set-cookie", "operation": "remove"}],
                }),
                base,
            ),
            "ignore-previous-rules" => {
                // Whole sites exempted (Shield's per-site pause, a list's
                // `$document` / `$elemhide`): allow every request made in
                // tabs whose top document is on those sites, and hide
                // nothing there that came before. Exact hosts match by
                // regex (`requestDomains` would take their subdomains
                // too); `*host` entries by domain.
                if let (Some(d), true) = (&if_domains, is_match_all(&t.url_filter)) {
                    for e in d {
                        out.hiding.sites.entry(e.host.clone()).or_default().push((
                            generation,
                            !e.subdomains,
                            -1,
                        ));
                    }
                    let exact: BTreeSet<String> = d
                        .iter()
                        .filter(|e| !e.subdomains)
                        .map(|e| regex_escape(&e.host))
                        .collect();
                    let wide: BTreeSet<&str> = d
                        .iter()
                        .filter(|e| e.subdomains)
                        .map(|e| e.host.as_str())
                        .collect();
                    if !exact.is_empty() {
                        let alts: Vec<String> = exact.into_iter().collect();
                        push(
                            &mut out.rules,
                            base - 1,
                            json!({"type": "allowAllRequests"}),
                            json!({
                                "regexFilter": format!("^[a-z][a-z0-9+.-]*://({})(:[0-9]+)?(/|$)", alts.join("|")),
                                "resourceTypes": ["main_frame"],
                            }),
                        );
                    }
                    if !wide.is_empty() {
                        push(
                            &mut out.rules,
                            base - 1,
                            json!({"type": "allowAllRequests"}),
                            json!({
                                "requestDomains": wide,
                                "resourceTypes": ["main_frame"],
                            }),
                        );
                    }
                    continue;
                }
                (json!({"type": "allow"}), base - 1)
            }
            other => {
                out.skipped.push(format!(
                    "rule {index}: action {other:?} has no DNR equivalent"
                ));
                continue;
            }
        };
        let mut types = types;
        if exception && t.resource_type.is_none() {
            types.insert(0, "main_frame");
        }
        condition.insert("resourceTypes".into(), json!(types));
        push(&mut out.rules, priority, action, Value::Object(condition));
    }
    out.rules = merged(std::mem::take(&mut out.rules));
    cap(&mut out);
    for (i, r) in out.rules.iter_mut().enumerate() {
        r["id"] = json!(i + 1);
    }
    Ok(out)
}

fn push(rules: &mut Vec<Value>, priority: u32, action: Value, condition: Value) {
    rules.push(json!({"id": 0, "priority": priority, "action": action, "condition": condition}));
}

/// Rules that differ only in `requestDomains` become one rule with all of
/// them (same priority, so order never mattered between them).
fn merged(rules: Vec<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::with_capacity(rules.len());
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for mut rule in rules {
        let Some(domains) = rule["condition"]
            .as_object_mut()
            .and_then(|c| c.remove("requestDomains"))
        else {
            out.push(rule);
            continue;
        };
        let key = format!(
            "{}|{}|{}",
            rule["priority"], rule["action"], rule["condition"]
        );
        match by_key.get(&key) {
            Some(&i) => {
                if let (Some(all), Some(more)) = (
                    out[i]["condition"]["requestDomains"].as_array_mut(),
                    domains.as_array(),
                ) {
                    all.extend(more.iter().cloned());
                }
            }
            None => {
                rule["condition"]["requestDomains"] = domains;
                by_key.insert(key, out.len());
                out.push(rule);
            }
        }
    }
    for rule in &mut out {
        // `get_mut`: indexing a missing key would add a null.
        let d = rule
            .get_mut("condition")
            .and_then(|c| c.get_mut("requestDomains"));
        if let Some(d) = d.and_then(Value::as_array_mut) {
            let set: BTreeSet<String> = d
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            *d = set.into_iter().map(Value::from).collect();
        }
    }
    out
}

fn is_regex(rule: &Value) -> bool {
    rule["condition"].get("regexFilter").is_some()
}

/// Hold the rules to Chromium's limits: regex rules past
/// [`MAX_REGEX_RULES`], then rules past [`MAX_RULES`] (blocks before
/// exceptions), are left out and counted.
fn cap(out: &mut Compiled) {
    let mut regex = 0;
    let before = out.rules.len();
    out.rules.retain(|r| {
        if !is_regex(r) {
            return true;
        }
        regex += 1;
        regex <= MAX_REGEX_RULES
    });
    if out.rules.len() < before {
        out.skipped.push(format!(
            "{} regex rules over Chromium's {MAX_REGEX_RULES} left out",
            before - out.rules.len()
        ));
    }
    if out.rules.len() > MAX_RULES {
        let over = out.rules.len() - MAX_RULES;
        let mut drop = over;
        // From the end, single rules before the merged domain ones (each
        // of those is many hosts); exceptions always stay.
        for pass in [false, true] {
            for i in (0..out.rules.len()).rev() {
                let r = &out.rules[i];
                let kind = r["action"]["type"].as_str().unwrap_or("allow");
                let merged = r["condition"].get("requestDomains").is_some();
                if drop > 0 && !kind.starts_with("allow") && (pass || !merged) {
                    out.rules[i] = Value::Null;
                    drop -= 1;
                }
            }
            out.rules.retain(|r| !r.is_null());
        }
        out.rules.truncate(MAX_RULES);
        out.skipped
            .push(format!("{over} rules over Chromium's {MAX_RULES} left out"));
    }
}

impl Compiled {
    /// Whether any rule rewrites headers (needs host permissions).
    fn modifies_headers(&self) -> bool {
        self.rules
            .iter()
            .any(|r| r["action"]["type"] == "modifyHeaders")
    }

    /// `manifest.json` for the extension of filter `id`. `version_hash`
    /// changes with the rules so a reload is never mistaken for the same build.
    pub fn manifest(&self, id: &str, version_hash: u64) -> Value {
        // Chromium wants 1-4 dot-separated integers, each below 65536.
        let v = version_hash;
        let version = format!(
            "1.{}.{}.{}",
            (v >> 32) & 0xffff,
            (v >> 16) & 0xffff,
            v & 0xffff
        );
        let mut m = json!({
            "manifest_version": 3,
            "name": format!("{EXTENSION_NAME_PREFIX}{id}"),
            "description": "Content blocking rules compiled by Copper.",
            "version": version,
            "permissions": ["declarativeNetRequest"],
            "declarative_net_request": {
                "rule_resources": [{"id": "rules", "enabled": true, "path": "rules.json"}]
            },
        });
        if !self.hiding.is_empty() {
            m["content_scripts"] = json!([{
                "matches": ["http://*/*", "https://*/*"],
                "js": ["hide.js"],
                "run_at": "document_start",
            }]);
        }
        if self.modifies_headers() {
            m["host_permissions"] = json!(["<all_urls>"]);
        }
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOLDEN: &str = include_str!(
        "../../../shared/copper-linux/crates/copper-shield/tests/golden/mac-rules.json"
    );

    #[test]
    fn golden_mac_list() {
        let c = compile(GOLDEN).unwrap();
        assert!(c.skipped.is_empty(), "{:?}", c.skipped);
        // The 44 third-party blocks differ only in their domain: one rule.
        assert_eq!(c.rules.len(), 1);
        let first = &c.rules[0];
        assert_eq!(first["id"], 1);
        assert_eq!(first["priority"], 1);
        assert_eq!(first["action"]["type"], "block");
        assert_eq!(first["condition"]["domainType"], "thirdParty");
        assert!(first["condition"].get("regexFilter").is_none());
        let types = first["condition"]["resourceTypes"].as_array().unwrap();
        assert!(!types.contains(&json!("main_frame")));
        let domains = first["condition"]["requestDomains"].as_array().unwrap();
        assert_eq!(domains.len(), 44);
        for d in copper_shield::UNWANTED {
            assert!(domains.contains(&json!(d)), "{d}");
        }
        let g = &c.hiding.generic;
        assert_eq!(g.len(), 1);
        assert!(g[0].1.contains(".adsbygoogle"));
        assert!(g[0].1.ends_with("{ display: none !important; }\n"));
        assert!(c.hiding.sites.is_empty());
        let m = c.manifest("t", 1);
        assert_eq!(m["content_scripts"][0]["js"], json!(["hide.js"]));
        assert_eq!(m["content_scripts"][0]["run_at"], "document_start");
        assert!(m.get("host_permissions").is_none());
    }

    #[test]
    fn shield_lists_compile() {
        let standard = copper_shield::List::standard();
        assert_eq!(compile(&standard.json).unwrap(), compile(GOLDEN).unwrap());
        let exempt = copper_shield::List::exempting(["news.example.com", "Shop.Example.org."]);
        let c = compile(&exempt.json).unwrap();
        assert_eq!(c.rules.len(), 2);
        let last = c.rules.last().unwrap();
        assert_eq!(last["action"]["type"], "allowAllRequests");
        assert_eq!(last["priority"], 2);
        assert_eq!(
            last["condition"]["regexFilter"],
            r"^[a-z][a-z0-9+.-]*://(news\.example\.com|shop\.example\.org)(:[0-9]+)?(/|$)"
        );
        assert_eq!(last["condition"]["resourceTypes"], json!(["main_frame"]));
        // The hide sheet stays off on the exempted sites (exact hosts).
        assert_eq!(c.hiding.sites["news.example.com"], vec![(1, true, -1)]);
        assert_eq!(c.hiding.sites["shop.example.org"], vec![(1, true, -1)]);
    }

    #[test]
    fn generations_and_actions() {
        let json = r#"[
          {"trigger":{"url-filter":"ads[0-9]+\\.js","resource-type":["script"],"url-filter-is-case-sensitive":true},"action":{"type":"block"}},
          {"trigger":{"url-filter":".*","if-domain":["*good.com"]},"action":{"type":"ignore-previous-rules"}},
          {"trigger":{"url-filter":"^http://","unless-domain":["plain.org"]},"action":{"type":"make-https"}},
          {"trigger":{"url-filter":"track","load-type":["first-party"]},"action":{"type":"block-cookies"}},
          {"trigger":{"url-filter":"x","if-top-url":["a"]},"action":{"type":"block"}},
          {"trigger":{"url-filter":"x"},"action":{"type":"notify","notification":"n"}},
          {"trigger":{"url-filter":"tracker"},"action":{"type":"ignore-previous-rules"}},
          {"trigger":{"url-filter":".*","if-domain":["*shop.com","exact.net"]},"action":{"type":"css-display-none","selector":".promo"}}
        ]"#;
        let c = compile(json).unwrap();
        assert_eq!(c.skipped.len(), 2, "{:?}", c.skipped);
        let r = &c.rules;
        assert_eq!(r[0]["condition"]["regexFilter"], "ads[0-9]+\\.js");
        assert_eq!(r[0]["condition"]["isUrlFilterCaseSensitive"], true);
        assert_eq!(r[0]["condition"]["resourceTypes"], json!(["script"]));
        assert_eq!(r[0]["priority"], 1);
        assert_eq!(r[1]["action"]["type"], "allowAllRequests");
        assert_eq!(r[1]["priority"], 2);
        assert_eq!(r[1]["condition"]["requestDomains"], json!(["good.com"]));
        assert_eq!(r[2]["action"]["type"], "upgradeScheme");
        assert_eq!(r[2]["priority"], 3);
        assert_eq!(r[2]["condition"]["urlFilter"], "|http://");
        assert_eq!(
            r[2]["condition"]["excludedInitiatorDomains"],
            json!(["plain.org"])
        );
        assert_eq!(r[3]["action"]["type"], "modifyHeaders");
        assert_eq!(r[3]["condition"]["domainType"], "firstParty");
        assert_eq!(r[3]["condition"]["urlFilter"], "track");
        assert_eq!(r[4]["action"]["type"], "allow");
        assert_eq!(r[4]["priority"], 4);
        let types = r[4]["condition"]["resourceTypes"].as_array().unwrap();
        assert_eq!(types[0], "main_frame");
        let ids: Vec<u64> = r.iter().map(|x| x["id"].as_u64().unwrap()).collect();
        assert_eq!(ids, [1, 2, 3, 4, 5]);
        // The site sheet, and the exemption for good.com before it.
        let h = &c.hiding;
        assert_eq!(h.sheets, [".promo { display: none !important; }\n"]);
        assert_eq!(h.sites["shop.com"], vec![(2, false, 0)]);
        assert_eq!(h.sites["exact.net"], vec![(2, true, 0)]);
        assert_eq!(h.sites["good.com"], vec![(1, false, -1)]);
        let m = c.manifest("t", 0x1234_5678_9abc);
        assert_eq!(m["host_permissions"], json!(["<all_urls>"]));
        assert_eq!(m["name"], "Copper filter: t");
        assert_eq!(m["version"], "1.4660.22136.39612");
    }

    #[test]
    fn domain_shapes() {
        assert_eq!(
            domain_shape(r"^https?:\/\/([^\/]+\.)?ads\.example\.com").as_deref(),
            Some("ads.example.com")
        );
        assert_eq!(
            domain_shape(r"^https?://([^/]+\.)?x-y\.io").as_deref(),
            Some("x-y.io")
        );
        assert_eq!(
            domain_shape(r"^[^:]+://+([^:/]+\.)?ads\.example\.com[/:]").as_deref(),
            Some("ads.example.com")
        );
        assert_eq!(
            domain_shape(r"^[^:]+://+([^:/]+\.)?ads\.example\.com"),
            None
        );
        assert_eq!(domain_shape(r"^https?://([^/]+\.)?example\.com/ads"), None);
        assert_eq!(domain_shape(r"^https?://([^/]+\.)?localhost"), None);
        assert_eq!(domain_shape("example.com"), None);
    }

    #[test]
    fn url_filters_from_converted_lists() {
        let f = |s: &str| url_filter(s);
        assert_eq!(
            f(r"^[^:]+://+([^:/]+\.)?ads\.example\.com\/banner\/").as_deref(),
            Some("||ads.example.com/banner/")
        );
        assert_eq!(
            f(r"^[^:]+://+([^:/]+\.)?pahe\..*[/:&?]").as_deref(),
            Some("||pahe.*^")
        );
        assert_eq!(
            f(r"^[^:]+://+([^:/]+\.)?bash\.im\/webmaster$").as_deref(),
            Some("||bash.im/webmaster|")
        );
        assert_eq!(
            f(r"^[^:]+://+([^:/]+\.)?6profis\.de[/:].*\/banner_").as_deref(),
            Some("||6profis.de^*/banner_")
        );
        assert_eq!(
            f(r"\/pagepeelpro\.js\?").as_deref(),
            Some("/pagepeelpro.js?")
        );
        assert_eq!(f(r":\/\/10\.0\.0\.").as_deref(), Some("://10.0.0."));
        assert_eq!(f(r"&gtm=.*&tag_exp=").as_deref(), Some("&gtm=*&tag_exp="));
        assert_eq!(f("track").as_deref(), Some("track"));
        // Real regex stays regex.
        assert_eq!(
            f(r":\/\/ya\.r.*\/search").as_deref(),
            Some("://ya.r*/search")
        );
        assert_eq!(f(r"ads[0-9]+\.js"), None);
        assert_eq!(f(r"a.b"), None);
        assert_eq!(f(r"\d+"), None);
        assert_eq!(f(r"(a|b)"), None);
        assert_eq!(f(r"x$y"), None);
        assert_eq!(f(r"\*"), None);
        assert_eq!(f("bücher"), None);
        assert_eq!(f(r"^[^:]+://+([^:/]+\.)?.*x"), None);
        assert_eq!(f(""), None);
    }

    #[test]
    fn load_context_and_limits() {
        let mut rules = vec![
            json!({"trigger":{"url-filter":"x","load-context":["child-frame"]},"action":{"type":"block"}}),
            json!({"trigger":{"url-filter":".*","load-context":["child-frame"],"if-domain":["*a.test"]},"action":{"type":"ignore-previous-rules"}}),
        ];
        for i in 0..1_005 {
            rules.push(
                json!({"trigger":{"url-filter":format!("ad[0-9]{i}")},"action":{"type":"block"}}),
            );
        }
        for i in 0..40_000 {
            rules.push(json!({"trigger":{"url-filter":format!("\\/ad{i}\\.js")},"action":{"type":"block"}}));
        }
        for i in 0..20_000 {
            rules.push(json!({"trigger":{"url-filter":format!("^[^:]+://+([^:/]+\\.)?h{i}\\.test[/:]")},"action":{"type":"block"}}));
        }
        let c = compile(&serde_json::to_string(&rules).unwrap()).unwrap();
        assert_eq!(c.rules.len(), MAX_RULES);
        assert!(c.rules.iter().filter(|r| is_regex(r)).count() <= MAX_REGEX_RULES);
        assert!(c.skipped.iter().any(|s| s.contains("load-context")));
        assert!(
            c.skipped.iter().any(|s| s.contains("5 regex rules")),
            "{:?}",
            &c.skipped[c.skipped.len() - 2..]
        );
        assert!(
            c.skipped
                .iter()
                .any(|s| s.contains("over Chromium's 30000"))
        );
        // The exception held to child frames still applies; the 20,000
        // hosts are one rule.
        assert!(
            c.rules
                .iter()
                .any(|r| r["action"]["type"] == "allowAllRequests")
        );
        let hosts: Vec<usize> = c
            .rules
            .iter()
            .filter_map(|r| r["condition"]["requestDomains"].as_array().map(Vec::len))
            .collect();
        assert!(hosts.contains(&20_000), "{hosts:?}");
        // No rule carries a key it doesn't use.
        assert!(c.rules.iter().all(|r| {
            r["condition"]
                .as_object()
                .unwrap()
                .values()
                .all(|v| !v.is_null())
        }));
    }

    /// `hide.js` run by Node (when it is there) on a stand-in document:
    /// what each host ends up hiding.
    fn hidden_on(script: &str, host: &str) -> Option<String> {
        let harness = format!(
            "globalThis.location={{hostname:{host:?}}};let out='';\
             globalThis.document={{head:null,documentElement:{{appendChild:s=>{{out=s.textContent}}}},\
             createElement:()=>({{}})}};{script}\nprocess.stdout.write(out);"
        );
        let out = std::process::Command::new("node")
            .args(["-e", &harness])
            .output()
            .ok()?;
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Some(String::from_utf8(out.stdout).unwrap())
    }

    #[test]
    fn hide_js_picks_the_sheets_for_the_page() {
        let json = r##"[
          {"trigger":{"url-filter":".*","resource-type":["document"]},"action":{"type":"css-display-none","selector":".ad"}},
          {"trigger":{"url-filter":".*","unless-domain":["*news.test"]},"action":{"type":"css-display-none","selector":".banner"}},
          {"trigger":{"url-filter":".*","if-domain":["*shop.test","exact.test"]},"action":{"type":"css-display-none","selector":"#promo"}},
          {"trigger":{"url-filter":".*","if-domain":["*free.test"]},"action":{"type":"ignore-previous-rules"}},
          {"trigger":{"url-filter":".*","if-domain":["*free.test"]},"action":{"type":"css-display-none","selector":".late"}}
        ]"##;
        let c = compile(json).unwrap();
        let js = c.hiding.script().unwrap();
        let Some(plain) = hidden_on(&js, "example.com") else {
            eprintln!("SKIPPED: no node to run hide.js");
            return;
        };
        let sel = |css: &str| -> Vec<String> {
            css.lines()
                .map(|l| l.split(" {").next().unwrap().to_string())
                .collect()
        };
        assert_eq!(sel(&plain), [".ad", ".banner"]);
        assert_eq!(sel(&hidden_on(&js, "www.news.test").unwrap()), [".ad"]);
        assert_eq!(
            sel(&hidden_on(&js, "m.shop.test").unwrap()),
            [".ad", ".banner", "#promo"]
        );
        assert_eq!(
            sel(&hidden_on(&js, "exact.test").unwrap()),
            [".ad", ".banner", "#promo"]
        );
        assert_eq!(
            sel(&hidden_on(&js, "sub.exact.test").unwrap()),
            [".ad", ".banner"]
        );
        // Exempt from everything before the exception, not after it.
        assert_eq!(sel(&hidden_on(&js, "a.free.test.").unwrap()), [".late"]);
        // Copper's own pause: exact hosts, after everything.
        let paused = copper_shield::List::of("p", json.into(), ["shop.test"]);
        let js = compile(&paused.json).unwrap().hiding.script().unwrap();
        assert_eq!(hidden_on(&js, "shop.test").unwrap(), "");
        assert_eq!(
            sel(&hidden_on(&js, "m.shop.test").unwrap()),
            [".ad", ".banner", "#promo"]
        );
    }

    #[test]
    fn malformed_lists_fail() {
        assert!(matches!(compile("{"), Err(CompileError::Json(_))));
        assert!(matches!(compile("{}"), Err(CompileError::Json(_))));
        assert!(matches!(
            compile(r#"[{"trigger":{},"action":{"type":"block"}}]"#),
            Err(CompileError::Rule { index: 0, .. })
        ));
        assert!(matches!(
            compile(r#"[{"trigger":{"url-filter":".*"},"action":{"type":"css-display-none"}}]"#),
            Err(CompileError::Rule { index: 0, .. })
        ));
        let empty = compile("[]").unwrap();
        assert_eq!(empty.rules.len(), 0);
        assert!(empty.hiding.script().is_none());
        assert!(empty.manifest("e", 0).get("content_scripts").is_none());
    }

    #[test]
    fn every_bundled_list_compiles_within_chromium_limits() {
        let mut report = Vec::new();
        for piece in copper_shield::lists::every() {
            let (json, n) = piece.read().unwrap();
            let c = compile(&json).unwrap();
            let regex = c.rules.iter().filter(|r| is_regex(r)).count();
            assert!(
                c.rules.len() <= MAX_RULES && regex <= MAX_REGEX_RULES,
                "{}",
                piece.id
            );
            let js = c.hiding.script().unwrap_or_default();
            report.push(format!(
                "{} {n} → {} rules ({regex} regex), {} generic + {} site sheets, hide.js {} KB, {} skipped",
                piece.id,
                c.rules.len(),
                c.hiding.generic.len(),
                c.hiding.sheets.len(),
                js.len() / 1024,
                c.skipped.len()
            ));
        }
        println!("{}", report.join("\n"));
    }
}
