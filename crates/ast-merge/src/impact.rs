//! Language-agnostic symbol-level impact analysis over SM-extracted `FileFacts`.
//!
//! Language crates (`prism-merge`, `rust-merge`, `typescript-merge`) extract
//! `FileFacts`: declared symbols, declared scopes (classes, modules, impl
//! targets) with their ancestry, call sites with what is statically known about
//! their receiver, and the constructs the static model cannot follow.
//!
//! This module owns constant and method resolution, symbol diffing, call-graph
//! propagation, consumer call-site matching, and verdict classification. The
//! JSON shape of [`ImpactReport`] is shared with the Ruby implementation in
//! `Ast::Merge::Impact`.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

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

    /// Whether every call `other` accepts is accepted here too, or `None`
    /// when that cannot be shown. A method that takes positional arguments
    /// may have been handed keywords as a hash, so giving it keyword
    /// parameters is not shown to be safe.
    pub fn covers(&self, other: &Self) -> Option<bool> {
        if self.reject_keywords && !other.reject_keywords {
            return Some(false);
        }
        if self.required > other.required {
            return Some(false);
        }
        if !self.rest
            && (other.rest || self.required + self.optional < other.required + other.optional)
        {
            return Some(false);
        }
        if self.required_keywords.iter().any(|name| !other.required_keywords.contains(name)) {
            return Some(false);
        }
        let named = |name: &String| {
            self.required_keywords.contains(name) || self.optional_keywords.contains(name)
        };
        let takes_keywords = !self.required_keywords.is_empty()
            || !self.optional_keywords.is_empty()
            || self.keyword_rest;
        if other.required_keywords.is_empty()
            && other.optional_keywords.is_empty()
            && !other.keyword_rest
        {
            if !takes_keywords || (!other.rest && other.required + other.optional == 0) {
                return Some(true);
            }
            return None;
        }
        Some(
            self.keyword_rest
                || (!other.keyword_rest
                    && other.required_keywords.iter().chain(&other.optional_keywords).all(named)),
        )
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
    /// Fingerprint of the statements of the body that run at load time and
    /// are not declarations. The scope `<main>` holds a file's top-level
    /// statements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_fingerprint: Option<String>,
}

/// A mixin applied outside the body of the class or module that receives it.
/// `target` and `path` are unresolved constant paths, looked up from
/// `nesting`; `kind` is `include`, `extend` or `prepend`.
///
/// Without `hook`, `target` itself gains the mixin: `Target.extend(Mod)` or
/// `Target.class_eval { extend Mod }`. With `hook` (`included`, `extended` or
/// `prepended`), `target` is a module whose hook applies the mixin to
/// whatever mixes `target` in.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct MixinRecord {
    pub target: String,
    pub nesting: Vec<String>,
    pub kind: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
}

/// Id of the scope that holds a file's top-level statements.
pub const MAIN_SCOPE: &str = "<main>";
/// Suffix on the fingerprint of a protected method.
pub const PROTECTED_MARK: &str = ":protected";
/// Methods Ruby and its core library call on their own: conversions,
/// comparison, hashing, iteration, copying and serialization.
const PROTOCOL_METHODS: &[&str] = &[
    "to_s",
    "inspect",
    "to_str",
    "to_a",
    "to_ary",
    "to_h",
    "to_hash",
    "to_proc",
    "to_i",
    "to_int",
    "to_f",
    "to_sym",
    "to_json",
    "as_json",
    "==",
    "!=",
    "eql?",
    "equal?",
    "hash",
    "<=>",
    "===",
    "=~",
    "!",
    "each",
    "coerce",
    "initialize_copy",
    "initialize_dup",
    "initialize_clone",
    "marshal_dump",
    "marshal_load",
    "encode_with",
    "init_with",
    "deconstruct",
    "deconstruct_keys",
];
/// Classes and modules Ruby and its standard library define. A dependency
/// that names one reopens it; it does not own it.
const CORE_CONSTANTS: &[&str] = &[
    "Object",
    "BasicObject",
    "Kernel",
    "Module",
    "Class",
    "Comparable",
    "Enumerable",
    "Enumerator",
    "String",
    "Symbol",
    "Integer",
    "Float",
    "Numeric",
    "Rational",
    "Complex",
    "BigDecimal",
    "Array",
    "Hash",
    "Range",
    "Struct",
    "Set",
    "Proc",
    "Method",
    "UnboundMethod",
    "NilClass",
    "TrueClass",
    "FalseClass",
    "Exception",
    "StandardError",
    "RuntimeError",
    "ArgumentError",
    "Time",
    "Date",
    "DateTime",
    "Regexp",
    "MatchData",
    "IO",
    "File",
    "Dir",
    "Process",
    "Signal",
    "Thread",
    "Mutex",
    "Queue",
    "Fiber",
    "Random",
    "Math",
    "GC",
    "ObjectSpace",
    "Marshal",
    "Encoding",
    "OpenStruct",
    "Pathname",
    "URI",
    "Data",
    "Binding",
    "Warning",
];

/// How many of the consumer's ways into one hidden reach a note names.
const REACH_SHOWN: usize = 3;
/// Dynamic escapes that dispatch a callable by name, or fetch one to call.
const SEND_KINDS: &[&str] = &[
    "send",
    "public_send",
    "__send__",
    "method",
    "public_method",
    "instance_method",
    "public_instance_method",
];

/// Besides operators and `to_*` conversions: see [`is_common_name`].
const COMMON_NAMES: &[&str] = &["inspect", "hash", "eql?", "equal?", "coerce"];

/// How a bare call is matched when only its name ties it to a dependency
/// callable.
const NAME_MATCH: &str = "name";

/// Methods every object has, besides [`INERT_QUERIES`]. A bare call to one
/// is never matched to a dependency method by name alone.
const CORE_CALLS: &[&str] = &[
    "raise",
    "fail",
    "puts",
    "print",
    "p",
    "pp",
    "warn",
    "require",
    "require_relative",
    "load",
    "format",
    "sprintf",
    "printf",
    "putc",
    "gets",
    "open",
    "loop",
    "lambda",
    "proc",
    "catch",
    "throw",
    "sleep",
    "rand",
    "srand",
    "exit",
    "exit!",
    "abort",
    "at_exit",
    "binding",
    "block_given?",
    "caller",
    "system",
    "exec",
    "fork",
    "spawn",
    "trap",
    "select",
    "test",
    "freeze",
    "dup",
    "clone",
    "tap",
    "then",
    "yield_self",
    "itself",
    "send",
    "__send__",
    "public_send",
    "inspect",
    "to_s",
    "hash",
    "display",
    "instance_exec",
    "instance_eval",
    "define_method",
    "attr_reader",
    "attr_writer",
    "attr_accessor",
    "private",
    "public",
    "protected",
    "Integer",
    "Float",
    "String",
    "Array",
    "Hash",
    "Rational",
    "Complex",
];

/// Built-ins that never call back into the receiver. Mixing in and
/// `class_eval` run a hook or a block, which are modelled on their own.
const INERT_QUERIES: &[&str] = &[
    "include",
    "extend",
    "prepend",
    "class_eval",
    "module_eval",
    "class_exec",
    "module_exec",
    "nil?",
    "class",
    "frozen?",
    "object_id",
    "__id__",
    "equal?",
    "instance_of?",
    "is_a?",
    "kind_of?",
    "respond_to?",
    "singleton_class",
    "instance_variable_get",
    "instance_variable_set",
    "instance_variable_defined?",
    "instance_variables",
    "method",
    "public_method",
    "methods",
    "public_methods",
];
/// Every object answers to methods a dependency adds to these.
const CORE_ROOTS: &[&str] = &["Object", "Kernel", "BasicObject"];
/// Core mixins of the classes literals belong to.
fn core_ancestors(scope: &str) -> &'static [&'static str] {
    match scope {
        "String" | "Symbol" => &["Comparable"],
        "Integer" | "Float" | "Rational" => &["Numeric", "Comparable"],
        "Complex" => &["Numeric"],
        "Array" | "Hash" | "Range" => &["Enumerable"],
        _ => &[],
    }
}
/// Hooks Ruby runs when a class is subclassed or a module mixed in.
const HOOK_METHODS: &[&str] = &["inherited", "included", "extended", "prepended"];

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
    /// A literal. `receiver_path` names its core class when that is known.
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
    /// The receiver as a chain of calls, when its type is not known from
    /// the call alone.
    #[serde(skip)]
    pub chain: Option<ReceiverChain>,
    /// For a call to `new`, what each positional argument is; `None` when
    /// the arguments cannot be counted.
    #[serde(skip)]
    pub arg_types: Option<Vec<ArgType>>,
}

/// What a chained receiver starts from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChainRoot {
    /// The current object.
    Current,
    /// A type named by a constant path.
    Const(String),
    /// An instance of the type named by a constant path.
    New(String),
    /// An instance variable of the current object, by name.
    Ivar(String),
}

/// The receiver of a call, when it is itself a chain of calls:
/// `client.auth_code` in `client.auth_code.get_token`. `calls` are the
/// methods applied to `root`, in order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReceiverChain {
    pub root: ChainRoot,
    pub calls: Vec<String>,
}

/// What a positional argument of a call to `new` is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ArgType {
    /// The current object.
    Current,
    /// A new instance of the type named by a constant path.
    New(String),
    Unknown,
}

/// A method that always returns a new instance of one class: its body ends in
/// `Const.new(...)`, possibly memoized. `path` is an unresolved constant
/// path, looked up from `nesting`.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct ReturnRecord {
    pub symbol: String,
    pub path: String,
    pub nesting: Vec<String>,
}

/// An assignment to an instance variable of `scope` (`singleton` when it
/// belongs to the class itself). `kind` is `new` for `Const.new(...)`
/// (`path`, looked up from `nesting`), `param` for a positional parameter of
/// `initialize` that the method never reassigns (`position`), and `unknown`
/// for anything else, including an attribute writer.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct IvarRecord {
    pub scope: String,
    pub singleton: bool,
    pub name: String,
    pub kind: String,
    pub path: Option<String>,
    pub position: Option<usize>,
    pub nesting: Vec<String>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mixins: Vec<MixinRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub returns: Vec<ReturnRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ivars: Vec<IvarRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<RequireRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub autoloads: Vec<AutoloadRecord>,
    /// What loads a file by a name the model cannot read, as
    /// `"<what> at <file>:<line>"`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dynamic_loads: Vec<String>,
    /// The global variables the file reads, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub global_reads: Vec<String>,
    /// The global variables the file assigns, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub global_writes: Vec<String>,
    /// What comments say about the file's declarations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<TagRecord>,
}

/// What a comment says about the class, module, method or constant `id`
/// declared under it: "private" (`@api private`, `@private`, `:nodoc:`) or
/// "deprecated" (`@deprecated`).
#[derive(Clone, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct TagRecord {
    pub id: String,
    pub tag: String,
}

/// An `autoload` of a literal path. `constant` is the full name of the
/// constant whose first use loads `path`.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct AutoloadRecord {
    #[serde(rename = "const")]
    pub constant: String,
    pub path: String,
}

/// A `require` or `require_relative` of a literal path. `path` is as
/// written; a relative one is resolved against the requiring file.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct RequireRecord {
    pub path: String,
    pub relative: bool,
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
    /// "direct", "inherited", "constructor", "constant", "super", "receiver"
    /// or "name" (a likely match: see `NAME_MATCH`).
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

/// What a finding means for the consumer, most urgent first.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// A call that will fail or bind differently after the upgrade.
    Breaks,
    /// A call whose behaviour may differ.
    Changed,
    /// Something the model could not follow, so it proves nothing.
    Unchecked,
    /// A danger the analysis looked for and did not find.
    RuledOut,
}

/// A consumer location.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Site {
    pub file: String,
    pub line: usize,
}

/// One line of the report.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Finding {
    pub level: Level,
    /// The kind of change (`breaks`, `changed`) or the key in [`CHECKS`].
    pub check: String,
    /// The dependency symbol concerned, when there is one.
    pub subject: Option<String>,
    pub message: String,
    pub sites: Vec<Site>,
}

/// The dangers the analysis cannot rule in, only out. Each names what is
/// known when nothing of the kind was found.
pub const CHECKS: &[(&str, &str)] = &[
    (
        "load_time_reached",
        "No class or file the consumer reaches changed the code it runs at load time",
    ),
    (
        "load_time_required",
        "No other file the consumer requires changed the code it runs at load time",
    ),
    ("load_time_unreached", "No other class or file changed the code it runs at load time"),
    ("requires_changed", "No dependency file changed which outside libraries it requires"),
    (
        "unresolved_receiver",
        "No call on a receiver of unknown type could be a call to a changed method",
    ),
    (
        "unresolved_arguments",
        "Every call to a re-signatured method passes arguments the model can count",
    ),
    (
        "hidden_reach",
        "No method the consumer calls hands off to changed code through a call the model cannot follow",
    ),
    ("dynamic_definition", "No method the consumer calls is generated at load time"),
    ("dynamic_dispatch", "No dynamic dispatch in the consumer can reach the dependency"),
];
/// The check behind an uncertainty that stopped the comparison.
const NOT_COMPARABLE: &str = "not_comparable";
/// Unreached scopes named in one uncertainty before the rest are counted.
const UNREACHED_SHOWN: usize = 5;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ImpactReport {
    /// The worst thing found among the calls the model resolved.
    pub verdict: Verdict,
    /// `UNKNOWN` whenever anything could not be checked.
    pub strict_verdict: Verdict,
    pub summary: String,
    pub coverage: String,
    /// The report as one list, most urgent first.
    pub findings: Vec<Finding>,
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
    /// Whether type bodies run as code when a file loads and the runtime
    /// calls conversion, comparison and hook methods on its own.
    implicit: bool,
}

fn conventions(language: &str) -> Conventions {
    match language {
        "rust" => Conventions {
            singleton: "::",
            instance: "::",
            arity_model: false,
            suffix_paths: true,
            implicit: false,
        },
        "typescript" | "tsx" => Conventions {
            singleton: ".",
            instance: ".",
            arity_model: false,
            suffix_paths: false,
            implicit: false,
        },
        _ => Conventions {
            singleton: ".",
            instance: "#",
            arity_model: true,
            suffix_paths: false,
            implicit: true,
        },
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
    /// Fingerprints of the dependency's load-time statements.
    bodies: Vec<String>,
}

/// Constructions whose result is only the receiver of another call:
/// `(file, offset, receiver_path)`.
type Consumed = HashSet<(String, usize, Option<String>)>;

/// Implicitly called callables, keyed by `(name, type-level)`.
type Protocols = BTreeMap<(String, bool), Entry>;

/// Constructions whose result is only the receiver of another call, as in
/// `A.new.name`: both calls start at the same offset.
fn consumed(files: &[FileFacts]) -> Consumed {
    files
        .iter()
        .flat_map(|facts| &facts.calls)
        .filter(|call| {
            call.dispatch == Dispatch::Method
                && call.receiver_kind == ReceiverKind::New
                && call.name != "new"
        })
        .map(|call| (call.file.clone(), call.offset, call.receiver_path.clone()))
        .collect()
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
    protocols: std::cell::RefCell<HashMap<String, Protocols>>,
    /// Constant paths the definitions of a callable return a new instance of.
    returns: HashMap<String, Vec<ConstRef>>,
    /// Assignments to instance variables, by scope.
    ivar_writes: HashMap<String, Vec<IvarRecord>>,
    ivar_types: std::cell::RefCell<HashMap<(String, bool, String), Option<String>>>,
    /// Every call to `new`.
    constructions: Vec<CallSite>,
}

impl World {
    fn new(dependency: &[FileFacts], consumer: &[FileFacts], conv: Conventions) -> Self {
        let mut world = Self {
            conv,
            scopes: BTreeMap::new(),
            symbols: BTreeMap::new(),
            descendants: HashMap::new(),
            effective: BTreeMap::new(),
            protocols: Default::default(),
            returns: HashMap::new(),
            ivar_writes: HashMap::new(),
            ivar_types: Default::default(),
            constructions: Vec::new(),
        };
        world.add_facts(dependency, true);
        world.add_facts(consumer, false);
        world.apply_mixins(dependency.iter().chain(consumer).flat_map(|facts| &facts.mixins));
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
                if let Some(body) = record.body_fingerprint.as_ref().filter(|_| dependency) {
                    scope.bodies.push(body.clone());
                }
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
            for record in &facts.returns {
                self.returns
                    .entry(record.symbol.clone())
                    .or_default()
                    .push((record.path.clone(), record.nesting.clone()));
            }
            for record in &facts.ivars {
                self.ivar_writes.entry(record.scope.clone()).or_default().push(record.clone());
            }
            self.constructions.extend(
                facts
                    .calls
                    .iter()
                    .filter(|call| call.name == "new" && call.dispatch == Dispatch::Method)
                    .cloned(),
            );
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

    /// Mixins applied from outside a class body, then the ones a module's
    /// `included`, `extended` or `prepended` hook applies to whatever mixes
    /// the module in. A granted mixin is added last, as Ruby does.
    fn apply_mixins<'f>(&mut self, records: impl Iterator<Item = &'f MixinRecord>) {
        fn list<'s>(scope: &'s mut Scope, kind: &str) -> &'s mut Vec<ConstRef> {
            match kind {
                "include" => &mut scope.includes,
                "extend" => &mut scope.extends,
                _ => &mut scope.prepends,
            }
        }
        let mut grants: HashMap<(String, String), Vec<(String, ConstRef)>> = HashMap::new();
        for record in records {
            let owner = self.resolve_const(&record.target, &record.nesting);
            let reference = (record.path.clone(), record.nesting.clone());
            if let Some(hook) = &record.hook {
                grants
                    .entry((owner, hook.clone()))
                    .or_default()
                    .push((record.kind.clone(), reference));
            } else if let Some(scope) = self.scopes.get_mut(&owner) {
                let list = list(scope, &record.kind);
                if !list.contains(&reference) {
                    list.push(reference);
                }
            }
        }
        if grants.is_empty() {
            return;
        }
        let ids: Vec<String> = self.scopes.keys().cloned().collect();
        loop {
            let mut added = false;
            for id in &ids {
                for (kind, hook) in
                    [("include", "included"), ("extend", "extended"), ("prepend", "prepended")]
                {
                    let Some(refs) = self.scopes.get_mut(id).map(|scope| list(scope, kind).clone())
                    else {
                        continue;
                    };
                    for (path, nesting) in refs {
                        let module = self.resolve_const(&path, &nesting);
                        let Some(granted) = grants.get(&(module, hook.to_string())) else {
                            continue;
                        };
                        let Some(scope) = self.scopes.get_mut(id) else { continue };
                        for (kind, reference) in granted {
                            let list = list(scope, kind);
                            if !list.contains(reference) {
                                list.push(reference.clone());
                                added = true;
                            }
                        }
                    }
                }
            }
            if !added {
                break;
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
                "{}ancestry:{superclass};{};{};{}",
                self.scope_body(id).unwrap_or_default(),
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

    /// Fingerprint of the load-time statements of a dependency scope.
    fn scope_body(&self, id: &str) -> Option<String> {
        let mut bodies = self.scopes.get(id).map(|scope| scope.bodies.clone())?;
        if bodies.is_empty() {
            return None;
        }
        bodies.sort_unstable();
        Some(bodies.join("|"))
    }

    /// The class or module a call names: the constant itself, or the
    /// receiver of a method call.
    fn named_scope(&self, call: &CallSite) -> Option<String> {
        let named = call.dispatch == Dispatch::Constant
            || (call.dispatch == Dispatch::Method
                && matches!(call.receiver_kind, ReceiverKind::Const | ReceiverKind::New));
        let path = call.receiver_path.as_deref().filter(|_| named)?;
        let id = self.lookup_const(path, &call.nesting);
        self.scopes.contains_key(&id).then_some(id)
    }

    /// Dependency methods the runtime or its core library may call on their
    /// own where `call` hands an object to code outside the model.
    fn protocols(&self, call: &CallSite, consumed: &Consumed) -> Protocols {
        let Some(scope) = self.named_scope(call).filter(|_| self.conv.implicit) else {
            return Protocols::new();
        };
        let mut singleton =
            call.dispatch == Dispatch::Constant || call.receiver_kind == ReceiverKind::Const;
        if call.dispatch == Dispatch::Method {
            if call.receiver_kind == ReceiverKind::Const && call.name == "new" {
                let site = (call.file.clone(), call.offset, call.receiver_path.clone());
                if consumed.contains(&site) {
                    return Protocols::new();
                }
                singleton = false;
            } else if INERT_QUERIES.contains(&call.name.as_str())
                || self.resolve(call).entry.is_some()
            {
                return Protocols::new();
            }
        }
        let mut cache = self.protocols.borrow_mut();
        let all = cache.entry(scope.clone()).or_insert_with(|| {
            let mut found = Protocols::new();
            for name in PROTOCOL_METHODS {
                for level in [false, true] {
                    if let Some(entry) =
                        self.lookup(&scope, name, level, None).filter(|entry| entry.dependency)
                    {
                        found.insert((name.to_string(), level), entry.clone());
                    }
                }
            }
            found
        });
        all.iter()
            .filter(|((_, level), _)| *level == singleton)
            .map(|(key, entry)| (key.clone(), entry.clone()))
            .collect()
    }

    fn dependency_scope(&self, id: &str) -> bool {
        self.scopes.get(id).is_some_and(|scope| scope.dependency)
            || self.symbols.get(id).is_some_and(|entry| entry.dependency)
    }

    fn known_const(&self, id: &str) -> bool {
        self.scopes.contains_key(id)
            || self.symbols.get(id).is_some_and(|entry| entry.record.kind == "constant")
    }

    fn scope_kind(&self, id: &str) -> Option<&str> {
        self.scopes.get(id).map(|scope| scope.kind.as_str())
    }

    /// The record that answers for `id`: its own, or the one its scope
    /// inherits, renamed to `id`. `None` when the scope does not exist. A
    /// class with no `initialize` of its own takes the one of `Object`, or
    /// one of unknown arity when an ancestor is not modelled.
    fn answering(&self, id: &str) -> Option<SymbolRecord> {
        if let Some(own) = self.effective.get(id) {
            return Some(own.clone());
        }
        let Some(at) = id.find(['#', '.']) else {
            let (owner, _) = id.rsplit_once("::")?;
            self.scopes.get(owner)?;
            let found = self.effective.get(&self.lookup_const(&format!("::{id}"), &[]))?;
            return Some(SymbolRecord {
                id: id.to_string(),
                owner: owner.to_string(),
                ..found.clone()
            });
        };
        let (owner, name) = (&id[..at], &id[at + 1..]);
        let scope = self.scopes.get(owner)?;
        let singleton = id[at..].starts_with('.');
        if let Some(found) = self.lookup(owner, name, singleton, None) {
            let record = self.effective.get(&found.record.id).unwrap_or(&found.record);
            return Some(SymbolRecord {
                id: id.to_string(),
                owner: owner.to_string(),
                singleton,
                ..record.clone()
            });
        }
        if singleton || name != "initialize" || scope.kind != "class" {
            return None;
        }
        let modelled =
            self.ancestors(owner).iter().all(|ancestor| self.scopes.contains_key(ancestor));
        let parameters = modelled.then(|| CallableSignature::arity(0, 0));
        Some(SymbolRecord {
            id: id.to_string(),
            name: name.to_string(),
            kind: "method".to_string(),
            owner: owner.to_string(),
            signature: parameters
                .as_ref()
                .map_or_else(|| "(?)".to_string(), CallableSignature::canonical),
            parameters,
            file: scope.file.clone(),
            line: scope.line,
            ..SymbolRecord::default()
        })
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
                && record.body_fingerprint.ends_with(PROTECTED_MARK)
                    == peer.record.body_fingerprint.ends_with(PROTECTED_MARK)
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
        self.declared_method(scope, name, after).or_else(|| {
            let roots = core_ancestors(scope).iter().chain(CORE_ROOTS);
            self.core_method(roots, name)
        })
    }

    /// A method the dependency adds to a core class every object inherits from.
    fn core_method<'r>(
        &self,
        roots: impl IntoIterator<Item = &'r &'static str>,
        name: &str,
    ) -> Option<&Entry> {
        if !self.conv.implicit {
            return None;
        }
        roots
            .into_iter()
            .find_map(|root| self.symbols.get(&format!("{root}{}{name}", self.conv.instance)))
    }

    /// An instance-level callable found through the declared ancestors of `scope`.
    fn declared_method(&self, scope: &str, name: &str, after: Option<&str>) -> Option<&Entry> {
        let chain = self.ancestors(scope);
        let start = after.and_then(|a| chain.iter().position(|c| c == a)).map_or(0, |at| at + 1);
        chain[start..].iter().find_map(|ancestor| {
            self.symbols.get(&format!("{ancestor}{}{name}", self.conv.instance))
        })
    }

    fn singleton_method(&self, scope: &str, name: &str, after: Option<&str>) -> Option<&Entry> {
        self.declared_singleton_method(scope, name, after)
            .or_else(|| self.core_method(["Class", "Module"].iter().chain(CORE_ROOTS), name))
    }

    fn declared_singleton_method(
        &self,
        scope: &str,
        name: &str,
        after: Option<&str>,
    ) -> Option<&Entry> {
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
                    self.declared_method(&self.resolve_const(path, nesting), name, None)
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

    /// The class a chained receiver is an instance of, when every method in
    /// the chain is known to return a new instance of one modelled class.
    fn chain_type(&self, call: &CallSite) -> Option<String> {
        let chain = call.chain.as_ref()?;
        let (mut scope, mut singleton) = match &chain.root {
            ChainRoot::Const(path) => (Some(self.lookup_const(path, &call.nesting)), true),
            ChainRoot::New(path) => (Some(self.lookup_const(path, &call.nesting)), false),
            ChainRoot::Current => (call.self_scope.clone(), call.self_singleton),
            ChainRoot::Ivar(name) => {
                (self.ivar_type(call.self_scope.as_deref(), call.self_singleton, name), false)
            }
        };
        // Outside any class, a bare call is a call to a top-level method.
        let mut toplevel = chain.root == ChainRoot::Current && scope.is_none();
        for name in &chain.calls {
            let entry = if toplevel {
                self.toplevel(name)
            } else {
                scope
                    .as_deref()
                    .filter(|scope| self.scopes.contains_key(*scope))
                    .and_then(|scope| self.lookup(scope, name, singleton, None))
            };
            scope = Some(self.return_type(&entry?.record.id)?);
            singleton = false;
            toplevel = false;
        }
        scope
    }

    /// The modelled class every definition of `id` returns a new instance of.
    fn return_type(&self, id: &str) -> Option<String> {
        let mut types: Vec<String> = self
            .returns
            .get(id)?
            .iter()
            .map(|(path, nesting)| self.lookup_const(path, nesting))
            .collect();
        types.sort();
        types.dedup();
        match types.as_slice() {
            [only] if self.scopes.contains_key(only) => Some(only.clone()),
            _ => None,
        }
    }

    /// The modelled class an instance variable always holds: every assignment
    /// in the class, its ancestors and its descendants gives it a new instance
    /// of that class, or an `initialize` parameter that every construction
    /// fills with one.
    fn ivar_type(&self, scope: Option<&str>, singleton: bool, name: &str) -> Option<String> {
        let scope = scope?;
        let key = (scope.to_string(), singleton, name.to_string());
        if let Some(known) = self.ivar_types.borrow().get(&key) {
            return known.clone();
        }
        self.ivar_types.borrow_mut().insert(key.clone(), None);
        let mut family = vec![scope.to_string()];
        if !singleton {
            family = self.ancestors(scope);
            family.extend(self.descendants.get(scope).into_iter().flatten().cloned());
        }
        let mut types: Vec<Option<String>> = family
            .iter()
            .flat_map(|id| self.ivar_writes.get(id).into_iter().flatten())
            .filter(|record| record.name == name && record.singleton == singleton)
            .map(|record| match record.kind.as_str() {
                "new" => {
                    record.path.as_deref().map(|path| self.lookup_const(path, &record.nesting))
                }
                "param" => self.param_type(record),
                _ => None,
            })
            .collect();
        types.sort();
        types.dedup();
        let found = match types.as_slice() {
            [Some(only)] if self.scopes.contains_key(only) => Some(only.clone()),
            _ => None,
        };
        self.ivar_types.borrow_mut().insert(key, found.clone());
        found
    }

    /// The class every construction passes for a parameter of `initialize`. A
    /// call to `new` on a receiver the model cannot type counts as a
    /// construction when it passes enough arguments.
    fn param_type(&self, record: &IvarRecord) -> Option<String> {
        let position = record.position?;
        let initializer = format!("{}{}initialize", record.scope, self.conv.instance);
        if !self.symbols.contains_key(&initializer) {
            return None;
        }
        // A subclass with its own initialize may pass something else to super.
        let overridden =
            self.descendants.get(&record.scope).into_iter().flatten().any(|id| {
                self.symbols.contains_key(&format!("{id}{}initialize", self.conv.instance))
            });
        if overridden {
            return None;
        }
        let mut types: Vec<Option<String>> = Vec::new();
        for call in &self.constructions {
            let built = match call.receiver_kind {
                ReceiverKind::Const => {
                    call.receiver_path.as_deref().map(|path| self.lookup_const(path, &call.nesting))
                }
                ReceiverKind::Current if call.self_singleton => call.self_scope.clone(),
                _ => None,
            };
            match built {
                Some(built) => {
                    let ours = self.scopes.contains_key(&built)
                        && self
                            .instance_method(&built, "initialize", None)
                            .is_some_and(|entry| entry.record.id == initializer);
                    if !ours {
                        continue;
                    }
                }
                None => {
                    if call.arg_types.as_ref().is_some_and(|args| args.len() <= position) {
                        continue;
                    }
                }
            }
            let passed = call.arg_types.as_ref().and_then(|args| args.get(position));
            types.push(match passed {
                Some(ArgType::Current) if !call.self_singleton => call.self_scope.clone(),
                Some(ArgType::New(path)) => Some(self.lookup_const(path, &call.nesting)),
                _ => None,
            });
        }
        types.sort();
        types.dedup();
        match types.as_slice() {
            [Some(only)] => Some(only.clone()),
            _ => None,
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

    /// A literal of a known core class is an instance of that class.
    fn receiver_kind(&self, call: &CallSite) -> ReceiverKind {
        match call.receiver_kind {
            ReceiverKind::Literal if call.receiver_path.is_some() => ReceiverKind::New,
            kind => kind,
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
            Dispatch::Method => match self.receiver_kind(call) {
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
                        .or_else(|| self.toplevel(&call.name))
                        .or_else(|| {
                            call.self_scope
                                .is_none()
                                .then(|| self.core_method(CORE_ROOTS, &call.name))
                                .flatten()
                        });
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
        // Ancestry changes are tracked on their own, so a hook call does not
        // depend on which class it is sent to.
        if call.dispatch == Dispatch::Method
            && !(self.conv.implicit && HOOK_METHODS.contains(&call.name.as_str()))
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
    /// What a visibility word or a comment makes private, before and after.
    hidden: [HashSet<String>; 2],
    changes: BTreeMap<String, SymbolChange>,
    callers: HashMap<String, BTreeSet<String>>,
    unknown_calls: BTreeMap<String, Vec<CallSite>>,
    suspects: BTreeMap<String, String>,
    /// Each hidden reach noted, with the consumer's ways into it.
    reach: Vec<(String, Vec<String>)>,
    /// Each generator and name noted, with the call sites of that name.
    generated: Vec<(String, Vec<String>)>,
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
    /// The check each uncertainty belongs to.
    checks: HashMap<String, &'static str>,
    /// Load-time changes the consumer runs, with the check each belongs to.
    load_changes: Vec<(String, &'static str)>,
    /// Load-time changes the consumer provably does not run.
    ruled: Vec<(String, &'static str)>,
    /// What the consumer reaches and loads, kept for `rule_out_untouched`.
    reached: HashSet<String>,
    reached_symbols: HashSet<String>,
    loaded: HashSet<String>,
    /// Every `method_missing` and `respond_to_missing?` that changed, came or went.
    fallbacks: Vec<String>,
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
        self.note_reach(&hook);
        None
    }

    /// Note that `id`, which the consumer calls, may reach changed code
    /// through something the model cannot follow. One note for each such
    /// thing, however many of the consumer's calls lead to it.
    fn note_reach(&mut self, id: &str) {
        let Some(suspect) = self.suspects.get(id) else { return };
        let root = suspect.split(" (via ").next().unwrap_or(suspect);
        let key = format!("\0{root}");
        self.note(key.clone(), "hidden_reach");
        let at = self.reach.iter().position(|(known, _)| known == &key).unwrap_or_else(|| {
            self.reach.push((key, vec![]));
            self.reach.len() - 1
        });
        if !self.reach[at].1.iter().any(|entry| entry == id) {
            self.reach[at].1.push(id.to_string());
        }
    }

    fn fold_generated(&mut self) {
        for (key, sites) in std::mem::take(&mut self.generated) {
            let message = match sites.as_slice() {
                [site] => format!("{} at {site} is not statically resolvable", &key[1..]),
                _ => format!(
                    "{} is not statically resolvable at {} call sites, first at {}",
                    &key[1..],
                    sites.len(),
                    sites[0]
                ),
            };
            self.rename_note(&key, message);
        }
    }

    fn rename_note(&mut self, key: &str, message: String) {
        if let Some(at) = self.uncertainties.iter().position(|known| known == key) {
            self.uncertainties[at] = message.clone();
        }
        if let Some(check) = self.checks.remove(key) {
            self.checks.insert(message, check);
        }
    }

    fn fold_reach(&mut self) {
        for (key, entries) in std::mem::take(&mut self.reach) {
            let mut through =
                entries.iter().take(REACH_SHOWN).cloned().collect::<Vec<_>>().join(", ");
            if entries.len() > REACH_SHOWN {
                through.push_str(&format!(" and {} more", entries.len() - REACH_SHOWN));
            }
            let message = format!("{} may reach changed code: called through {through}", &key[1..]);
            self.rename_note(&key, message);
        }
    }

    /// Code that runs when the consumer loads the dependency, and changed: a
    /// change in behaviour, like a changed method the consumer calls.
    fn load_change(&mut self, message: String, check: &'static str) {
        if !self.load_changes.iter().any(|(known, _)| *known == message) {
            self.load_changes.push((message, check));
        }
    }

    fn note(&mut self, message: String, check: &'static str) {
        if !self.uncertainties.contains(&message) {
            self.checks.insert(message.clone(), check);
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
    let hidden = [before, after].map(|files| {
        let tags = files.iter().flat_map(|facts| &facts.tags);
        tags.filter(|record| record.tag == "private").map(|record| record.id.clone()).collect()
    });
    let mut state = State { hidden, ..State::default() };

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
                        .is_some_and(|(a, b)| a.defaults != b.defaults)
                    || old.scope_kind(id) != new.scope_kind(id) =>
            {
                ChangeKind::BodyChanged
            }
            Some(_) => continue,
        };
        // Ruby still defines the class when a dependency stops reopening it.
        // The methods it added there are symbols of their own.
        if kind == ChangeKind::Removed
            && matches!(prior.kind.as_str(), "class" | "module")
            && prior.file.ends_with(".rb")
            && CORE_CONSTANTS.contains(&id.as_str())
        {
            continue;
        }
        state.changes.insert(id.clone(), change(prior, current, kind, None));
    }

    // Callee -> callers edges inside the dependency, from both versions so that
    // a caller of a removed callable is still reached.
    state.find_reparented(old, new);
    let mut observed: BTreeMap<String, String> = BTreeMap::new();
    let mut reached: [BTreeMap<String, BTreeSet<String>>; 2] = Default::default();
    for (version, (files, world)) in [(before, old), (after, new)].into_iter().enumerate() {
        let consumed = consumed(files);
        for call in files.iter().flat_map(|facts| &facts.calls) {
            // Class bodies and top-level code run when the file loads.
            let loaded = call.self_scope.clone().unwrap_or_else(|| MAIN_SCOPE.to_string());
            let Some(owner) = &call.owner.clone().or_else(|| world.conv.implicit.then_some(loaded))
            else {
                continue;
            };
            let resolution = world.resolve(call);
            // A class body naming its own ancestors is ancestry, tracked apart.
            if call.owner.is_none()
                && call.dispatch == Dispatch::Constant
                && resolution
                    .scope
                    .as_ref()
                    .is_some_and(|scope| world.lineage(owner).contains(scope))
            {
                continue;
            }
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
            // The core library converts, compares, hashes and iterates the
            // objects it is handed.
            for entry in world.protocols(call, &consumed).into_values() {
                reached[version].entry(owner.clone()).or_default().insert(entry.record.id.clone());
                if &entry.record.id != owner {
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
        // Another instance of the class can call a protected method.
        let reachable = record.exported
            || [Some(record), new.effective.get(id)]
                .into_iter()
                .flatten()
                .any(|version| version.body_fingerprint.contains(PROTECTED_MARK));
        if record.is_callable() && reachable {
            state.changed_names.entry(record.name.clone()).or_default().push(record.clone());
        }
    }

    // Unchanged dependency callables that may still reach changed code through
    // something the model cannot follow.
    // `send` and `method` can only run a callable: with none changed, directly or through
    // what it calls, there is nothing for it to reach.
    let callables_changed =
        state.changes.keys().any(|id| old.effective.get(id).is_some_and(SymbolRecord::is_callable));
    for (role, files) in [before, after].into_iter().enumerate() {
        for escape in files.iter().flat_map(|facts| &facts.dynamic_escapes) {
            let reaches = !state.changes.is_empty()
                && (callables_changed || !SEND_KINDS.contains(&escape.kind.as_str()));
            match &escape.owner {
                Some(owner) if reaches => {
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
                    "a call to `{}` on an unresolved receiver at {}:{}",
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
        state.note(
            format!("unresolved arguments for {} at {}:{}", prior.id, call.file, call.line),
            "unresolved_arguments",
        );
        return None;
    };
    if !before.accepts(arguments) {
        state.note(
            format!("unresolved arguments for {} at {}:{}", prior.id, call.file, call.line),
            "unresolved_arguments",
        );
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
                state.note(
                    format!(
                        "unresolved arguments for {} at {}:{}",
                        target.id, call.file, call.line
                    ),
                    "unresolved_arguments",
                );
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
            state.note_reach(id);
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
        // One note for each generator and name, however many calls there are.
        let key = format!(
            "\0{ancestor} defines methods dynamically ({} at {}:{}); `{}`",
            escape.kind, escape.file, escape.line, call.name
        );
        state.note(key.clone(), "dynamic_definition");
        let site = format!("{}:{}", call.file, call.line);
        let at = state.generated.iter().position(|(known, _)| known == &key).unwrap_or_else(|| {
            state.generated.push((key, vec![]));
            state.generated.len() - 1
        });
        if !state.generated[at].1.contains(&site) {
            state.generated[at].1.push(site);
        }
        return;
    }
}

fn match_consumer_calls(consumer: &[FileFacts], old: &World, new: &World, state: &mut State) {
    let mut unresolved: Vec<(String, Vec<&CallSite>)> = Vec::new();
    let consumed = consumed(consumer);
    let consumer_names: HashSet<&str> = consumer
        .iter()
        .flat_map(|facts| &facts.symbols)
        .filter(|record| record.is_callable())
        .map(|record| record.name.as_str())
        .collect();
    let mut dependency_names: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for record in old.effective.values().chain(new.effective.values()) {
        if record.is_callable() {
            dependency_names.entry(record.name.as_str()).or_default().insert(record.id.as_str());
        }
    }
    for call in consumer.iter().flat_map(|facts| &facts.calls) {
        let matched = state.affected.len();
        let name_match = match_call(call, old, new, state);
        if state.affected.len() == matched {
            match_implicit(call, &consumed, old, new, state);
        }
        if name_match {
            // A name keeps the place of its first call, matched or not, so
            // the notes come out in the order the Ruby analyzer gives them.
            let at =
                unresolved.iter().position(|(name, _)| name == &call.name).unwrap_or_else(|| {
                    unresolved.push((call.name.clone(), vec![]));
                    unresolved.len() - 1
                });
            if let Some(change) = named_change(call, &consumer_names, &dependency_names, state) {
                state.affected.push(AffectedCall {
                    call: call.clone(),
                    change,
                    matched_by: NAME_MATCH.into(),
                });
                continue;
            }
            unresolved[at].1.push(call);
        }
    }
    unresolved.retain(|(_, calls)| !calls.is_empty());
    let (common, particular): (Vec<_>, Vec<_>) =
        unresolved.into_iter().partition(|(name, _)| is_common_name(name));
    for (name, calls) in particular {
        state.note(
            format!(
                "unresolved receiver for `{name}`: {} call site(s), first at {}:{}",
                calls.len(),
                calls[0].file,
                calls[0].line
            ),
            "unresolved_receiver",
        );
    }
    let Some((_, first_calls)) = common.first() else { return };
    let names = common
        .iter()
        .take(UNREACHED_SHOWN)
        .map(|(name, _)| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let more = match common.len().saturating_sub(UNREACHED_SHOWN) {
        0 => String::new(),
        extra => format!(" and {extra} more"),
    };
    let sites: usize = common.iter().map(|(_, calls)| calls.len()).sum();
    state.note(
        format!(
            "unresolved receivers for {} common method name(s) ({names}{more}): {sites} call site(s), first at {}:{}",
            common.len(),
            first_calls[0].file,
            first_calls[0].line
        ),
        "unresolved_receiver",
    );
}

/// The hooks Ruby falls back to for a name no method has, with the call each
/// answers (none: any call).
const FALLBACKS: &[(&str, Option<&str>)] =
    &[("method_missing", None), ("respond_to_missing?", Some("respond_to?"))];

/// A `method_missing` answers names no method has, and a `respond_to_missing?`
/// answers for them. When one changed, came or went, a call on a receiver of
/// unknown type may be one it answers.
fn note_fallbacks(consumer: &[FileFacts], old: &World, new: &World, state: &mut State) {
    for (hook, asked) in FALLBACKS {
        let ids: BTreeSet<&String> = old
            .effective
            .values()
            .chain(new.effective.values())
            .filter(|record| record.name == *hook && record.is_callable())
            .filter(|record| {
                state.changes.contains_key(&record.id)
                    || !(old.effective.contains_key(&record.id)
                        && new.effective.contains_key(&record.id))
            })
            .map(|record| &record.id)
            .collect();
        state.fallbacks.extend(ids.iter().map(|id| (*id).clone()));
        let Some(first_id) = ids.first() else { continue };
        let calls: Vec<&CallSite> = consumer
            .iter()
            .flat_map(|facts| &facts.calls)
            .filter(|call| asked.is_none_or(|name| call.name == name))
            .filter(|call| unanswered(call, old, new, state))
            .collect();
        let Some(first) = calls.first() else { continue };
        let more = match ids.len() - 1 {
            0 => String::new(),
            extra => format!(" and {extra} more"),
        };
        let what = asked.map_or_else(|| "calls".to_string(), |name| format!("`{name}`"));
        state.note(
            format!(
                "`{first_id}`{more} changed and may answer {what} on unresolved receivers: {} call site(s), first at {}:{}",
                calls.len(),
                first.file,
                first.line
            ),
            "unresolved_receiver",
        );
    }
}

/// Whether nothing the model knows answers this call.
fn unanswered(call: &CallSite, old: &World, new: &World, state: &State) -> bool {
    if call.dispatch != Dispatch::Method || state.may_hit_changed(call) {
        return false;
    }
    match call.receiver_kind {
        ReceiverKind::Unknown => true,
        ReceiverKind::Current => {
            call.in_block && old.resolve(call).entry.is_none() && new.resolve(call).entry.is_none()
        }
        _ => false,
    }
}

/// Operators and conversions nearly every class defines. A call to one on a
/// receiver of unknown type says little, so they share one line.
fn is_common_name(name: &str) -> bool {
    let word = name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_');
    let conversion = name
        .strip_prefix("to_")
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_lowercase()));
    !word || conversion || COMMON_NAMES.contains(&name)
}

/// A bare call inside a block may run with another `self`, as the body of an
/// RSpec example does. When one dependency callable has the name and the
/// consumer defines none, the call is taken to be that callable. It is a
/// likely match, not a proven one, so it never reads as a break.
fn named_change(
    call: &CallSite,
    consumer_names: &HashSet<&str>,
    dependency_names: &HashMap<&str, BTreeSet<&str>>,
    state: &State,
) -> Option<SymbolChange> {
    let name = call.name.as_str();
    if call.receiver_kind != ReceiverKind::Current
        || INERT_QUERIES.contains(&name)
        || CORE_CALLS.contains(&name)
        || consumer_names.contains(name)
    {
        return None;
    }
    let ids = dependency_names.get(name)?;
    let only = ids.first().filter(|_| ids.len() == 1)?;
    state.changes.get(*only).cloned()
}

/// A class that can no longer be constructed: it became a module, or made
/// `new` private.
fn lost_constructor(
    call: &CallSite,
    old: &World,
    new: &World,
    state: &State,
) -> Option<SymbolChange> {
    if !old.conv.arity_model
        || call.dispatch != Dispatch::Method
        || call.name != "new"
        || call.receiver_kind != ReceiverKind::Const
    {
        return None;
    }
    let scope = old.named_scope(call)?;
    let id = format!("{scope}.new");
    if old.scope_kind(&scope) != Some("class")
        || !old.dependency_scope(&scope)
        || new.symbols.contains_key(&id)
    {
        return None;
    }
    let hidden =
        |world: &World, side: usize| hidden_new(world, &scope, || state.hidden[side].contains(&id));
    let kind = if new.scope_kind(&scope) == Some("module") {
        ChangeKind::Removed
    } else if hidden(new, 1) && !hidden(old, 0) && !call.bypass_visibility {
        ChangeKind::VisibilityRestricted
    } else {
        return None;
    };
    let record = old.answering(&format!("{scope}#initialize"))?;
    Some(SymbolChange {
        symbol_id: id,
        name: "new".to_string(),
        ..change(&record, None, kind, None)
    })
}

/// Match one consumer call. Returns whether it is a call on a receiver of
/// unknown type that could be a call to a changed callable.
fn match_call(call: &CallSite, old: &World, new: &World, state: &mut State) -> bool {
    if let Some(change) = lost_constructor(call, old, new, state) {
        state.affected.push(AffectedCall {
            call: call.clone(),
            change,
            matched_by: "constructor".into(),
        });
        return false;
    }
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
        return false;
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
                file: record.map(|record| record.file.clone()).unwrap_or_else(|| call.file.clone()),
                before_signature: signature.clone(),
                after_signature: signature,
                via: state.membership.get(&observed).cloned(),
                replaces: None,
                symbol_id: observed,
            },
            matched_by: "ancestry".into(),
        });
        return false;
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
        return false;
    }
    if let Some(entry) = &resolution.entry {
        if !entry.dependency {
            return false;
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
        } else {
            state.note_reach(id);
        }
        return false;
    }
    if call.dispatch != Dispatch::Method {
        return false;
    }
    match call.receiver_kind {
        ReceiverKind::Const | ReceiverKind::New | ReceiverKind::Literal => {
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
    }
}

/// What naming a class observes besides the call itself: the code its body
/// runs at load time, and the methods the runtime calls on its own.
fn match_implicit(
    call: &CallSite,
    consumed: &Consumed,
    old: &World,
    new: &World,
    state: &mut State,
) {
    if !old.conv.implicit {
        return;
    }
    let Some(scope) = old.named_scope(call).or_else(|| new.named_scope(call)) else {
        return;
    };
    let scope_symbol = old
        .effective
        .get(&scope)
        .is_some_and(|record| matches!(record.kind.as_str(), "class" | "module"));
    if let Some(loaded) =
        state.changes.get(&scope).filter(|c| scope_symbol && c.kind != ChangeKind::Removed)
    {
        state.affected.push(AffectedCall {
            call: call.clone(),
            change: loaded.clone(),
            matched_by: "receiver".into(),
        });
        return;
    }
    let was = old.protocols(call, consumed);
    let now = new.protocols(call, consumed);
    let keys: BTreeSet<&(String, bool)> = was.keys().chain(now.keys()).collect();
    for key in keys {
        let (prior, current) = (was.get(key), now.get(key));
        let same = prior.map(|e| &e.record.id) == current.map(|e| &e.record.id);
        let own = prior.filter(|_| same).and_then(|entry| state.changes.get(&entry.record.id));
        if same && own.is_none() {
            continue;
        }
        let Some(record) = current.or(prior).map(|entry| &entry.record) else { continue };
        let transitive = own.is_some_and(|c| c.kind == ChangeKind::TransitiveBodyChanged);
        let change = SymbolChange {
            symbol_id: record.id.clone(),
            name: record.name.clone(),
            kind: if transitive {
                ChangeKind::TransitiveBodyChanged
            } else {
                ChangeKind::BodyChanged
            },
            file: record.file.clone(),
            before_signature: prior.map(|entry| entry.record.signature.clone()),
            after_signature: current.map(|entry| entry.record.signature.clone()),
            via: own.and_then(|c| c.via.clone()),
            replaces: prior
                .filter(|_| current.is_some() && own.is_none())
                .map(|e| e.record.id.clone()),
        };
        state.affected.push(AffectedCall {
            call: call.clone(),
            change,
            matched_by: "protocol".into(),
        });
        return;
    }
}

/// Type bodies and top-level code run once, when the file loads, and can
/// change state any consumer reads. Their reach is not modelled.
fn note_load_time(
    before: &[FileFacts],
    after: &[FileFacts],
    consumer: &[FileFacts],
    old: &World,
    new: &World,
    state: &mut State,
) {
    let bodies = [load_time_bodies(before), load_time_bodies(after)];
    let (scopes, symbols) = reached(consumer, old, new, state);
    let loaded = loaded_files(before, after, consumer, &scopes);
    let blocker = load_blockers(before, after, consumer, &loaded).into_iter().min();
    let proven = !loaded.is_empty() && blocker.is_none();
    let computed = match &blocker {
        Some(blocker) if !loaded.is_empty() => {
            format!(" (may be loaded by a computed path: {blocker})")
        }
        _ => String::new(),
    };
    // A file the consumer is not seen to load only counts for what no loaded
    // file declares: reopening a namespace the consumer got elsewhere does
    // not show the file ran.
    let elsewhere: HashSet<&str> = before
        .iter()
        .chain(after)
        .filter(|facts| loaded.contains(facts.file.as_str()))
        .flat_map(|facts| facts.scopes.iter().map(|scope| scope.id.as_str()))
        .collect();
    let reached_files: HashSet<&str> = before
        .iter()
        .chain(after)
        .filter(|facts| {
            let open = loaded.contains(facts.file.as_str());
            facts.scopes.iter().any(|scope| {
                scope.id != MAIN_SCOPE
                    && scopes.contains(&scope.id)
                    && (open || !elsewhere.contains(scope.id.as_str()))
            }) || facts.symbols.iter().any(|record| symbols.contains(&record.id))
        })
        .map(|facts| facts.file.as_str())
        .collect();
    let mut notes = Vec::new();
    let mut required = Vec::new();
    let mut unreached = Vec::new();
    for change in state.changes.values() {
        let id = &change.symbol_id;
        let (was, now) = (old.scope_body(id), new.scope_body(id));
        if was.is_none() && now.is_none() {
            continue;
        }
        let differs = was != now;
        if change.via.is_none() && change.kind != ChangeKind::TransitiveBodyChanged && !differs {
            continue;
        }
        let files = load_time_files(id, &bodies[0], &bodies[1]);
        // Top-level code concerns the consumer when its file declares something reached.
        let file = if id == MAIN_SCOPE {
            files.iter().find(|file| reached_files.contains(file.as_str()))
        } else {
            files.first()
        };
        let concerns = if id == MAIN_SCOPE { file.is_some() } else { scopes.contains(id) };
        if concerns {
            let file = file.unwrap_or(&change.file);
            let what = if differs { "changed" } else { "runs changed code" };
            notes.push(format!("load-time code of {id} {what} ({file})"));
        } else if let Some(run) = files.iter().find(|file| loaded.contains(file.as_str())) {
            required.push(if id == MAIN_SCOPE { format!("{id} ({run})") } else { id.clone() });
        } else if let Some(file) = files.first().filter(|_| id == MAIN_SCOPE) {
            unreached.push(format!("{id} ({file})"));
        } else {
            unreached.push(id.clone());
        }
    }
    for message in notes {
        state.load_change(message, "load_time_reached");
    }
    if let Some(message) = scopes_message(&required, "of files the consumer requires") {
        state.load_change(message, "load_time_required");
    }
    if proven {
        if let Some(message) = scopes_message(&unreached, "of files the consumer does not load") {
            state.ruled.push((message, "load_time_unreached"));
        }
    } else if let Some(message) = scopes_message(&unreached, "the consumer does not reach") {
        state.note(format!("{message}{computed}"), "load_time_unreached");
    }
    note_outside_requires(before, after, &loaded, proven, &computed, state);
    state.reached = scopes;
    state.reached_symbols = symbols;
    state.loaded = loaded;
}

/// Methods Ruby calls itself, by a protocol of the language: a change to one
/// can be met by code that never writes its name.
const IMPLICIT_NAMES: &[&str] = &[
    "initialize",
    "initialize_copy",
    "initialize_dup",
    "initialize_clone",
    "new",
    "allocate",
    "dup",
    "clone",
    "freeze",
    "each",
    "succ",
    "call",
    "hash",
    "eql?",
    "equal?",
    "coerce",
    "inspect",
    "write",
    "method_missing",
    "respond_to?",
    "respond_to_missing?",
    "const_missing",
    "method_added",
    "singleton_method_added",
    "to_s",
    "to_str",
    "to_a",
    "to_ary",
    "to_h",
    "to_hash",
    "to_proc",
    "to_sym",
    "to_int",
    "to_io",
    "to_path",
    "to_enum",
    "exception",
    "message",
    "full_message",
    "detailed_message",
    "backtrace",
    "marshal_dump",
    "marshal_load",
    "_dump",
    "_load",
    "require",
    "require_relative",
    "load",
    "autoload",
];

/// The checks a dependency the consumer never touches cannot fail.
const UNTOUCHED: &[&str] =
    &["load_time_unreached", "requires_changed", "unresolved_receiver", "dynamic_dispatch"];

/// A dependency the consumer neither requires nor names can only reach it
/// through another library, and what other libraries do with it is not
/// checked. What is left to doubt is then ruled out, and says so.
fn rule_out_untouched(
    before: &[FileFacts],
    after: &[FileFacts],
    consumer: &[FileFacts],
    old: &World,
    new: &World,
    state: &mut State,
) {
    if !untouched(before, after, consumer, old, new, state) {
        return;
    }
    let (ruled, kept): (Vec<String>, Vec<String>) =
        std::mem::take(&mut state.uncertainties).into_iter().partition(|message| {
            state.checks.get(message).is_some_and(|check| UNTOUCHED.contains(check))
        });
    state.uncertainties = kept;
    for message in ruled {
        let Some(check) = state.checks.remove(&message) else { continue };
        state.ruled.push((
            format!("{message}; the consumer neither requires nor names this dependency"),
            check,
        ));
    }
}

fn core_id(id: &str) -> bool {
    let root = id.split("::").next().unwrap_or_default();
    let root = root.split(['#', '.']).next().unwrap_or_default();
    CORE_CONSTANTS.contains(&root) || CORE_ROOTS.contains(&root)
}

fn untouched(
    before: &[FileFacts],
    after: &[FileFacts],
    consumer: &[FileFacts],
    old: &World,
    new: &World,
    state: &State,
) -> bool {
    // What a file loads, and the globals it uses, are only read for Ruby.
    if before.iter().chain(after).chain(consumer).any(|facts| facts.language != "ruby") {
        return false;
    }
    if !state.loaded.is_empty() || !state.affected.is_empty() || !state.load_changes.is_empty() {
        return false;
    }
    let computed = consumer
        .iter()
        .flat_map(|facts| &facts.dynamic_loads)
        .any(|load| !load.starts_with("const_get ") && !load.starts_with("Zeitwerk "));
    if computed {
        return false;
    }
    // A global the dependency assigns reaches whoever reads it.
    let read: HashSet<&String> = consumer.iter().flat_map(|facts| &facts.global_reads).collect();
    if before
        .iter()
        .chain(after)
        .flat_map(|facts| &facts.global_writes)
        .any(|name| read.contains(name))
    {
        return false;
    }
    // A class Ruby defines is everyone's: reaching it is not reaching the
    // dependency, unless the dependency changed something there.
    let own = |id: &str| id != MAIN_SCOPE && !core_id(id);
    if state
        .reached
        .iter()
        .any(|id| own(id) && (old.dependency_scope(id) || new.dependency_scope(id)))
    {
        return false;
    }
    let symbol = |id: &str| old.symbols.get(id).or_else(|| new.symbols.get(id));
    if state
        .reached_symbols
        .iter()
        .any(|id| own(id) && symbol(id).is_some_and(|entry| entry.dependency))
    {
        return false;
    }
    // Whether a changed symbol lives where code can meet it without naming
    // the dependency: at top level, or in a class Ruby defines or the
    // consumer declares.
    let shared = |id: &str| {
        if id == MAIN_SCOPE {
            return false;
        }
        let owner = match symbol(id).map(|entry| &entry.record) {
            Some(record) if !matches!(record.kind.as_str(), "class" | "module") => {
                record.owner.as_str()
            }
            _ => id,
        };
        owner.is_empty()
            || owner == MAIN_SCOPE
            || core_id(owner)
            || consumer.iter().any(|facts| facts.scopes.iter().any(|scope| scope.id == owner))
    };
    let met: Vec<&String> =
        state.changes.keys().chain(&state.fallbacks).filter(|id| shared(id)).collect();
    if met.is_empty() {
        return true;
    }
    // A name computed when the program runs may be any of them.
    if consumer.iter().any(|facts| !facts.dynamic_escapes.is_empty()) {
        return false;
    }
    let mut written: HashSet<&str> = HashSet::new();
    for facts in consumer {
        constant_names(facts, &mut written);
        written.extend(facts.calls.iter().map(|call| call.name.as_str()));
    }
    !met.into_iter().any(|id| {
        let name = symbol(id).map(|entry| entry.record.name.as_str()).unwrap_or_default();
        name.is_empty() || implicit_name(name) || written.contains(name)
    })
}

/// Whether Ruby calls a method of this name itself, with no call written: an
/// operator, or a name in a protocol of the language.
fn implicit_name(name: &str) -> bool {
    !name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
        || HOOK_METHODS.contains(&name)
        || IMPLICIT_NAMES.contains(&name)
}

/// What keeps a file from being ruled out as never loaded: something the
/// consumer runs loads files by a name the model cannot read.
fn load_blockers(
    before: &[FileFacts],
    after: &[FileFacts],
    consumer: &[FileFacts],
    loaded: &HashSet<String>,
) -> Vec<String> {
    let mut found: Vec<String> = consumer
        .iter()
        .flat_map(|facts| &facts.dynamic_loads)
        .filter(|load| !load.starts_with("const_get ") && !load.starts_with("Zeitwerk "))
        .cloned()
        .collect();
    for files in [before, after] {
        let run: Vec<&FileFacts> =
            files.iter().filter(|facts| loaded.contains(&facts.file)).collect();
        let lazy = run.iter().any(|facts| !facts.autoloads.is_empty());
        found.extend(
            run.iter()
                .flat_map(|facts| &facts.dynamic_loads)
                .filter(|load| lazy || !load.starts_with("const_get "))
                .cloned(),
        );
    }
    found
}

/// A file that starts or stops requiring a library outside the dependency
/// changes what is loaded, whatever else it does.
fn note_outside_requires(
    before: &[FileFacts],
    after: &[FileFacts],
    loaded: &HashSet<String>,
    proven: bool,
    computed: &str,
    state: &mut State,
) {
    let (was, now) = (outside_requires(before), outside_requires(after));
    for (file, prior) in &was {
        let Some(current) = now.get(file) else { continue };
        let list = |paths: Vec<&&str>| {
            paths.iter().map(|path| format!("`{path}`")).collect::<Vec<_>>().join(", ")
        };
        let added: Vec<&&str> = current.difference(prior).collect();
        let dropped: Vec<&&str> = prior.difference(current).collect();
        let mut parts = Vec::new();
        if !added.is_empty() {
            parts.push(format!("now requires {}", list(added)));
        }
        if !dropped.is_empty() {
            parts.push(format!("no longer requires {}", list(dropped)));
        }
        if parts.is_empty() {
            continue;
        }
        let message = format!("{file} {}", parts.join(" and "));
        if loaded.contains(*file) {
            state.load_change(message, "requires_changed");
        } else if proven {
            state
                .ruled
                .push((format!("{message}; the consumer does not load it"), "requires_changed"));
        } else {
            state.note(format!("{message}{computed}"), "requires_changed");
        }
    }
}

/// File => required paths that name no dependency file.
fn outside_requires(files: &[FileFacts]) -> BTreeMap<&str, BTreeSet<&str>> {
    let known: HashSet<&str> = files.iter().map(|facts| facts.file.as_str()).collect();
    files
        .iter()
        .map(|facts| {
            let paths = facts
                .requires
                .iter()
                .filter(|record| !record.relative)
                .map(|record| record.path.as_str())
                .filter(|path| {
                    let feature = if path.ends_with(".rb") {
                        (*path).to_string()
                    } else {
                        format!("{path}.rb")
                    };
                    !known.contains(feature.as_str())
                })
                .collect();
            (facts.file.as_str(), paths)
        })
        .collect()
}

fn scopes_message(scopes: &[String], place: &str) -> Option<String> {
    if scopes.is_empty() {
        return None;
    }
    let shown = scopes.iter().take(UNREACHED_SHOWN).cloned().collect::<Vec<_>>().join(", ");
    let more = match scopes.len().saturating_sub(UNREACHED_SHOWN) {
        0 => String::new(),
        extra => format!(" and {extra} more"),
    };
    Some(format!("load-time code changed in {} scope(s) {place}: {shown}{more}", scopes.len()))
}

/// Dependency files the consumer loads: those it requires by a literal path,
/// those they require in turn, and those an `autoload` in one of them names
/// for a constant that is used. Requiring a file runs its load-time code
/// whether or not the consumer names anything in it.
///
/// A constant counts as used when the consumer reaches it, or when the
/// consumer or a loaded file writes its name anywhere. That errs towards
/// loading.
fn loaded_files(
    before: &[FileFacts],
    after: &[FileFacts],
    consumer: &[FileFacts],
    reached: &HashSet<String>,
) -> HashSet<String> {
    let feature =
        |path: &str| if path.ends_with(".rb") { path.to_string() } else { format!("{path}.rb") };
    let mut loaded = HashSet::new();
    for files in [before, after] {
        let known: HashMap<&str, &FileFacts> =
            files.iter().map(|facts| (facts.file.as_str(), facts)).collect();
        let mut seen: HashSet<&str> = HashSet::new();
        let mut named: HashSet<&str> = HashSet::new();
        consumer.iter().for_each(|facts| constant_names(facts, &mut named));
        let mut lazy: Vec<&AutoloadRecord> = Vec::new();
        let mut queue: VecDeque<String> = consumer
            .iter()
            .flat_map(|facts| &facts.requires)
            .filter(|record| !record.relative)
            .map(|record| feature(&record.path))
            .collect();
        while let Some(file) = queue.pop_front() {
            if let Some(facts) = known.get(file.as_str())
                && seen.insert(facts.file.as_str())
            {
                for record in &facts.requires {
                    let path = if record.relative {
                        relative_path(&facts.file, &record.path)
                    } else {
                        record.path.clone()
                    };
                    queue.push_back(feature(&path));
                }
                constant_names(facts, &mut named);
                lazy.extend(&facts.autoloads);
            }
            if !queue.is_empty() {
                continue;
            }
            let (used, rest): (Vec<_>, Vec<_>) = lazy.into_iter().partition(|record| {
                reached.contains(&record.constant)
                    || named.contains(record.constant.rsplit("::").next().unwrap_or_default())
            });
            lazy = rest;
            queue.extend(used.into_iter().map(|record| feature(&record.path)));
        }
        loaded.extend(seen.into_iter().map(str::to_string));
    }
    loaded
}

/// Every name written as part of a constant.
fn constant_names<'a>(facts: &'a FileFacts, names: &mut HashSet<&'a str>) {
    let mut add = |path: &'a str| names.extend(path.split("::"));
    for call in &facts.calls {
        call.target.iter().chain(&call.receiver_path).for_each(|path| add(path));
    }
    for scope in &facts.scopes {
        scope
            .superclass
            .iter()
            .chain(&scope.includes)
            .chain(&scope.extends)
            .chain(&scope.prepends)
            .for_each(|path| add(path));
    }
    facts.mixins.iter().for_each(|mixin| add(&mixin.path));
}

/// `path` resolved against the directory of `file`, without touching disk.
fn relative_path(file: &str, path: &str) -> String {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    if path.starts_with('/') {
        parts.clear();
    }
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// Load-time fingerprints: scope id => file => fingerprint.
fn load_time_bodies(files: &[FileFacts]) -> HashMap<&str, BTreeMap<&str, &str>> {
    let mut found: HashMap<&str, BTreeMap<&str, &str>> = HashMap::new();
    for scope in files.iter().flat_map(|facts| &facts.scopes) {
        if let Some(body) = &scope.body_fingerprint {
            found.entry(&scope.id).or_default().insert(&scope.file, body);
        }
    }
    found
}

/// The files whose load-time code of `id` differs, or every file holding
/// some when only what it calls changed.
fn load_time_files(
    id: &str,
    before: &HashMap<&str, BTreeMap<&str, &str>>,
    after: &HashMap<&str, BTreeMap<&str, &str>>,
) -> Vec<String> {
    let empty = BTreeMap::new();
    let (was, now) = (before.get(id).unwrap_or(&empty), after.get(id).unwrap_or(&empty));
    let all: BTreeSet<&str> = was.keys().chain(now.keys()).copied().collect();
    let changed: Vec<String> = all
        .iter()
        .filter(|file| was.get(*file) != now.get(*file))
        .map(|file| file.to_string())
        .collect();
    if changed.is_empty() { all.iter().map(|file| file.to_string()).collect() } else { changed }
}

/// Load-time code is taken to set up its own scope. It concerns the consumer
/// when the consumer can reach that scope: by naming it, by inheriting from
/// it, or through the code its calls run.
///
/// Returns the reached scopes and the reached symbols.
fn reached(
    consumer: &[FileFacts],
    old: &World,
    new: &World,
    state: &State,
) -> (HashSet<String>, HashSet<String>) {
    let mut callees: HashMap<&str, Vec<&str>> = HashMap::new();
    for (callee, callers) in &state.callers {
        for caller in callers {
            callees.entry(caller).or_default().push(callee);
        }
    }
    let consumed = consumed(consumer);
    let mut scopes: BTreeSet<String> = BTreeSet::new();
    let mut queue: Vec<String> = Vec::new();
    for world in [old, new] {
        for call in consumer.iter().flat_map(|facts| &facts.calls) {
            scopes.extend(world.named_scope(call));
            scopes.extend(world.resolve(call).scope);
            queue.extend(world.targets(call).into_iter().map(|entry| entry.record.id));
            queue.extend(
                world.protocols(call, &consumed).into_values().map(|entry| entry.record.id),
            );
        }
        for scope in consumer.iter().flat_map(|facts| &facts.scopes) {
            scopes.extend(world.ancestors(&scope.id));
        }
    }
    let mut symbols: HashSet<String> = HashSet::new();
    while let Some(id) = queue.pop() {
        if !symbols.insert(id.clone()) {
            continue;
        }
        if let Some(next) = callees.get(id.as_str()) {
            queue.extend(next.iter().map(|callee| callee.to_string()));
        }
    }
    for id in &symbols {
        let Some(record) = old.effective.get(id).or_else(|| new.effective.get(id)) else {
            continue;
        };
        if matches!(record.kind.as_str(), "class" | "module") {
            scopes.insert(id.clone());
        } else {
            scopes.insert(record.owner.clone());
        }
    }
    let mut closed: HashSet<String> = HashSet::new();
    for id in &scopes {
        for world in [old, new] {
            closed.extend(world.ancestors(id));
        }
        let parts: Vec<&str> = id.split("::").collect();
        for end in 1..=parts.len() {
            closed.insert(parts[..end].join("::"));
        }
    }
    closed.remove("");
    (closed, symbols)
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
            state.note(
                format!("dynamic dispatch ({}) at {}:{}", escape.kind, escape.file, escape.line),
                "dynamic_dispatch",
            );
        }
    }
    if let Some(first) = unresolved.first() {
        state.note(
            format!(
                "dynamic dispatch on unresolved receivers: {} call site(s), first at {}:{}",
                unresolved.len(),
                first.file,
                first.line
            ),
            "dynamic_dispatch",
        );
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

/// One change to the public API. `kind` names the change, `symbol` is the id
/// of what changed (a file path for the file kinds), `before` and `after`
/// its signature or ancestors where that applies.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ApiFact {
    pub kind: String,
    pub symbol: String,
    pub symbol_kind: String,
    pub file: String,
    pub line: Option<usize>,
    pub before: Option<String>,
    pub after: Option<String>,
    pub detail: Option<String>,
}

/// What changed in the public API between two versions of a library.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ApiReport {
    pub mode: String,
    pub language: String,
    pub summary: String,
    pub facts: Vec<ApiFact>,
    pub parse_errors: Vec<String>,
}

/// Whether a class makes its own `new` private: a `new` it declares, or the
/// inherited one named by a visibility word.
fn hidden_new(world: &World, id: &str, tagged: impl Fn() -> bool) -> bool {
    match world.effective.get(&format!("{id}.new")) {
        Some(declared) => !declared.exported,
        None => tagged(),
    }
}

/// The two versions and what their comments say, for the public-API report.
struct Api<'a> {
    worlds: [&'a World; 2],
    tags: [HashMap<&'a str, Vec<&'a str>>; 2],
    internal: &'a [String],
}

impl Api<'_> {
    fn tagged(&self, id: &str, side: usize, tag: &str) -> bool {
        self.tags[side].get(id).is_some_and(|tags| tags.contains(&tag))
    }

    /// Public: visible in Ruby, and neither it nor a scope around it is
    /// hidden by `private_constant`, tagged private, or named internal.
    fn public(&self, record: &SymbolRecord, side: usize) -> bool {
        if !record.exported && !self.constructor(record, side) {
            return false;
        }
        let names: Vec<&str> =
            if record.owner.is_empty() { vec![] } else { record.owner.split("::").collect() };
        let mut paths = vec![record.id.clone()];
        paths.extend(
            (1..=names.len())
                .map(|count| names[..count].join("::"))
                .filter(|path| path != MAIN_SCOPE),
        );
        !paths.iter().any(|path| {
            let own = *path == record.id;
            // A comment on a reopened class Ruby defines hides what is added
            // there, not the class.
            (self.tagged(path, side, "private") && !(own && core_id(path)))
                || self.internal.iter().any(|name| {
                    path == name
                        || path
                            .strip_prefix(name.as_str())
                            .is_some_and(|rest| rest.starts_with("::"))
                })
                || (!own
                    && self.worlds[side].effective.get(path).is_some_and(|holder| !holder.exported))
        })
    }

    /// `initialize` is private, but its arguments are those of `new`.
    fn constructor(&self, record: &SymbolRecord, side: usize) -> bool {
        let world = self.worlds[side];
        record.id.ends_with("#initialize")
            && world.scope_kind(&record.owner) == Some("class")
            && !hidden_new(world, &record.owner, || {
                self.tagged(&format!("{}.new", record.owner), side, "private")
            })
    }

    /// Whether the scope that holds this symbol is public in that version.
    fn holder_public(&self, record: &SymbolRecord, side: usize) -> bool {
        if core_id(&record.owner) {
            return true;
        }
        self.worlds[side].scope_kind(&record.owner).is_some()
            && self.worlds[side]
                .effective
                .get(&record.owner)
                .is_some_and(|holder| self.public(holder, side))
    }
}

/// What changed in the public API between `before` and `after`, as neutral
/// facts. Which fact calls for which version bump is the caller's policy.
/// `internal` names namespaces that are not public API.
pub fn analyze_api(before: &[FileFacts], after: &[FileFacts], internal: &[String]) -> ApiReport {
    let parse_errors: Vec<String> = [("before", before), ("after", after)]
        .into_iter()
        .flat_map(|(role, files)| {
            files.iter().flat_map(move |facts| {
                facts
                    .parse_errors
                    .iter()
                    .map(move |error| format!("{role}/{}: {error}", facts.file))
            })
        })
        .collect();
    let languages: BTreeSet<&str> =
        before.iter().chain(after).map(|facts| facts.language.as_str()).collect();
    let language = match languages.len() {
        1 => languages.into_iter().next().unwrap_or_default().to_string(),
        _ => "mixed".to_string(),
    };
    let mut facts = Vec::new();
    if parse_errors.is_empty() {
        let conv = conventions(&language_of(&[before, after]));
        let old = World::new(before, &[], conv);
        let new = World::new(after, &[], conv);
        let typed_before = &type_chains(before, &[&old]);
        let typed_after = &type_chains(after, &[&new]);
        let state = compare(typed_before, typed_after, &old, &new);
        let tags = [before, after].map(|files| {
            let mut found: HashMap<&str, Vec<&str>> = HashMap::new();
            for record in files.iter().flat_map(|facts| &facts.tags) {
                found.entry(record.id.as_str()).or_default().push(record.tag.as_str());
            }
            found
        });
        let api = Api { worlds: [&old, &new], tags, internal };
        api_symbol_facts(&api, &state, &mut facts);
        let was: Vec<&String> = before.iter().map(|facts| &facts.file).collect();
        let now: Vec<&String> = after.iter().map(|facts| &facts.file).collect();
        let moved =
            was.iter().filter(|file| !now.contains(file)).map(|file| ("file_removed", file)).chain(
                now.iter().filter(|file| !was.contains(file)).map(|file| ("file_added", file)),
            );
        for (kind, file) in moved {
            facts.push(ApiFact {
                kind: kind.to_string(),
                symbol: (*file).clone(),
                symbol_kind: "file".to_string(),
                file: (*file).clone(),
                line: None,
                before: None,
                after: None,
                detail: None,
            });
        }
        facts.sort_by(|a, b| (&a.symbol, &a.kind).cmp(&(&b.symbol, &b.kind)));
    }
    let summary = if !parse_errors.is_empty() {
        format!("Not analyzed: {} parse error(s).", parse_errors.len())
    } else if facts.is_empty() {
        "No public API changes.".to_string()
    } else {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for fact in &facts {
            *counts.entry(fact.kind.as_str()).or_default() += 1;
        }
        let counts: Vec<String> =
            counts.into_iter().map(|(kind, count)| format!("{count} {kind}")).collect();
        format!("{} public API change(s): {}.", facts.len(), counts.join(", "))
    };
    ApiReport { mode: "api".to_string(), language, summary, facts, parse_errors }
}

fn api_symbol_facts(api: &Api<'_>, state: &State, facts: &mut Vec<ApiFact>) {
    let [old, new] = api.worlds;
    // A visibility word can name an inherited method, which has no symbol.
    let named = api.tags.iter().flat_map(HashMap::keys).filter(|id| id.contains(['#', '.']));
    let named = named.map(|id| match id.strip_suffix(".new") {
        Some(owner) => format!("{owner}#initialize"),
        None => id.to_string(),
    });
    let ids: BTreeSet<String> =
        old.effective.keys().chain(new.effective.keys()).cloned().chain(named).collect();
    for id in &ids {
        let before = old.answering(id);
        let after = new.answering(id);
        let (before, after) = (before.as_ref(), after.as_ref());
        let Some(record) = after.or(before) else { continue };
        // A class Ruby defines is not the library's to add or remove.
        if !(before.is_some() && after.is_some())
            && matches!(record.kind.as_str(), "class" | "module")
            && core_id(id)
        {
            continue;
        }
        let was = before.is_some_and(|record| api.public(record, 0));
        let now = after.is_some_and(|record| api.public(record, 1));
        let mut fact =
            |kind: &str, was: Option<String>, now: Option<String>, detail: Option<String>| {
                facts.push(ApiFact {
                    kind: kind.to_string(),
                    symbol: id.clone(),
                    symbol_kind: match (record.kind.as_str(), record.singleton) {
                        ("method" | "singleton_method", true) => "singleton_method".to_string(),
                        ("method" | "singleton_method", false) => "method".to_string(),
                        (kind, _) => kind.to_string(),
                    },
                    file: record.file.clone(),
                    line: Some(record.line),
                    before: was,
                    after: now,
                    detail,
                });
            };
        let signature =
            |record: Option<&SymbolRecord>| record.map(|record| record.signature.clone());
        match (before, after) {
            (Some(prior), _) if was && !now => {
                // What a removed or hidden class held went with it.
                if api.holder_public(prior, 0) && !api.holder_public(prior, 1) {
                    continue;
                }
                let kind = if after.is_some() { "visibility_restricted" } else { "removed" };
                fact(kind, signature(before), signature(after), None);
            }
            (_, Some(current)) if now && !was => {
                if api.holder_public(current, 1) && !api.holder_public(current, 0) {
                    continue;
                }
                let kind = if before.is_some() { "visibility_loosened" } else { "added" };
                fact(kind, signature(before), signature(after), None);
            }
            (Some(prior), Some(current)) if was && now => {
                api_changes(api, state, id, prior, current, &mut fact);
            }
            _ => {}
        }
    }
}

/// Records one fact about the symbol at hand: its kind, what was, what is,
/// and a detail.
type AddFact<'a> = dyn FnMut(&str, Option<String>, Option<String>, Option<String>) + 'a;

fn api_changes(
    api: &Api<'_>,
    state: &State,
    id: &str,
    before: &SymbolRecord,
    after: &SymbolRecord,
    fact: &mut AddFact<'_>,
) {
    let [old, new] = api.worlds;
    // One side of the comparison is inherited.
    let moved = !(old.effective.contains_key(id) && new.effective.contains_key(id));
    if api.tagged(id, 1, "deprecated") && !api.tagged(id, 0, "deprecated") {
        fact("deprecated", None, None, None);
    }
    if !after.is_callable() {
        let was = old.scope_kind(id).unwrap_or(&before.kind);
        let now = new.scope_kind(id).unwrap_or(&after.kind);
        if was != now {
            return fact("kind_changed", Some(was.to_string()), Some(now.to_string()), None);
        }
    }
    if matches!(after.kind.as_str(), "class" | "module") {
        let lineage = |world: &World| -> Vec<String> {
            world.lineage(id).into_iter().filter(|ancestor| ancestor != id).collect()
        };
        let (was, now) = (lineage(old), lineage(new));
        let gone: Vec<&str> =
            was.iter().filter(|name| !now.contains(name)).map(String::as_str).collect();
        let come: Vec<&str> =
            now.iter().filter(|name| !was.contains(name)).map(String::as_str).collect();
        if !gone.is_empty() {
            fact(
                "ancestor_removed",
                Some(was.join(", ")),
                Some(now.join(", ")),
                Some(gone.join(", ")),
            );
        }
        if !come.is_empty() {
            fact(
                "ancestor_added",
                Some(was.join(", ")),
                Some(now.join(", ")),
                Some(come.join(", ")),
            );
        }
        if old.scope_body(id) != new.scope_body(id) {
            fact("load_time_changed", None, None, None);
        }
        let made = |role: usize| -> Vec<&str> {
            let mut snippets: Vec<&str> = state.scope_escapes[role]
                .get(id)
                .into_iter()
                .flatten()
                .map(|escape| escape.snippet.as_str())
                .collect();
            snippets.sort_unstable();
            snippets
        };
        if made(0) != made(1) {
            fact("dynamic_definition_changed", None, None, None);
        }
    } else if after.kind == "constant" {
        if before.body_fingerprint != after.body_fingerprint {
            fact("value_changed", None, None, None);
        }
    } else if before.signature != after.signature {
        let wider = match (&before.parameters, &after.parameters) {
            (Some(prior), Some(current)) => current.covers(prior),
            _ => None,
        };
        let kind = match wider {
            Some(true) => "signature_widened",
            Some(false) => "signature_narrowed",
            None => "signature_changed",
        };
        fact(kind, Some(before.signature.clone()), Some(after.signature.clone()), None);
    } else if before.parameters.as_ref().map(|parameters| &parameters.defaults)
        != after.parameters.as_ref().map(|parameters| &parameters.defaults)
    {
        fact(
            "default_changed",
            Some(before.signature.clone()),
            Some(after.signature.clone()),
            None,
        );
    } else if moved {
        if before.body_fingerprint != after.body_fingerprint {
            fact("body_changed", None, None, None);
        }
    } else if let Some(change) = state.changes.get(id) {
        fact(
            "body_changed",
            None,
            None,
            change.via.as_ref().map(|_| "through what it calls".to_string()),
        );
    }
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
        let before = &type_chains(before, &[&old]);
        let after = &type_chains(after, &[&new]);
        let consumer = &type_chains(consumer, &[&old, &new]);
        state = compare(before, after, &old, &new);
        note_load_time(before, after, consumer, &old, &new, &mut state);
        match_consumer_calls(consumer, &old, &new, &mut state);
        note_fallbacks(consumer, &old, &new, &mut state);
        check_consumer_escapes(consumer, &old, &new, &mut state);
        rule_out_untouched(before, after, consumer, &old, &new, &mut state);
    }
    state.fold_reach();
    state.fold_generated();
    for message in std::mem::take(&mut state.uncertainties) {
        if !uncertainties.contains(&message) {
            uncertainties.push(message);
        }
    }

    let affected_calls = state.affected;
    let breaking = affected_calls
        .iter()
        .any(|hit| hit.change.kind.is_breaking() && hit.matched_by != NAME_MATCH);
    let found = |unknown: bool| {
        if breaking {
            Verdict::Breaking
        } else if unknown {
            Verdict::Unknown
        } else if !affected_calls.is_empty() || !state.load_changes.is_empty() {
            Verdict::Behavioral
        } else {
            Verdict::Safe
        }
    };
    let strict_verdict = found(!uncertainties.is_empty());
    let verdict = found(!comparable);
    let loads = match state.load_changes.len() {
        0 => String::new(),
        count => format!("{count} load-time change(s), "),
    };
    let mut summary = format!(
        "{}: {} affected call site(s), {loads}{} uncertainty reason(s).",
        verdict.as_str(),
        affected_calls.len(),
        uncertainties.len()
    );
    if strict_verdict != verdict {
        summary.push_str(&format!(" {} unchecked.", uncertainties.len()));
    }
    let findings = findings(
        &affected_calls,
        &uncertainties,
        &state.checks,
        &state.load_changes,
        &state.ruled,
        comparable,
    );
    ImpactReport {
        verdict,
        strict_verdict,
        summary,
        coverage: if uncertainties.is_empty() { "complete_within_model" } else { "partial" }.into(),
        findings,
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

/// Type the receiver of a chained call, `client.auth_code.x` or `@client.x`,
/// when every world given agrees on the class it is an instance of: the
/// dependency's own calls in their version, the consumer's in both. Each link
/// is a call site of its own, so a link that changed is still reported.
fn type_chains(files: &[FileFacts], worlds: &[&World]) -> Vec<FileFacts> {
    let mut files = files.to_vec();
    for call in files.iter_mut().flat_map(|facts| &mut facts.calls) {
        if call.chain.is_none() || call.receiver_kind != ReceiverKind::Unknown {
            continue;
        }
        let mut types = worlds.iter().map(|world| world.chain_type(call));
        let Some(Some(found)) = types.next() else { continue };
        if types.any(|other| other.as_deref() != Some(found.as_str())) {
            continue;
        }
        call.receiver_kind = ReceiverKind::New;
        call.target = Some(format!("{found}#{}", call.name));
        call.receiver_path = Some(format!("::{found}"));
    }
    files
}

/// The report as one list, most urgent first; within a level, the finding
/// with the most call sites first.
fn findings(
    affected: &[AffectedCall],
    uncertainties: &[String],
    checks: &HashMap<String, &'static str>,
    load_changes: &[(String, &'static str)],
    ruled: &[(String, &'static str)],
    comparable: bool,
) -> Vec<Finding> {
    let mut found: Vec<Finding> = Vec::new();
    for hit in affected {
        let check = hit.change.kind.as_str();
        let site = Site { file: hit.call.file.clone(), line: hit.call.line };
        let likely = hit.matched_by == NAME_MATCH;
        let message = if likely {
            format!("{}: {check} (likely: matched by name only)", hit.change.symbol_id)
        } else {
            format!("{}: {check}", hit.change.symbol_id)
        };
        let known = found.iter_mut().find(|finding| finding.message == message);
        match known {
            Some(finding) => finding.sites.push(site),
            None => found.push(Finding {
                level: if hit.change.kind.is_breaking() && !likely {
                    Level::Breaks
                } else {
                    Level::Changed
                },
                check: check.into(),
                subject: Some(hit.change.symbol_id.clone()),
                message,
                sites: vec![site],
            }),
        }
    }
    for finding in &mut found {
        finding.sites.sort();
        finding.sites.dedup();
    }
    let mut failed: HashSet<&str> = HashSet::new();
    for message in uncertainties {
        let check = checks.get(message).copied().unwrap_or(NOT_COMPARABLE);
        failed.insert(check);
        found.push(Finding {
            level: Level::Unchecked,
            check: check.into(),
            subject: None,
            message: message.clone(),
            sites: Vec::new(),
        });
    }
    let plain = |level: Level, (message, check): &(String, &'static str)| Finding {
        level,
        check: (*check).into(),
        subject: None,
        message: message.clone(),
        sites: Vec::new(),
    };
    found.extend(load_changes.iter().map(|change| plain(Level::Changed, change)));
    failed.extend(load_changes.iter().map(|(_, check)| *check));
    if comparable {
        found.extend(ruled.iter().map(|change| plain(Level::RuledOut, change)));
        failed.extend(ruled.iter().map(|(_, check)| *check));
        for (check, message) in CHECKS.iter().filter(|(check, _)| !failed.contains(check)) {
            found.push(Finding {
                level: Level::RuledOut,
                check: (*check).into(),
                subject: None,
                message: (*message).into(),
                sites: Vec::new(),
            });
        }
    }
    found.sort_by_key(|finding| {
        (
            finding.level,
            std::cmp::Reverse(finding.sites.len()),
            finding.subject.clone().unwrap_or_default(),
        )
    });
    found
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
