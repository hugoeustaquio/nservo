use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use crate::core::adblock_match::host_matches_domain;
use crate::core::adblock_parse::{
    is_safe_css_selector, is_simple_css_selector, parse_cosmetic_domains, split_cosmetic_rule,
};

/// Maximum complex global cosmetic rules emitted by default.
/// Plain `#id`/`.class` selectors are uncapped because Stylo indexes them in O(1).
pub const MAX_GLOBAL_COMPLEX_COSMETIC_RULES: usize = 2500;
const MAX_SITE_COSMETIC_RULES: usize = 1000;
const SIMPLE_GROUP_CHUNK: usize = 128;

#[derive(Debug, Clone)]
struct DomainCosmeticRule {
    selector: String,
    excludes: Vec<String>,
}

/// Global + domain-scoped ABP cosmetic rule store (`##` / `#@#`).
#[derive(Debug, Default, Clone)]
pub(crate) struct CosmeticStore {
    global_simple: Vec<String>,
    global_simple_seen: HashSet<String>,
    global_complex: Vec<String>,
    global_complex_seen: HashSet<String>,
    global_exceptions: HashSet<String>,
    domain_hides: HashMap<String, Vec<DomainCosmeticRule>>,
    domain_exceptions: HashMap<String, HashSet<String>>,
}

impl CosmeticStore {
    /// Try to consume `line` as a cosmetic rule (or unsupported extended cosmetic rule).
    /// Returns `(consumed, added_rule)`.
    pub fn try_add_line(&mut self, line: &str) -> (bool, bool) {
        if line.contains("#?#")
            || line.contains("#%#")
            || line.contains("#$#")
            || line.contains("#@$#")
            || line.contains("#@?#")
        {
            return (true, false);
        }
        if let Some((domains_part, sel)) = split_cosmetic_rule(line, "#@#") {
            return (true, self.add_exception(domains_part, sel));
        }
        if let Some((domains_part, sel)) = split_cosmetic_rule(line, "##") {
            return (true, self.add_hide(domains_part, sel));
        }
        if line.starts_with('#') {
            return (true, false);
        }
        (false, false)
    }

    pub fn global_selectors_iter(&self) -> impl Iterator<Item = &str> {
        self.global_simple
            .iter()
            .chain(self.global_complex.iter())
            .map(String::as_str)
    }

    pub fn global_css(&self, max_rules: usize) -> String {
        self.build_global_css(max_rules, None)
    }

    pub fn global_css_for_host(&self, host: &str, max_rules: usize) -> String {
        let excluded = self.collect_domain_exceptions(&host.to_ascii_lowercase());
        self.build_global_css(max_rules, Some(&excluded))
    }

    pub fn site_css_for_host(&self, host: &str) -> String {
        if host.is_empty() || self.domain_hides.is_empty() {
            return String::new();
        }
        let lower = host.to_ascii_lowercase();
        let excluded = self.collect_domain_exceptions(&lower);
        let mut seen: HashSet<&str> = HashSet::new();
        let mut simple = Vec::new();
        let mut complex = Vec::new();
        let mut count = 0usize;

        let mut slice = lower.as_str();
        while !slice.is_empty() && count < MAX_SITE_COSMETIC_RULES {
            if let Some(rules) = self.domain_hides.get(slice) {
                for rule in rules {
                    if count >= MAX_SITE_COSMETIC_RULES {
                        break;
                    }
                    let sel = rule.selector.as_str();
                    if self.global_exceptions.contains(sel)
                        || excluded.contains(sel)
                        || rule
                            .excludes
                            .iter()
                            .any(|ex| host_matches_domain(&lower, ex))
                    {
                        continue;
                    }
                    if seen.insert(sel) {
                        if is_simple_css_selector(sel) {
                            simple.push(sel);
                        } else {
                            complex.push(sel);
                        }
                        count += 1;
                    }
                }
            }
            match slice.find('.') {
                Some(dot) => slice = &slice[dot + 1..],
                None => break,
            }
        }
        format_cosmetic_css(&simple, &complex)
    }

    fn push_global(&mut self, sel: &str) -> bool {
        if is_simple_css_selector(sel) {
            if self.global_simple_seen.insert(sel.to_string()) {
                self.global_simple.push(sel.to_string());
                return true;
            }
        } else if self.global_complex.len() < MAX_GLOBAL_COMPLEX_COSMETIC_RULES
            && self.global_complex_seen.insert(sel.to_string())
        {
            self.global_complex.push(sel.to_string());
            return true;
        }
        false
    }

    fn add_hide(&mut self, domains_part: &str, sel_raw: &str) -> bool {
        let sel = sel_raw.trim();
        if !is_safe_css_selector(sel) {
            return false;
        }
        if domains_part.is_empty() {
            return self.push_global(sel);
        }
        let Some((includes, excludes)) = parse_cosmetic_domains(domains_part) else {
            return false;
        };
        if includes.is_empty() {
            let added = self.push_global(sel);
            for dom in excludes {
                self.domain_exceptions
                    .entry(dom)
                    .or_default()
                    .insert(sel.to_string());
            }
            return added;
        }
        for dom in includes {
            self.domain_hides
                .entry(dom)
                .or_default()
                .push(DomainCosmeticRule {
                    selector: sel.to_string(),
                    excludes: excludes.clone(),
                });
        }
        true
    }

    fn add_exception(&mut self, domains_part: &str, sel_raw: &str) -> bool {
        let sel = sel_raw.trim();
        if !is_safe_css_selector(sel) {
            return false;
        }
        if domains_part.is_empty() {
            return self.global_exceptions.insert(sel.to_string());
        }
        let Some((includes, _)) = parse_cosmetic_domains(domains_part) else {
            return false;
        };
        if includes.is_empty() {
            return false;
        }
        for dom in includes {
            self.domain_exceptions
                .entry(dom)
                .or_default()
                .insert(sel.to_string());
        }
        true
    }

    fn build_global_css(
        &self,
        max_complex_rules: usize,
        extra_excluded: Option<&HashSet<&str>>,
    ) -> String {
        let is_excluded = |s: &str| {
            self.global_exceptions.contains(s) || extra_excluded.is_some_and(|ex| ex.contains(s))
        };
        let mut simple = Vec::with_capacity(self.global_simple.len());
        for sel in &self.global_simple {
            if !is_excluded(sel) {
                simple.push(sel.as_str());
            }
        }
        let mut complex = Vec::new();
        for sel in &self.global_complex {
            if complex.len() >= max_complex_rules {
                break;
            }
            if !is_excluded(sel) {
                complex.push(sel.as_str());
            }
        }
        format_cosmetic_css(&simple, &complex)
    }

    fn collect_domain_exceptions(&self, host_lower: &str) -> HashSet<&str> {
        let mut excluded = HashSet::new();
        if self.domain_exceptions.is_empty() || host_lower.is_empty() {
            return excluded;
        }
        let mut slice = host_lower;
        while !slice.is_empty() {
            if let Some(set) = self.domain_exceptions.get(slice) {
                for sel in set {
                    excluded.insert(sel.as_str());
                }
            }
            match slice.find('.') {
                Some(dot) => slice = &slice[dot + 1..],
                None => break,
            }
        }
        excluded
    }
}

fn format_cosmetic_css(simple: &[&str], complex: &[&str]) -> String {
    let mut css = String::new();
    for chunk in simple.chunks(SIMPLE_GROUP_CHUNK) {
        for (i, sel) in chunk.iter().enumerate() {
            if i > 0 {
                css.push(',');
            }
            css.push_str(sel);
        }
        css.push_str(" { display: none !important; }\n");
    }
    for sel in complex {
        let _ = writeln!(&mut css, "{sel} {{ display: none !important; }}");
    }
    css
}
