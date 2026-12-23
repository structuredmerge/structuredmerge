//! Language-agnostic symbol-level impact analysis over SM-extracted `FileFacts`.
//!
//! Family crates (`ruby-merge`, `rust-merge`, `typescript-merge`) extract
//! `FileFacts`: declared symbols, declared scopes (classes, modules, impl
//! targets) with their ancestry, call sites with what is statically known about
//! their receiver, and the constructs the static model cannot follow.
//!
//! This module owns constant and method resolution, symbol diffing, call-graph
//! propagation, consumer call-site matching, and verdict classification. The
//! JSON shape of [`ImpactReport`] is shared with the Ruby implementation in
//! `Ast::Merge::Impact`.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Body fingerprint for grammars whose parameters carry `pattern` and `value`
/// fields (Rust and TypeScript). It adds what a types-only signature and the
/// body miss, for each binding the body mentions: its position, so swapping
/// two same-typed parameters is a change, and its default value.
pub fn positional_body_fingerprint(
    index: &tree_haver::NormalizedTreeIndex<'_>,
    parameters: Option<&tree_haver::NormalizedTreeNode>,
    body: Option<&tree_haver::NormalizedTreeNode>,
) -> String {
    let Some(body) = body else { return "empty".into() };
    let mut result = index.canonical_ast_fingerprint(body);
    let Some(params) = parameters else { return result };
    let names: HashSet<_> = std::iter::once(body)
        .chain(index.descendants(body))
        .filter(|n| n.kind == "identifier")
        .map(|n| n.source_fragment.as_str())
        .collect();
    for (i, param) in index
        .children(params)
        .into_iter()
        .filter(|p| p.named && p.role != tree_haver::NodeRole::Comment)
        .enumerate()
    {
        let field = |name: &str| {
            index.children(param).into_iter().find(|n| n.field_name.as_deref() == Some(name))
        };
        if let Some(pattern) =
            field("pattern").filter(|p| names.contains(p.source_fragment.as_str()))
        {
            result.push_str(&format!(":{i}:{}", pattern.source_fragment));
        }
        // A default may have side effects even when its binding is unused.
        if let Some(value) = field("value") {
            result.push_str(&format!("={}", index.canonical_ast_fingerprint(value)));
        }
    }
    result
}

/// Positional count and keyword names supplied at a call site.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CallShape {
    pub positional: usize,
    pub keywords: Vec<String>,
}

/// Arity model of a callable. [`CallableSignature::canonical`] is the signature string.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CallableSignature {
    pub required: usize,
    pub optional: usize,
    pub rest: bool,
    pub required_keywords: Vec<String>,
    pub optional_keywords: Vec<String>,
    pub keyword_rest: bool,
    #[serde(default)]
    pub reject_keywords: bool,
    /// Numeric keys are optional positional slots. Other keys are keyword names.
    #[serde(default)]
    pub defaults: BTreeMap<String, String>,
}

impl CallableSignature {
    pub fn arity(required: usize, optional: usize) -> Self {
        Self { required, optional, ..Self::default() }
    }

    fn evaluated_defaults(&self, call: Option<&CallShape>) -> BTreeMap<&str, &str> {
        self.defaults
            .iter()
            .filter(|(key, _)| {
                let Some(call) = call else { return true };
                if let Ok(slot) = key.parse::<usize>() {
                    let hash = !call.keywords.is_empty()
                        && self.required_keywords.is_empty()
                        && self.optional_keywords.is_empty()
                        && !self.keyword_rest;
                    call.positional + usize::from(hash) <= self.required + slot
                } else {
                    !call.keywords.contains(key)
                }
            })
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect()
    }

    fn captures(&self, call: Option<&CallShape>) -> Vec<String> {
        if !self.keyword_rest {
            return vec![];
        }
        let Some(call) = call else {
            return [self.required_keywords.clone(), self.optional_keywords.clone()].concat();
        };
        call.keywords
            .iter()
            .filter(|key| {
                !self.required_keywords.contains(key) && !self.optional_keywords.contains(key)
            })
            .cloned()
            .collect()
    }

    fn same_bindings(&self, other: &Self, call: Option<&CallShape>) -> bool {
        self.evaluated_defaults(call) == other.evaluated_defaults(call)
            && self.captures(call) == other.captures(call)
    }

    pub fn accepts(&self, call: &CallShape) -> bool {
        if self.reject_keywords && !call.keywords.is_empty() {
            return false;
        }
        let mut positional = call.positional;
        let mut keys: &[String] = &call.keywords;
        if !keys.is_empty()
            && self.required_keywords.is_empty()
            && self.optional_keywords.is_empty()
            && !self.keyword_rest
        {
            // Keywords passed to a callable without keyword parameters become one positional hash.
            positional += 1;
            keys = &[];
        }
        if positional < self.required || (!self.rest && positional > self.required + self.optional)
        {
            return false;
        }
        if !self.required_keywords.iter().all(|key| keys.contains(key)) {
            return false;
        }
        self.keyword_rest
            || keys.iter().all(|key| {
                self.required_keywords.contains(key) || self.optional_keywords.contains(key)
            })
    }

    pub fn canonical(&self) -> String {
        let mut parts = vec!["_".to_string(); self.required];
        parts.extend(vec!["_=?".to_string(); self.optional]);
        if self.rest {
            parts.push("*".into());
        }
        let mut required = self.required_keywords.clone();
        required.sort();
        parts.extend(required.iter().map(|key| format!("{key}:")));
        let mut optional = self.optional_keywords.clone();
        optional.sort();
        parts.extend(optional.iter().map(|key| format!("{key}:?")));
        if self.reject_keywords {
            parts.push("**nil".into());
        } else if self.keyword_rest {
            parts.push("**".into());
        }
        format!("({})", parts.join(", "))
    }
}

/// A declared callable, constant or alias.
///
/// `owner` is the id of the enclosing scope (empty at the top level),
/// `singleton` tells type-level from instance-level callables, `parameters` is
/// `None` when the arity is not statically modelled, and `alias_of` is the id
/// the forwarded-to callable would have in the same scope.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct SymbolRecord {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub owner: String,
    pub singleton: bool,
    pub signature: String,
    /// Earlier signatures still accepted after adding trailing optional arguments.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub compatible_signatures: Vec<String>,
    pub parameters: Option<CallableSignature>,
    pub body_fingerprint: String,
    pub exported: bool,
    pub file: String,
    pub line: usize,
    pub alias_of: Option<String>,
}

impl SymbolRecord {
    fn is_callable(&self) -> bool {
        !matches!(self.kind.as_str(), "constant" | "class" | "module")
    }
}

/// A class, module or other type scope. Ancestry entries are unresolved
/// constant paths; `nesting` is the lexical nesting outside the declaration.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct ScopeRecord {
    pub id: String,
    pub kind: String,
    pub superclass: Option<String>,
    pub includes: Vec<String>,
    pub extends: Vec<String>,
    pub prepends: Vec<String>,
    pub nesting: Vec<String>,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Dispatch {
    #[default]
    Method,
    Constant,
    Super,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiverKind {
    /// A type or module named by a constant path.
    Const,
    /// An instance of the type named by a constant path.
    New,
    /// The implicit or explicit current object.
    #[serde(rename = "self")]
    Current,
    /// A literal, which can never be a dependency object.
    Literal,
    #[default]
    Unknown,
}

/// A call or constant reference. Only the first seven fields are part of the
/// report; the rest is resolution context for the analysis.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CallSite {
    pub name: String,
    pub qualifier: Option<String>,
    pub file: String,
    pub line: usize,
    pub offset: usize,
    pub target: Option<String>,
    pub arguments: Option<CallShape>,
    #[serde(skip)]
    pub dispatch: Dispatch,
    #[serde(skip)]
    pub receiver_kind: ReceiverKind,
    #[serde(skip)]
    pub receiver_path: Option<String>,
    /// Lexical nesting at the call, innermost last.
    #[serde(skip)]
    pub nesting: Vec<String>,
    /// Id of the enclosing callable.
    #[serde(skip)]
    pub owner: Option<String>,
    /// Id of the scope whose instance (or the scope itself) is the current object.
    #[serde(skip)]
    pub self_scope: Option<String>,
    #[serde(skip)]
    pub self_singleton: bool,
    #[serde(skip)]
    pub in_block: bool,
    #[serde(skip)]
    pub bypass_visibility: bool,
    /// Literal member requested by a Ruby reflection predicate.
    #[serde(skip)]
    pub member_name: Option<String>,
}

/// A construct the static model cannot follow. `call` carries the receiver of
/// the dynamic call, `owner` the enclosing callable and `scope` the enclosing
/// type scope.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct DynamicEscape {
    pub kind: String,
    pub file: String,
    pub line: usize,
    pub snippet: String,
    #[serde(skip)]
    pub owner: Option<String>,
    #[serde(skip)]
    pub scope: Option<String>,
    #[serde(skip)]
    pub call: Option<CallSite>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct FileFacts {
    pub file: String,
    pub language: String,
    pub symbols: Vec<SymbolRecord>,
    pub calls: Vec<CallSite>,
    pub dynamic_escapes: Vec<DynamicEscape>,
    pub parse_errors: Vec<String>,
    #[serde(default)]
    pub scopes: Vec<ScopeRecord>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Removed,
    SignatureChanged,
    VisibilityRestricted,
    BodyChanged,
    TransitiveBodyChanged,
}

impl ChangeKind {
    pub fn is_breaking(self) -> bool {
        matches!(self, Self::Removed | Self::SignatureChanged | Self::VisibilityRestricted)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Removed => "removed",
            Self::SignatureChanged => "signature_changed",
            Self::VisibilityRestricted => "visibility_restricted",
            Self::BodyChanged => "body_changed",
            Self::TransitiveBodyChanged => "transitive_body_changed",
        }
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
    /// The changed symbol this one reaches, when the change is (also) in
    /// something it calls.
    pub via: Option<String>,
    /// The symbol the call resolved to before the upgrade, when it now
    /// resolves to `symbol_id` instead.
    #[serde(default)]
    pub replaces: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AffectedCall {
    pub call: CallSite,
    pub change: SymbolChange,
    /// "direct", "inherited", "constructor", "constant", "super" or "receiver".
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
    pub verdict: Verdict,
    pub summary: String,
    pub coverage: String,
    pub uncertainties: Vec<String>,
    pub changed_symbols: Vec<SymbolChange>,
    pub affected_calls: Vec<AffectedCall>,
    pub dynamic_escapes: Vec<DynamicEscape>,
    pub parse_errors: Vec<String>,
}

/// How a language spells symbol ids and what the analysis may assume about it.
#[derive(Clone, Copy, Debug)]
struct Conventions {
    /// Separator between a scope and a type-level callable.
    singleton: &'static str,
    /// Separator between a scope and an instance-level callable.
    instance: &'static str,
    /// Whether `CallableSignature` decides call compatibility. Without it any
    /// signature change at a matched call is breaking.
    arity_model: bool,
    /// Whether a qualified path may name a symbol by any of its suffixes
    /// (`crate::a::Type::f` for `Type::f`).
    suffix_paths: bool,
}

fn conventions(language: &str) -> Conventions {
    match language {
        "rust" => {
            Conventions { singleton: "::", instance: "::", arity_model: false, suffix_paths: true }
        }
        "typescript" | "tsx" => {
            Conventions { singleton: ".", instance: ".", arity_model: false, suffix_paths: false }
        }
        _ => Conventions { singleton: ".", instance: "#", arity_model: true, suffix_paths: false },
    }
}

type ConstRef = (String, Vec<String>);

#[derive(Clone, Debug, Default)]
struct Scope {
    kind: String,
    dependency: bool,
    superclasses: Vec<ConstRef>,
    includes: Vec<ConstRef>,
    extends: Vec<ConstRef>,
    prepends: Vec<ConstRef>,
    file: String,
    line: usize,
}

#[derive(Clone, Debug)]
struct Entry {
    record: SymbolRecord,
    dependency: bool,
}

struct Resolution {
    entry: Option<Entry>,
    matched_by: &'static str,
    scope: Option<String>,
}

/// One version of the dependency overlaid with the consumer: merged scopes,
/// merged symbols, constant resolution and method lookup.
struct World {
    conv: Conventions,
    scopes: BTreeMap<String, Scope>,
    symbols: BTreeMap<String, Entry>,
    descendants: HashMap<String, Vec<String>>,
    /// Dependency symbols with aliases resolved to what they forward to.
    effective: BTreeMap<String, SymbolRecord>,
}

impl World {
    fn new(dependency: &[FileFacts], consumer: &[FileFacts], conv: Conventions) -> Self {
        let mut world = Self {
            conv,
            scopes: BTreeMap::new(),
            symbols: BTreeMap::new(),
            descendants: HashMap::new(),
            effective: BTreeMap::new(),
        };
        world.add_facts(dependency, true);
        world.add_facts(consumer, false);
        world.add_scope_symbols();

        let ids: Vec<String> = world.scopes.keys().cloned().collect();
        for id in &ids {
            for ancestor in world.ancestors(id) {
                if &ancestor != id {
                    world.descendants.entry(ancestor).or_default().push(id.clone());
                }
            }
        }
        let dependency_ids: Vec<String> = world
            .symbols
            .iter()
            .filter(|(_, entry)| entry.dependency)
            .map(|(id, _)| id.clone())
            .collect();
        for id in dependency_ids {
            let record = world.effective_record(&id, &mut Vec::new());
            world.effective.insert(id, record);
        }
        world
    }

    fn add_facts(&mut self, files: &[FileFacts], dependency: bool) {
        for facts in files {
            for record in &facts.scopes {
                let scope = self.scopes.entry(record.id.clone()).or_insert_with(|| Scope {
                    kind: record.kind.clone(),
                    file: record.file.clone(),
                    line: record.line,
                    ..Scope::default()
                });
                scope.dependency |= dependency;
                let mut inner = record.nesting.clone();
                inner.push(record.id.clone());
                if let Some(superclass) = &record.superclass {
                    scope.superclasses.push((superclass.clone(), record.nesting.clone()));
                }
                scope.includes.extend(record.includes.iter().map(|p| (p.clone(), inner.clone())));
                scope.extends.extend(record.extends.iter().map(|p| (p.clone(), inner.clone())));
                scope.prepends.extend(record.prepends.iter().map(|p| (p.clone(), inner.clone())));
            }
            for record in &facts.symbols {
                self.add_symbol(record, dependency);
            }
        }
    }

    /// Several declarations of one id within a role are merged: any of them
    /// changing changes the merged fingerprint, and a disagreement on arity
    /// drops the arity model. Consumer declarations override the dependency.
    fn add_symbol(&mut self, record: &SymbolRecord, dependency: bool) {
        match self.symbols.get_mut(&record.id) {
            Some(existing) if existing.dependency == dependency => {
                let prior = &mut existing.record;
                if prior.signature != record.signature {
                    prior.signature = "(ambiguous)".into();
                    prior.parameters = None;
                }
                let mut fingerprints: Vec<&str> = prior.body_fingerprint.split('|').collect();
                fingerprints.push(&record.body_fingerprint);
                fingerprints.sort_unstable();
                fingerprints.dedup();
                prior.body_fingerprint = fingerprints.join("|");
                prior.exported |= record.exported;
            }
            _ => {
                self.symbols
                    .insert(record.id.clone(), Entry { record: record.clone(), dependency });
            }
        }
    }

    fn add_scope_symbols(&mut self) {
        let mut synthesized = Vec::new();
        for (id, scope) in &self.scopes {
            if !scope.dependency || self.symbols.contains_key(id) {
                continue;
            }
            // Only ancestors outside the model: a change among modelled
            // ancestors shows up as calls resolving to different symbols.
            let resolve = |refs: &[ConstRef]| {
                let mut ids: Vec<String> = refs
                    .iter()
                    .map(|(path, nesting)| self.resolve_const(path, nesting))
                    .filter(|id| !self.scopes.contains_key(id))
                    .collect();
                let mut seen = HashSet::new();
                ids.retain(|id| seen.insert(id.clone()));
                ids.join(",")
            };
            let superclass = scope
                .superclasses
                .last()
                .map(|(path, nesting)| self.resolve_const(path, nesting))
                .filter(|id| !self.scopes.contains_key(id))
                .unwrap_or_default();
            let ancestry = format!(
                "ancestry:{superclass};{};{};{}",
                resolve(&scope.includes),
                resolve(&scope.extends),
                resolve(&scope.prepends)
            );
            let (owner, name) = match id.rsplit_once("::") {
                Some((owner, name)) => (owner.to_string(), name.to_string()),
                None => (String::new(), id.clone()),
            };
            synthesized.push(SymbolRecord {
                id: id.clone(),
                name,
                kind: scope.kind.clone(),
                owner,
                body_fingerprint: ancestry,
                exported: true,
                file: scope.file.clone(),
                line: scope.line,
                ..SymbolRecord::default()
            });
        }
        for record in synthesized {
            self.symbols.insert(record.id.clone(), Entry { record, dependency: true });
        }
    }

    /// An alias takes the arity and body of whatever it forwards to.
    fn effective_record(&self, id: &str, seen: &mut Vec<String>) -> SymbolRecord {
        let record = self.symbols[id].record.clone();
        if record.alias_of.is_none() || seen.iter().any(|s| s == id) {
            return record;
        }
        seen.push(id.to_string());
        let resolved = match self.alias_target(&record) {
            Some(target) => {
                let source = self.effective_record(&target.record.id, seen);
                SymbolRecord {
                    signature: source.signature,
                    parameters: source.parameters,
                    body_fingerprint: source.body_fingerprint,
                    ..record
                }
            }
            None => SymbolRecord {
                body_fingerprint: format!(
                    "unresolved-alias:{}",
                    record.alias_of.as_deref().unwrap_or_default()
                ),
                ..record
            },
        };
        seen.pop();
        resolved
    }

    /// The symbol an alias forwards to. `alias_of` is the id the target would
    /// have in the alias's own scope; it may be inherited instead.
    fn alias_target(&self, record: &SymbolRecord) -> Option<&Entry> {
        let alias_of = record.alias_of.as_deref()?;
        let mut target = self.symbols.get(alias_of);
        if target.is_none() && !record.owner.is_empty() {
            let rest = alias_of.strip_prefix(record.owner.as_str())?;
            let singleton = rest.starts_with(self.conv.singleton)
                && (self.conv.singleton != self.conv.instance || record.singleton);
            let separator = if singleton { self.conv.singleton } else { self.conv.instance };
            let name = rest.strip_prefix(separator)?;
            target = self.lookup(&record.owner, name, singleton, None);
        }
        target.filter(|entry| entry.record.id != record.id)
    }

    fn dependency_scope(&self, id: &str) -> bool {
        self.scopes.get(id).is_some_and(|scope| scope.dependency)
            || self.symbols.get(id).is_some_and(|entry| entry.dependency)
    }

    fn known_const(&self, id: &str) -> bool {
        self.scopes.contains_key(id)
            || self.symbols.get(id).is_some_and(|entry| entry.record.kind == "constant")
    }

    /// Include modules extended by a superclass, whose singleton methods
    /// are also visible on its descendants.
    fn lineage(&self, id: &str) -> Vec<String> {
        let mut list = self.ancestors(id);
        let mut current = Some(id.to_owned());
        let mut seen = HashSet::new();
        while let Some(owner) = current {
            if !seen.insert(owner.clone()) {
                break;
            }
            let Some(scope) = self.scopes.get(&owner) else {
                break;
            };
            for (path, nesting) in &scope.extends {
                list.extend(self.ancestors(&self.resolve_const(path, nesting)));
            }
            current =
                scope.superclasses.last().map(|(path, nesting)| self.resolve_const(path, nesting));
        }
        list
    }

    /// Compare by full id before projecting to names: moving an override to a
    /// parent is observable through instance_methods(false).
    fn changed_members(&self, other: &Self) -> HashMap<&str, Vec<Member>> {
        let mut changes = HashMap::new();
        for (id, entry) in &self.symbols {
            let record = &entry.record;
            if let Some(peer) = other.symbols.get(id)
                && record.exported == peer.record.exported
            {
                continue;
            }
            changes
                .entry(record.owner.as_str())
                .or_insert_with(Vec::new)
                .push(Member { name: record.name.clone(), callable: record.is_callable() });
        }
        changes
    }

    /// Constant lookup as Ruby does it: lexical scopes first, then the
    /// ancestors of the innermost one, and ancestors again for each further
    /// `::` segment.
    fn lookup_const(&self, path: &str, nesting: &[String]) -> String {
        let id = self.resolve_const(path, nesting);
        if !self.conv.arity_model {
            return id;
        }
        let inherited = |scope: &str, name: &str| {
            self.ancestors(scope)
                .into_iter()
                .map(|ancestor| format!("{ancestor}::{name}"))
                .find(|candidate| self.known_const(candidate))
        };
        // Leading :: anchors only the first component at the root.
        let nesting = if path.starts_with("::") { &[][..] } else { nesting };
        let mut segments = path.trim_start_matches("::").split("::");
        let head = segments.next().unwrap_or_default();
        let lexical = nesting
            .iter()
            .rev()
            .map(|namespace| format!("{namespace}::{head}"))
            .find(|candidate| self.known_const(candidate));
        let start = lexical
            .or_else(|| nesting.last().and_then(|scope| inherited(scope, head)))
            .or_else(|| self.known_const(head).then(|| head.to_string()));
        let Some(mut current) = start else { return id };
        for name in segments {
            let direct = format!("{current}::{name}");
            current = if self.known_const(&direct) {
                direct
            } else {
                inherited(&current, name).unwrap_or(direct)
            };
        }
        current
    }

    /// Resolve a constant path against a lexical nesting (innermost last).
    fn resolve_const(&self, path: &str, nesting: &[String]) -> String {
        if let Some(absolute) = path.strip_prefix("::") {
            return absolute.to_string();
        }
        let (head, rest) = match path.split_once("::") {
            Some((head, rest)) => (head, Some(rest)),
            None => (path, None),
        };
        for namespace in nesting.iter().rev() {
            let candidate = format!("{namespace}::{head}");
            if self.known_const(&candidate) {
                return match rest {
                    Some(rest) => format!("{candidate}::{rest}"),
                    None => candidate,
                };
            }
        }
        if self.conv.suffix_paths && !self.known_const(path) {
            let mut suffix = path;
            while let Some((_, shorter)) = suffix.split_once("::") {
                if self.known_const(shorter) {
                    return shorter.to_string();
                }
                suffix = shorter;
            }
        }
        path.to_string()
    }

    /// Method resolution order for instance-level callables of `id`.
    fn ancestors(&self, id: &str) -> Vec<String> {
        self.ancestors_within(id, &mut Vec::new())
    }

    fn ancestors_within(&self, id: &str, stack: &mut Vec<String>) -> Vec<String> {
        let Some(scope) = self.scopes.get(id) else {
            return vec![id.to_string()];
        };
        if stack.iter().any(|seen| seen == id) {
            return vec![id.to_string()];
        }
        stack.push(id.to_string());
        let mut list = Vec::new();
        for (path, nesting) in scope.prepends.iter().rev() {
            list.extend(self.ancestors_within(&self.resolve_const(path, nesting), stack));
        }
        list.push(id.to_string());
        for (path, nesting) in scope.includes.iter().rev() {
            list.extend(self.ancestors_within(&self.resolve_const(path, nesting), stack));
        }
        if let Some((path, nesting)) = scope.superclasses.last() {
            list.extend(self.ancestors_within(&self.resolve_const(path, nesting), stack));
        }
        stack.pop();
        let mut seen = HashSet::new();
        list.retain(|ancestor| seen.insert(ancestor.clone()));
        list
    }

    fn instance_method(&self, scope: &str, name: &str, after: Option<&str>) -> Option<&Entry> {
        let chain = self.ancestors(scope);
        let start = after.and_then(|a| chain.iter().position(|c| c == a)).map_or(0, |at| at + 1);
        chain[start..].iter().find_map(|ancestor| {
            self.symbols.get(&format!("{ancestor}{}{name}", self.conv.instance))
        })
    }

    fn singleton_method(&self, scope: &str, name: &str, after: Option<&str>) -> Option<&Entry> {
        let mut current = Some(scope.to_string());
        let mut seen = HashSet::new();
        while let Some(id) = current {
            if !seen.insert(id.clone()) {
                break;
            }
            if after != Some(id.as_str())
                && let Some(entry) = self.symbols.get(&format!("{id}{}{name}", self.conv.singleton))
            {
                return Some(entry);
            }
            let scope = self.scopes.get(&id)?;
            for (path, nesting) in scope.extends.iter().rev() {
                if let Some(entry) =
                    self.instance_method(&self.resolve_const(path, nesting), name, None)
                {
                    return Some(entry);
                }
            }
            current =
                scope.superclasses.last().map(|(path, nesting)| self.resolve_const(path, nesting));
        }
        None
    }

    fn lookup(
        &self,
        scope: &str,
        name: &str,
        singleton: bool,
        after: Option<&str>,
    ) -> Option<&Entry> {
        if singleton {
            self.singleton_method(scope, name, after)
        } else {
            self.instance_method(scope, name, after)
        }
    }

    fn toplevel(&self, name: &str) -> Option<&Entry> {
        self.symbols
            .get(name)
            .filter(|entry| entry.record.owner.is_empty() && entry.record.is_callable())
    }

    fn matched_by(entry: Option<&Entry>, scope: Option<&str>) -> &'static str {
        match entry {
            None => "unresolved",
            Some(entry) if entry.record.owner == scope.unwrap_or_default() => "direct",
            Some(_) => "inherited",
        }
    }

    fn resolve(&self, call: &CallSite) -> Resolution {
        let path = call.receiver_path.as_deref().unwrap_or_default();
        match call.dispatch {
            Dispatch::Constant => {
                let id = self.lookup_const(path, &call.nesting);
                Resolution {
                    entry: self.symbols.get(&id).cloned(),
                    matched_by: "constant",
                    scope: Some(id),
                }
            }
            Dispatch::Super => {
                let entry = call.self_scope.as_deref().and_then(|scope| {
                    self.lookup(scope, &call.name, call.self_singleton, Some(scope))
                });
                Resolution {
                    entry: entry.cloned(),
                    matched_by: "super",
                    scope: call.self_scope.clone(),
                }
            }
            Dispatch::Method => match call.receiver_kind {
                ReceiverKind::Const => {
                    let scope = self.lookup_const(path, &call.nesting);
                    let mut entry = self.singleton_method(&scope, &call.name, None);
                    let mut matched_by = Self::matched_by(entry, Some(&scope));
                    if entry.is_none() && call.name == "new" && self.conv.arity_model {
                        entry = self.instance_method(&scope, "initialize", None);
                        matched_by = "constructor";
                    }
                    if entry.is_none() && self.conv.suffix_paths && !self.known_const(&scope) {
                        // A module-qualified free function.
                        entry = self.toplevel(&call.name);
                        matched_by = Self::matched_by(entry, None);
                    }
                    Resolution { entry: entry.cloned(), matched_by, scope: Some(scope) }
                }
                ReceiverKind::New => {
                    let scope = self.lookup_const(path, &call.nesting);
                    let entry = self.instance_method(&scope, &call.name, None);
                    Resolution {
                        entry: entry.cloned(),
                        matched_by: Self::matched_by(entry, Some(&scope)),
                        scope: Some(scope),
                    }
                }
                ReceiverKind::Current => {
                    let entry = call
                        .self_scope
                        .as_deref()
                        .and_then(|scope| self.lookup(scope, &call.name, call.self_singleton, None))
                        .or_else(|| self.toplevel(&call.name));
                    Resolution {
                        entry: entry.cloned(),
                        matched_by: Self::matched_by(entry, call.self_scope.as_deref()),
                        scope: call.self_scope.clone(),
                    }
                }
                ReceiverKind::Literal | ReceiverKind::Unknown => {
                    Resolution { entry: None, matched_by: "unresolved", scope: None }
                }
            },
        }
    }

    /// What a Ruby lookup falls back to when the named member is missing:
    /// `respond_to_missing?`, `const_missing`, or a top-level constant.
    fn fallback(&self, call: &CallSite) -> Option<&Entry> {
        if !self.conv.arity_model || self.resolve(call).entry.is_some() {
            return None;
        }
        let path = call.receiver_path.as_deref().unwrap_or_default();
        if call.dispatch == Dispatch::Constant {
            if self.known_const(&self.lookup_const(path, &call.nesting)) {
                return None;
            }
            let scope = match path.rsplit_once("::") {
                Some((scope, _)) => self.lookup_const(scope, &call.nesting),
                None => call.nesting.last()?.clone(),
            };
            return self.singleton_method(&scope, "const_missing", None);
        }
        if call.dispatch != Dispatch::Method {
            return None;
        }
        let (scope, singleton) = match call.receiver_kind {
            ReceiverKind::Const => (self.lookup_const(path, &call.nesting), true),
            ReceiverKind::New => (self.lookup_const(path, &call.nesting), false),
            ReceiverKind::Current => (call.self_scope.clone()?, call.self_singleton),
            _ => return None,
        };
        let member = call.member_name.as_deref();
        match call.name.as_str() {
            "respond_to?" | "method" | "public_method" => {
                let found = member.and_then(|name| self.lookup(&scope, name, singleton, None));
                if found.is_some_and(|entry| entry.record.exported || call.name == "method") {
                    return None;
                }
                self.lookup(&scope, "respond_to_missing?", singleton, None)
            }
            "const_get" | "const_defined?" if singleton => {
                if let Some(name) = member {
                    if self.known_const(&self.lookup_const(&format!("::{scope}::{name}"), &[])) {
                        return None;
                    }
                    if self.known_const(name) {
                        return self.symbols.get(name);
                    }
                }
                // A literal const_get on a constant is also recorded as a
                // constant reference, which reaches const_missing itself.
                let recorded = member.is_some() && call.receiver_kind == ReceiverKind::Const;
                if call.name == "const_defined?" || recorded {
                    return None;
                }
                self.singleton_method(&scope, "const_missing", None)
            }
            _ => None,
        }
    }

    /// Every symbol a call may dispatch to, including overrides in descendants
    /// when the receiver is the current object.
    fn targets(&self, call: &CallSite) -> Vec<Entry> {
        let mut found: Vec<Entry> = self.resolve(call).entry.into_iter().collect();
        found.extend(self.fallback(call).cloned());
        // A call on a constant also depends on the constant's own value.
        if call.dispatch == Dispatch::Method
            && matches!(call.receiver_kind, ReceiverKind::Const | ReceiverKind::New)
            && let Some(path) = &call.receiver_path
            && let Some(entry) = self.symbols.get(&self.lookup_const(path, &call.nesting))
            && !found.iter().any(|known| known.record.id == entry.record.id)
        {
            found.push(entry.clone());
        }
        if call.dispatch != Dispatch::Constant
            && call.receiver_kind == ReceiverKind::Current
            && let Some(scope) = &call.self_scope
        {
            let separator =
                if call.self_singleton { self.conv.singleton } else { self.conv.instance };
            for descendant in self.descendants.get(scope).into_iter().flatten() {
                let id = format!("{descendant}{separator}{}", call.name);
                if let Some(entry) = self.symbols.get(&id)
                    && !found.iter().any(|known| known.record.id == id)
                {
                    found.push(entry.clone());
                }
            }
        }
        found
    }
}

#[derive(Default)]
struct State {
    changes: BTreeMap<String, SymbolChange>,
    callers: HashMap<String, BTreeSet<String>>,
    unknown_calls: BTreeMap<String, Vec<CallSite>>,
    suspects: BTreeMap<String, String>,
    /// Calls behind each (callee, caller) edge, from both versions.
    edge_calls: HashMap<(String, String), Vec<CallSite>>,
    /// (target, alias) edges.
    aliases: HashSet<(String, String)>,
    /// Scopes whose ancestor chain changed.
    reparented: HashSet<String>,
    /// Ancestors some scope gained or lost, with that scope.
    membership: BTreeMap<String, String>,
    /// Scopes with a different set of callables and constants.
    retabled: HashMap<String, Vec<Member>>,
    /// Class-level escapes per scope, for the before and after version.
    scope_escapes: [HashMap<String, Vec<DynamicEscape>>; 2],
    changed_names: HashMap<String, Vec<SymbolRecord>>,
    uncertainties: Vec<String>,
    affected: Vec<AffectedCall>,
}

/// Built-in queries that observe a class's ancestors rather than call into them.
const ANCESTRY_QUERIES: &[&str] = &[
    "is_a?",
    "kind_of?",
    "===",
    "<",
    "<=",
    ">",
    ">=",
    "<=>",
    "ancestors",
    "superclass",
    "include?",
    "included_modules",
    "subclasses",
];
#[derive(Clone, Debug)]
struct Member {
    name: String,
    callable: bool,
}

impl Member {
    fn observed_by(&self, call: &CallSite) -> bool {
        let constant = matches!(call.name.as_str(), "const_defined?" | "const_get" | "constants");
        if constant == self.callable {
            return false;
        }
        call.member_name.as_ref().is_none_or(|name| name == &self.name)
    }
}

/// Built-in queries that observe which methods and constants a class has.
const TABLE_QUERIES: &[&str] = &[
    "const_defined?",
    "constants",
    "const_get",
    "respond_to?",
    "method_defined?",
    "public_method_defined?",
    "private_method_defined?",
    "protected_method_defined?",
    "instance_methods",
    "public_instance_methods",
    "private_instance_methods",
    "methods",
    "public_methods",
    "private_methods",
    "singleton_methods",
    "instance_method",
    "public_instance_method",
    "method",
    "public_method",
];

impl State {
    /// Scopes whose ancestry or method table differs between the versions.
    fn find_reparented(&mut self, old: &World, new: &World) {
        if !old.conv.arity_model {
            return;
        }
        let before = old.changed_members(new);
        let after = new.changed_members(old);
        for id in old.scopes.keys() {
            if !new.scopes.contains_key(id) {
                continue;
            }
            let (was, now) = (old.lineage(id), new.lineage(id));
            if was == now {
                for owner in was {
                    for changes in [&before, &after] {
                        if let Some(members) = changes.get(owner.as_str()) {
                            self.retabled.entry(id.clone()).or_default().extend_from_slice(members);
                        }
                    }
                }
                continue;
            }
            self.reparented.insert(id.clone());
            for ancestor in was.iter().chain(&now) {
                if was.contains(ancestor) != now.contains(ancestor) {
                    self.membership.entry(ancestor.clone()).or_insert_with(|| id.clone());
                }
            }
        }
    }

    /// The scope whose ancestry or method table this call observes, when that
    /// changed. Reparenting a class changes `rescue P`, `when P`, `P === x`
    /// and `x.is_a?(P)` without changing any callable.
    fn observed_scope(
        &self,
        call: &CallSite,
        unresolved: bool,
        scope: Option<&str>,
    ) -> Option<String> {
        let scope = scope?;
        let hit = match call.dispatch {
            Dispatch::Constant => self.membership.contains_key(scope),
            Dispatch::Method
                if unresolved
                    && matches!(
                        call.receiver_kind,
                        ReceiverKind::Const | ReceiverKind::New | ReceiverKind::Current
                    ) =>
            {
                let name = call.name.as_str();
                if ANCESTRY_QUERIES.contains(&name) {
                    self.reparented.contains(scope) || self.membership.contains_key(scope)
                } else {
                    TABLE_QUERIES.contains(&name)
                        && (self.reparented.contains(scope)
                            || self.retabled.get(scope).is_some_and(|members| {
                                members.iter().any(|member| member.observed_by(call))
                            }))
                }
            }
            _ => false,
        };
        hit.then(|| scope.to_string())
    }

    /// The receiver whose fallback for a missing member changed. See
    /// [`World::fallback`].
    fn observed_fallback(&mut self, call: &CallSite, old: &World, new: &World) -> Option<String> {
        let (was, now) = (old.fallback(call), new.fallback(call));
        let id = |entry: Option<&Entry>| entry.map(|entry| entry.record.id.clone());
        let (was, now) = (id(was), id(now));
        let hook = was.clone().or_else(|| now.clone())?;
        // Whether a constant is defined does not depend on its value.
        let changed = call.name != "const_defined?" && self.changes.contains_key(&hook);
        if was != now || changed {
            return Some(hook);
        }
        if let Some(reason) = self.suspects.get(&hook).cloned() {
            self.note(format!("{hook} may reach changed code: {reason}"));
        }
        None
    }

    fn note(&mut self, message: String) {
        if !self.uncertainties.contains(&message) {
            self.uncertainties.push(message);
        }
    }

    /// Whether a call on a receiver of unknown type could be a call to a
    /// changed dependency callable: the name matches and the old arity accepts it.
    fn may_hit_changed(&self, call: &CallSite) -> bool {
        self.changed_names.get(&call.name).is_some_and(|records| {
            records.iter().any(|record| match (&record.parameters, &call.arguments) {
                (Some(parameters), Some(arguments)) => parameters.accepts(arguments),
                _ => true,
            })
        })
    }
}

fn language_of(files: &[&[FileFacts]]) -> String {
    files
        .iter()
        .flat_map(|role| role.iter())
        .map(|facts| facts.language.clone())
        .next()
        .unwrap_or_else(|| "ruby".to_string())
}

fn change(
    before: &SymbolRecord,
    after: Option<&SymbolRecord>,
    kind: ChangeKind,
    via: Option<String>,
) -> SymbolChange {
    SymbolChange {
        symbol_id: before.id.clone(),
        name: before.name.clone(),
        kind,
        file: after.unwrap_or(before).file.clone(),
        before_signature: Some(before.signature.clone()),
        after_signature: after.map(|record| record.signature.clone()),
        via,
        replaces: None,
    }
}

fn compare(before: &[FileFacts], after: &[FileFacts], old: &World, new: &World) -> State {
    let mut state = State::default();

    for (id, prior) in &old.effective {
        let current = new.effective.get(id);
        let kind = match current {
            None => ChangeKind::Removed,
            Some(current) if prior.exported && !current.exported => {
                ChangeKind::VisibilityRestricted
            }
            Some(current) if prior.signature != current.signature => ChangeKind::SignatureChanged,
            Some(current)
                if prior.body_fingerprint != current.body_fingerprint
                    || prior
                        .parameters
                        .as_ref()
                        .zip(current.parameters.as_ref())
                        .is_some_and(|(a, b)| a.defaults != b.defaults) =>
            {
                ChangeKind::BodyChanged
            }
            Some(_) => continue,
        };
        state.changes.insert(id.clone(), change(prior, current, kind, None));
    }

    // Callee -> callers edges inside the dependency, from both versions so that
    // a caller of a removed callable is still reached.
    state.find_reparented(old, new);
    let mut observed: BTreeMap<String, String> = BTreeMap::new();
    let mut reached: [BTreeMap<String, BTreeSet<String>>; 2] = Default::default();
    for (version, (files, world)) in [(before, old), (after, new)].into_iter().enumerate() {
        for call in files.iter().flat_map(|facts| &facts.calls) {
            let Some(owner) = &call.owner else { continue };
            let resolution = world.resolve(call);
            if let Some(scope) =
                state.observed_scope(call, resolution.entry.is_none(), resolution.scope.as_deref())
            {
                observed.entry(owner.clone()).or_insert(scope);
            }
            for entry in world.targets(call) {
                reached[version].entry(owner.clone()).or_default().insert(entry.record.id.clone());
                if entry.dependency && &entry.record.id != owner {
                    state
                        .edge_calls
                        .entry((entry.record.id.clone(), owner.clone()))
                        .or_default()
                        .push(call.clone());
                    state.callers.entry(entry.record.id).or_default().insert(owner.clone());
                }
            }
            if call.dispatch == Dispatch::Method && call.receiver_kind == ReceiverKind::Unknown {
                state.unknown_calls.entry(owner.clone()).or_default().push(call.clone());
            }
        }
        for record in world.effective.values() {
            if let Some(target) = world.alias_target(record) {
                let edge = (target.record.id.clone(), record.id.clone());
                state.callers.entry(edge.0.clone()).or_default().insert(edge.1.clone());
                state.aliases.insert(edge);
            }
        }
    }

    // An unchanged body can still call something else: an added override,
    // mixin or shadowing constant changes what its calls resolve to.
    let [old_targets, new_targets] = &reached;
    let owners: BTreeSet<&String> =
        old_targets.keys().chain(new_targets.keys()).chain(observed.keys()).collect();
    let none = BTreeSet::new();
    for owner in owners {
        let (Some(prior), Some(current)) = (old.effective.get(owner), new.effective.get(owner))
        else {
            continue;
        };
        let was = old_targets.get(owner).unwrap_or(&none);
        let now = new_targets.get(owner).unwrap_or(&none);
        let moved =
            was.symmetric_difference(now).next().into_iter().chain(observed.get(owner)).min();
        if let Some(moved) = moved {
            if let Some(direct) = state.changes.get_mut(owner) {
                if matches!(
                    direct.kind,
                    ChangeKind::SignatureChanged | ChangeKind::VisibilityRestricted
                ) {
                    direct.via = Some(moved.clone());
                }
                continue;
            }
            let kind = ChangeKind::TransitiveBodyChanged;
            state
                .changes
                .insert(owner.clone(), change(prior, Some(current), kind, Some(moved.clone())));
        }
    }

    let mut queue: Vec<String> = state.changes.keys().cloned().collect();
    let mut at = 0;
    while at < queue.len() {
        let callee = queue[at].clone();
        at += 1;
        let callers: Vec<String> =
            state.callers.get(&callee).into_iter().flatten().cloned().collect();
        for caller in callers {
            if unaffected_caller(&callee, &caller, old, new, &state) {
                continue;
            }
            if let Some(direct) = state.changes.get_mut(&caller) {
                if matches!(
                    direct.kind,
                    ChangeKind::SignatureChanged | ChangeKind::VisibilityRestricted
                ) && direct.via.is_none()
                {
                    direct.via = Some(callee.clone());
                    // Its own callers may have been skipped while it looked signature-only.
                    queue.push(caller);
                }
                continue;
            }
            let (Some(prior), Some(current)) =
                (old.effective.get(&caller), new.effective.get(&caller))
            else {
                continue;
            };
            state.changes.insert(
                caller.clone(),
                change(
                    prior,
                    Some(current),
                    ChangeKind::TransitiveBodyChanged,
                    Some(callee.clone()),
                ),
            );
            queue.push(caller);
        }
    }

    for id in state.changes.keys() {
        let record = &old.effective[id];
        if record.is_callable() && record.exported {
            state.changed_names.entry(record.name.clone()).or_default().push(record.clone());
        }
    }

    // Unchanged dependency callables that may still reach changed code through
    // something the model cannot follow.
    for (role, files) in [before, after].into_iter().enumerate() {
        for escape in files.iter().flat_map(|facts| &facts.dynamic_escapes) {
            match &escape.owner {
                Some(owner) if !state.changes.is_empty() => {
                    state.suspects.entry(owner.clone()).or_insert_with(|| {
                        format!(
                            "dynamic dispatch ({}) at {}:{}",
                            escape.kind, escape.file, escape.line
                        )
                    });
                }
                Some(_) => {}
                None => state.scope_escapes[role]
                    .entry(escape.scope.clone().unwrap_or_default())
                    .or_default()
                    .push(escape.clone()),
            }
        }
    }
    let seeds: Vec<(String, String)> = state
        .unknown_calls
        .iter()
        .filter_map(|(owner, calls)| {
            let call = calls.iter().find(|call| state.may_hit_changed(call))?;
            Some((
                owner.clone(),
                format!(
                    "calls `{}` on an unresolved receiver at {}:{}",
                    call.name, call.file, call.line
                ),
            ))
        })
        .collect();
    for (owner, reason) in seeds {
        state.suspects.entry(owner).or_insert(reason);
    }
    let mut queue: Vec<String> = state.suspects.keys().cloned().collect();
    let mut at = 0;
    while at < queue.len() {
        let callee = queue[at].clone();
        at += 1;
        let reason = format!("{} (via {callee})", state.suspects[&callee]);
        let callers: Vec<String> =
            state.callers.get(&callee).into_iter().flatten().cloned().collect();
        for caller in callers {
            if !state.suspects.contains_key(&caller) {
                state.suspects.insert(caller.clone(), reason.clone());
                queue.push(caller);
            }
        }
    }
    state
}

/// Narrow a symbol change to what this call site can observe. Returns `None`
/// when the call is unaffected.
fn classify(
    call: &CallSite,
    entry: &Entry,
    found: &SymbolChange,
    old: &World,
    new: &World,
    state: &mut State,
) -> Option<SymbolChange> {
    let prior = &old.effective[&entry.record.id];
    match found.kind {
        // A call that falls back to another dependency symbol is a redirect.
        ChangeKind::Removed => Some(found.clone()),
        ChangeKind::SignatureChanged | ChangeKind::BodyChanged => {
            let current = &new.effective[&entry.record.id];
            compare_arity(call, prior, current, found.clone(), old.conv, state)
        }
        ChangeKind::VisibilityRestricted => {
            let internal = call.bypass_visibility
                || call.dispatch == Dispatch::Super
                || (old.conv.arity_model && call.receiver_kind == ReceiverKind::Current);
            if !internal {
                return Some(found.clone());
            }
            let current = &new.effective[&entry.record.id];
            compare_arity(call, prior, current, found.clone(), old.conv, state)
        }
        ChangeKind::TransitiveBodyChanged => Some(found.clone()),
    }
}

fn compare_arity(
    call: &CallSite,
    prior: &SymbolRecord,
    current: &SymbolRecord,
    found: SymbolChange,
    conv: Conventions,
    state: &mut State,
) -> Option<SymbolChange> {
    // `via` on a direct change means something it calls changed too.
    let same_body = prior.body_fingerprint == current.body_fingerprint
        && found.via.is_none()
        && prior
            .parameters
            .as_ref()
            .zip(current.parameters.as_ref())
            .is_none_or(|(a, b)| a.same_bindings(b, call.arguments.as_ref()));
    let body_change = || SymbolChange { kind: ChangeKind::BodyChanged, ..found.clone() };
    if prior.signature == current.signature
        || current.compatible_signatures.contains(&prior.signature)
    {
        return (!same_body).then(body_change);
    }
    let breaking = SymbolChange { kind: ChangeKind::SignatureChanged, ..found.clone() };
    if !conv.arity_model {
        return Some(breaking);
    }
    let (Some(arguments), Some(before), Some(after)) =
        (&call.arguments, &prior.parameters, &current.parameters)
    else {
        state.note(format!("unresolved arguments for {} at {}:{}", prior.id, call.file, call.line));
        return None;
    };
    if !before.accepts(arguments) {
        state.note(format!("unresolved arguments for {} at {}:{}", prior.id, call.file, call.line));
        return None;
    }
    if !after.accepts(arguments) {
        return Some(breaking);
    }
    (!same_body).then(body_change)
}

fn dependency_ancestry(scope: &str, old: &World, new: &World) -> bool {
    old.ancestors(scope)
        .iter()
        .chain(new.ancestors(scope).iter())
        .any(|ancestor| old.dependency_scope(ancestor) || new.dependency_scope(ancestor))
}

fn match_redirect(
    call: &CallSite,
    entry: Option<&Entry>,
    next: &Entry,
    old: &World,
    new: &World,
    state: &mut State,
) {
    let id = &next.record.id;
    let target = new.effective.get(id).unwrap_or(&next.record);
    let prior = entry.map(|entry| old.effective.get(&entry.record.id).unwrap_or(&entry.record));
    let delta = SymbolChange {
        symbol_id: target.id.clone(),
        name: target.name.clone(),
        kind: ChangeKind::BodyChanged,
        file: target.file.clone(),
        before_signature: Some(prior.map_or_else(|| "(?)".into(), |p| p.signature.clone())),
        after_signature: Some(target.signature.clone()),
        via: None,
        replaces: entry.map(|entry| entry.record.id.clone()),
    };
    let mut result = match prior {
        // The previous callable was inherited from outside the model, so its
        // arity is unknown. The consumer's call worked before; it breaks
        // when the added one rejects it.
        None => match (&call.arguments, &target.parameters) {
            (Some(arguments), Some(parameters)) if parameters.accepts(arguments) => Some(delta),
            (Some(_), Some(_)) => {
                Some(SymbolChange { kind: ChangeKind::SignatureChanged, ..delta })
            }
            _ if call.name != "new" => Some(delta),
            _ => {
                state.note(format!(
                    "unresolved arguments for {} at {}:{}",
                    target.id, call.file, call.line
                ));
                None
            }
        },
        Some(prior)
            if prior.exported
                && !target.exported
                && !call.bypass_visibility
                && call.dispatch == Dispatch::Method
                && call.receiver_kind != ReceiverKind::Current
                && target.name != "initialize" =>
        {
            Some(SymbolChange { kind: ChangeKind::VisibilityRestricted, ..delta })
        }
        Some(prior) => compare_arity(call, prior, target, delta, old.conv, state),
    };
    // The new target may be unchanged text that now reaches changed code.
    if result.is_none()
        && old.effective.contains_key(id)
        && let Some(own) = state.changes.get(id).cloned()
    {
        result = classify(call, next, &own, old, new, state);
    }
    match result {
        Some(change) => state.affected.push(AffectedCall {
            call: call.clone(),
            change,
            matched_by: "dispatch".into(),
        }),
        None => {
            if let Some(reason) = state.suspects.get(id).cloned() {
                state.note(format!("{id} may reach changed code: {reason}"));
            }
        }
    }
}

/// A callee whose only change is a signature every call from this caller
/// still satisfies does nothing new for the caller.
fn unaffected_caller(callee: &str, caller: &str, old: &World, new: &World, state: &State) -> bool {
    let Some(found) = state.changes.get(callee) else { return false };
    let edge = (callee.to_string(), caller.to_string());
    let calls = state.edge_calls.get(&edge);
    // An alias is the same callable: its own diff already shows a direct change.
    if calls.is_none()
        && state.aliases.contains(&edge)
        && found.via.is_none()
        && found.kind != ChangeKind::TransitiveBodyChanged
    {
        return true;
    }
    if found.kind != ChangeKind::SignatureChanged || found.via.is_some() {
        return false;
    }
    let (Some(prior), Some(current)) = (old.effective.get(callee), new.effective.get(callee))
    else {
        return false;
    };
    if current.compatible_signatures.contains(&prior.signature) {
        return prior.body_fingerprint == current.body_fingerprint;
    }
    let (Some(before), Some(after)) = (&prior.parameters, &current.parameters) else {
        return false;
    };
    if prior.body_fingerprint != current.body_fingerprint {
        return false;
    }
    calls.is_some_and(|calls| {
        calls.iter().all(|call| {
            call.arguments.as_ref().is_some_and(|shape| {
                before.accepts(shape)
                    && after.accepts(shape)
                    && before.same_bindings(after, Some(shape))
            })
        })
    })
}

/// A callable that is not declared statically on a scope whose ancestry
/// generates callables at load time.
fn note_generated(call: &CallSite, scope: &str, old: &World, new: &World, state: &mut State) {
    if call.name == "new" && call.receiver_kind == ReceiverKind::Const {
        return;
    }
    let mut chain = old.ancestors(scope);
    for ancestor in new.ancestors(scope) {
        if !chain.contains(&ancestor) {
            chain.push(ancestor);
        }
    }
    let snippets = |escapes: Option<&Vec<DynamicEscape>>| {
        let mut list: Vec<String> =
            escapes.into_iter().flatten().map(|escape| escape.snippet.clone()).collect();
        list.sort();
        list
    };
    for ancestor in chain {
        let before = state.scope_escapes[0].get(&ancestor);
        let after = state.scope_escapes[1].get(&ancestor);
        let Some(escape) = before.into_iter().chain(after).flatten().next().cloned() else {
            continue;
        };
        if state.changes.is_empty() && snippets(before) == snippets(after) {
            continue;
        }
        state.note(format!(
            "{ancestor} defines methods dynamically ({} at {}:{}); `{}` at {}:{} is not statically resolvable",
            escape.kind, escape.file, escape.line, call.name, call.file, call.line
        ));
        return;
    }
}

fn match_consumer_calls(consumer: &[FileFacts], old: &World, new: &World, state: &mut State) {
    let mut unresolved: Vec<(String, Vec<&CallSite>)> = Vec::new();
    for call in consumer.iter().flat_map(|facts| &facts.calls) {
        let resolution = old.resolve(call);
        let next_resolution = new.resolve(call);
        // A mixin or parent may disappear from the lookup chain while its
        // declaration survives. Only this particular receiver lost the method.
        if let Some(entry) = &resolution.entry
            && entry.dependency
            && next_resolution.entry.is_none()
            && new.effective.contains_key(&entry.record.id)
        {
            state.affected.push(AffectedCall {
                call: call.clone(),
                change: change(&entry.record, None, ChangeKind::Removed, None),
                matched_by: "dispatch".into(),
            });
            continue;
        }
        let unresolved_call = resolution.entry.is_none() && next_resolution.entry.is_none();
        let mut observed = state.observed_scope(call, unresolved_call, resolution.scope.as_deref());
        if observed.is_none() && unresolved_call {
            observed = state.observed_fallback(call, old, new);
        }
        if let Some(observed) = observed {
            let record = old.effective.get(&observed).or_else(|| new.effective.get(&observed));
            let signature = record.map(|record| record.signature.clone());
            state.affected.push(AffectedCall {
                call: call.clone(),
                change: SymbolChange {
                    name: record.map_or_else(
                        || observed.rsplit("::").next().unwrap_or_default().to_string(),
                        |record| record.name.clone(),
                    ),
                    kind: ChangeKind::BodyChanged,
                    file: record
                        .map(|record| record.file.clone())
                        .unwrap_or_else(|| call.file.clone()),
                    before_signature: signature.clone(),
                    after_signature: signature,
                    via: state.membership.get(&observed).cloned(),
                    replaces: None,
                    symbol_id: observed,
                },
                matched_by: "ancestry".into(),
            });
            continue;
        }
        // The call resolves to a different dependency symbol after the upgrade:
        // an added override or mixin replaces an unchanged inherited callable,
        // or a method such as `to_s` that comes from outside the model.
        if let Some(next) = next_resolution.entry
            && next.dependency
            && resolution.entry.as_ref().is_none_or(|e| e.record.id != next.record.id)
            && (resolution.entry.is_some()
                || (old.conv.arity_model
                    && call.dispatch == Dispatch::Method
                    && (call.name != "new"
                        || resolution.scope.as_deref().is_some_and(|s| old.dependency_scope(s)))))
        {
            match_redirect(call, resolution.entry.as_ref(), &next, old, new, state);
            continue;
        }
        if let Some(entry) = &resolution.entry {
            if !entry.dependency {
                continue;
            }
            let id = &entry.record.id;
            if let Some(found) = state.changes.get(id).cloned() {
                if let Some(narrowed) = classify(call, entry, &found, old, new, state) {
                    state.affected.push(AffectedCall {
                        call: call.clone(),
                        change: narrowed,
                        matched_by: resolution.matched_by.to_string(),
                    });
                }
            } else if let Some(reason) = state.suspects.get(id).cloned() {
                state.note(format!("{id} may reach changed code: {reason}"));
            }
            continue;
        }
        if call.dispatch != Dispatch::Method {
            continue;
        }
        let name_match = match call.receiver_kind {
            ReceiverKind::Const | ReceiverKind::New => {
                let scope = resolution.scope.unwrap_or_default();
                if old.dependency_scope(&scope) || new.dependency_scope(&scope) {
                    match state.changes.get(&scope).cloned() {
                        Some(found) => state.affected.push(AffectedCall {
                            call: call.clone(),
                            change: found,
                            matched_by: "receiver".into(),
                        }),
                        None => note_generated(call, &scope, old, new, state),
                    }
                }
                false
            }
            ReceiverKind::Current => {
                if let Some(scope) = &call.self_scope {
                    note_generated(call, scope, old, new, state);
                }
                call.in_block && state.may_hit_changed(call)
            }
            ReceiverKind::Unknown => state.may_hit_changed(call),
            ReceiverKind::Literal => false,
        };
        if name_match {
            match unresolved.iter_mut().find(|(name, _)| name == &call.name) {
                Some((_, calls)) => calls.push(call),
                None => unresolved.push((call.name.clone(), vec![call])),
            }
        }
    }
    for (name, calls) in unresolved {
        state.note(format!(
            "unresolved receiver for `{name}`: {} call site(s), first at {}:{}",
            calls.len(),
            calls[0].file,
            calls[0].line
        ));
    }
}

/// Dynamic dispatch in the consumer only matters when it can land in the
/// dependency and the dependency changed.
fn check_consumer_escapes(consumer: &[FileFacts], old: &World, new: &World, state: &mut State) {
    if state.changes.is_empty() {
        return;
    }
    let mut unresolved: Vec<&DynamicEscape> = Vec::new();
    for escape in consumer.iter().flat_map(|facts| &facts.dynamic_escapes) {
        let Some(call) = &escape.call else { continue };
        let reaches = match call.receiver_kind {
            ReceiverKind::Const | ReceiverKind::New => {
                let path = call.receiver_path.as_deref().unwrap_or_default();
                dependency_ancestry(&old.resolve_const(path, &call.nesting), old, new)
            }
            ReceiverKind::Current => {
                call.self_scope.as_deref().is_some_and(|scope| dependency_ancestry(scope, old, new))
            }
            ReceiverKind::Literal => false,
            ReceiverKind::Unknown => {
                unresolved.push(escape);
                false
            }
        };
        if reaches {
            state.note(format!(
                "dynamic dispatch ({}) at {}:{}",
                escape.kind, escape.file, escape.line
            ));
        }
    }
    if let Some(first) = unresolved.first() {
        state.note(format!(
            "dynamic dispatch on unresolved receivers: {} call site(s), first at {}:{}",
            unresolved.len(),
            first.file,
            first.line
        ));
    }
}

/// Diff extracted `FileFacts` between two dependency versions, including
/// fixed-point propagation through the dependency's own call graph.
pub fn diff_symbol_facts(before: &[FileFacts], after: &[FileFacts]) -> Vec<SymbolChange> {
    let conv = conventions(&language_of(&[before, after]));
    let old = World::new(before, &[], conv);
    let new = World::new(after, &[], conv);
    compare(before, after, &old, &new).changes.into_values().collect()
}

/// Analyze the impact of upgrading a dependency (`before` -> `after`) on `consumer`.
pub fn analyze_impact(
    before: &[FileFacts],
    after: &[FileFacts],
    consumer: &[FileFacts],
) -> ImpactReport {
    let mut uncertainties = Vec::new();
    let mut parse_errors = Vec::new();
    let mut comparable = true;
    for (role, files) in [("before", before), ("after", after), ("consumer", consumer)] {
        if files.is_empty() {
            uncertainties.push(format!("{role}: no supported files"));
            comparable = false;
        }
        for facts in files {
            for error in &facts.parse_errors {
                parse_errors.push(format!("{role}/{}: {error}", facts.file));
                comparable &= role == "consumer";
            }
        }
    }
    uncertainties.extend(parse_errors.iter().cloned());
    let languages: HashSet<&str> = before
        .iter()
        .chain(after)
        .chain(consumer)
        .map(|facts| if facts.language == "tsx" { "typescript" } else { facts.language.as_str() })
        .collect();
    if languages.len() > 1 {
        uncertainties.push("mixed languages: analyze one language per run".into());
        comparable = false;
    }

    let mut state = State::default();
    if comparable {
        let conv = conventions(&language_of(&[before, after, consumer]));
        let old = World::new(before, consumer, conv);
        let new = World::new(after, consumer, conv);
        state = compare(before, after, &old, &new);
        match_consumer_calls(consumer, &old, &new, &mut state);
        check_consumer_escapes(consumer, &old, &new, &mut state);
    }
    for message in std::mem::take(&mut state.uncertainties) {
        if !uncertainties.contains(&message) {
            uncertainties.push(message);
        }
    }

    let affected_calls = state.affected;
    let verdict = if affected_calls.iter().any(|hit| hit.change.kind.is_breaking()) {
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
        verdict,
        summary,
        coverage: if uncertainties.is_empty() { "complete_within_model" } else { "partial" }.into(),
        uncertainties,
        changed_symbols: state.changes.into_values().collect(),
        affected_calls,
        dynamic_escapes: before
            .iter()
            .chain(after)
            .chain(consumer)
            .flat_map(|facts| facts.dynamic_escapes.clone())
            .collect(),
        parse_errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signature(required: usize, optional: usize) -> CallableSignature {
        CallableSignature::arity(required, optional)
    }

    fn shape(positional: usize, keywords: &[&str]) -> CallShape {
        CallShape { positional, keywords: keywords.iter().map(|key| key.to_string()).collect() }
    }

    fn method(id: &str, fingerprint: &str) -> SymbolRecord {
        let at = id.rfind(['#', '.']).expect("method id");
        let parameters = signature(0, 0);
        SymbolRecord {
            id: id.into(),
            name: id[at + 1..].into(),
            kind: if &id[at..=at] == "." { "singleton_method" } else { "method" }.into(),
            owner: id[..at].into(),
            singleton: &id[at..=at] == ".",
            signature: parameters.canonical(),
            parameters: Some(parameters),
            body_fingerprint: fingerprint.into(),
            exported: true,
            file: "dep.rb".into(),
            line: 1,
            compatible_signatures: vec![],
            alias_of: None,
        }
    }

    fn scope(id: &str, superclass: Option<&str>, includes: &[&str]) -> ScopeRecord {
        ScopeRecord {
            id: id.into(),
            kind: "class".into(),
            superclass: superclass.map(str::to_string),
            includes: includes.iter().map(|path| path.to_string()).collect(),
            file: "dep.rb".into(),
            line: 1,
            ..ScopeRecord::default()
        }
    }

    fn self_call(name: &str, owner: &str, scope: &str) -> CallSite {
        CallSite {
            name: name.into(),
            file: "dep.rb".into(),
            line: 1,
            arguments: Some(shape(0, &[])),
            receiver_kind: ReceiverKind::Current,
            owner: Some(owner.into()),
            self_scope: Some(scope.into()),
            ..CallSite::default()
        }
    }

    fn facts(
        symbols: Vec<SymbolRecord>,
        scopes: Vec<ScopeRecord>,
        calls: Vec<CallSite>,
    ) -> FileFacts {
        FileFacts {
            file: "dep.rb".into(),
            language: "ruby".into(),
            symbols,
            scopes,
            calls,
            ..FileFacts::default()
        }
    }

    #[test]
    fn canonical_signature_and_acceptance() {
        let full = CallableSignature {
            required: 2,
            optional: 1,
            rest: true,
            required_keywords: vec!["b".into(), "a".into()],
            optional_keywords: vec!["c".into()],
            keyword_rest: true,
            reject_keywords: false,
            defaults: BTreeMap::new(),
        };
        assert_eq!(full.canonical(), "(_, _, _=?, *, a:, b:, c:?, **)");
        assert_eq!(signature(0, 0).canonical(), "()");

        let bounded = signature(1, 1);
        assert!(!bounded.accepts(&shape(0, &[])));
        assert!(bounded.accepts(&shape(1, &[])));
        assert!(bounded.accepts(&shape(2, &[])));
        assert!(!bounded.accepts(&shape(3, &[])));

        let keyed = CallableSignature {
            required_keywords: vec!["a".into()],
            optional_keywords: vec!["b".into()],
            ..CallableSignature::default()
        };
        assert!(keyed.accepts(&shape(0, &["a", "b"])));
        assert!(!keyed.accepts(&shape(0, &["b"])));
        assert!(!keyed.accepts(&shape(0, &["a", "c"])));

        // Keywords become a positional hash when the callable takes no keywords.
        assert!(signature(1, 0).accepts(&shape(0, &["a"])));
        assert!(!signature(0, 0).accepts(&shape(0, &["a"])));
    }

    #[test]
    fn propagates_to_a_fixed_point_through_cycles() {
        let symbols = |fingerprint: &str| {
            vec![method("A#f", "a"), method("A#g", "a"), method("A#h", fingerprint)]
        };
        let calls = || {
            vec![self_call("g", "A#f", "A"), self_call("h", "A#g", "A"), self_call("f", "A#g", "A")]
        };
        let before = [facts(symbols("a"), vec![scope("A", None, &[])], calls())];
        let after = [facts(symbols("b"), vec![scope("A", None, &[])], calls())];
        let changes: Vec<(String, ChangeKind, Option<String>)> = diff_symbol_facts(&before, &after)
            .into_iter()
            .map(|found| (found.symbol_id, found.kind, found.via))
            .collect();
        assert_eq!(
            changes,
            vec![
                ("A#f".into(), ChangeKind::TransitiveBodyChanged, Some("A#g".into())),
                ("A#g".into(), ChangeKind::TransitiveBodyChanged, Some("A#h".into())),
                ("A#h".into(), ChangeKind::BodyChanged, None),
            ]
        );
    }

    #[test]
    fn merges_duplicate_declarations() {
        let before = [facts(vec![method("A.f", "a"), method("A.f", "b")], vec![], vec![])];
        let same = [facts(vec![method("A.f", "b"), method("A.f", "a")], vec![], vec![])];
        let changed = [facts(vec![method("A.f", "a"), method("A.f", "c")], vec![], vec![])];
        assert!(diff_symbol_facts(&before, &same).is_empty());
        assert_eq!(diff_symbol_facts(&before, &changed)[0].kind, ChangeKind::BodyChanged);
    }

    #[test]
    fn resolves_through_a_consumer_subclass_and_a_dependency_mixin() {
        let dependency = |symbols| {
            [facts(symbols, vec![scope("M", None, &[]), scope("A", None, &["M"])], vec![])]
        };
        let consumer = [FileFacts {
            file: "app.rb".into(),
            language: "ruby".into(),
            scopes: vec![scope("B", Some("A"), &[])],
            calls: vec![CallSite {
                name: "f".into(),
                file: "app.rb".into(),
                line: 1,
                arguments: Some(shape(0, &[])),
                receiver_kind: ReceiverKind::New,
                receiver_path: Some("B".into()),
                ..CallSite::default()
            }],
            ..FileFacts::default()
        }];
        let report =
            analyze_impact(&dependency(vec![method("M#f", "a")]), &dependency(vec![]), &consumer);
        assert_eq!(report.verdict, Verdict::Breaking);
        assert_eq!(report.affected_calls[0].matched_by, "inherited");
        assert_eq!(report.coverage, "complete_within_model");
    }

    #[test]
    fn does_not_compare_when_a_dependency_side_failed_to_parse() {
        let broken = [FileFacts {
            file: "dep.rb".into(),
            language: "ruby".into(),
            parse_errors: vec!["unexpected end-of-input".into()],
            ..FileFacts::default()
        }];
        let ok = [facts(vec![method("A.f", "a")], vec![], vec![])];
        let report = analyze_impact(&ok, &broken, &ok);
        assert_eq!(report.verdict, Verdict::Unknown);
        assert!(report.changed_symbols.is_empty());
        assert_eq!(report.parse_errors, vec!["after/dep.rb: unexpected end-of-input"]);
        assert_eq!(report.coverage, "partial");
    }

    #[test]
    fn report_serializes_only_the_shared_fields() {
        let call = CallSite { name: "f".into(), owner: Some("A#g".into()), ..CallSite::default() };
        let json = serde_json::to_value(&call).unwrap();
        let mut keys: Vec<&String> = json.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["arguments", "file", "line", "name", "offset", "qualifier", "target"]);
        assert_eq!(
            serde_json::to_value(ChangeKind::VisibilityRestricted).unwrap(),
            "visibility_restricted"
        );
    }
}
