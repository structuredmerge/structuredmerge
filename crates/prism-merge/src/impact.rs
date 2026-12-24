//! Ruby fact extraction for `ast_merge::impact`, built on Prism (the
//! `ruby-prism` crate), the parser Ruby itself ships.
//!
//! One pass over the tree records declared scopes with their ancestry,
//! declared symbols, call sites with what is statically known about their
//! receiver, and the constructs the static model cannot follow. It mirrors
//! `Prism::Merge::ImpactExtractor` in the Ruby implementation, node for node.

use crate::prism_tree::{children, kind, write_canonical};
use ast_merge::impact::{
    ArgType, AutoloadRecord, CallShape, CallSite, CallableSignature, ChainRoot, Dispatch,
    DynamicEscape, FileFacts, IvarRecord, MAIN_SCOPE, MixinRecord, PROTECTED_MARK, ReceiverChain,
    ReceiverKind, RequireRecord, ReturnRecord, ScopeRecord, SymbolRecord, TagRecord,
};
use ruby_prism::{CallNode, ConstantId, DefNode, IfNode, Node, ParametersNode};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap, HashSet};

const SEND_METHODS: &[&str] = &["send", "public_send", "__send__"];
const EVAL_METHODS: &[&str] = &["eval", "instance_eval", "class_eval", "module_eval"];
const LOOKUP_METHODS: &[&str] =
    &["const_get", "method", "public_method", "instance_method", "constantize", "safe_constantize"];
/// Fingerprint of a method removed with `undef`.
const UNDEFINED: &str = "undefined";
/// Marks a typed local that holds a class, where it otherwise holds an
/// instance of one.
const CLASS_LOCAL: &str = "class ";
const DESCRIBERS: &[&str] =
    &["describe", "context", "fdescribe", "fcontext", "xdescribe", "xcontext"];
const MIXIN_KINDS: &[&str] = &["include", "extend", "prepend"];
const MIXIN_HOOKS: &[&str] = &["included", "extended", "prepended"];
const BLOCK_EVALS: &[&str] = &["class_eval", "module_eval", "class_exec", "module_exec"];
const CONCERN: &str = "ActiveSupport::Concern";
/// Longest chain of calls followed to type a receiver.
const MAX_CHAIN: usize = 4;

/// The hook Ruby runs on a module when it is mixed in.
fn mixin_hook(kind: &str) -> &'static str {
    match kind {
        "include" => "included",
        "extend" => "extended",
        _ => "prepended",
    }
}
const IGNORED_CALLS: &[&str] = &["require", "require_relative"];
const PRIVATE_BY_DEFAULT: &[&str] =
    &["initialize", "initialize_copy", "method_missing", "respond_to_missing?"];
const ATTRIBUTE_MACROS: &[&str] = &["attr_reader", "attr_writer", "attr_accessor", "attr"];
/// Class-body calls the model follows; anything else is load-time code.
const DECLARATIONS: &[&str] = &[
    "public",
    "private",
    "protected",
    "private_class_method",
    "public_class_method",
    "module_function",
    "private_constant",
    "public_constant",
    "attr_reader",
    "attr_writer",
    "attr_accessor",
    "attr",
    "include",
    "extend",
    "prepend",
    "alias_method",
    "undef_method",
    "remove_method",
    "define_method",
    "define_singleton_method",
    "def_delegators",
    "def_instance_delegators",
    "def_delegator",
    "def_instance_delegator",
    "delegate",
    "require",
    "require_relative",
];

/// The core class of a literal.
fn literal_class(node: &Node<'_>) -> Option<&'static str> {
    Some(match node {
        Node::StringNode { .. } | Node::InterpolatedStringNode { .. } => "String",
        Node::SymbolNode { .. } | Node::InterpolatedSymbolNode { .. } => "Symbol",
        Node::IntegerNode { .. } => "Integer",
        Node::FloatNode { .. } => "Float",
        Node::RationalNode { .. } => "Rational",
        Node::ImaginaryNode { .. } => "Complex",
        Node::ArrayNode { .. } => "Array",
        Node::HashNode { .. } => "Hash",
        Node::RangeNode { .. } => "Range",
        Node::RegularExpressionNode { .. } | Node::InterpolatedRegularExpressionNode { .. } => {
            "Regexp"
        }
        Node::TrueNode { .. } => "TrueClass",
        Node::FalseNode { .. } => "FalseClass",
        Node::NilNode { .. } => "NilClass",
        Node::LambdaNode { .. } => "Proc",
        _ => return None,
    })
}

/// Whether a comment line is `# frozen_string_literal: true`.
fn frozen_string_comment(line: &str) -> bool {
    let line = line.to_ascii_lowercase();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    [
        "frozen_string_literal",
        "frozen-string-literal",
        "frozen_string-literal",
        "frozen-string_literal",
    ]
    .iter()
    .any(|key| {
        line.match_indices(key).any(|(at, _)| {
            if line[..at].chars().next_back().is_none_or(word) {
                return false;
            }
            let rest = line[at + key.len()..].trim_start();
            let Some(rest) = rest.strip_prefix(':') else { return false };
            rest.trim_start()
                .strip_prefix("true")
                .is_some_and(|tail| !tail.chars().next().is_some_and(word))
        })
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Visibility {
    Public,
    Protected,
    Private,
}

/// Private and protected both hide a method from outside callers, but only
/// protected lets another instance of the class call it.
fn mark(fingerprint: &str, visibility: Visibility) -> String {
    let plain = fingerprint.strip_suffix(PROTECTED_MARK).unwrap_or(fingerprint);
    if visibility == Visibility::Protected {
        format!("{plain}{PROTECTED_MARK}")
    } else {
        plain.to_string()
    }
}

/// Extract scopes, symbols, call sites and dynamic escapes from Ruby source.
/// `"#{__dir__}/lib/version.rb"` names a file beside this one, as
/// `require_relative` does. Returns the path after `__dir__/`.
fn anchored(node: &Node<'_>) -> Option<String> {
    let parts: Vec<Node<'_>> = node.as_interpolated_string_node()?.parts().iter().collect();
    let (first, rest) = parts.split_first().filter(|(_, rest)| !rest.is_empty())?;
    let body: Vec<Node<'_>> =
        first.as_embedded_statements_node()?.statements()?.body().iter().collect();
    let [only] = body.as_slice() else { return None };
    let dir = only.as_call_node()?;
    if dir.name().as_slice() != b"__dir__" || dir.receiver().is_some() || dir.arguments().is_some()
    {
        return None;
    }
    let mut path = String::new();
    for part in rest {
        path.push_str(&String::from_utf8_lossy(part.as_string_node()?.unescaped()));
    }
    path.strip_prefix('/').map(str::to_string)
}

/// The global variables a file reads and assigns, each list sorted.
fn globals(root: &Node<'_>) -> (Vec<String>, Vec<String>) {
    let (mut reads, mut writes) = (BTreeSet::new(), BTreeSet::new());
    let mut queue = vec![children(root)];
    while let Some(nodes) = queue.pop() {
        for node in nodes {
            let kind = kind(&node);
            if kind.starts_with("GlobalVariable") {
                // The node starts with the name: `$name`, `$-w` or `$!`.
                let source = text(&node);
                let mut end = source
                    .char_indices()
                    .skip(1)
                    .find(|(_, c)| !(c.is_alphanumeric() || *c == '_'))
                    .map_or(source.len(), |(at, _)| at);
                if end == 1 {
                    let lead = source.chars().nth(1);
                    end += lead.map_or(0, char::len_utf8);
                    if lead == Some('-') {
                        end += source[end..].chars().next().map_or(0, char::len_utf8);
                    }
                }
                let name = source[..end].to_string();
                if kind == "GlobalVariableReadNode" {
                    reads.insert(name)
                } else {
                    writes.insert(name)
                };
            }
            queue.push(children(&node));
        }
    }
    (reads.into_iter().collect(), writes.into_iter().collect())
}

pub fn extract_symbol_facts(source: &str, file: &str) -> FileFacts {
    crate::ensure_backend_registered();
    let mut facts =
        FileFacts { file: file.to_string(), language: "ruby".to_string(), ..Default::default() };
    let parsed = ruby_prism::parse(source.as_bytes());
    facts
        .parse_errors
        .extend(parsed.errors().map(|error| String::from_utf8_lossy(error.message()).into_owned()));
    if !facts.parse_errors.is_empty() {
        return facts;
    }
    let root = parsed.node();
    let Some(program) = root.as_program_node() else { return facts };

    let mut walker = Walker::new(source, file);
    // The magic comment only counts in the leading comment block.
    walker.frozen_strings = source
        .lines()
        .take_while(|line| line.trim().is_empty() || line.trim_start().starts_with('#'))
        .any(|line| frozen_string_comment(line.trim_start()));
    let mut ctx = Ctx::default();
    walker.visit(&root, &mut ctx);
    (facts.global_reads, facts.global_writes) = globals(&root);
    let residue = walker.residue(Some(program.statements().as_node()));
    let first = residue.iter().find_map(|item| match item {
        Residue::Statement(node) => Some(Walker::line(node)),
        Residue::Mark(_) => None,
    });
    if let Some(line) = first {
        walker.scopes.push(ScopeRecord {
            id: MAIN_SCOPE.to_string(),
            kind: "module".to_string(),
            file: file.to_string(),
            line,
            body_fingerprint: walker.residue_fingerprint(&residue),
            ..ScopeRecord::default()
        });
    }
    let hidden = std::mem::take(&mut walker.hidden);
    walker.finish(&mut facts);
    facts.tags = tags(&parsed, source, &facts, hidden);
    facts
}

fn word_ends(text: &str, at: usize) -> bool {
    !text[at..].starts_with(|next: char| next.is_ascii_alphanumeric() || next == '_')
}

fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| word_ends(text, at + word.len()))
}

/// `@api private`, `@private` or `:nodoc:`.
fn says_private(text: &str) -> bool {
    text.contains(":nodoc:")
        || has_word(text, "@private")
        || text.match_indices("@api").any(|(at, _)| {
            let rest = &text[at + 4..];
            let word = rest.trim_start();
            word.len() < rest.len() && word.starts_with("private") && word_ends(word, 7)
        })
}

/// What the comments say about each declaration: the comment lines right
/// above it, and a comment after it on its own line.
fn tags(
    parsed: &ruby_prism::ParseResult<'_>,
    source: &str,
    facts: &FileFacts,
    hidden: Vec<String>,
) -> Vec<TagRecord> {
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let mut text: HashMap<usize, String> = HashMap::new();
    let mut above: HashSet<usize> = HashSet::new();
    for comment in parsed.comments() {
        let location = comment.location();
        let line = usize::try_from(location.start_line()).unwrap_or_default();
        if location.end_line() != location.start_line() {
            continue;
        }
        text.insert(line, String::from_utf8_lossy(comment.text()).into_owned());
        if lines.get(line.wrapping_sub(1)).is_some_and(|code| code.trim_start().starts_with('#')) {
            above.insert(line);
        }
    }
    let mut declared: Vec<(&str, usize)> = facts
        .symbols
        .iter()
        .map(|record| (record.id.as_str(), record.line))
        .chain(facts.scopes.iter().map(|scope| (scope.id.as_str(), scope.line)))
        .collect();
    declared.sort_unstable();
    declared.dedup();
    let mut found: Vec<TagRecord> =
        hidden.into_iter().map(|id| TagRecord { id, tag: "private".to_string() }).collect();
    for (id, line) in declared {
        let mut said: Vec<&str> = text.get(&line).map(String::as_str).into_iter().collect();
        let mut cursor = line.wrapping_sub(1);
        while above.contains(&cursor) {
            said.extend(text.get(&cursor).map(String::as_str));
            cursor = cursor.wrapping_sub(1);
        }
        let said = said.join("\n");
        if says_private(&said) {
            found.push(TagRecord { id: id.to_string(), tag: "private".to_string() });
        }
        if has_word(&said, "@deprecated") {
            found.push(TagRecord { id: id.to_string(), tag: "deprecated".to_string() });
        }
    }
    found.sort();
    found.dedup();
    found
}

/// Load-time code of a body: a statement, or a marker for the shape of the
/// conditional around it.
enum Residue<'pr> {
    Statement(Node<'pr>),
    Mark(String),
}

/// Mixins declared in one class body: include, extend, prepend.
#[derive(Default)]
struct Mixins {
    include: Vec<String>,
    extend: Vec<String>,
    prepend: Vec<String>,
}

/// Per class-body mutable state.
struct BodyState {
    visibility: Visibility,
    module_function: bool,
    mixins: usize,
}

/// Where the walk currently is. `scope` is the enclosing class or module id,
/// `owner` the enclosing method id. `locals` maps a local to the constant it
/// was constructed from, when that is known.
#[derive(Clone, Default)]
struct Ctx {
    nesting: Vec<String>,
    scope: Option<String>,
    singleton: bool,
    owner: Option<String>,
    owner_name: Option<String>,
    self_singleton: bool,
    in_block: bool,
    locals: HashMap<String, String>,
    /// The class the enclosing RSpec example group describes.
    described: Option<String>,
    state: usize,
    /// Id of the constant whose value is being computed.
    constant: Option<String>,
    /// Inside `initialize`: its positional parameters, by position, that the
    /// body never assigns.
    params: Option<HashMap<String, usize>>,
}

type IvarKey = (Option<String>, bool, String);

/// What is statically known about a receiver. `ivar` names the instance
/// variable it is, which is typed once the whole file has been read.
struct Receiver {
    kind: ReceiverKind,
    path: Option<String>,
    ivar: Option<String>,
}

impl Receiver {
    fn of(kind: ReceiverKind, path: Option<String>) -> Self {
        Self { kind, path, ivar: None }
    }
}

fn name_of(id: &ConstantId<'_>) -> String {
    String::from_utf8_lossy(id.as_slice()).into_owned()
}

fn text(node: &Node<'_>) -> String {
    String::from_utf8_lossy(node.location().as_slice()).trim().to_string()
}

/// The statements of a body: those of a statement list, or the body itself.
fn statements<'pr>(body: Option<Node<'pr>>) -> Vec<Node<'pr>> {
    match body {
        None => vec![],
        Some(node) => match node.as_statements_node() {
            Some(list) => list.body().iter().collect(),
            None => vec![node],
        },
    }
}

/// The single expression inside `(expr)`.
fn parenthesized<'pr>(node: &Node<'pr>) -> Option<Node<'pr>> {
    let body = node.as_parentheses_node()?.body()?.as_statements_node()?.body();
    if body.iter().count() == 1 { body.first() } else { None }
}

/// A constant path made only of constants (`A`, `A::B`, `::A`).
fn is_constant(node: &Node<'_>) -> bool {
    if node.as_constant_read_node().is_some() {
        return true;
    }
    node.as_constant_path_node()
        .is_some_and(|path| path.parent().is_none_or(|parent| is_constant(&parent)))
}

/// `Const` in `Const.new(...)`.
fn constructed_constant(node: &Node<'_>) -> Option<String> {
    let call = node.as_call_node()?;
    let receiver = call.receiver()?;
    (call.name().as_slice() == b"new" && is_constant(&receiver)).then(|| text(&receiver))
}

fn arguments<'pr>(call: &CallNode<'pr>) -> Vec<Node<'pr>> {
    call.arguments().map(|list| list.arguments().iter().collect()).unwrap_or_default()
}

/// The text of a symbol or plain string literal.
fn literal(node: &Node<'_>) -> Option<String> {
    let bytes = match node {
        Node::SymbolNode { .. } => node.as_symbol_node()?.unescaped().to_vec(),
        Node::StringNode { .. } => node.as_string_node()?.unescaped().to_vec(),
        _ => return None,
    };
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn literals(args: &[Node<'_>]) -> Vec<String> {
    args.iter().filter_map(literal).collect()
}

fn shape(args: &[Node<'_>]) -> Option<CallShape> {
    if args
        .iter()
        .any(|arg| matches!(arg, Node::SplatNode { .. } | Node::ForwardingArgumentsNode { .. }))
    {
        return None;
    }
    let mut shape = CallShape { positional: args.len(), keywords: vec![] };
    if let Some(keywords) = args.last().and_then(Node::as_keyword_hash_node) {
        shape.positional -= 1;
        for pair in &keywords.elements() {
            shape.keywords.push(literal(&pair.as_assoc_node()?.key()).filter(|_| {
                pair.as_assoc_node().is_some_and(|pair| pair.key().as_symbol_node().is_some())
            })?);
        }
    }
    Some(shape)
}

/// A splat that binds a name instead of expanding a value.
fn is_target(node: &Node<'_>) -> bool {
    kind(node).ends_with("TargetNode")
}

/// Names of the locals and bare calls a piece of code mentions.
fn mentioned_names(node: &Node<'_>, names: &mut HashSet<String>) {
    let name = match node {
        Node::CallNode { .. } => node.as_call_node().map(|n| name_of(&n.name())),
        Node::LocalVariableReadNode { .. } => {
            node.as_local_variable_read_node().map(|n| name_of(&n.name()))
        }
        Node::LocalVariableWriteNode { .. }
        | Node::LocalVariableOrWriteNode { .. }
        | Node::LocalVariableAndWriteNode { .. }
        | Node::LocalVariableOperatorWriteNode { .. }
        | Node::LocalVariableTargetNode { .. } => assigned_local(node),
        _ => None,
    };
    names.extend(name);
    for child in children(node) {
        mentioned_names(&child, names);
    }
}

/// The local a node assigns.
fn assigned_local(node: &Node<'_>) -> Option<String> {
    Some(match node {
        Node::LocalVariableWriteNode { .. } => {
            name_of(&node.as_local_variable_write_node()?.name())
        }
        Node::LocalVariableOrWriteNode { .. } => {
            name_of(&node.as_local_variable_or_write_node()?.name())
        }
        Node::LocalVariableAndWriteNode { .. } => {
            name_of(&node.as_local_variable_and_write_node()?.name())
        }
        Node::LocalVariableOperatorWriteNode { .. } => {
            name_of(&node.as_local_variable_operator_write_node()?.name())
        }
        Node::LocalVariableTargetNode { .. } => {
            name_of(&node.as_local_variable_target_node()?.name())
        }
        _ => return None,
    })
}

fn assigned_locals(node: &Node<'_>, names: &mut Vec<String>) {
    names.extend(assigned_local(node));
    for child in children(node) {
        assigned_locals(&child, names);
    }
}

/// Names bound by a parameter list.
fn parameter_names(node: &Node<'_>, names: &mut Vec<String>) {
    let name = match node {
        Node::RequiredParameterNode { .. } => node.as_required_parameter_node().map(|n| n.name()),
        Node::OptionalParameterNode { .. } => node.as_optional_parameter_node().map(|n| n.name()),
        Node::RestParameterNode { .. } => node.as_rest_parameter_node().and_then(|n| n.name()),
        Node::RequiredKeywordParameterNode { .. } => {
            node.as_required_keyword_parameter_node().map(|n| n.name())
        }
        Node::OptionalKeywordParameterNode { .. } => {
            node.as_optional_keyword_parameter_node().map(|n| n.name())
        }
        Node::KeywordRestParameterNode { .. } => {
            node.as_keyword_rest_parameter_node().and_then(|n| n.name())
        }
        Node::BlockParameterNode { .. } => node.as_block_parameter_node().and_then(|n| n.name()),
        Node::BlockLocalVariableNode { .. } => {
            node.as_block_local_variable_node().map(|n| n.name())
        }
        _ => None,
    };
    names.extend(name.map(|name| name_of(&name)));
    for child in children(node) {
        // A default value binds nothing.
        if !matches!(
            node,
            Node::OptionalParameterNode { .. } | Node::OptionalKeywordParameterNode { .. }
        ) {
            parameter_names(&child, names);
        }
    }
}

/// The parameter list of a block or lambda.
fn block_parameters<'pr>(parameters: Option<Node<'pr>>) -> Option<ParametersNode<'pr>> {
    parameters?.as_block_parameters_node()?.parameters()
}

/// The parameters and body of a block or lambda.
fn block_parts<'pr>(node: &Node<'pr>) -> Option<(Option<Node<'pr>>, Option<Node<'pr>>)> {
    if let Some(block) = node.as_block_node() {
        return Some((block.parameters(), block.body()));
    }
    node.as_lambda_node().map(|lambda| (lambda.parameters(), lambda.body()))
}

fn returns_early(node: &Node<'_>) -> bool {
    match node {
        Node::ReturnNode { .. } => true,
        Node::DefNode { .. } => false,
        _ => children(node).iter().any(returns_early),
    }
}

/// Every call in `node`, outside nested definitions.
fn collect_calls<'pr>(node: &Node<'pr>, calls: &mut Vec<CallNode<'pr>>) {
    if matches!(node, Node::DefNode { .. } | Node::ClassNode { .. } | Node::ModuleNode { .. }) {
        return;
    }
    calls.extend(node.as_call_node());
    for child in children(node) {
        collect_calls(&child, calls);
    }
}

/// Whether the magic comment freezes a string in this code. Interpolated
/// strings stay mutable.
fn frozen_literal(node: &Node<'_>) -> bool {
    match node {
        Node::StringNode { .. } => true,
        Node::InterpolatedStringNode { .. } => {
            let parts: Vec<_> = node
                .as_interpolated_string_node()
                .map(|string| string.parts().iter().collect())
                .unwrap_or_default();
            let plain = |part: &Node<'_>| part.as_string_node().is_some();
            parts.iter().all(plain) || parts.iter().any(|part| !plain(part) && frozen_literal(part))
        }
        _ => children(node).iter().any(frozen_literal),
    }
}

struct Walker<'s> {
    /// Address of the first byte of the source, to turn a slice into an offset.
    base: usize,
    file: &'s str,
    symbols: Vec<SymbolRecord>,
    scopes: Vec<ScopeRecord>,
    calls: Vec<CallSite>,
    escapes: Vec<DynamicEscape>,
    /// For each escape, the index of the call it was raised for.
    escape_calls: Vec<Option<usize>>,
    /// Calls that belong to an escape (by index) without being call sites.
    escape_sites: HashMap<usize, CallSite>,
    frozen_strings: bool,
    /// How many anonymous classes and modules each scope has built so far.
    built: HashMap<Option<String>, usize>,
    /// Calls whose receiver is an instance variable, settled in `finish`.
    ivar_calls: Vec<(usize, IvarKey)>,
    ivars: HashMap<IvarKey, BTreeSet<Option<String>>>,
    states: Vec<BodyState>,
    mixins: Vec<Mixins>,
    /// Mixins applied outside the body of the scope that receives them.
    late_mixins: Vec<MixinRecord>,
    /// Methods that end in a construction, with the instance variable that
    /// memoizes it.
    returns: Vec<(ReturnRecord, Option<IvarKey>)>,
    ivar_writes: Vec<IvarRecord>,
    requires: Vec<RequireRecord>,
    autoloads: Vec<AutoloadRecord>,
    dynamic_loads: Vec<String>,
    /// Classes and modules a `private_constant` hides.
    hidden: Vec<String>,
}

impl<'s> Walker<'s> {
    fn new(source: &'s str, file: &'s str) -> Self {
        Self {
            built: HashMap::new(),
            base: source.as_ptr() as usize,
            file,
            symbols: Vec::new(),
            scopes: Vec::new(),
            calls: Vec::new(),
            escapes: Vec::new(),
            escape_calls: Vec::new(),
            escape_sites: HashMap::new(),
            frozen_strings: false,
            ivar_calls: Vec::new(),
            ivars: HashMap::new(),
            states: vec![BodyState {
                visibility: Visibility::Public,
                module_function: false,
                mixins: 0,
            }],
            mixins: vec![Mixins::default()],
            late_mixins: Vec::new(),
            returns: Vec::new(),
            ivar_writes: Vec::new(),
            requires: Vec::new(),
            autoloads: Vec::new(),
            dynamic_loads: Vec::new(),
            hidden: Vec::new(),
        }
    }

    /// An instance variable only ever assigned `Const.new` is typed as that constant.
    fn finish(mut self, facts: &mut FileFacts) {
        // A later definition replaces an `undef` marker.
        let undefined = |symbol: &SymbolRecord| symbol.body_fingerprint == UNDEFINED;
        let defined: HashSet<String> =
            self.symbols.iter().filter(|s| !undefined(s)).map(|s| s.id.clone()).collect();
        self.symbols.retain(|symbol| !undefined(symbol) || !defined.contains(&symbol.id));
        for (at, key) in std::mem::take(&mut self.ivar_calls) {
            let types = self.ivars.get(&key);
            let path = types
                .filter(|types| types.len() == 1)
                .and_then(|types| types.iter().next().cloned().flatten());
            let call = &mut self.calls[at];
            if let Some(path) = path {
                call.receiver_kind = ReceiverKind::New;
                call.target = Some(format!("{}#{}", path.trim_start_matches("::"), call.name));
                call.receiver_path = Some(path);
            }
        }
        for (index, (escape, at)) in self.escapes.iter_mut().zip(&self.escape_calls).enumerate() {
            escape.call =
                at.map(|at| self.calls[at].clone()).or_else(|| self.escape_sites.remove(&index));
        }
        facts.symbols = self.symbols;
        facts.scopes = self.scopes;
        facts.mixins = self.late_mixins;
        // A memoized return holds only when nothing else is assigned to the variable.
        facts.returns = std::mem::take(&mut self.returns)
            .into_iter()
            .filter(|(record, ivar)| {
                ivar.as_ref().is_none_or(|key| {
                    self.ivars.get(key).is_some_and(|types| {
                        types.len() == 1 && types.contains(&Some(record.path.clone()))
                    })
                })
            })
            .map(|(record, _)| record)
            .collect();
        facts.ivars = self.ivar_writes;
        facts.requires = self.requires;
        facts.autoloads = self.autoloads;
        for load in self.dynamic_loads {
            if !facts.dynamic_loads.contains(&load) {
                facts.dynamic_loads.push(load);
            }
        }
        facts.calls = self.calls;
        facts.dynamic_escapes = self.escapes;
    }

    fn line(node: &Node<'_>) -> usize {
        usize::try_from(node.location().start_line()).unwrap_or_default()
    }

    fn offset(&self, node: &Node<'_>) -> usize {
        (node.location().as_slice().as_ptr() as usize).saturating_sub(self.base)
    }

    fn visit_children(&mut self, node: &Node<'_>, ctx: &mut Ctx) {
        for child in children(node) {
            self.visit(&child, ctx);
        }
    }

    fn visit_optional(&mut self, node: Option<Node<'_>>, ctx: &mut Ctx) {
        if let Some(node) = node {
            self.visit(&node, ctx);
        }
    }

    fn unknown_call(&mut self, node: &Node<'_>, name: &str, ctx: &Ctx) {
        let shape = CallShape { positional: 1, keywords: vec![] };
        self.typed_call(node, name, ReceiverKind::Unknown, None, Some(shape), ctx);
    }

    fn visit(&mut self, node: &Node<'_>, ctx: &mut Ctx) {
        match node {
            Node::ClassNode { .. } => {
                if let Some(class) = node.as_class_node() {
                    let (path, body) = (class.constant_path(), class.body());
                    self.visit_scope(node, &path, class.superclass(), body, "class", ctx);
                }
            }
            Node::ModuleNode { .. } => {
                if let Some(module) = node.as_module_node() {
                    let (path, body) = (module.constant_path(), module.body());
                    self.visit_scope(node, &path, None, body, "module", ctx);
                }
            }
            Node::SingletonClassNode { .. } => self.visit_singleton_class(node, ctx),
            Node::DefNode { .. } => {
                if let Some(def) = node.as_def_node() {
                    self.visit_def(&def, ctx, None);
                }
            }
            Node::CallNode { .. } => {
                if let Some(call) = node.as_call_node() {
                    self.visit_call(&call, ctx);
                }
            }
            Node::AliasMethodNode { .. } => {
                let Some(alias) = node.as_alias_method_node() else { return };
                let symbol = |name: Node<'_>| name.as_symbol_node().and_then(|_| literal(&name));
                if let (Some(new_name), Some(old_name), true, true) = (
                    symbol(alias.new_name()),
                    symbol(alias.old_name()),
                    ctx.scope.is_some(),
                    ctx.owner.is_none(),
                ) {
                    self.add_alias(node, &new_name, &old_name, ctx);
                }
            }
            Node::UndefNode { .. } => {
                let Some(undef) = node.as_undef_node() else { return };
                if ctx.scope.is_some() && ctx.owner.is_none() {
                    for name in &undef.names() {
                        if let Some(name) = name.as_symbol_node().and_then(|_| literal(&name)) {
                            self.undefine(node, &name, true, ctx);
                        }
                    }
                }
            }
            Node::ConstantWriteNode { .. } => {
                if let Some(write) = node.as_constant_write_node() {
                    self.visit_constant_write(node, &name_of(&write.name()), &write.value(), ctx);
                }
            }
            Node::ConstantOrWriteNode { .. } => {
                if let Some(write) = node.as_constant_or_write_node() {
                    self.visit_constant_write(node, &name_of(&write.name()), &write.value(), ctx);
                }
            }
            Node::ConstantPathWriteNode { .. } => {
                if let Some(write) = node.as_constant_path_write_node() {
                    let target = text(&write.target().as_node());
                    self.visit_constant_write(node, &target, &write.value(), ctx);
                }
            }
            Node::ConstantReadNode { .. } | Node::ConstantPathNode { .. } => {
                self.visit_constant(node, ctx);
            }
            Node::SuperNode { .. } => {
                let args: Vec<Node<'_>> = node
                    .as_super_node()
                    .and_then(|call| call.arguments())
                    .map(|list| list.arguments().iter().collect())
                    .unwrap_or_default();
                self.record_super(node, shape(&args), ctx);
                self.visit_children(node, ctx);
            }
            Node::ForwardingSuperNode { .. } => {
                self.record_super(node, None, ctx);
                self.visit_children(node, ctx);
            }
            Node::LocalVariableWriteNode { .. } => {
                if let Some(write) = node.as_local_variable_write_node() {
                    self.visit_local_write(&name_of(&write.name()), &write.value(), ctx);
                }
            }
            Node::LocalVariableOrWriteNode { .. } => {
                if let Some(write) = node.as_local_variable_or_write_node() {
                    self.visit_local_write(&name_of(&write.name()), &write.value(), ctx);
                }
            }
            Node::LocalVariableOperatorWriteNode { .. } => {
                let Some(write) = node.as_local_variable_operator_write_node() else { return };
                let name = name_of(&write.name());
                // `x += 1` calls `+` on the current value.
                let (kind, path) = match Self::local_type(&name, ctx) {
                    Some((kind, path)) => (kind, Some(path)),
                    None => (ReceiverKind::Unknown, None),
                };
                let shape = CallShape { positional: 1, keywords: vec![] };
                let operator = name_of(&write.binary_operator());
                self.typed_call(node, &operator, kind, path, Some(shape), ctx);
                self.visit_children(node, ctx);
                ctx.locals.remove(&name);
            }
            Node::LocalVariableAndWriteNode { .. } | Node::LocalVariableTargetNode { .. } => {
                self.visit_children(node, ctx);
                if let Some(name) = assigned_local(node) {
                    ctx.locals.remove(&name);
                }
            }
            Node::InstanceVariableWriteNode { .. } => {
                if let Some(write) = node.as_instance_variable_write_node() {
                    self.visit_ivar_write(&name_of(&write.name()), Some(&write.value()), ctx);
                    self.visit_children(node, ctx);
                }
            }
            Node::InstanceVariableOrWriteNode { .. } => {
                if let Some(write) = node.as_instance_variable_or_write_node() {
                    self.visit_ivar_write(&name_of(&write.name()), Some(&write.value()), ctx);
                    self.visit_children(node, ctx);
                }
            }
            Node::InstanceVariableOperatorWriteNode { .. } => {
                if let Some(write) = node.as_instance_variable_operator_write_node() {
                    self.unknown_call(node, &name_of(&write.binary_operator()), ctx);
                    self.visit_ivar_write(&name_of(&write.name()), None, ctx);
                    self.visit_children(node, ctx);
                }
            }
            Node::InstanceVariableAndWriteNode { .. } => {
                if let Some(write) = node.as_instance_variable_and_write_node() {
                    self.visit_ivar_write(&name_of(&write.name()), None, ctx);
                    self.visit_children(node, ctx);
                }
            }
            Node::InstanceVariableTargetNode { .. } => {
                if let Some(write) = node.as_instance_variable_target_node() {
                    self.visit_ivar_write(&name_of(&write.name()), None, ctx);
                }
            }
            Node::ClassVariableOperatorWriteNode { .. } => {
                if let Some(write) = node.as_class_variable_operator_write_node() {
                    self.unknown_call(node, &name_of(&write.binary_operator()), ctx);
                    self.visit_children(node, ctx);
                }
            }
            Node::GlobalVariableOperatorWriteNode { .. } => {
                if let Some(write) = node.as_global_variable_operator_write_node() {
                    self.unknown_call(node, &name_of(&write.binary_operator()), ctx);
                    self.visit_children(node, ctx);
                }
            }
            Node::ConstantOperatorWriteNode { .. } => {
                if let Some(write) = node.as_constant_operator_write_node() {
                    self.unknown_call(node, &name_of(&write.binary_operator()), ctx);
                    self.visit_children(node, ctx);
                }
            }
            Node::ConstantPathOperatorWriteNode { .. } => {
                if let Some(write) = node.as_constant_path_operator_write_node() {
                    self.unknown_call(node, &name_of(&write.binary_operator()), ctx);
                    self.visit_children(node, ctx);
                }
            }
            // The calls Ruby makes on its own: string interpolation calls
            // `to_s`, `for` calls `each`, `when` calls `===`.
            Node::InterpolatedStringNode { .. }
            | Node::InterpolatedSymbolNode { .. }
            | Node::InterpolatedRegularExpressionNode { .. }
            | Node::InterpolatedXStringNode { .. } => {
                for part in children(node) {
                    let value = part
                        .as_embedded_statements_node()
                        .and_then(|part| part.statements())
                        .and_then(|list| list.body().last());
                    if let Some(value) = value {
                        self.implicit_call(&value, "to_s", 0, ctx);
                    }
                }
                self.visit_children(node, ctx);
            }
            Node::BlockArgumentNode { .. } => {
                let value = node.as_block_argument_node().and_then(|arg| arg.expression());
                if let Some(value) = value {
                    match value.as_symbol_node().and_then(|_| literal(&value)) {
                        // `&:name` calls `name` on whatever the block receives.
                        Some(name) => {
                            self.typed_call(node, &name, ReceiverKind::Unknown, None, None, ctx);
                        }
                        None => self.implicit_call(&value, "to_proc", 0, ctx),
                    }
                }
                self.visit_children(node, ctx);
            }
            Node::SplatNode { .. } => {
                let value = node.as_splat_node().and_then(|splat| splat.expression());
                if let Some(value) = value.filter(|value| !is_target(value)) {
                    self.implicit_call(&value, "to_a", 0, ctx);
                }
                self.visit_children(node, ctx);
            }
            Node::AssocSplatNode { .. } => {
                let value = node.as_assoc_splat_node().and_then(|splat| splat.value());
                if let Some(value) = value.filter(|value| !is_target(value)) {
                    self.implicit_call(&value, "to_hash", 0, ctx);
                }
                self.visit_children(node, ctx);
            }
            Node::ForNode { .. } => {
                if let Some(each) = node.as_for_node() {
                    self.implicit_call(&each.collection(), "each", 0, ctx);
                }
                self.visit_children(node, ctx);
            }
            Node::WhenNode { .. } => {
                if let Some(when) = node.as_when_node() {
                    for condition in &when.conditions() {
                        // A constant condition is already a constant reference.
                        if condition.as_splat_node().is_none() && !is_constant(&condition) {
                            self.implicit_call(&condition, "===", 1, ctx);
                        }
                    }
                }
                self.visit_children(node, ctx);
            }
            Node::CaseMatchNode { .. } => {
                if let Some(value) = node.as_case_match_node().and_then(|case| case.predicate()) {
                    self.implicit_call(&value, "deconstruct", 0, ctx);
                    self.implicit_call(&value, "deconstruct_keys", 1, ctx);
                }
                self.visit_children(node, ctx);
            }
            Node::MultiWriteNode { .. } => {
                if let Some(value) = node.as_multi_write_node().map(|write| write.value())
                    && value.as_array_node().is_none()
                {
                    self.implicit_call(&value, "to_ary", 0, ctx);
                }
                self.visit_children(node, ctx);
            }
            Node::BlockNode { .. } | Node::LambdaNode { .. } => self.visit_block(node, ctx),
            // `x.y += 1` and `x[k] ||= v` call both the reader and the writer.
            Node::CallOperatorWriteNode { .. } => {
                if let Some(write) = node.as_call_operator_write_node() {
                    let names = (name_of(&write.read_name()), name_of(&write.write_name()));
                    self.visit_compound_write(node, write.receiver(), &names, 0, ctx);
                    self.unknown_call(node, &name_of(&write.binary_operator()), ctx);
                }
            }
            Node::CallOrWriteNode { .. } => {
                if let Some(write) = node.as_call_or_write_node() {
                    let names = (name_of(&write.read_name()), name_of(&write.write_name()));
                    self.visit_compound_write(node, write.receiver(), &names, 0, ctx);
                }
            }
            Node::CallAndWriteNode { .. } => {
                if let Some(write) = node.as_call_and_write_node() {
                    let names = (name_of(&write.read_name()), name_of(&write.write_name()));
                    self.visit_compound_write(node, write.receiver(), &names, 0, ctx);
                }
            }
            Node::IndexOperatorWriteNode { .. } => {
                if let Some(write) = node.as_index_operator_write_node() {
                    let keys = write.arguments().map_or(0, |list| list.arguments().iter().count());
                    let names = ("[]".to_string(), "[]=".to_string());
                    self.visit_compound_write(node, write.receiver(), &names, keys, ctx);
                    self.unknown_call(node, &name_of(&write.binary_operator()), ctx);
                }
            }
            Node::IndexOrWriteNode { .. } => {
                if let Some(write) = node.as_index_or_write_node() {
                    let keys = write.arguments().map_or(0, |list| list.arguments().iter().count());
                    let names = ("[]".to_string(), "[]=".to_string());
                    self.visit_compound_write(node, write.receiver(), &names, keys, ctx);
                }
            }
            Node::IndexAndWriteNode { .. } => {
                if let Some(write) = node.as_index_and_write_node() {
                    let keys = write.arguments().map_or(0, |list| list.arguments().iter().count());
                    let names = ("[]".to_string(), "[]=".to_string());
                    self.visit_compound_write(node, write.receiver(), &names, keys, ctx);
                }
            }
            _ => self.visit_children(node, ctx),
        }
    }

    fn visit_compound_write(
        &mut self,
        node: &Node<'_>,
        receiver: Option<Node<'_>>,
        (reader, writer): &(String, String),
        positional: usize,
        ctx: &mut Ctx,
    ) {
        let shape = |positional| Some(CallShape { positional, keywords: vec![] });
        self.record_plain_call(node, reader, receiver.as_ref(), shape(positional), ctx);
        self.record_plain_call(node, writer, receiver.as_ref(), shape(positional + 1), ctx);
        let constant_receiver = receiver.as_ref().is_some_and(is_constant);
        for (at, child) in children(node).into_iter().enumerate() {
            // The receiver is the first child when there is one.
            if !(at == 0 && constant_receiver) {
                self.visit(&child, ctx);
            }
        }
    }

    fn visit_local_write(&mut self, name: &str, value: &Node<'_>, ctx: &mut Ctx) {
        if ctx.owner.is_none()
            && Self::scope_builder(value).is_some()
            && let Some(call) = value.as_call_node()
            && call.block().is_some_and(|block| block.as_block_node().is_some())
        {
            // The local holds the class or module the block is the body of.
            let id = self.built_scope(&call, None, ctx);
            ctx.locals.insert(name.to_string(), format!("{CLASS_LOCAL}::{id}"));
            return;
        }
        self.visit(value, ctx);
        match Self::local_value(value, ctx) {
            Some(path) => ctx.locals.insert(name.to_string(), path),
            None => ctx.locals.remove(name),
        };
    }

    /// What a local assigned `value` holds: the path of the class it is an
    /// instance of, or `CLASS_LOCAL` and the path of the class it is.
    fn local_value(value: &Node<'_>, ctx: &Ctx) -> Option<String> {
        if let Some(kind) = Self::scope_builder(value) {
            // A class built without a body answers as its parent does.
            let parent = value.as_call_node().and_then(|call| arguments(&call).into_iter().next());
            return parent
                .filter(|parent| kind == "class" && is_constant(parent))
                .map(|parent| format!("{CLASS_LOCAL}{}", text(&parent)));
        }
        match Self::class_path(value, ctx) {
            Some(path) => Some(format!("{CLASS_LOCAL}{path}")),
            None => Self::instance_path(value, ctx),
        }
    }

    /// The receiver kind and path a typed local stands for.
    fn local_type(name: &str, ctx: &Ctx) -> Option<(ReceiverKind, String)> {
        let held = ctx.locals.get(name)?;
        Some(match held.strip_prefix(CLASS_LOCAL) {
            Some(path) => (ReceiverKind::Const, path.to_string()),
            None => (ReceiverKind::New, held.clone()),
        })
    }

    /// The path of the class or module `node` evaluates to, when known: a
    /// constant, RSpec's `described_class`, or a local holding a class.
    fn class_path(node: &Node<'_>, ctx: &Ctx) -> Option<String> {
        if let Some(read) = node.as_local_variable_read_node() {
            return match Self::local_type(&name_of(&read.name()), ctx)? {
                (ReceiverKind::Const, path) => Some(path),
                _ => None,
            };
        }
        if let Some(call) = node.as_call_node() {
            let bare = call.receiver().is_none() && call.arguments().is_none();
            return ctx
                .described
                .clone()
                .filter(|_| bare && call.name().as_slice() == b"described_class");
        }
        is_constant(node).then(|| text(node))
    }

    /// The path of the class `node` builds an instance of: `<class>.new`.
    fn instance_path(node: &Node<'_>, ctx: &Ctx) -> Option<String> {
        let call = node.as_call_node()?;
        let receiver = call.receiver()?;
        (call.name().as_slice() == b"new").then(|| Self::class_path(&receiver, ctx)).flatten()
    }

    /// RSpec example groups that describe a class: `described_class` is the
    /// argument of the innermost one given a constant.
    fn described(call: &CallNode<'_>) -> Option<String> {
        let name = name_of(&call.name());
        if !DESCRIBERS.contains(&name.as_str())
            || !call.block().is_some_and(|b| b.as_block_node().is_some())
        {
            return None;
        }
        if let Some(receiver) = call.receiver()
            && text(&receiver).trim_start_matches("::") != "RSpec"
        {
            return None;
        }
        arguments(call).into_iter().next().filter(is_constant).map(|subject| text(&subject))
    }

    /// `value` is what a plain or `||=` assignment assigns.
    fn visit_ivar_write(&mut self, name: &str, value: Option<&Node<'_>>, ctx: &Ctx) {
        let typed = value.and_then(constructed_constant);
        self.note_ivar(name, value, typed.clone(), ctx);
        let key = (ctx.scope.clone(), ctx.self_singleton, name.to_string());
        self.ivars.entry(key).or_default().insert(typed);
    }

    fn visit_block(&mut self, node: &Node<'_>, ctx: &mut Ctx) {
        let mut inner = ctx.clone();
        inner.in_block = true;
        if let Some((Some(parameters), _)) = block_parts(node) {
            let mut names = Vec::new();
            parameter_names(&parameters, &mut names);
            for name in names {
                inner.locals.remove(&name);
            }
        }
        self.visit_children(node, &mut inner);
    }

    fn qualify(path: &str, ctx: &Ctx) -> String {
        match (path.strip_prefix("::"), ctx.nesting.last()) {
            (Some(absolute), _) => absolute.to_string(),
            (None, Some(namespace)) => format!("{namespace}::{path}"),
            (None, None) => path.to_string(),
        }
    }

    fn method_id(scope: Option<&str>, name: &str, singleton: bool) -> String {
        match scope.filter(|scope| !scope.is_empty()) {
            Some(scope) => format!("{scope}{}{name}", if singleton { "." } else { "#" }),
            None => name.to_string(),
        }
    }

    fn open_scope(
        &mut self,
        id: &str,
        kind: &str,
        superclass: Option<String>,
        node: &Node<'_>,
        ctx: &Ctx,
    ) -> Ctx {
        self.mixins.push(Mixins::default());
        self.states.push(BodyState {
            visibility: Visibility::Public,
            module_function: false,
            mixins: self.mixins.len() - 1,
        });
        self.scopes.push(ScopeRecord {
            id: id.to_string(),
            kind: kind.to_string(),
            superclass,
            nesting: ctx.nesting.clone(),
            file: self.file.to_string(),
            line: Self::line(node),
            ..ScopeRecord::default()
        });
        let mut nesting = ctx.nesting.clone();
        nesting.push(id.to_string());
        Ctx {
            nesting,
            scope: Some(id.to_string()),
            self_singleton: true,
            state: self.states.len() - 1,
            described: ctx.described.clone(),
            ..Ctx::default()
        }
    }

    /// What `Class.new` or `Module.new` builds: "class" or "module".
    fn scope_builder(node: &Node<'_>) -> Option<&'static str> {
        let call = node.as_call_node()?;
        let receiver = call.receiver().filter(is_constant)?;
        if name_of(&call.name()) != "new" {
            return None;
        }
        match text(&receiver).trim_start_matches("::") {
            "Class" => Some("class"),
            "Module" => Some("module"),
            _ => None,
        }
    }

    /// `Class.new(Parent) { ... }` and `Module.new { ... }`: the block is the
    /// body of a class or module, named `id` when it is assigned to a
    /// constant. The block does not open a lexical scope for constants.
    fn built_scope(&mut self, call: &CallNode<'_>, id: Option<String>, ctx: &mut Ctx) -> String {
        let node = call.as_node();
        let kind = Self::scope_builder(&node).unwrap_or("class");
        // An anonymous one is told from its siblings by its place in its
        // scope, which a line number would not keep between two versions.
        let id = id.unwrap_or_else(|| {
            let count = self.built.entry(ctx.scope.clone()).or_insert(0);
            *count += 1;
            format!("<{kind} {} {} {count}>", self.file, ctx.scope.as_deref().unwrap_or("main"))
        });
        let parent = arguments(call).into_iter().next().filter(|_| kind == "class");
        let superclass = parent
            .as_ref()
            .map(|parent| if is_constant(parent) { text(parent) } else { "<dynamic>".to_string() });
        self.record_call(call, "new", call.receiver().as_ref(), ctx);
        self.visit_optional(call.arguments().map(|list| list.as_node()), ctx);
        if let Some(path) = parent.as_ref().filter(|parent| is_constant(parent)).map(text) {
            // Subclassing runs the parent's `inherited` hook.
            let inner = Ctx { scope: Some(id.clone()), owner: None, ..ctx.clone() };
            let shape = CallShape { positional: 1, keywords: vec![] };
            self.typed_call(
                &node,
                "inherited",
                ReceiverKind::Const,
                Some(path),
                Some(shape),
                &inner,
            );
        }
        let mut inner = self.open_scope(&id, kind, superclass, &node, ctx);
        inner.nesting = ctx.nesting.clone();
        let at = self.scopes.len() - 1;
        let body = call.block().and_then(|block| block.as_block_node()).and_then(|b| b.body());
        self.visit_optional(body, &mut inner);
        self.close_scope(at, &inner);
        id
    }

    /// Copy the mixins gathered while walking a body onto its scope record.
    fn close_scope(&mut self, at: usize, inner: &Ctx) {
        let mixins = std::mem::take(&mut self.mixins[self.states[inner.state].mixins]);
        let scope = &mut self.scopes[at];
        scope.includes = mixins.include;
        scope.extends = mixins.extend;
        scope.prepends = mixins.prepend;
        if scope.extends.iter().any(|path| path.trim_start_matches("::") == CONCERN) {
            // ActiveSupport::Concern extends ClassMethods onto whatever includes the module.
            let mut nesting = scope.nesting.clone();
            nesting.push(scope.id.clone());
            self.late_mixins.push(MixinRecord {
                target: format!("::{}", scope.id),
                nesting,
                kind: "extend".into(),
                path: format!("::{}::ClassMethods", scope.id),
                hook: Some("included".into()),
            });
        }
    }

    fn visit_scope(
        &mut self,
        node: &Node<'_>,
        path: &Node<'_>,
        parent: Option<Node<'_>>,
        body: Option<Node<'_>>,
        kind: &str,
        ctx: &mut Ctx,
    ) {
        let id = Self::qualify(&text(path), ctx);
        let mut superclass = None;
        let mut generated = None;
        if let Some(parent) = &parent {
            if is_constant(parent) {
                let path = text(parent);
                self.visit(parent, ctx);
                // Subclassing runs the parent's `inherited` hook.
                let inner = Ctx { scope: Some(id.clone()), owner: None, ..ctx.clone() };
                let shape = CallShape { positional: 1, keywords: vec![] };
                self.typed_call(
                    node,
                    "inherited",
                    ReceiverKind::Const,
                    Some(path.clone()),
                    Some(shape),
                    &inner,
                );
                superclass = Some(path);
            } else if let Some((call, base)) = Self::generated_base(parent) {
                superclass = Some(base.to_string());
                generated = Some((call, base));
            } else {
                superclass = Some("<dynamic>".to_string());
                self.visit(parent, ctx);
            }
        }
        let mut inner = self.open_scope(&id, kind, superclass, node, ctx);
        let at = self.scopes.len() - 1;
        if let Some((call, base)) = generated {
            self.visit_generated_class(&call, base, &id, ctx, &mut inner);
        }
        if let Some(body) = body {
            let residue = self.residue(Some(body));
            self.scopes[at].body_fingerprint = self.residue_fingerprint(&residue);
        }
        // `body` was consumed by the residue walk; read it again from the node.
        let body = match node {
            Node::ClassNode { .. } => node.as_class_node().and_then(|class| class.body()),
            _ => node.as_module_node().and_then(|module| module.body()),
        };
        self.visit_optional(body, &mut inner);
        self.close_scope(at, &inner);
    }

    /// Statements of a class body or file that run at load time and are not
    /// declarations the model follows.
    fn residue<'pr>(&self, body: Option<Node<'pr>>) -> Vec<Residue<'pr>> {
        let mut found: Vec<Residue<'pr>> = Vec::new();
        for statement in statements(body) {
            if let Some(condition) = statement.as_if_node() {
                found.extend(self.conditional_residue(&condition, "if"));
            } else if let Some(unless) = statement.as_unless_node() {
                found.push(Residue::Statement(unless.predicate()));
                let taken = unless.statements().map(|list| list.as_node());
                found.push(Residue::Mark(format!("unless({})", Self::declared(taken))));
                found.extend(self.residue(unless.statements().map(|list| list.as_node())));
                if let Some(other) = unless.else_clause() {
                    let branch = || other.statements().map(|list| list.as_node());
                    found.push(Residue::Mark(format!("else({})", Self::declared(branch()))));
                    found.extend(self.residue(branch()));
                }
                found.push(Residue::Mark("end".into()));
            } else if let Some(singleton) = statement.as_singleton_class_node() {
                if singleton.expression().as_self_node().is_some() {
                    found.extend(self.residue(singleton.body()));
                } else {
                    found.push(Residue::Statement(statement));
                }
            } else if !Self::declares(&statement) {
                found.push(Residue::Statement(statement));
            }
        }
        found
    }

    /// Whether a statement is a declaration the model follows.
    fn declares(statement: &Node<'_>) -> bool {
        match statement {
            Node::DefNode { .. }
            | Node::ClassNode { .. }
            | Node::ModuleNode { .. }
            | Node::AliasMethodNode { .. }
            | Node::UndefNode { .. }
            | Node::ConstantWriteNode { .. }
            | Node::ConstantOrWriteNode { .. }
            | Node::ConstantPathWriteNode { .. } => true,
            Node::CallNode { .. } => statement.as_call_node().is_some_and(|call| {
                call.receiver().is_none() && DECLARATIONS.contains(&name_of(&call.name()).as_str())
            }),
            _ => false,
        }
    }

    /// A conditional runs its condition and the statements of the branch
    /// taken. The declarations in a branch are symbols like any other, so only
    /// which branch declares what is load-time code.
    fn conditional_residue<'pr>(&self, node: &IfNode<'pr>, keyword: &str) -> Vec<Residue<'pr>> {
        let mut found: Vec<Residue<'pr>> = vec![Residue::Statement(node.predicate())];
        let taken = || node.statements().map(|list| list.as_node());
        found.push(Residue::Mark(format!("{keyword}({})", Self::declared(taken()))));
        found.extend(self.residue(taken()));
        if let Some(other) = node.subsequent() {
            if let Some(nested) = other.as_if_node() {
                found.extend(self.conditional_residue(&nested, "elsif"));
            } else if let Some(other) = other.as_else_node() {
                let branch = || other.statements().map(|list| list.as_node());
                found.push(Residue::Mark(format!("else({})", Self::declared(branch()))));
                found.extend(self.residue(branch()));
            }
        }
        found.push(Residue::Mark("end".into()));
        found
    }

    /// The declarations directly in a branch, by what they declare.
    fn declared(body: Option<Node<'_>>) -> String {
        let spaced = |node: &Node<'_>| text(node).split_whitespace().collect::<Vec<_>>().join(" ");
        let mut found: Vec<String> = Vec::new();
        for statement in statements(body).iter().filter(|statement| Self::declares(statement)) {
            found.push(match statement {
                Node::DefNode { .. } => {
                    let Some(def) = statement.as_def_node() else { continue };
                    let receiver = def.receiver().map(|node| text(&node)).unwrap_or_default();
                    format!("def {receiver}.{}", name_of(&def.name()))
                }
                Node::ClassNode { .. } => match statement.as_class_node() {
                    Some(class) => format!("scope {}", text(&class.constant_path())),
                    None => continue,
                },
                Node::ModuleNode { .. } => match statement.as_module_node() {
                    Some(module) => format!("scope {}", text(&module.constant_path())),
                    None => continue,
                },
                Node::ConstantWriteNode { .. } => match statement.as_constant_write_node() {
                    Some(write) => format!("const {}", name_of(&write.name())),
                    None => continue,
                },
                Node::ConstantOrWriteNode { .. } => match statement.as_constant_or_write_node() {
                    Some(write) => format!("const {}", name_of(&write.name())),
                    None => continue,
                },
                Node::ConstantPathWriteNode { .. } => {
                    match statement.as_constant_path_write_node() {
                        Some(write) => format!("const {}", text(&write.target().as_node())),
                        None => continue,
                    }
                }
                _ => spaced(statement),
            });
        }
        found.join(";")
    }

    fn residue_fingerprint(&self, items: &[Residue<'_>]) -> Option<String> {
        if items.is_empty() {
            return None;
        }
        let parts: Vec<String> = items
            .iter()
            .map(|item| match item {
                Residue::Statement(node) => self.fingerprint(node),
                Residue::Mark(mark) => mark.clone(),
            })
            .collect();
        Some(parts.join(":"))
    }

    /// Comment-free, location-free hash of the code under `node`.
    fn fingerprint(&self, node: &Node<'_>) -> String {
        let mut canonical = String::new();
        write_canonical(node, &mut canonical);
        let digest = format!("{:x}", Sha256::digest(canonical.as_bytes()));
        if self.frozen_strings && frozen_literal(node) {
            format!("{digest}:frozen")
        } else {
            digest
        }
    }

    fn optional_fingerprint(&self, node: Option<&Node<'_>>) -> String {
        node.map_or_else(|| "empty".to_string(), |node| self.fingerprint(node))
    }

    fn visit_singleton_class(&mut self, node: &Node<'_>, ctx: &mut Ctx) {
        let Some(singleton) = node.as_singleton_class_node() else { return };
        if singleton.expression().as_self_node().is_none() || ctx.scope.is_none() {
            return self.visit_children(node, ctx);
        }
        self.states.push(BodyState {
            visibility: Visibility::Public,
            module_function: false,
            mixins: self.states[ctx.state].mixins,
        });
        let mut inner = ctx.clone();
        inner.singleton = true;
        inner.state = self.states.len() - 1;
        self.visit_optional(singleton.body(), &mut inner);
    }

    /// Returns the id of the declared method.
    fn visit_def(
        &mut self,
        def: &DefNode<'_>,
        ctx: &mut Ctx,
        visibility: Option<Visibility>,
    ) -> String {
        let node = def.as_node();
        let name = name_of(&def.name());
        let object = def.receiver();
        let singleton = ctx.singleton || object.is_some();
        let scope = match &object {
            Some(object) if object.as_self_node().is_none() => {
                Some(text(object).trim_start_matches("::").to_string())
            }
            _ => ctx.scope.clone(),
        };
        let id = Self::method_id(scope.as_deref(), &name, singleton);
        let copy = self.states[ctx.state].module_function && !singleton && scope.is_some();
        let visibility = visibility.unwrap_or_else(|| {
            if object.is_some() {
                Visibility::Public
            } else if ctx.scope.is_none() || copy || PRIVATE_BY_DEFAULT.contains(&name.as_str()) {
                Visibility::Private
            } else {
                self.states[ctx.state].visibility
            }
        });
        let parameters = def.parameters();
        let body = def.body();
        let mut signature = Self::signature_for(parameters.as_ref());
        let record = SymbolRecord {
            id: id.clone(),
            name: name.clone(),
            kind: if singleton { "singleton_method" } else { "method" }.into(),
            owner: scope.clone().unwrap_or_default(),
            singleton,
            signature: signature.canonical(),
            body_fingerprint: mark(
                &self.callable_fingerprint(parameters.as_ref(), body.as_ref(), &mut signature),
                visibility,
            ),
            parameters: Some(signature),
            exported: visibility == Visibility::Public,
            file: self.file.to_string(),
            line: Self::line(&node),
            compatible_signatures: vec![],
            alias_of: None,
        };
        if copy {
            self.symbols.push(SymbolRecord {
                id: Self::method_id(scope.as_deref(), &name, true),
                kind: "singleton_method".into(),
                singleton: true,
                exported: true,
                alias_of: Some(id.clone()),
                ..record.clone()
            });
        }
        self.symbols.push(record);
        if name == "method_missing" {
            self.escape("method_missing", &node, None, ctx.scope.clone(), None);
        }
        if singleton
            && MIXIN_HOOKS.contains(&name.as_str())
            && let Some(scope) = &scope
        {
            self.hook_grants(&name, parameters.as_ref(), body.as_ref(), scope, ctx);
        }

        let params = (name == "initialize" && !singleton)
            .then(|| Self::stable_parameters(parameters.as_ref(), body.as_ref()));
        let mut inner = Ctx {
            scope,
            owner: Some(id.clone()),
            owner_name: Some(name),
            self_singleton: singleton,
            in_block: false,
            locals: HashMap::new(),
            params,
            ..ctx.clone()
        };
        self.note_return(&id, body.as_ref(), &inner);
        self.visit_optional(parameters.map(|parameters| parameters.as_node()), &mut inner);
        self.visit_optional(body, &mut inner);
        id
    }

    fn signature_for(parameters: Option<&ParametersNode<'_>>) -> CallableSignature {
        let mut signature = CallableSignature::default();
        let Some(parameters) = parameters else {
            return signature;
        };
        signature.required =
            parameters.requireds().iter().count() + parameters.posts().iter().count();
        signature.optional = parameters.optionals().iter().count();
        signature.rest = parameters.rest().is_some();
        for keyword in &parameters.keywords() {
            if let Some(keyword) = keyword.as_required_keyword_parameter_node() {
                signature.required_keywords.push(name_of(&keyword.name()));
            } else if let Some(keyword) = keyword.as_optional_keyword_parameter_node() {
                signature.optional_keywords.push(name_of(&keyword.name()));
            }
        }
        match parameters.keyword_rest() {
            Some(Node::KeywordRestParameterNode { .. }) => signature.keyword_rest = true,
            Some(Node::NoKeywordsParameterNode { .. }) => signature.reject_keywords = true,
            Some(Node::ForwardingParameterNode { .. }) => {
                signature.rest = true;
                signature.keyword_rest = true;
            }
            _ => {}
        }
        signature.required_keywords.sort();
        signature.optional_keywords.sort();
        signature
    }

    /// The body's fingerprint, plus what the parameter list adds to it: where
    /// each binding the body mentions sits, and the defaults that can run.
    fn callable_fingerprint(
        &self,
        parameters: Option<&ParametersNode<'_>>,
        body: Option<&Node<'_>>,
        signature: &mut CallableSignature,
    ) -> String {
        let mut parts = vec![self.optional_fingerprint(body)];
        let Some(parameters) = parameters else { return parts.join(":") };
        let mut names = HashSet::new();
        if let Some(body) = body {
            mentioned_names(body, &mut names);
        }
        let defaults = || parameters.optionals().iter().chain(parameters.keywords().iter());
        for parameter in defaults() {
            for value in children(&parameter) {
                mentioned_names(&value, &mut names);
            }
        }
        // `binding` and `eval` can read any local by name.
        let reflective =
            ["binding", "eval", "instance_eval", "local_variable_get", "local_variables"]
                .iter()
                .any(|name| names.contains(*name));
        // Only elide unused, inert literals. Other defaults execute even
        // when the body never reads the binding.
        for (order, parameter) in defaults().enumerate() {
            let (key, name, value) = if let Some(optional) = parameter.as_optional_parameter_node()
            {
                (order.to_string(), name_of(&optional.name()), optional.value())
            } else if let Some(keyword) = parameter.as_optional_keyword_parameter_node() {
                let name = name_of(&keyword.name());
                (name.clone(), name, keyword.value())
            } else {
                continue;
            };
            let inert = matches!(
                value,
                Node::IntegerNode { .. }
                    | Node::FloatNode { .. }
                    | Node::TrueNode { .. }
                    | Node::FalseNode { .. }
                    | Node::NilNode { .. }
                    | Node::SymbolNode { .. }
                    | Node::StringNode { .. }
            );
            if !inert || reflective || names.contains(&name) {
                let fingerprint = self.fingerprint(&value);
                signature.defaults.insert(
                    key,
                    if inert { fingerprint } else { format!("{order}:{fingerprint}") },
                );
            }
        }
        // Block capture changes a local read into a method call when removed.
        if let Some(block) = parameters
            .block()
            .and_then(|block| block.as_block_parameter_node())
            .and_then(|block| block.name())
            && names.contains(&name_of(&block))
        {
            parts.push(format!("&{}", name_of(&block)));
        }
        // Positional parameters bind by position: record where each name the
        // body mentions sits, so swapping two parameters is a change.
        let positional = parameters
            .requireds()
            .iter()
            .chain(parameters.optionals().iter())
            .chain(parameters.rest())
            .chain(parameters.posts().iter());
        for (position, parameter) in positional.enumerate() {
            if parameter.as_multi_target_node().is_some() {
                parts.push(format!("{position}:{}", self.fingerprint(&parameter)));
                continue;
            }
            let mut bound = Vec::new();
            parameter_names(&parameter, &mut bound);
            if let Some(name) = bound.first().filter(|name| names.contains(*name)) {
                parts.push(format!("{position}:{name}"));
            }
        }
        parts.join(":")
    }

    fn visit_call(&mut self, call: &CallNode<'_>, ctx: &mut Ctx) {
        let name = name_of(&call.name());
        let receiver = call.receiver();
        if receiver.is_none()
            && ctx.owner.is_none()
            && ctx.scope.is_some()
            && self.declaration(call, &name, ctx)
        {
            return;
        }
        if ctx.owner.is_none()
            && call.block().is_some_and(|block| block.as_block_node().is_some())
            && Self::scope_builder(&call.as_node()).is_some()
        {
            self.built_scope(call, None, ctx);
            return;
        }
        self.record_call(call, &name, receiver.as_ref(), ctx);
        self.add_late_mixins(call, ctx);
        if let Some(receiver) = receiver
            && !is_constant(&receiver)
        {
            self.visit(&receiver, ctx);
        }
        self.visit_optional(call.arguments().map(|list| list.as_node()), ctx);
        match Self::described(call) {
            Some(subject) => {
                let mut inner = Ctx { described: Some(subject), ..ctx.clone() };
                self.visit_optional(call.block(), &mut inner);
            }
            None => self.visit_optional(call.block(), ctx),
        }
    }

    /// Class-body macros that declare symbols or ancestry. Returns whether the
    /// call was handled here.
    fn declaration(&mut self, call: &CallNode<'_>, name: &str, ctx: &mut Ctx) -> bool {
        let node = call.as_node();
        let args = arguments(call);
        match name {
            "public" | "private" | "protected" => {
                let visibility = match name {
                    "public" => Visibility::Public,
                    "protected" => Visibility::Protected,
                    _ => Visibility::Private,
                };
                if args.is_empty() {
                    let state = &mut self.states[ctx.state];
                    state.visibility = visibility;
                    state.module_function = false;
                }
                for arg in &args {
                    self.apply_visibility(arg, ctx, visibility);
                }
            }
            "private_class_method" | "public_class_method" => {
                let mut inner = ctx.clone();
                inner.singleton = true;
                let visibility = if name == "public_class_method" {
                    Visibility::Public
                } else {
                    Visibility::Private
                };
                for arg in &args {
                    self.apply_visibility(arg, &mut inner, visibility);
                }
            }
            "module_function" => {
                if args.is_empty() {
                    self.states[ctx.state].module_function = true;
                }
                for function in literals(&args) {
                    let id = Self::method_id(ctx.scope.as_deref(), &function, false);
                    self.export(&id, Visibility::Private);
                    self.add_symbol(&node, ctx, &function, true, None, "alias", true, Some(id));
                }
            }
            "private_constant" | "public_constant" => {
                for constant in literals(&args) {
                    let id = format!("{}::{constant}", ctx.scope.as_deref().unwrap_or_default());
                    let visibility = if name == "public_constant" {
                        Visibility::Public
                    } else {
                        Visibility::Private
                    };
                    self.export(&id, visibility);
                }
            }
            "attr_reader" | "attr_writer" | "attr_accessor" | "attr" => {
                let visibility = self.states[ctx.state].visibility;
                self.add_attributes(call, name, ctx, visibility);
            }
            "include" | "extend" | "prepend" => {
                self.add_mixins(&node, name, &args, ctx);
                self.visit_optional(call.arguments().map(|list| list.as_node()), ctx);
            }
            "alias_method" => {
                let names = literals(&args);
                if names.len() != 2 || args.len() != 2 {
                    return self.dynamic_declaration(&node, name, ctx);
                }
                self.add_alias(&node, &names[0], &names[1], ctx);
            }
            "undef_method" | "remove_method" => {
                let names = literals(&args);
                if names.len() != args.len() {
                    return self.dynamic_declaration(&node, name, ctx);
                }
                for method in names {
                    self.undefine(&node, &method, name == "undef_method", ctx);
                }
            }
            "define_method" | "define_singleton_method" => {
                return self.define_method(call, name, &args, ctx);
            }
            "def_delegators" | "def_instance_delegators" => {
                let target = args.first().map(text).unwrap_or_default();
                for delegated in literals(args.get(1..).unwrap_or_default()) {
                    self.add_delegator(&node, &delegated, &target, ctx);
                }
            }
            "def_delegator" | "def_instance_delegator" => {
                let target = args.first().map(text).unwrap_or_default();
                if let Some(delegated) = literals(args.get(1..).unwrap_or_default()).last() {
                    self.add_delegator(&node, delegated, &target, ctx);
                }
            }
            "delegate" => {
                let Some(options) = args.last().filter(|arg| arg.as_keyword_hash_node().is_some())
                else {
                    return false;
                };
                let target = text(options).split_whitespace().collect::<Vec<_>>().join(" ");
                if target.contains("prefix") {
                    return self.dynamic_declaration(&node, name, ctx);
                }
                for delegated in literals(&args[..args.len() - 1]) {
                    self.add_delegator(&node, &delegated, &target, ctx);
                }
            }
            _ => return false,
        }
        true
    }

    fn dynamic_declaration(&mut self, node: &Node<'_>, kind: &str, ctx: &mut Ctx) -> bool {
        self.escape(kind, node, None, ctx.scope.clone(), None);
        self.visit_children(node, ctx);
        true
    }

    fn apply_visibility(&mut self, arg: &Node<'_>, ctx: &mut Ctx, visibility: Visibility) {
        match arg {
            Node::DefNode { .. } => {
                if let Some(def) = arg.as_def_node() {
                    self.visit_def(&def, ctx, Some(visibility));
                }
            }
            Node::SymbolNode { .. } | Node::StringNode { .. } => {
                if let Some(name) = literal(arg) {
                    let id = Self::method_id(ctx.scope.as_deref(), &name, ctx.singleton);
                    self.export(&id, visibility);
                }
            }
            Node::ArrayNode { .. } => {
                for element in children(arg) {
                    self.apply_visibility(&element, ctx, visibility);
                }
            }
            Node::CallNode { .. } => {
                let attribute = arg.as_call_node().filter(|call| {
                    call.receiver().is_none()
                        && ATTRIBUTE_MACROS.contains(&name_of(&call.name()).as_str())
                });
                match attribute {
                    Some(call) => {
                        self.add_attributes(&call, &name_of(&call.name()), ctx, visibility);
                    }
                    None => self.visit(arg, ctx),
                }
            }
            _ => self.visit(arg, ctx),
        }
    }

    fn export(&mut self, id: &str, visibility: Visibility) {
        if let Some(symbol) = self.symbols.iter_mut().rev().find(|symbol| symbol.id == id) {
            symbol.exported = visibility == Visibility::Public;
            symbol.body_fingerprint = mark(&symbol.body_fingerprint, visibility);
        } else if visibility == Visibility::Private {
            // A class or module is not a symbol of its own: keep the word.
            self.hidden.push(id.to_string());
        } else {
            self.hidden.retain(|hidden| hidden != id);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_symbol(
        &mut self,
        node: &Node<'_>,
        ctx: &Ctx,
        name: &str,
        singleton: bool,
        parameters: Option<CallableSignature>,
        body_fingerprint: &str,
        exported: bool,
        alias_of: Option<String>,
    ) -> String {
        let id = Self::method_id(ctx.scope.as_deref(), name, singleton);
        self.symbols.push(SymbolRecord {
            id: id.clone(),
            name: name.to_string(),
            kind: if singleton { "singleton_method" } else { "method" }.into(),
            owner: ctx.scope.clone().unwrap_or_default(),
            singleton,
            signature: parameters.as_ref().map_or_else(|| "(?)".to_string(), |p| p.canonical()),
            parameters,
            body_fingerprint: body_fingerprint.to_string(),
            exported,
            file: self.file.to_string(),
            line: Self::line(node),
            compatible_signatures: vec![],
            alias_of,
        });
        id
    }

    fn add_accessors(
        &mut self,
        node: &Node<'_>,
        ctx: &Ctx,
        name: &str,
        read: bool,
        write: bool,
        visibility: Visibility,
    ) {
        let exported = visibility == Visibility::Public;
        let body = mark("attribute", visibility);
        if read {
            let arity = Some(CallableSignature::arity(0, 0));
            self.add_symbol(node, ctx, name, ctx.singleton, arity, &body, exported, None);
        }
        if write {
            let arity = Some(CallableSignature::arity(1, 0));
            let writer = format!("{name}=");
            self.add_symbol(node, ctx, &writer, ctx.singleton, arity, &body, exported, None);
        }
    }

    fn add_attributes(
        &mut self,
        call: &CallNode<'_>,
        kind: &str,
        ctx: &Ctx,
        visibility: Visibility,
    ) {
        let node = call.as_node();
        for name in literals(&arguments(call)) {
            let read = kind != "attr_writer";
            let write = !matches!(kind, "attr_reader" | "attr");
            if write {
                // A writer lets anything be assigned from outside.
                let attribute = Ctx { self_singleton: ctx.singleton, ..ctx.clone() };
                self.note_ivar(&format!("@{name}"), None, None, &attribute);
                let key = (ctx.scope.clone(), ctx.singleton, format!("@{name}"));
                self.ivars.entry(key).or_default().insert(None);
            }
            self.add_accessors(&node, ctx, &name, read, write, visibility);
        }
    }

    /// Mixins applied to a named class from outside its body:
    /// `Const.extend(Mod)` and `Const.class_eval { extend Mod }`.
    fn add_late_mixins(&mut self, call: &CallNode<'_>, ctx: &Ctx) {
        let Some(receiver) = call.receiver().filter(is_constant) else {
            return;
        };
        // A bare mixin call in a class body is already a declaration there.
        let declared = ctx.scope.is_some() && ctx.owner.is_none();
        for (statement, kind, path) in Self::mixin_calls(call, None) {
            self.late_mixins.push(MixinRecord {
                target: text(&receiver),
                nesting: ctx.nesting.clone(),
                kind: kind.clone(),
                path: path.clone(),
                hook: None,
            });
            if declared && statement.is_some() {
                continue;
            }
            let shape = CallShape { positional: 1, keywords: vec![] };
            self.typed_call(
                &statement.unwrap_or_else(|| call.as_node()),
                mixin_hook(&kind),
                ReceiverKind::Const,
                Some(path),
                Some(shape),
                ctx,
            );
        }
    }

    /// What an `included`, `extended` or `prepended` hook mixes into its
    /// argument: `base.extend(ClassMethods)`.
    fn hook_grants(
        &mut self,
        hook: &str,
        parameters: Option<&ParametersNode<'_>>,
        body: Option<&Node<'_>>,
        scope: &str,
        ctx: &Ctx,
    ) {
        let (Some(parameters), Some(body)) = (parameters, body) else { return };
        let Some(base) = parameters
            .requireds()
            .first()
            .and_then(|first| first.as_required_parameter_node())
            .map(|base| name_of(&base.name()))
        else {
            return;
        };
        let is_base = |node: &Node<'_>| {
            node.as_local_variable_read_node().is_some_and(|read| name_of(&read.name()) == base)
        };
        let self_path = format!("::{scope}");
        let mut calls = Vec::new();
        collect_calls(body, &mut calls);
        for call in calls {
            let Some(receiver) = call.receiver() else { continue };
            let singleton = receiver.as_call_node().is_some_and(|inner| {
                inner.name().as_slice() == b"singleton_class"
                    && inner.receiver().is_some_and(|inner| is_base(&inner))
            });
            if !singleton && !is_base(&receiver) {
                continue;
            }
            for (_, kind, path) in Self::mixin_calls(&call, Some(&self_path)) {
                self.late_mixins.push(MixinRecord {
                    target: self_path.clone(),
                    nesting: ctx.nesting.clone(),
                    kind: if singleton { "extend".into() } else { kind },
                    path,
                    hook: Some(hook.to_string()),
                });
            }
        }
    }

    /// `(statement, kind, path)` for each module `call` mixes into its
    /// receiver. `statement` is the mixin call inside a `class_eval` block, or
    /// `None` when `call` is the mixin call itself.
    fn mixin_calls<'pr>(
        call: &CallNode<'pr>,
        self_path: Option<&str>,
    ) -> Vec<(Option<Node<'pr>>, String, String)> {
        let mut name = name_of(&call.name());
        let mut args = arguments(call);
        if SEND_METHODS.contains(&name.as_str()) {
            name = args.first().and_then(literal).unwrap_or_default();
            args.drain(..args.len().min(1));
        }
        if MIXIN_KINDS.contains(&name.as_str()) {
            return args
                .iter()
                .filter_map(|arg| {
                    let path = if is_constant(arg) {
                        Some(text(arg))
                    } else if arg.as_self_node().is_some() {
                        self_path.map(str::to_string)
                    } else {
                        None
                    };
                    path.map(|path| (None, name.clone(), path))
                })
                .collect();
        }
        if !BLOCK_EVALS.contains(&name.as_str()) || !args.is_empty() {
            return vec![];
        }
        let body = call.block().and_then(|block| block.as_block_node()).and_then(|b| b.body());
        let mut found = Vec::new();
        for statement in statements(body.filter(|body| body.as_statements_node().is_some())) {
            let mixin = statement.as_call_node().filter(|inner| {
                inner.receiver().is_none() && MIXIN_KINDS.contains(&name_of(&inner.name()).as_str())
            });
            let Some(mixin) = mixin else { continue };
            for (_, kind, path) in Self::mixin_calls(&mixin, self_path) {
                found.push((Some(mixin.as_node()), kind, path));
            }
        }
        found
    }

    fn add_mixins(&mut self, node: &Node<'_>, kind: &str, args: &[Node<'_>], ctx: &Ctx) {
        let at = self.states[ctx.state].mixins;
        for arg in args {
            let path = if arg.as_self_node().is_some() {
                format!("::{}", ctx.scope.as_deref().unwrap_or_default())
            } else if is_constant(arg) {
                let path = text(arg);
                // Mixing in runs the module's hook.
                let shape = CallShape { positional: 1, keywords: vec![] };
                self.typed_call(
                    node,
                    mixin_hook(kind),
                    ReceiverKind::Const,
                    Some(path.clone()),
                    Some(shape),
                    ctx,
                );
                path
            } else {
                self.escape(kind, node, None, ctx.scope.clone(), None);
                continue;
            };
            let mixins = &mut self.mixins[at];
            match kind {
                _ if ctx.singleton => mixins.extend.push(path),
                "include" => mixins.include.push(path),
                "extend" => mixins.extend.push(path),
                _ => mixins.prepend.push(path),
            }
        }
    }

    fn add_alias(&mut self, node: &Node<'_>, new_name: &str, old_name: &str, ctx: &Ctx) {
        let target = Self::method_id(ctx.scope.as_deref(), old_name, ctx.singleton);
        let exported = self.states[ctx.state].visibility == Visibility::Public;
        self.add_symbol(node, ctx, new_name, ctx.singleton, None, "alias", exported, Some(target));
    }

    /// Drop a method declared earlier in this file. `undef` also leaves a
    /// private marker, which hides an inherited method of the same name.
    fn undefine(&mut self, node: &Node<'_>, name: &str, marker: bool, ctx: &Ctx) {
        let id = Self::method_id(ctx.scope.as_deref(), name, ctx.singleton);
        // An alias keeps the implementation it was made from.
        if let Some(source) = self.symbols.iter().rev().find(|symbol| symbol.id == id).cloned() {
            for symbol in &mut self.symbols {
                if symbol.alias_of.as_deref() == Some(id.as_str()) {
                    symbol.signature = source.signature.clone();
                    symbol.parameters = source.parameters.clone();
                    symbol.body_fingerprint = source.body_fingerprint.clone();
                    symbol.alias_of = source.alias_of.clone();
                }
            }
        }
        self.symbols.retain(|symbol| symbol.id != id);
        if marker {
            self.add_symbol(node, ctx, name, ctx.singleton, None, UNDEFINED, false, None);
        }
    }

    fn add_delegator(&mut self, node: &Node<'_>, name: &str, target: &str, ctx: &Ctx) {
        let exported = self.states[ctx.state].visibility == Visibility::Public;
        let fingerprint = format!("delegate:{target}");
        self.add_symbol(node, ctx, name, ctx.singleton, None, &fingerprint, exported, None);
    }

    fn define_method(
        &mut self,
        call: &CallNode<'_>,
        kind: &str,
        args: &[Node<'_>],
        ctx: &mut Ctx,
    ) -> bool {
        let node = call.as_node();
        let Some(name) = args.first().and_then(literal) else {
            return self.dynamic_declaration(&node, kind, ctx);
        };
        let singleton = ctx.singleton || kind == "define_singleton_method";
        let exported = self.states[ctx.state].visibility == Visibility::Public;
        // The body is the block, or a second argument: a lambda or `method(:x)`.
        let block = call.block().filter(|block| block.as_block_node().is_some());
        let body = block.as_ref().or_else(|| args.get(1));
        let id = match body.and_then(block_parts) {
            Some((parameters, inner_body)) => {
                let parameters = block_parameters(parameters);
                let mut signature = Self::signature_for(parameters.as_ref());
                let fingerprint = self.callable_fingerprint(
                    parameters.as_ref(),
                    inner_body.as_ref(),
                    &mut signature,
                );
                self.add_symbol(
                    &node,
                    ctx,
                    &name,
                    singleton,
                    Some(signature),
                    &fingerprint,
                    exported,
                    None,
                )
            }
            None => {
                let fingerprint = self.optional_fingerprint(body);
                self.add_symbol(&node, ctx, &name, singleton, None, &fingerprint, exported, None)
            }
        };
        if let Some(body) = body {
            let mut inner = Ctx {
                owner: Some(id),
                owner_name: Some(name),
                self_singleton: singleton,
                in_block: false,
                locals: HashMap::new(),
                params: None,
                ..ctx.clone()
            };
            self.visit_children(body, &mut inner);
        }
        true
    }

    /// `Struct.new` and `Data.define` generate a class with accessors.
    fn generated_base<'pr>(node: &Node<'pr>) -> Option<(CallNode<'pr>, &'static str)> {
        let call = node.as_call_node()?;
        let receiver = call.receiver().filter(is_constant)?;
        let base = match (text(&receiver).trim_start_matches("::"), call.name().as_slice()) {
            ("Struct", b"new") => "Struct",
            ("Data", b"define") => "Data",
            _ => return None,
        };
        Some((call, base))
    }

    /// Declare the accessors of a generated class on `inner`'s scope and walk
    /// the generating call, with its block as the class body.
    fn visit_generated_class(
        &mut self,
        call: &CallNode<'_>,
        base: &str,
        id: &str,
        ctx: &mut Ctx,
        inner: &mut Ctx,
    ) {
        let node = call.as_node();
        let owner = Ctx { scope: Some(id.to_string()), singleton: false, ..Ctx::default() };
        for name in literals(&arguments(call)) {
            self.add_accessors(&node, &owner, &name, true, base == "Struct", Visibility::Public);
        }
        self.visit_optional(call.arguments().map(|list| list.as_node()), ctx);
        let body = call.block().and_then(|block| block.as_block_node()).and_then(|b| b.body());
        self.visit_optional(body, inner);
    }

    fn visit_constant_write(
        &mut self,
        node: &Node<'_>,
        target: &str,
        value: &Node<'_>,
        ctx: &mut Ctx,
    ) {
        if ctx.owner.is_some() {
            return self.visit(value, ctx);
        }
        let id = Self::qualify(target, ctx);
        let (owner, name) = match id.rsplit_once("::") {
            Some((owner, name)) => (owner.to_string(), name.to_string()),
            None => (String::new(), id.clone()),
        };
        self.symbols.push(SymbolRecord {
            id: id.clone(),
            name,
            kind: "constant".into(),
            owner,
            body_fingerprint: self.fingerprint(value),
            exported: true,
            file: self.file.to_string(),
            line: Self::line(node),
            ..SymbolRecord::default()
        });
        if let Some((call, base)) = Self::generated_base(value) {
            let mut inner = self.open_scope(&id, "class", Some(base.to_string()), node, ctx);
            let at = self.scopes.len() - 1;
            self.visit_generated_class(&call, base, &id, ctx, &mut inner);
            self.close_scope(at, &inner);
        } else if let Some(call) =
            value.as_call_node().filter(|_| Self::scope_builder(value).is_some())
        {
            self.built_scope(&call, Some(id), ctx);
        } else {
            // The value is computed by whatever it calls.
            let mut inner = Ctx { constant: Some(id), ..ctx.clone() };
            self.visit(value, &mut inner);
        }
    }

    fn visit_constant(&mut self, node: &Node<'_>, ctx: &mut Ctx) {
        if !is_constant(node) {
            let parent = node.as_constant_path_node().and_then(|path| path.parent());
            return self.visit_optional(parent, ctx);
        }
        let path = text(node);
        self.note_loader(node);
        let mut call = self.call_site(node, ctx);
        call.name = path.rsplit("::").next().unwrap_or_default().to_string();
        call.target = Some(path.trim_start_matches("::").to_string());
        call.dispatch = Dispatch::Constant;
        call.receiver_kind = ReceiverKind::Const;
        call.receiver_path = Some(path);
        self.calls.push(call);
    }

    fn record_super(&mut self, node: &Node<'_>, arguments: Option<CallShape>, ctx: &Ctx) {
        let Some(name) = ctx.owner_name.clone() else { return };
        let mut call = self.call_site(node, ctx);
        call.name = name;
        call.arguments = arguments;
        call.dispatch = Dispatch::Super;
        call.receiver_kind = ReceiverKind::Current;
        self.calls.push(call);
    }

    fn call_site(&self, node: &Node<'_>, ctx: &Ctx) -> CallSite {
        CallSite {
            file: self.file.to_string(),
            line: Self::line(node),
            offset: self.offset(node),
            nesting: ctx.nesting.clone(),
            owner: ctx.owner.clone().or_else(|| ctx.constant.clone()),
            self_scope: ctx.scope.clone(),
            self_singleton: ctx.self_singleton,
            in_block: ctx.in_block,
            ..CallSite::default()
        }
    }

    /// Record a call Ruby makes on `receiver` on its own.
    fn implicit_call(&mut self, receiver: &Node<'_>, name: &str, positional: usize, ctx: &Ctx) {
        let shape = CallShape { positional, keywords: vec![] };
        self.record_plain_call(receiver, name, Some(receiver), Some(shape), ctx);
    }

    /// Record a call whose receiver is already classified.
    fn typed_call(
        &mut self,
        node: &Node<'_>,
        name: &str,
        kind: ReceiverKind,
        path: Option<String>,
        arguments: Option<CallShape>,
        ctx: &Ctx,
    ) {
        let mut call = self.call_site(node, ctx);
        call.name = name.to_string();
        call.arguments = arguments;
        call.receiver_kind = kind;
        call.target = path.as_deref().and_then(|path| {
            let separator = match kind {
                ReceiverKind::Const => ".",
                ReceiverKind::New => "#",
                _ => return None,
            };
            Some(format!("{}{separator}{name}", path.trim_start_matches("::")))
        });
        call.receiver_path = path;
        self.calls.push(call);
    }

    /// Record a call with a statically classified receiver. Returns its index.
    fn record_plain_call(
        &mut self,
        node: &Node<'_>,
        name: &str,
        receiver: Option<&Node<'_>>,
        arguments: Option<CallShape>,
        ctx: &Ctx,
    ) -> usize {
        let mut call = self.call_site(node, ctx);
        call.name = name.to_string();
        call.arguments = arguments;
        call.qualifier = receiver.filter(|r| r.as_self_node().is_none()).map(text);
        let Receiver { kind, path, ivar } = Self::receiver_info(receiver, ctx);
        call.receiver_kind = kind;
        call.target = match (kind, &path) {
            (ReceiverKind::Const, Some(path)) => {
                Some(format!("{}.{name}", path.trim_start_matches("::")))
            }
            (ReceiverKind::New, Some(path)) => {
                Some(format!("{}#{name}", path.trim_start_matches("::")))
            }
            _ => None,
        };
        call.receiver_path = path;
        call.chain = match &ivar {
            Some(name) => {
                Some(ReceiverChain { root: ChainRoot::Ivar(name.clone()), calls: vec![] })
            }
            None if kind == ReceiverKind::Unknown => Self::receiver_chain(receiver, ctx),
            None => None,
        };
        self.calls.push(call);
        let at = self.calls.len() - 1;
        if let Some(name) = ivar {
            self.ivar_calls.push((at, (ctx.scope.clone(), ctx.self_singleton, name)));
        }
        at
    }

    /// Positional parameters of a method, by position, that its body never
    /// assigns: what they hold is what the caller passed.
    fn stable_parameters(
        parameters: Option<&ParametersNode<'_>>,
        body: Option<&Node<'_>>,
    ) -> HashMap<String, usize> {
        let mut names = HashMap::new();
        let Some(parameters) = parameters else { return names };
        // A required parameter after an optional one is filled from the end.
        let positional = parameters.requireds().iter().chain(parameters.optionals().iter());
        for (index, parameter) in positional.enumerate() {
            let name = match &parameter {
                Node::RequiredParameterNode { .. } => {
                    parameter.as_required_parameter_node().map(|p| name_of(&p.name()))
                }
                _ => parameter.as_optional_parameter_node().map(|p| name_of(&p.name())),
            };
            let Some(name) = name else { break };
            names.insert(name, index);
        }
        let mut assigned = Vec::new();
        if let Some(body) = body {
            assigned_locals(body, &mut assigned);
        }
        for name in assigned {
            names.remove(&name);
        }
        names
    }

    /// Record an assignment to an instance variable. `value` is what a plain
    /// or `||=` assignment assigns, `typed` the constant it constructs.
    fn note_ivar(
        &mut self,
        name: &str,
        value: Option<&Node<'_>>,
        typed: Option<String>,
        ctx: &Ctx,
    ) {
        let Some(scope) = ctx.scope.clone() else { return };
        let position = value
            .and_then(Node::as_local_variable_read_node)
            .and_then(|value| ctx.params.as_ref()?.get(&name_of(&value.name())).copied());
        let kind = match (&typed, position) {
            (Some(_), _) => "new",
            (None, Some(_)) => "param",
            _ => "unknown",
        };
        self.ivar_writes.push(IvarRecord {
            scope,
            singleton: ctx.self_singleton,
            name: name.to_string(),
            kind: kind.to_string(),
            position: position.filter(|_| typed.is_none()),
            path: typed,
            nesting: ctx.nesting.clone(),
        });
    }

    /// A method whose body ends in `Const.new(...)`, or in `@x ||= Const.new(...)`
    /// or `@x = Const.new(...)`, and never returns early, returns a new `Const`.
    fn note_return(&mut self, id: &str, body: Option<&Node<'_>>, ctx: &Ctx) {
        let Some(body) = body else { return };
        let Some(last) = body.as_statements_node().and_then(|list| list.body().last()) else {
            return;
        };
        let memoized = match &last {
            Node::InstanceVariableWriteNode { .. } => last
                .as_instance_variable_write_node()
                .map(|write| (name_of(&write.name()), write.value())),
            Node::InstanceVariableOrWriteNode { .. } => last
                .as_instance_variable_or_write_node()
                .map(|write| (name_of(&write.name()), write.value())),
            _ => None,
        };
        let path = match &memoized {
            Some((_, value)) => constructed_constant(value),
            None => constructed_constant(&last),
        };
        let Some(path) = path else { return };
        if returns_early(body) {
            return;
        }
        let record = ReturnRecord { symbol: id.to_string(), path, nesting: ctx.nesting.clone() };
        let key = memoized.map(|(ivar, _)| (ctx.scope.clone(), ctx.self_singleton, ivar));
        self.returns.push((record, key));
    }

    /// What each positional argument of a call to `new` is.
    fn argument_types(args: &[Node<'_>], ctx: &Ctx) -> Vec<ArgType> {
        args.iter()
            .filter(|arg| arg.as_keyword_hash_node().is_none())
            .map(|arg| match Self::receiver_info(Some(arg), ctx) {
                Receiver { ivar: Some(_), .. } => ArgType::Unknown,
                Receiver { kind: ReceiverKind::Current, .. } => ArgType::Current,
                Receiver { kind: ReceiverKind::New, path: Some(path), .. } => ArgType::New(path),
                _ => ArgType::Unknown,
            })
            .collect()
    }

    /// The receiver as a chain of calls from something typed: `client.auth_code`
    /// is `auth_code` applied to `client` applied to the current object.
    fn receiver_chain(receiver: Option<&Node<'_>>, ctx: &Ctx) -> Option<ReceiverChain> {
        let mut calls = Vec::new();
        let mut call = parenthesized(receiver?)
            .as_ref()
            .map_or_else(|| receiver?.as_call_node(), Node::as_call_node)?;
        while calls.len() < MAX_CHAIN {
            calls.insert(0, name_of(&call.name()));
            let inner = call.receiver();
            let root = match Self::receiver_info(inner.as_ref(), ctx) {
                Receiver { ivar: Some(ivar), .. } => Some(ChainRoot::Ivar(ivar)),
                Receiver { kind: ReceiverKind::Current, .. } => Some(ChainRoot::Current),
                Receiver { kind: ReceiverKind::Const, path: Some(path), .. } => {
                    Some(ChainRoot::Const(path))
                }
                Receiver { kind: ReceiverKind::New, path: Some(path), .. } => {
                    Some(ChainRoot::New(path))
                }
                _ => None,
            };
            if let Some(root) = root {
                return Some(ReceiverChain { root, calls });
            }
            let inner = inner?;
            call = parenthesized(&inner).unwrap_or(inner).as_call_node()?;
        }
        None
    }

    /// What is statically known about a receiver.
    fn receiver_info(receiver: Option<&Node<'_>>, ctx: &Ctx) -> Receiver {
        let Some(receiver) = receiver else {
            return Receiver::of(ReceiverKind::Current, None);
        };
        let inner = parenthesized(receiver);
        let receiver = inner.as_ref().unwrap_or(receiver);
        match receiver {
            Node::SelfNode { .. } => Receiver::of(ReceiverKind::Current, None),
            Node::LocalVariableReadNode { .. } => {
                let held = receiver
                    .as_local_variable_read_node()
                    .and_then(|read| Self::local_type(&name_of(&read.name()), ctx));
                match held {
                    Some((kind, path)) => Receiver::of(kind, Some(path)),
                    None => Receiver::of(ReceiverKind::Unknown, None),
                }
            }
            Node::InstanceVariableReadNode { .. } => Receiver {
                kind: ReceiverKind::Unknown,
                path: None,
                ivar: receiver.as_instance_variable_read_node().map(|read| name_of(&read.name())),
            },
            _ => {
                if let Some(class) = literal_class(receiver) {
                    Receiver::of(ReceiverKind::Literal, Some(format!("::{class}")))
                } else if let Some(path) = Self::class_path(receiver, ctx) {
                    Receiver::of(ReceiverKind::Const, Some(path))
                } else if let Some(path) = Self::instance_path(receiver, ctx) {
                    Receiver::of(ReceiverKind::New, Some(path))
                } else {
                    Receiver::of(ReceiverKind::Unknown, None)
                }
            }
        }
    }

    /// Note the literal member a reflective call asks for.
    fn record_member(
        &mut self,
        node: &Node<'_>,
        name: &str,
        member: String,
        receiver: Option<&Node<'_>>,
        at: usize,
        ctx: &Ctx,
    ) {
        match name {
            "respond_to?"
            | "method_defined?"
            | "public_method_defined?"
            | "private_method_defined?"
            | "protected_method_defined?" => {}
            // The returned object runs the named method.
            "method" | "public_method" | "instance_method" | "public_instance_method" => {
                let instance = name.ends_with("instance_method");
                if !instance || self.calls[at].receiver_kind == ReceiverKind::Const {
                    let fetched = self.record_plain_call(node, &member, receiver, None, ctx);
                    let call = &mut self.calls[fetched];
                    call.bypass_visibility = !name.starts_with("public");
                    if instance {
                        call.receiver_kind = ReceiverKind::New;
                        call.target = call.target.take().map(|target| {
                            let scope = target.len() - member.len() - 1;
                            format!("{}#{member}", &target[..scope])
                        });
                    }
                }
            }
            "const_defined?" | "const_get" if member.contains("::") => {
                // Every segment is looked up in the one before it.
                let mut step = self.calls[at].clone();
                if step.receiver_kind != ReceiverKind::Const || member.starts_with("::") {
                    return;
                }
                let mut path = step.receiver_path.take().unwrap_or_default();
                for (depth, segment) in member.split("::").enumerate() {
                    step.receiver_path = Some(path.clone());
                    step.member_name = Some(segment.to_string());
                    path = format!("{path}::{segment}");
                    if depth == 0 {
                        self.calls[at] = step.clone();
                    } else {
                        self.calls.push(step.clone());
                    }
                }
                return;
            }
            "const_defined?" | "const_get" => {}
            _ => return,
        }
        self.calls[at].member_name = Some(member);
    }

    /// What a call loads. Only a literal path is followed: `require
    /// "a/#{name}"` names no file, and is recorded as a load the model cannot
    /// follow. So is anything that can load a file by a computed name:
    /// `load`, a computed `autoload`, a computed `const_get`.
    fn note_load(
        &mut self,
        node: &Node<'_>,
        method: &str,
        receiver: Option<&Node<'_>>,
        args: &[Node<'_>],
        ctx: &Ctx,
    ) {
        let bare = receiver.is_none_or(|receiver| receiver.as_self_node().is_some());
        let named = |name: &str| {
            receiver.is_some_and(|receiver| text(receiver).trim_start_matches("::") == name)
        };
        if let Some(receiver) = receiver.filter(|receiver| is_constant(receiver)) {
            self.note_loader(receiver);
        }
        let path = args.last().filter(|path| path.as_string_node().is_some()).and_then(literal);
        let beside = args
            .first()
            .filter(|_| args.len() == 1 || (method == "load" && args.len() == 2))
            .and_then(anchored);
        match method {
            "require" | "require_relative" | "load" if bare || named("Kernel") => match path {
                _ if beside.is_some() => {
                    self.requires.extend(beside.map(|path| RequireRecord { path, relative: true }));
                }
                Some(path) if method != "load" && args.len() == 1 => {
                    self.requires
                        .push(RequireRecord { path, relative: method == "require_relative" });
                }
                _ => self.dynamic_load(method, node),
            },
            // It requires each gem by its name, which the model does not know.
            "require" if named("Bundler") => self.dynamic_load("Bundler.require", node),
            "autoload" => {
                let owner = if bare {
                    Some(ctx.scope.clone())
                } else {
                    receiver
                        .filter(|receiver| is_constant(receiver))
                        .map(|receiver| Some(text(receiver).trim_start_matches("::").to_string()))
                };
                match (owner, args.first().and_then(literal), path) {
                    (Some(owner), Some(constant), Some(path)) if args.len() == 2 => {
                        let constant = match owner {
                            Some(owner) => format!("{owner}::{constant}"),
                            None => constant,
                        };
                        self.autoloads.push(AutoloadRecord { constant, path });
                    }
                    _ => self.dynamic_load(method, node),
                }
            }
            "const_get" if args.first().and_then(literal).is_none() => {
                self.dynamic_load(method, node);
            }
            _ => {}
        }
    }

    /// Zeitwerk loads files by the constants they are named for.
    fn note_loader(&mut self, constant: &Node<'_>) {
        if text(constant).trim_start_matches("::").split("::").next() == Some("Zeitwerk") {
            self.dynamic_load("Zeitwerk", constant);
        }
    }

    fn dynamic_load(&mut self, kind: &str, node: &Node<'_>) {
        self.dynamic_loads.push(format!("{kind} at {}:{}", self.file, Self::line(node)));
    }

    fn record_call(
        &mut self,
        call: &CallNode<'_>,
        method: &str,
        receiver: Option<&Node<'_>>,
        ctx: &mut Ctx,
    ) {
        let node = call.as_node();
        let mut name = method.to_string();
        let mut args = arguments(call);
        let mut dynamic = None;
        let first_literal = args.first().and_then(literal);
        self.note_load(&node, method, receiver, &args, ctx);
        if method == "const_get"
            && args.len() == 1
            && let Some(owner) = receiver.filter(|r| is_constant(r))
            && let Some(key) =
                first_literal.as_deref().filter(|k| k.starts_with(char::is_uppercase))
        {
            let path = format!("{}::{key}", text(owner));
            let mut site = self.call_site(&node, ctx);
            site.name = key.to_owned();
            site.target = Some(path.trim_start_matches("::").to_owned());
            site.dispatch = Dispatch::Constant;
            site.receiver_kind = ReceiverKind::Const;
            site.receiver_path = Some(path);
            self.calls.push(site);
            // Keep the method call too: a class can override const_get.
        }
        if SEND_METHODS.contains(&method) {
            match first_literal {
                Some(literal) => {
                    name = literal;
                    args.remove(0);
                }
                None => dynamic = Some(method),
            }
        } else if EVAL_METHODS.contains(&method) {
            // `instance_eval(&block)` only forwards a block; a string argument is code.
            dynamic = (!args.is_empty()).then_some(method);
        } else if LOOKUP_METHODS.contains(&method) {
            dynamic = (!args.is_empty() && first_literal.is_none()).then_some(method);
        } else if matches!(method, "define_method" | "define_singleton_method" | "alias_method") {
            return self.escape(method, &node, None, ctx.scope.clone(), None);
        }
        if IGNORED_CALLS.contains(&name.as_str()) && receiver.is_none() {
            return;
        }
        if method == "using"
            && receiver.is_none()
            && let [module] = args.as_slice()
            && is_constant(module)
        {
            // Refinements change what calls in this file resolve to.
            let mut site = self.call_site(&node, ctx);
            site.name = "using".to_string();
            site.receiver_kind = ReceiverKind::Const;
            site.receiver_path = Some(text(module));
            self.escape_sites.insert(self.escapes.len(), site);
            self.escape("using", &node, ctx.owner.clone(), ctx.scope.clone(), None);
        }
        let shape = shape(&args);
        let arg_types =
            (name == "new" && shape.is_some()).then(|| Self::argument_types(&args, ctx));
        let at = self.record_plain_call(&node, &name, receiver, shape.clone(), ctx);
        self.calls[at].arg_types = arg_types;
        self.calls[at].bypass_visibility = matches!(method, "send" | "__send__");
        // `a != b` and `a !~ b` are `==` and `=~` unless overridden.
        let negated = match name.as_str() {
            "!=" => Some("=="),
            "!~" => Some("=~"),
            _ => None,
        };
        if let Some(negated) = negated {
            self.record_plain_call(&node, negated, receiver, shape, ctx);
        }
        if let Some(member) = args.first().and_then(literal) {
            self.record_member(&node, &name, member, receiver, at, ctx);
        }
        if let Some(kind) = dynamic {
            self.escape(kind, &node, ctx.owner.clone(), ctx.scope.clone(), Some(at));
        }
    }

    fn escape(
        &mut self,
        kind: &str,
        node: &Node<'_>,
        owner: Option<String>,
        scope: Option<String>,
        call: Option<usize>,
    ) {
        self.escapes.push(DynamicEscape {
            kind: kind.to_string(),
            file: self.file.to_string(),
            line: Self::line(node),
            snippet: text(node).lines().next().unwrap_or("").trim().to_string(),
            owner,
            scope,
            call: None,
        });
        self.escape_calls.push(call);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn extract(source: &str) -> FileFacts {
        let facts = extract_symbol_facts(source, "x.rb");
        assert!(facts.parse_errors.is_empty(), "{:?}", facts.parse_errors);
        facts
    }

    fn symbol<'f>(facts: &'f FileFacts, id: &str) -> &'f SymbolRecord {
        facts
            .symbols
            .iter()
            .find(|symbol| symbol.id == id)
            .unwrap_or_else(|| panic!("missing {id} in {:?}", ids(facts)))
    }

    fn ids(facts: &FileFacts) -> Vec<&str> {
        facts.symbols.iter().map(|symbol| symbol.id.as_str()).collect()
    }

    #[test]
    fn records_scopes_with_nesting_and_ancestry() {
        let facts = extract(
            "module Outer\n  class Inner < Base\n    include Mixin\n    extend self\n    prepend ::Top\n    class << self\n      include Singleton\n    end\n  end\nend\n",
        );
        let inner = facts.scopes.iter().find(|scope| scope.id == "Outer::Inner").unwrap();
        assert_eq!(inner.kind, "class");
        assert_eq!(inner.superclass.as_deref(), Some("Base"));
        assert_eq!(inner.includes, ["Mixin"]);
        assert_eq!(inner.extends, ["::Outer::Inner", "Singleton"]);
        assert_eq!(inner.prepends, ["::Top"]);
        assert_eq!(inner.nesting, ["Outer"]);
    }

    #[test]
    fn reads_the_block_of_class_new_and_module_new_as_a_body() {
        let facts = extract(
            "module Outer\n  Named = Class.new(Base) do\n    include Mixin\n    def go; end\n  end\n  Class.new do\n    extend Macros\n    macro :a\n  end\n  Module.new { def help; end }\n  def build\n    Class.new { def inner; end }\n  end\nend\n",
        );
        let scope = |id: &str| facts.scopes.iter().find(|scope| scope.id == id).unwrap();
        let mut ids: Vec<&str> = facts.scopes.iter().map(|scope| scope.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["<class x.rb Outer 1>", "<module x.rb Outer 2>", "Outer", "Outer::Named"]);
        let named = scope("Outer::Named");
        assert_eq!(named.kind, "class");
        assert_eq!(named.superclass.as_deref(), Some("Base"));
        assert_eq!(named.includes, ["Mixin"]);
        assert_eq!(named.nesting, ["Outer"]);
        let anonymous = scope("<class x.rb Outer 1>");
        assert_eq!((anonymous.kind.as_str(), anonymous.superclass.as_deref()), ("class", None));
        assert_eq!(anonymous.extends, ["Macros"]);
        assert_eq!(scope("<module x.rb Outer 2>").kind, "module");
        symbol(&facts, "Outer::Named#go");
        symbol(&facts, "<module x.rb Outer 2>#help");
        let call = facts.calls.iter().find(|call| call.name == "macro").unwrap();
        assert_eq!(call.self_scope.as_deref(), Some("<class x.rb Outer 1>"));
        assert!(call.self_singleton);
        assert_eq!(call.nesting, ["Outer"]);
        // Inside a method the block is not read as a class body.
        symbol(&facts, "Outer#inner");
    }

    #[test]
    fn records_what_a_file_loads_and_what_it_loads_by_a_computed_name() {
        let facts = extract(
            "require \"a/b\"\nrequire_relative \"c\"\nKernel.require \"d\"\nrequire name\nload \"e.rb\"\nBundler.require(:default)\nmodule Dep\n  autoload :One, \"dep/one\"\n  Other.autoload(\"Two\", \"dep/two\")\n  autoload name, \"dep/x\"\n  loader = Zeitwerk::Loader.for_gem\n  const_get(:Fixed)\n  const_get(name)\nend\nautoload :Top, \"top\"\nKernel.load(\"#{__dir__}/lib/v.rb\", mod)\nrequire \"#{__dir__}/#{name}\"\n",
        );
        let requires: Vec<(&str, bool)> =
            facts.requires.iter().map(|record| (record.path.as_str(), record.relative)).collect();
        assert_eq!(requires, [("a/b", false), ("c", true), ("d", false), ("lib/v.rb", true)]);
        let autoloads: Vec<(&str, &str)> = facts
            .autoloads
            .iter()
            .map(|record| (record.constant.as_str(), record.path.as_str()))
            .collect();
        assert_eq!(autoloads, [("Dep::One", "dep/one"), ("Other::Two", "dep/two"), ("Top", "top")]);
        assert_eq!(
            facts.dynamic_loads,
            [
                "require at x.rb:4",
                "load at x.rb:5",
                "Bundler.require at x.rb:6",
                "autoload at x.rb:10",
                "Zeitwerk at x.rb:11",
                "const_get at x.rb:13",
                "require at x.rb:17"
            ]
        );
    }

    #[test]
    fn records_the_global_variables_a_file_reads_and_assigns() {
        let facts = extract(
            "$seen = 1\n$count += 1\n$memo ||= {}\n$first, rest = list\nputs $stderr, $seen, $-w, $!\nalias $new $old\n",
        );
        assert_eq!(facts.global_writes, ["$count", "$first", "$memo", "$seen"]);
        assert_eq!(facts.global_reads, ["$!", "$-w", "$new", "$old", "$seen", "$stderr"]);
    }

    #[test]
    fn records_what_comments_and_private_constant_say_about_declarations() {
        let facts = extract(
            "# Kept apart.\n\n# @api private\nmodule Lib\n  # Sizes things.\n  # @deprecated use {#count}\n  def size; end\n\n  def b; end # :nodoc:\n\n  # @privateer is not a tag\n  def c; end\n  LIMIT = 1 # @private\n  class Inner; end\n  class Shown; end\n  private_constant :Inner, :Shown\n  public_constant :Shown\nend\n",
        );
        let found: Vec<(&str, &str)> =
            facts.tags.iter().map(|record| (record.id.as_str(), record.tag.as_str())).collect();
        assert_eq!(
            found,
            [
                ("Lib", "private"),
                ("Lib#b", "private"),
                ("Lib#size", "deprecated"),
                ("Lib::Inner", "private"),
                ("Lib::LIMIT", "private")
            ]
        );
    }

    #[test]
    fn types_described_class_and_locals_that_hold_a_class() {
        let facts = extract(
            "RSpec.describe Dep::Base do\n  context 'built' do\n    it { described_class.make }\n    it { described_class.new.run }\n  end\nend\nklass = Dep::Base\nklass.hold\nsub = Class.new(Dep::Base)\nsub.new.go\nbuilt = Class.new { def own; end }\nbuilt.name\ndescribed_class.stray\n",
        );
        for (name, kind, path) in [
            ("make", ReceiverKind::Const, Some("Dep::Base")),
            ("run", ReceiverKind::New, Some("Dep::Base")),
            ("hold", ReceiverKind::Const, Some("Dep::Base")),
            ("go", ReceiverKind::New, Some("Dep::Base")),
            ("name", ReceiverKind::Const, Some("::<class x.rb main 1>")),
            ("stray", ReceiverKind::Unknown, None),
        ] {
            let call = facts.calls.iter().find(|call| call.name == name).unwrap();
            assert_eq!((call.receiver_kind, call.receiver_path.as_deref()), (kind, path), "{name}");
        }
    }

    #[test]
    fn records_methods_with_visibility_and_canonical_signatures() {
        let facts = extract(
            "class A\n  def initialize(a, b = 1, *rest, k:, o: 2, **opts, &blk); end\n  def self.build(...) = new(...)\n  private\n  def hidden; end\n  public def shown; end\n  private_class_method def self.secret; end\n  class << self\n    def meta; end\n    private\n    def meta_hidden; end\n  end\nend\ndef top; end\n",
        );
        assert_eq!(symbol(&facts, "A#initialize").signature, "(_, _=?, *, k:, o:?, **)");
        assert_eq!(symbol(&facts, "A.build").signature, "(*, **)");
        let exported: Vec<(&str, bool)> =
            facts.symbols.iter().map(|symbol| (symbol.id.as_str(), symbol.exported)).collect();
        assert_eq!(
            exported,
            [
                ("A#initialize", false),
                ("A.build", true),
                ("A#hidden", false),
                ("A#shown", true),
                ("A.secret", false),
                ("A.meta", true),
                ("A.meta_hidden", false),
                ("top", false),
            ]
        );
    }

    #[test]
    fn models_declaration_macros_instead_of_treating_them_as_dynamic() {
        let facts = extract(
            "module U\n  module_function\n  def helper; end\nend\nclass A\n  X = 1\n  private_constant :X\n  attr_accessor :name\n  private attr_reader :secret\n  alias_method :title, :name\n  alias label name\n  define_method(:made) { |x| x }\n  def_delegators :@list, :size, :each\n  if RUBY_VERSION > \"3\"\n    def conditional; end\n  end\nend\nP = Struct.new(:a) do\n  def extra; end\nend\nD = Data.define(:b)\n",
        );
        assert!(facts.dynamic_escapes.is_empty(), "{:?}", facts.dynamic_escapes);
        let found = ids(&facts);
        for id in [
            "U#helper",
            "U.helper",
            "A::X",
            "A#name",
            "A#name=",
            "A#secret",
            "A#title",
            "A#label",
            "A#made",
            "A#size",
            "A#each",
            "A#conditional",
            "P",
            "P#a",
            "P#a=",
            "P#extra",
            "D",
            "D#b",
        ] {
            assert!(found.contains(&id), "missing {id} in {found:?}");
        }
        assert!(!found.contains(&"D#b=") && !found.contains(&"extra"), "{found:?}");
        assert_eq!(symbol(&facts, "U.helper").alias_of.as_deref(), Some("U#helper"));
        assert!(!symbol(&facts, "U#helper").exported);
        assert!(!symbol(&facts, "A::X").exported);
        assert!(!symbol(&facts, "A#secret").exported);
        assert_eq!(symbol(&facts, "A#title").alias_of.as_deref(), Some("A#name"));
        assert_eq!(symbol(&facts, "A#made").signature, "(_)");
        assert!(symbol(&facts, "A#size").parameters.is_none());
    }

    #[test]
    fn records_the_calls_ruby_makes_on_its_own() {
        let facts = extract(
            "class C < Base\n  include Mixin\n\n  def run(list, other)\n    text = \"#{Dep.new}\"\n    for item in list do item end\n    total = Dep.new\n    total += 1\n    list.map(&:name)\n    [*other, text != other, -total, total.()]\n  end\nend\n",
        );
        let has = |name: &str, kind: ReceiverKind, path: Option<&str>| {
            facts.calls.iter().any(|call| {
                call.name == name
                    && call.receiver_kind == kind
                    && call.receiver_path.as_deref() == path
            })
        };
        assert!(has("inherited", ReceiverKind::Const, Some("Base")));
        assert!(has("included", ReceiverKind::Const, Some("Mixin")));
        assert!(has("to_s", ReceiverKind::New, Some("Dep")));
        assert!(has("each", ReceiverKind::Unknown, None));
        assert!(has("+", ReceiverKind::New, Some("Dep")));
        assert!(has("name", ReceiverKind::Unknown, None));
        assert!(has("to_a", ReceiverKind::Unknown, None));
        assert!(has("==", ReceiverKind::Unknown, None));
        // `total += 1` rebinds the local, so its type is no longer known.
        assert!(has("-@", ReceiverKind::Unknown, None));
        assert!(has("call", ReceiverKind::Unknown, None));
    }

    #[test]
    fn fingerprints_load_time_statements_and_marks_protected_methods() {
        let facts = extract(
            "setup!\nclass C\n  attr_reader :name\n  register :c\n  LIMIT = compute\n\n  protected\n\n  def peer; end\nend\n",
        );
        let mut scopes: Vec<_> = facts.scopes.iter().map(|scope| scope.id.as_str()).collect();
        scopes.sort_unstable();
        assert_eq!(scopes, ["<main>", "C"]);
        assert!(facts.scopes.iter().all(|scope| scope.body_fingerprint.is_some()));
        let plain = extract("class C\n  attr_reader :name\n  LIMIT = 1\nend\n");
        assert_eq!(plain.scopes[0].body_fingerprint, None);
        assert!(symbol(&facts, "C#peer").body_fingerprint.ends_with(":protected"));
        let compute = facts.calls.iter().find(|call| call.name == "compute").unwrap();
        assert_eq!(compute.owner.as_deref(), Some("C::LIMIT"));
    }

    #[test]
    fn classifies_call_receivers() {
        let facts = extract(
            "class C < Base\n  def initialize\n    @client = Dep::Client.new\n  end\n\n  def run(arg)\n    local = Dep::Worker.new(1)\n    local.work\n    @client.get\n    helper\n    arg.unknown\n    \"text\".upcase\n    Dep.configure(a: 1)\n    Dep::Client.new.close\n    super\n  end\nend\n",
        );
        let call = |name: &str| {
            facts
                .calls
                .iter()
                .find(|call| call.name == name && call.owner.as_deref() == Some("C#run"))
                .unwrap_or_else(|| panic!("missing call {name}"))
        };
        let receiver = |name: &str| (call(name).receiver_kind, call(name).receiver_path.clone());
        assert_eq!(receiver("work"), (ReceiverKind::New, Some("Dep::Worker".into())));
        assert_eq!(receiver("get"), (ReceiverKind::New, Some("Dep::Client".into())));
        assert_eq!(receiver("helper"), (ReceiverKind::Current, None));
        assert_eq!(receiver("unknown"), (ReceiverKind::Unknown, None));
        assert_eq!(receiver("upcase"), (ReceiverKind::Literal, Some("::String".to_string())));
        assert_eq!(receiver("configure"), (ReceiverKind::Const, Some("Dep".into())));
        assert_eq!(receiver("close"), (ReceiverKind::New, Some("Dep::Client".into())));
        assert_eq!(call("run").dispatch, Dispatch::Super);
        let configure = call("configure").arguments.clone().unwrap();
        assert_eq!((configure.positional, configure.keywords), (0, vec!["a".to_string()]));
        let helper = call("helper");
        assert_eq!(helper.self_scope.as_deref(), Some("C"));
        assert!(!helper.self_singleton);
        assert_eq!(helper.nesting, ["C"]);
    }

    #[test]
    fn records_constant_references_once_per_path() {
        let facts = extract("class A < Dep::Base; rescue_from Dep::Error; Dep::Util.call; end");
        let constants: Vec<&str> = facts
            .calls
            .iter()
            .filter(|call| call.dispatch == Dispatch::Constant)
            .filter_map(|call| call.receiver_path.as_deref())
            .collect();
        assert_eq!(constants, ["Dep::Base", "Dep::Error"]);
    }

    #[test]
    fn resolves_literal_sends_and_flags_only_unresolvable_dynamic_dispatch() {
        let facts = extract(
            "class A\n  def run(name)\n    send(:literal, 1)\n    public_send(name)\n    instance_eval { helper }\n    eval(\"code\")\n    Object.const_get(:Known)\n    Object.const_get(name)\n  end\n  names.each { |n| define_method(n) {} }\n  def method_missing(name, *args) = super\nend\n",
        );
        let literal = facts.calls.iter().find(|call| call.name == "literal").unwrap();
        assert_eq!(literal.arguments.as_ref().unwrap().positional, 1);
        let escapes: Vec<(&str, Option<&str>, Option<&str>)> = facts
            .dynamic_escapes
            .iter()
            .map(|escape| (escape.kind.as_str(), escape.owner.as_deref(), escape.scope.as_deref()))
            .collect();
        assert_eq!(
            escapes,
            [
                ("public_send", Some("A#run"), Some("A")),
                ("eval", Some("A#run"), Some("A")),
                ("const_get", Some("A#run"), Some("A")),
                ("define_method", None, Some("A")),
                ("method_missing", None, Some("A")),
            ]
        );
    }

    #[test]
    fn locals_and_string_contents_are_not_calls() {
        let facts = extract(
            "class Calc\n  def add(a, b)\n    # comment\n    total = a + b\n    [total].each { |item| item }\n    \"send eval const_get\"\n  rescue => error\n    error\n  end\nend\n",
        );
        assert!(facts.dynamic_escapes.is_empty());
        let bare: Vec<&str> = facts
            .calls
            .iter()
            .filter(|call| call.receiver_kind == ReceiverKind::Current)
            .map(|call| call.name.as_str())
            .collect();
        assert!(bare.is_empty(), "{bare:?}");
    }

    #[test]
    fn fingerprints_bodies_without_comments() {
        let plain = extract("class A; def f(a); a + 1; end; end");
        let noisy = extract("class A\n  # doc\n  def f(a)\n    a + 1 # why\n  end\nend\n");
        let other = extract("class A; def f(a); a - 1; end; end");
        let fingerprint = |facts: &FileFacts| symbol(facts, "A#f").body_fingerprint.clone();
        assert_eq!(fingerprint(&noisy), fingerprint(&plain));
        assert_ne!(fingerprint(&other), fingerprint(&plain));
    }

    #[test]
    fn invalid_source_yields_parse_errors_and_no_facts() {
        let facts = extract_symbol_facts("class A; def", "x.rb");
        assert!(!facts.parse_errors.is_empty());
        assert!(facts.symbols.is_empty() && facts.calls.is_empty());
    }
}
