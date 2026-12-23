//! Language-agnostic symbol-level impact analysis over SM-extracted `FileFacts`.
//!
//! Family crates (`ruby-merge`, `rust-merge`, `typescript-merge`, etc.) extract
//! `FileFacts` from `tree-haver` normalized trees using `canonical_ast_fingerprint`.
//! This module owns symbol diffing, transitive callee propagation, consumer
//! call-site matching, and verdict classification.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CallShape {
    pub positional: usize,
    pub keywords: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CallableSignature {
    pub required: usize,
    pub optional: usize,
    pub required_keywords: Vec<String>,
    pub optional_keywords: Vec<String>,
}

impl CallableSignature {
    fn accepts(&self, call: &CallShape) -> bool {
        (self.required..=self.required + self.optional).contains(&call.positional)
            && self.required_keywords.iter().all(|key| call.keywords.contains(key))
            && call.keywords.iter().all(|key| {
                self.required_keywords.contains(key) || self.optional_keywords.contains(key)
            })
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SymbolRecord {
    pub parameters: Option<CallableSignature>,
    pub id: String,
    pub name: String,
    pub kind: String,
    pub signature: String,
    pub body_fingerprint: String,
    pub callees: Vec<String>,
    pub exported: bool,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CallSite {
    pub arguments: Option<CallShape>,
    pub offset: usize,
    pub target: Option<String>,
    pub name: String,
    pub qualifier: Option<String>,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DynamicEscape {
    pub kind: String,
    pub file: String,
    pub line: usize,
    pub snippet: String,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct FileFacts {
    pub file: String,
    pub language: String,
    pub symbols: Vec<SymbolRecord>,
    pub calls: Vec<CallSite>,
    pub dynamic_escapes: Vec<DynamicEscape>,
    pub parse_errors: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Removed,
    SignatureChanged,
    BodyChanged,
    TransitiveBodyChanged,
}

impl ChangeKind {
    pub fn severity(self) -> u8 {
        match self {
            Self::Removed => 3,
            Self::SignatureChanged => 2,
            Self::BodyChanged | Self::TransitiveBodyChanged => 1,
        }
    }

    pub fn is_breaking(self) -> bool {
        matches!(self, Self::Removed | Self::SignatureChanged)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SymbolChange {
    pub symbol_id: String,
    pub name: String,
    pub kind: ChangeKind,
    pub file: String,
    pub before_signature: Option<String>,
    pub after_signature: Option<String>,
    pub via: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AffectedCall {
    pub call: CallSite,
    pub change: SymbolChange,
    pub matched_by: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Verdict {
    Safe,
    Behavioral,
    Breaking,
    Unknown,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Safe => "SAFE",
            Self::Behavioral => "BEHAVIORAL",
            Self::Breaking => "BREAKING",
            Self::Unknown => "UNKNOWN",
        }
    }

    pub fn exit_code(self) -> i32 {
        match self {
            Self::Safe => 0,
            Self::Behavioral => 1,
            Self::Breaking => 2,
            Self::Unknown => 3,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ImpactReport {
    pub uncertainties: Vec<String>,
    pub coverage: String,
    pub verdict: Verdict,
    pub summary: String,
    pub changed_symbols: Vec<SymbolChange>,
    pub affected_calls: Vec<AffectedCall>,
    pub dynamic_escapes: Vec<DynamicEscape>,
    pub parse_errors: Vec<String>,
}

/// Diff extracted `FileFacts` between two dependency versions, including
/// fixed-point transitive callee propagation inside the dependency.
pub fn diff_symbol_facts(before: &[FileFacts], after: &[FileFacts]) -> Vec<SymbolChange> {
    let mut before_map: BTreeMap<&str, &SymbolRecord> = BTreeMap::new();
    for facts in before {
        for sym in &facts.symbols {
            before_map.insert(sym.id.as_str(), sym);
        }
    }

    let mut after_map: BTreeMap<&str, &SymbolRecord> = BTreeMap::new();
    for facts in after {
        for sym in &facts.symbols {
            after_map.insert(sym.id.as_str(), sym);
        }
    }

    let mut changes: BTreeMap<String, SymbolChange> = BTreeMap::new();

    for (id, before_sym) in &before_map {
        match after_map.get(id) {
            None => {
                changes.insert(
                    (*id).to_string(),
                    SymbolChange {
                        symbol_id: before_sym.id.clone(),
                        name: before_sym.name.clone(),
                        kind: ChangeKind::Removed,
                        file: before_sym.file.clone(),
                        before_signature: Some(before_sym.signature.clone()),
                        after_signature: None,
                        via: None,
                    },
                );
            }
            Some(after_sym) => {
                if before_sym.signature != after_sym.signature
                    || (before_sym.exported && !after_sym.exported)
                {
                    changes.insert(
                        (*id).to_string(),
                        SymbolChange {
                            symbol_id: after_sym.id.clone(),
                            name: after_sym.name.clone(),
                            kind: ChangeKind::SignatureChanged,
                            file: after_sym.file.clone(),
                            before_signature: Some(before_sym.signature.clone()),
                            after_signature: Some(after_sym.signature.clone()),
                            via: None,
                        },
                    );
                } else if before_sym.body_fingerprint != after_sym.body_fingerprint {
                    changes.insert(
                        (*id).to_string(),
                        SymbolChange {
                            symbol_id: after_sym.id.clone(),
                            name: after_sym.name.clone(),
                            kind: ChangeKind::BodyChanged,
                            file: after_sym.file.clone(),
                            before_signature: Some(before_sym.signature.clone()),
                            after_signature: Some(after_sym.signature.clone()),
                            via: None,
                        },
                    );
                }
            }
        }
    }

    let mut callers = BTreeMap::new();
    for sym in after_map.values() {
        for callee in &sym.callees {
            callers.entry(callee.as_str()).or_insert_with(Vec::new).push(*sym);
        }
    }
    let mut queue: VecDeque<_> = changes.keys().cloned().collect();
    while let Some(id) = queue.pop_front() {
        for sym in callers.get(id.as_str()).into_iter().flatten() {
            if changes.contains_key(&sym.id) {
                continue;
            }
            let Some(old) = before_map.get(sym.id.as_str()) else {
                continue;
            };
            queue.push_back(sym.id.clone());
            changes.insert(
                sym.id.clone(),
                SymbolChange {
                    symbol_id: sym.id.clone(),
                    name: sym.name.clone(),
                    kind: ChangeKind::TransitiveBodyChanged,
                    file: sym.file.clone(),
                    before_signature: Some(old.signature.clone()),
                    after_signature: Some(sym.signature.clone()),
                    via: Some(id.clone()),
                },
            );
        }
    }
    changes.into_values().collect()
}

/// Analyze the impact of upgrading a dependency (`before` -> `after`) on `consumer`.
pub fn analyze_impact(
    before: &[FileFacts],
    after: &[FileFacts],
    consumer: &[FileFacts],
) -> ImpactReport {
    let mut parse_errors = Vec::new();
    for facts in before.iter().chain(after).chain(consumer) {
        for err in &facts.parse_errors {
            parse_errors.push(format!("{}: {}", facts.file, err));
        }
    }

    let mut uncertainties = parse_errors.clone();
    let languages: HashSet<_> = before
        .iter()
        .chain(after)
        .chain(consumer)
        .map(|f| if f.language == "tsx" { "typescript" } else { &f.language })
        .collect();
    if languages.len() > 1 {
        uncertainties.push("mixed languages: select one with --lang".into());
    }
    for (role, files) in [("before", before), ("after", after), ("consumer", consumer)] {
        if files.is_empty() {
            uncertainties.push(format!("{role}: no supported files"));
        }
        if role != "consumer" {
            let mut ids = HashSet::new();
            for sym in files.iter().flat_map(|f| &f.symbols) {
                if !ids.insert(&sym.id) {
                    uncertainties.push(format!("{role}: ambiguous declaration {}", sym.id));
                }
            }
        }
    }
    let changed_symbols =
        if uncertainties.is_empty() { diff_symbol_facts(before, after) } else { vec![] };
    let by_id: HashMap<_, _> = changed_symbols.iter().map(|c| (c.symbol_id.as_str(), c)).collect();
    let names: HashSet<_> = changed_symbols.iter().map(|c| c.name.as_str()).collect();
    let dynamic_escapes: Vec<_> = before
        .iter()
        .chain(after)
        .chain(consumer)
        .flat_map(|f| f.dynamic_escapes.clone())
        .collect();
    if before.iter().chain(after).any(|f| !f.dynamic_escapes.is_empty())
        || (!dynamic_escapes.is_empty() && !changed_symbols.is_empty())
    {
        uncertainties.push("dynamic dispatch".into());
    }
    fn symbols(files: &[FileFacts]) -> HashMap<&str, &SymbolRecord> {
        files.iter().flat_map(|f| &f.symbols).map(|s| (s.id.as_str(), s)).collect()
    }
    let old = symbols(before);
    let new = symbols(after);
    let mut affected_calls = vec![];
    for facts in consumer {
        for call in &facts.calls {
            let resolved = call.target.clone().or_else(|| {
                if facts.language == "ruby" {
                    return None;
                }
                match &call.qualifier {
                    Some(q) => [".", "::", "#"]
                        .iter()
                        .map(|sep| format!("{q}{sep}{}", call.name))
                        .find(|id| by_id.contains_key(id.as_str())),
                    None => Some(call.name.clone()),
                }
            });
            let Some(id) = resolved else {
                if names.contains(call.name.as_str()) {
                    uncertainties
                        .push(format!("{}:{} unresolved {}", call.file, call.line, call.name));
                }
                continue;
            };
            let constructor = id
                .strip_suffix(".new")
                .filter(|_| {
                    facts.language == "ruby"
                        && !old.contains_key(id.as_str())
                        && !new.contains_key(id.as_str())
                })
                .map(|q| format!("{q}#initialize"));
            if let Some(&change) = by_id
                .get(id.as_str())
                .or_else(|| constructor.as_deref().and_then(|key| by_id.get(key)))
            {
                let mut change = change.clone();
                if change.kind == ChangeKind::SignatureChanged && facts.language == "ruby" {
                    let prior = old[change.symbol_id.as_str()];
                    let current = new[change.symbol_id.as_str()];
                    if prior.exported == current.exported {
                        match (&prior.parameters, &current.parameters, &call.arguments) {
                            (Some(a), Some(b), Some(args)) if a.accepts(args) => {
                                if b.accepts(args) {
                                    if prior.body_fingerprint == current.body_fingerprint {
                                        continue;
                                    }
                                    change.kind = ChangeKind::BodyChanged;
                                }
                            }
                            _ => {
                                uncertainties
                                    .push(format!("unresolved arguments for {}", change.symbol_id));
                                continue;
                            }
                        }
                    }
                }
                affected_calls.push(AffectedCall {
                    call: call.clone(),
                    change,
                    matched_by: "symbol".into(),
                });
            }
        }
    }
    let verdict = if affected_calls.iter().any(|a| a.change.kind.is_breaking()) {
        Verdict::Breaking
    } else if !uncertainties.is_empty() {
        Verdict::Unknown
    } else if !affected_calls.is_empty() {
        Verdict::Behavioral
    } else {
        Verdict::Safe
    };
    let summary = format!(
        "{}: {} affected call site(s), {} uncertainty reason(s).",
        verdict.as_str(),
        affected_calls.len(),
        uncertainties.len()
    );
    ImpactReport {
        coverage: if uncertainties.is_empty() { "complete_within_model" } else { "partial" }.into(),
        uncertainties,
        verdict,
        summary,
        changed_symbols,
        affected_calls,
        dynamic_escapes,
        parse_errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sym(id: &str, name: &str, sig: &str, fp: &str, callees: &[&str]) -> SymbolRecord {
        SymbolRecord {
            parameters: None,
            id: id.into(),
            name: name.into(),
            kind: "method".into(),
            signature: sig.into(),
            body_fingerprint: fp.into(),
            callees: callees.iter().map(|s| (*s).to_string()).collect(),
            exported: true,
            file: "lib.rb".into(),
            line: 1,
        }
    }

    #[test]
    fn transitive_helper_change_propagates_to_public_caller() {
        let before = vec![FileFacts {
            file: "lib.rb".into(),
            language: "ruby".into(),
            symbols: vec![
                sym("Calc#add", "add", "(a, b)", "fp_add", &["Calc#helper"]),
                sym("Calc#helper", "helper", "(x)", "fp_h1", &[]),
            ],
            ..Default::default()
        }];
        let after = vec![FileFacts {
            file: "lib.rb".into(),
            language: "ruby".into(),
            symbols: vec![
                sym("Calc#add", "add", "(a, b)", "fp_add", &["Calc#helper"]),
                sym("Calc#helper", "helper", "(x)", "fp_h2", &[]),
            ],
            ..Default::default()
        }];
        let consumer = vec![FileFacts {
            file: "app.rb".into(),
            language: "ruby".into(),
            calls: vec![CallSite {
                arguments: None,
                name: "add".into(),
                qualifier: Some("Calc.new".into()),
                target: Some("Calc#add".into()),
                offset: 0,
                file: "app.rb".into(),
                line: 3,
            }],
            ..Default::default()
        }];

        let report = analyze_impact(&before, &after, &consumer);
        assert_eq!(report.verdict, Verdict::Behavioral);
        assert_eq!(report.affected_calls.len(), 1);
        assert_eq!(report.affected_calls[0].change.kind, ChangeKind::TransitiveBodyChanged);
        assert_eq!(report.affected_calls[0].change.via.as_deref(), Some("Calc#helper"));
    }

    #[test]
    fn no_changes_with_dynamic_escape_is_still_safe() {
        let facts = vec![FileFacts {
            file: "lib.rb".into(),
            language: "ruby".into(),
            symbols: vec![sym("Calc#add", "add", "(a, b)", "fp_add", &[])],
            ..Default::default()
        }];
        let consumer = vec![FileFacts {
            file: "app.rb".into(),
            language: "ruby".into(),
            dynamic_escapes: vec![DynamicEscape {
                kind: "send".into(),
                file: "app.rb".into(),
                line: 2,
                snippet: "obj.send(m)".into(),
            }],
            ..Default::default()
        }];
        let report = analyze_impact(&facts, &facts, &consumer);
        assert_eq!(report.verdict, Verdict::Safe);
    }
}
