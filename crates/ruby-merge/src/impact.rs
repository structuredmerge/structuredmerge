//! Ruby fact extraction for `ast_merge::impact`, built on
//! `tree_haver::parse_normalized_with_language_pack` (TSLP) and
//! `NormalizedTreeIndex::canonical_ast_fingerprint`.
//!
//! One pass over the tree records declared scopes with their ancestry,
//! declared symbols, call sites with what is statically known about their
//! receiver, and the constructs the static model cannot follow. It mirrors
//! `Prism::Merge::ImpactExtractor` in the Ruby implementation.

use ast_merge::impact::{
    CallShape, CallSite, CallableSignature, Dispatch, DynamicEscape, FileFacts, ReceiverKind,
    ScopeRecord, SymbolRecord,
};
use std::collections::{BTreeSet, HashMap, HashSet};
use tree_haver::{
    NormalizedTreeIndex, NormalizedTreeNode, ParserRequest, parse_normalized_with_language_pack,
};

const SEND_METHODS: &[&str] = &["send", "public_send", "__send__"];
const EVAL_METHODS: &[&str] = &["eval", "instance_eval", "class_eval", "module_eval"];
const LOOKUP_METHODS: &[&str] =
    &["const_get", "method", "public_method", "instance_method", "constantize", "safe_constantize"];
/// Fingerprint of a method removed with `undef`.
const UNDEFINED: &str = "undefined";
const IGNORED_CALLS: &[&str] = &["require", "require_relative"];
const PRIVATE_BY_DEFAULT: &[&str] =
    &["initialize", "initialize_copy", "method_missing", "respond_to_missing?"];
const ATTRIBUTE_MACROS: &[&str] = &["attr_reader", "attr_writer", "attr_accessor", "attr"];
const LITERAL_KINDS: &[&str] = &[
    "string",
    "simple_symbol",
    "delimited_symbol",
    "integer",
    "float",
    "rational",
    "complex",
    "array",
    "hash",
    "range",
    "regex",
    "true",
    "false",
    "nil",
    "lambda",
    "string_array",
    "symbol_array",
    "heredoc_beginning",
    "character",
];
/// Binary operators that are method calls on the left operand.
const OPERATOR_METHODS: &[&str] = &[
    "+", "-", "*", "/", "%", "**", "==", "!=", "<", ">", "<=", ">=", "<=>", "===", "=~", "<<",
    ">>", "&", "|", "^",
];

/// Extract scopes, symbols, call sites and dynamic escapes from Ruby source.
pub fn extract_symbol_facts(source: &str, file: &str) -> FileFacts {
    let parsed = parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: "ruby".to_string(),
        dialect: Some("ruby".to_string()),
    });

    let mut facts =
        FileFacts { file: file.to_string(), language: "ruby".to_string(), ..Default::default() };

    if !parsed.ok {
        facts.parse_errors.extend(parsed.diagnostics.iter().cloned());
        if facts.parse_errors.is_empty() {
            facts.parse_errors.push("TreeHaver could not parse Ruby source".to_string());
        }
        return facts;
    }

    let index = match NormalizedTreeIndex::new(&parsed.nodes) {
        Ok(idx) => idx,
        Err(err) => {
            facts.parse_errors.push(err);
            return facts;
        }
    };
    let root = match index.root(&parsed.root_id) {
        Ok(root) => root,
        Err(err) => {
            facts.parse_errors.push(err);
            return facts;
        }
    };

    let mut walker = Walker::new(&index, file);
    let mut ctx = Ctx::default();
    walker.visit(root, &mut ctx);
    walker.finish(&mut facts);
    facts
}

type Node<'a> = &'a NormalizedTreeNode;

/// Mixins declared in one class body: include, extend, prepend.
#[derive(Default)]
struct Mixins {
    include: Vec<String>,
    extend: Vec<String>,
    prepend: Vec<String>,
}

/// Per class-body mutable state.
struct BodyState {
    public: bool,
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
    locals: HashMap<String, Option<String>>,
    state: usize,
}

type IvarKey = (Option<String>, bool, String);

struct Walker<'a> {
    index: &'a NormalizedTreeIndex<'a>,
    file: &'a str,
    symbols: Vec<SymbolRecord>,
    scopes: Vec<ScopeRecord>,
    calls: Vec<CallSite>,
    escapes: Vec<DynamicEscape>,
    /// For each escape, the index of the call it was raised for.
    escape_calls: Vec<Option<usize>>,
    /// Calls whose receiver is an instance variable, settled in `finish`.
    ivar_calls: Vec<(usize, IvarKey)>,
    ivars: HashMap<IvarKey, BTreeSet<Option<String>>>,
    states: Vec<BodyState>,
    mixins: Vec<Mixins>,
}

impl<'a> Walker<'a> {
    fn new(index: &'a NormalizedTreeIndex<'a>, file: &'a str) -> Self {
        Self {
            index,
            file,
            symbols: Vec::new(),
            scopes: Vec::new(),
            calls: Vec::new(),
            escapes: Vec::new(),
            escape_calls: Vec::new(),
            ivar_calls: Vec::new(),
            ivars: HashMap::new(),
            states: vec![BodyState { public: true, module_function: false, mixins: 0 }],
            mixins: vec![Mixins::default()],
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
        for (escape, at) in self.escapes.iter_mut().zip(&self.escape_calls) {
            escape.call = at.map(|at| self.calls[at].clone());
        }
        facts.symbols = self.symbols;
        facts.scopes = self.scopes;
        facts.calls = self.calls;
        facts.dynamic_escapes = self.escapes;
    }

    fn children(&self, node: Node<'_>) -> Vec<Node<'a>> {
        self.index.children(node)
    }

    fn named_children(&self, node: Node<'_>) -> Vec<Node<'a>> {
        self.children(node).into_iter().filter(|c| c.named && c.kind != "comment").collect()
    }

    fn field(&self, node: Node<'_>, field: &str) -> Option<Node<'a>> {
        self.children(node).into_iter().find(|c| c.field_name.as_deref() == Some(field))
    }

    fn line(node: Node<'_>) -> usize {
        node.span.start_point.row + 1
    }

    fn text(node: Node<'_>) -> &str {
        node.source_fragment.trim()
    }

    fn visit_children(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        for child in self.children(node) {
            self.visit(child, ctx);
        }
    }

    fn visit(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        match node.kind.as_str() {
            "class" | "module" => self.visit_scope(node, ctx),
            "singleton_class" => self.visit_singleton_class(node, ctx),
            "method" | "singleton_method" => {
                self.visit_def(node, ctx, None);
            }
            "call" => self.visit_call(node, ctx),
            "alias" => self.visit_alias(node, ctx),
            "assignment" | "operator_assignment" => self.visit_assignment(node, ctx),
            "constant" | "scope_resolution" => self.visit_constant(node, ctx),
            "super" => self.record_super(node, None, ctx),
            "identifier" => self.visit_identifier(node, ctx),
            "element_reference" => {
                let object = self.field(node, "object");
                let positional =
                    self.named_children(node).len().saturating_sub(usize::from(object.is_some()));
                let shape = CallShape { positional, keywords: vec![] };
                self.record_plain_call(node, "[]", object, Some(shape), ctx);
                self.visit_except_constant_receiver(node, object, ctx);
            }
            "binary" => {
                let operator = self.field(node, "operator").map(|op| op.kind.clone());
                if let Some(operator) =
                    operator.filter(|op| OPERATOR_METHODS.contains(&op.as_str()))
                {
                    let shape = CallShape { positional: 1, keywords: vec![] };
                    let left = self.field(node, "left");
                    self.record_plain_call(node, &operator, left, Some(shape), ctx);
                    self.visit_except_constant_receiver(node, left, ctx);
                } else {
                    self.visit_children(node, ctx);
                }
            }
            "block" | "do_block" | "lambda" => self.visit_block(node, ctx),
            "exception_variable" | "left_assignment_list" => {
                for name in self.binding_names(node) {
                    ctx.locals.insert(name, None);
                }
            }
            "pair" => {
                if let Some(value) = self.field(node, "value") {
                    self.visit(value, ctx);
                }
            }
            "undef" => {
                if ctx.scope.is_some() && ctx.owner.is_none() {
                    for name in self.named_children(node) {
                        let name = Self::text(name).trim_start_matches(':').to_string();
                        self.undefine(node, &name, true, ctx);
                    }
                }
            }
            "simple_symbol" | "hash_key_symbol" | "string_content" | "comment" => {}
            _ => self.visit_children(node, ctx),
        }
    }

    fn visit_block(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let mut inner = ctx.clone();
        inner.in_block = true;
        if let Some(parameters) = self.field(node, "parameters") {
            for name in self.binding_names(parameters) {
                inner.locals.insert(name, None);
            }
            self.visit_parameter_defaults(parameters, &mut inner);
        }
        if let Some(body) = self.field(node, "body") {
            if matches!(body.kind.as_str(), "block" | "do_block") {
                // A lambda's body is its block.
                self.visit_children(body, &mut inner);
            } else {
                self.visit(body, &mut inner);
            }
        }
    }

    /// Names bound by a parameter list, exception variable or multiple assignment.
    fn binding_names(&self, node: Node<'_>) -> Vec<String> {
        if node.kind == "identifier" {
            return vec![Self::text(node).to_string()];
        }
        self.children(node)
            .into_iter()
            .filter(|child| child.field_name.as_deref() != Some("value"))
            .flat_map(|child| self.binding_names(child))
            .collect()
    }

    fn visit_parameter_defaults(&mut self, parameters: Node<'_>, ctx: &mut Ctx) {
        for parameter in self.children(parameters) {
            if let Some(value) = self.field(parameter, "value") {
                self.visit(value, ctx);
            }
        }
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

    /// A constant path made only of constants (`A`, `A::B`, `::A`).
    fn is_constant(&self, node: Node<'_>) -> bool {
        match node.kind.as_str() {
            "constant" => true,
            "scope_resolution" => {
                self.field(node, "scope").is_none_or(|scope| self.is_constant(scope))
            }
            _ => false,
        }
    }

    fn constructed_constant(&self, node: Node<'_>) -> Option<String> {
        if node.kind != "call" || Self::text(self.field(node, "method")?) != "new" {
            return None;
        }
        let receiver = self.field(node, "receiver")?;
        self.is_constant(receiver).then(|| Self::text(receiver).to_string())
    }

    fn open_scope(
        &mut self,
        id: &str,
        kind: &str,
        superclass: Option<String>,
        node: Node<'_>,
        ctx: &Ctx,
    ) -> Ctx {
        self.mixins.push(Mixins::default());
        self.states.push(BodyState {
            public: true,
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
            ..Ctx::default()
        }
    }

    /// Copy the mixins gathered while walking a body onto its scope record.
    fn close_scope(&mut self, at: usize, inner: &Ctx) {
        let mixins = std::mem::take(&mut self.mixins[self.states[inner.state].mixins]);
        let scope = &mut self.scopes[at];
        scope.includes = mixins.include;
        scope.extends = mixins.extend;
        scope.prepends = mixins.prepend;
    }

    fn visit_scope(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let Some(name) = self.field(node, "name") else {
            return self.visit_children(node, ctx);
        };
        let id = Self::qualify(Self::text(name), ctx);
        let mut superclass = None;
        let mut generated = None;
        if let Some(parent) = self
            .field(node, "superclass")
            .and_then(|sup| self.named_children(sup).into_iter().next())
        {
            if self.is_constant(parent) {
                superclass = Some(Self::text(parent).to_string());
                self.visit(parent, ctx);
            } else if let Some(base) = self.generated_base(parent) {
                superclass = Some(base.to_string());
                generated = Some((parent, base));
            } else {
                superclass = Some("<dynamic>".to_string());
                self.visit(parent, ctx);
            }
        }
        let kind = if node.kind == "class" { "class" } else { "module" };
        let mut inner = self.open_scope(&id, kind, superclass, node, ctx);
        let at = self.scopes.len() - 1;
        if let Some((call, base)) = generated {
            self.visit_generated_class(call, base, &id, ctx, &mut inner);
        }
        if let Some(body) = self.field(node, "body") {
            self.visit(body, &mut inner);
        }
        self.close_scope(at, &inner);
    }

    fn visit_singleton_class(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let on_self = self.field(node, "value").is_some_and(|value| value.kind == "self");
        if !on_self || ctx.scope.is_none() {
            return self.visit_children(node, ctx);
        }
        self.states.push(BodyState {
            public: true,
            module_function: false,
            mixins: self.states[ctx.state].mixins,
        });
        let mut inner = ctx.clone();
        inner.singleton = true;
        inner.state = self.states.len() - 1;
        if let Some(body) = self.field(node, "body") {
            self.visit(body, &mut inner);
        }
    }

    /// Returns the id of the declared method.
    fn visit_def(
        &mut self,
        node: Node<'_>,
        ctx: &mut Ctx,
        exported: Option<bool>,
    ) -> Option<String> {
        let name = Self::text(self.field(node, "name")?).to_string();
        let object = self.field(node, "object");
        let singleton = ctx.singleton || object.is_some();
        let scope = match object {
            Some(object) if object.kind != "self" => {
                Some(Self::text(object).trim_start_matches("::").to_string())
            }
            _ => ctx.scope.clone(),
        };
        let id = Self::method_id(scope.as_deref(), &name, singleton);
        let copy = self.states[ctx.state].module_function && !singleton && scope.is_some();
        let exported = exported.unwrap_or_else(|| {
            if object.is_some() {
                true
            } else if ctx.scope.is_none() || copy || PRIVATE_BY_DEFAULT.contains(&name.as_str()) {
                false
            } else {
                self.states[ctx.state].public
            }
        });
        let parameters = self.field(node, "parameters");
        let body = self.field(node, "body");
        let mut signature = self.signature_for(parameters);
        let record = SymbolRecord {
            id: id.clone(),
            name: name.clone(),
            kind: if singleton { "singleton_method" } else { "method" }.into(),
            owner: scope.clone().unwrap_or_default(),
            singleton,
            signature: signature.canonical(),
            body_fingerprint: self.callable_fingerprint(parameters, body, &mut signature),
            parameters: Some(signature),
            exported,
            file: self.file.to_string(),
            line: Self::line(node),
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
            self.escape("method_missing", node, None, ctx.scope.clone(), None);
        }

        let mut inner = Ctx {
            scope,
            owner: Some(id.clone()),
            owner_name: Some(name),
            self_singleton: singleton,
            in_block: false,
            locals: HashMap::new(),
            ..ctx.clone()
        };
        if let Some(parameters) = parameters {
            for local in self.binding_names(parameters) {
                inner.locals.insert(local, None);
            }
            self.visit_parameter_defaults(parameters, &mut inner);
        }
        if let Some(body) = body {
            self.visit(body, &mut inner);
        }
        Some(id)
    }

    fn signature_for(&self, parameters: Option<Node<'_>>) -> CallableSignature {
        let mut signature = CallableSignature::default();
        let Some(parameters) = parameters else {
            return signature;
        };
        for parameter in self.named_children(parameters) {
            match parameter.kind.as_str() {
                "identifier" | "destructured_parameter" => signature.required += 1,
                "optional_parameter" => signature.optional += 1,
                "splat_parameter" => signature.rest = true,
                "hash_splat_nil" => signature.reject_keywords = true,
                "hash_splat_parameter" => signature.keyword_rest = true,
                "forward_parameter" => {
                    signature.rest = true;
                    signature.keyword_rest = true;
                }
                "keyword_parameter" => {
                    let Some(name) = self.field(parameter, "name") else { continue };
                    let name = Self::text(name).to_string();
                    if self.field(parameter, "value").is_some() {
                        signature.optional_keywords.push(name);
                    } else {
                        signature.required_keywords.push(name);
                    }
                }
                _ => {}
            }
        }
        signature.required_keywords.sort();
        signature.optional_keywords.sort();
        signature
    }

    fn callable_fingerprint(
        &self,
        parameters: Option<Node<'_>>,
        body: Option<Node<'_>>,
        signature: &mut CallableSignature,
    ) -> String {
        let mut parts = vec![
            body.map_or_else(|| "empty".to_string(), |b| self.index.canonical_ast_fingerprint(b)),
        ];
        if let Some(parameters) = parameters {
            let mut names: HashSet<_> = body
                .into_iter()
                .flat_map(|b| std::iter::once(b).chain(self.index.descendants(b)))
                .filter(|n| n.kind == "identifier")
                .map(Self::text)
                .collect();
            for parameter in self.named_children(parameters) {
                if let Some(value) = self.field(parameter, "value") {
                    names.extend(
                        std::iter::once(value)
                            .chain(self.index.descendants(value))
                            .filter(|n| n.kind == "identifier")
                            .map(Self::text),
                    );
                }
            }
            // `binding` and `eval` can read any local by name.
            let reflective =
                ["binding", "eval", "instance_eval", "local_variable_get", "local_variables"]
                    .iter()
                    .any(|name| names.contains(name));
            let mut bindings = vec![];
            let mut position = 0;
            let mut optional = 0;
            for (order, parameter) in self.named_children(parameters).into_iter().enumerate() {
                let name = Self::text(self.field(parameter, "name").unwrap_or(parameter));
                if let Some(value) = self.field(parameter, "value") {
                    let key = if parameter.kind == "keyword_parameter" {
                        name.to_string()
                    } else {
                        let slot = optional;
                        optional += 1;
                        slot.to_string()
                    };
                    let inert = matches!(
                        value.kind.as_str(),
                        "integer" | "float" | "true" | "false" | "nil" | "simple_symbol"
                    ) || (value.kind == "string"
                        && !self
                            .index
                            .descendants(value)
                            .iter()
                            .any(|n| n.kind == "interpolation"));
                    if !inert || reflective || names.contains(name) {
                        let fp = self.index.canonical_ast_fingerprint(value);
                        signature
                            .defaults
                            .insert(key, if inert { fp } else { format!("{order}:{fp}") });
                    }
                }
                match parameter.kind.as_str() {
                    "block_parameter" if names.contains(name) => bindings.push(format!("&{name}")),
                    "destructured_parameter" => {
                        let shape = self.index.canonical_ast_fingerprint(parameter);
                        bindings.push(format!("{position}:{shape}"));
                        position += 1;
                    }
                    "identifier" | "optional_parameter" | "splat_parameter" => {
                        if names.contains(name) {
                            bindings.push(format!("{position}:{name}"));
                        }
                        position += 1;
                    }
                    _ => {}
                }
            }

            parts.extend(bindings);
        }
        parts.join(":")
    }

    fn arguments(&self, node: Node<'_>) -> Vec<Node<'a>> {
        self.field(node, "arguments").map(|args| self.named_children(args)).unwrap_or_default()
    }

    /// The text of a symbol or plain string literal.
    fn literal(&self, node: Node<'_>) -> Option<String> {
        match node.kind.as_str() {
            "simple_symbol" => Some(Self::text(node).trim_start_matches(':').to_string()),
            "hash_key_symbol" => Some(Self::text(node).to_string()),
            "string" => {
                let parts = self.named_children(node);
                match parts.as_slice() {
                    [content] if content.kind == "string_content" => {
                        Some(content.source_fragment.clone())
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn literals(&self, args: &[Node<'_>]) -> Vec<String> {
        args.iter().filter_map(|arg| self.literal(arg)).collect()
    }

    fn shape(&self, args: &[Node<'_>]) -> Option<CallShape> {
        let mut shape = CallShape::default();
        for arg in args {
            match arg.kind.as_str() {
                "pair" => shape.keywords.push(self.literal(self.field(arg, "key")?)?),
                "splat_argument" | "hash_splat_argument" | "forward_argument" => return None,
                "block_argument" => {}
                _ => shape.positional += 1,
            }
        }
        Some(shape)
    }

    fn visit_call(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let Some(method) = self.field(node, "method") else {
            return self.visit_children(node, ctx);
        };
        let receiver = self.field(node, "receiver");
        if method.kind == "super" {
            let args = self.arguments(node);
            let shape = self.shape(&args);
            self.record_super(node, shape, ctx);
        } else {
            if receiver.is_none()
                && ctx.owner.is_none()
                && ctx.scope.is_some()
                && self.declaration(node, Self::text(method), ctx)
            {
                return;
            }
            if !self.record_call(node, Self::text(method), receiver, ctx) {
                return;
            }
        }
        if let Some(receiver) = receiver
            && !self.is_constant(receiver)
        {
            self.visit(receiver, ctx);
        }
        if let Some(arguments) = self.field(node, "arguments") {
            self.visit(arguments, ctx);
        }
        if let Some(block) = self.field(node, "block") {
            self.visit(block, ctx);
        }
    }

    /// Class-body macros that declare symbols or ancestry. Returns whether the
    /// call was handled here.
    fn declaration(&mut self, node: Node<'_>, name: &str, ctx: &mut Ctx) -> bool {
        let args = self.arguments(node);
        match name {
            "public" | "private" | "protected" => {
                for arg in &args {
                    self.apply_visibility(arg, ctx, name == "public");
                }
            }
            "private_class_method" | "public_class_method" => {
                let mut inner = ctx.clone();
                inner.singleton = true;
                for arg in &args {
                    self.apply_visibility(arg, &mut inner, name == "public_class_method");
                }
            }
            "module_function" => {
                for function in self.literals(&args) {
                    let id = Self::method_id(ctx.scope.as_deref(), &function, false);
                    self.export(&id, false);
                    self.add_symbol(node, ctx, &function, true, None, "alias", true, Some(id));
                }
            }
            "private_constant" | "public_constant" => {
                for constant in self.literals(&args) {
                    let id = format!("{}::{constant}", ctx.scope.as_deref().unwrap_or_default());
                    self.export(&id, name == "public_constant");
                }
            }
            "attr_reader" | "attr_writer" | "attr_accessor" | "attr" => {
                let exported = self.states[ctx.state].public;
                self.add_attributes(node, name, ctx, exported);
            }
            "include" | "extend" | "prepend" => {
                self.add_mixins(node, name, &args, ctx);
                if let Some(arguments) = self.field(node, "arguments") {
                    self.visit(arguments, ctx);
                }
            }
            "alias_method" => {
                let names = self.literals(&args);
                if names.len() != 2 || args.len() != 2 {
                    return self.dynamic_declaration(node, name, ctx);
                }
                self.add_alias(node, &names[0], &names[1], ctx);
            }
            "undef_method" | "remove_method" => {
                let names = self.literals(&args);
                if names.len() != args.len() {
                    return self.dynamic_declaration(node, name, ctx);
                }
                for method in names {
                    self.undefine(node, &method, name == "undef_method", ctx);
                }
            }
            "define_method" | "define_singleton_method" => {
                return self.define_method(node, name, &args, ctx);
            }
            "def_delegators" | "def_instance_delegators" => {
                let target =
                    args.first().map(|arg| Self::text(arg).to_string()).unwrap_or_default();
                for delegated in self.literals(args.get(1..).unwrap_or_default()) {
                    self.add_delegator(node, &delegated, &target, ctx);
                }
            }
            "def_delegator" | "def_instance_delegator" => {
                let target =
                    args.first().map(|arg| Self::text(arg).to_string()).unwrap_or_default();
                if let Some(delegated) = self.literals(args.get(1..).unwrap_or_default()).last() {
                    self.add_delegator(node, delegated, &target, ctx);
                }
            }
            "delegate" => {
                let Some(options) = args.iter().position(|arg| arg.kind == "pair") else {
                    return false;
                };
                let target: Vec<&str> = args[options..].iter().map(|arg| Self::text(arg)).collect();
                let target = target.join(", ");
                if target.contains("prefix") {
                    return self.dynamic_declaration(node, name, ctx);
                }
                for delegated in self.literals(&args[..options]) {
                    self.add_delegator(node, &delegated, &target, ctx);
                }
            }
            _ => return false,
        }
        true
    }

    fn dynamic_declaration(&mut self, node: Node<'_>, kind: &str, ctx: &mut Ctx) -> bool {
        self.escape(kind, node, None, ctx.scope.clone(), None);
        for child in self.children(node) {
            if child.field_name.as_deref() != Some("method") {
                self.visit(child, ctx);
            }
        }
        true
    }

    fn apply_visibility(&mut self, arg: Node<'_>, ctx: &mut Ctx, exported: bool) {
        match arg.kind.as_str() {
            "method" | "singleton_method" => {
                self.visit_def(arg, ctx, Some(exported));
            }
            "simple_symbol" | "string" => {
                if let Some(name) = self.literal(arg) {
                    let id = Self::method_id(ctx.scope.as_deref(), &name, ctx.singleton);
                    self.export(&id, exported);
                }
            }
            "array" => {
                for element in self.named_children(arg) {
                    self.apply_visibility(element, ctx, exported);
                }
            }
            "call" => {
                let macro_name = self.field(arg, "method").map(|m| Self::text(m).to_string());
                match macro_name {
                    Some(name)
                        if ATTRIBUTE_MACROS.contains(&name.as_str())
                            && self.field(arg, "receiver").is_none() =>
                    {
                        self.add_attributes(arg, &name, ctx, exported);
                    }
                    _ => self.visit(arg, ctx),
                }
            }
            _ => self.visit(arg, ctx),
        }
    }

    fn export(&mut self, id: &str, exported: bool) {
        if let Some(symbol) = self.symbols.iter_mut().rev().find(|symbol| symbol.id == id) {
            symbol.exported = exported;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_symbol(
        &mut self,
        node: Node<'_>,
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
        node: Node<'_>,
        ctx: &Ctx,
        name: &str,
        read: bool,
        write: bool,
        exported: bool,
    ) {
        if read {
            let arity = Some(CallableSignature::arity(0, 0));
            self.add_symbol(node, ctx, name, ctx.singleton, arity, "attribute", exported, None);
        }
        if write {
            let arity = Some(CallableSignature::arity(1, 0));
            let writer = format!("{name}=");
            self.add_symbol(node, ctx, &writer, ctx.singleton, arity, "attribute", exported, None);
        }
    }

    fn add_attributes(&mut self, node: Node<'_>, kind: &str, ctx: &Ctx, exported: bool) {
        let args = self.arguments(node);
        for name in self.literals(&args) {
            let read = kind != "attr_writer";
            let write = !matches!(kind, "attr_reader" | "attr");
            self.add_accessors(node, ctx, &name, read, write, exported);
        }
    }

    fn add_mixins(&mut self, node: Node<'_>, kind: &str, args: &[Node<'_>], ctx: &Ctx) {
        let at = self.states[ctx.state].mixins;
        for arg in args {
            let path = if arg.kind == "self" {
                format!("::{}", ctx.scope.as_deref().unwrap_or_default())
            } else if self.is_constant(arg) {
                Self::text(arg).to_string()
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

    fn add_alias(&mut self, node: Node<'_>, new_name: &str, old_name: &str, ctx: &Ctx) {
        let target = Self::method_id(ctx.scope.as_deref(), old_name, ctx.singleton);
        let exported = self.states[ctx.state].public;
        self.add_symbol(node, ctx, new_name, ctx.singleton, None, "alias", exported, Some(target));
    }

    /// Drop a method declared earlier in this file. `undef` also leaves a
    /// private marker, which hides an inherited method of the same name.
    fn undefine(&mut self, node: Node<'_>, name: &str, marker: bool, ctx: &Ctx) {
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

    fn add_delegator(&mut self, node: Node<'_>, name: &str, target: &str, ctx: &Ctx) {
        let exported = self.states[ctx.state].public;
        let fingerprint = format!("delegate:{target}");
        self.add_symbol(node, ctx, name, ctx.singleton, None, &fingerprint, exported, None);
    }

    fn define_method(
        &mut self,
        node: Node<'_>,
        kind: &str,
        args: &[Node<'_>],
        ctx: &mut Ctx,
    ) -> bool {
        let Some(name) = args.first().and_then(|arg| self.literal(arg)) else {
            return self.dynamic_declaration(node, kind, ctx);
        };
        let singleton = ctx.singleton || kind == "define_singleton_method";
        let exported = self.states[ctx.state].public;
        let body = self.field(node, "block").or_else(|| args.get(1).copied());
        let block =
            body.filter(|body| matches!(body.kind.as_str(), "block" | "do_block" | "lambda"));
        let id = match block {
            Some(block) => {
                let parameters = self.field(block, "parameters");
                let inner_body = self.field(block, "body");
                let mut signature = self.signature_for(parameters);
                let fingerprint = self.callable_fingerprint(parameters, inner_body, &mut signature);
                self.add_symbol(
                    node,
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
                let fingerprint = body.map_or_else(
                    || "empty".to_string(),
                    |body| self.index.canonical_ast_fingerprint(body),
                );
                self.add_symbol(node, ctx, &name, singleton, None, &fingerprint, exported, None)
            }
        };
        if let Some(body) = body {
            let mut inner = Ctx {
                owner: Some(id),
                owner_name: Some(name),
                self_singleton: singleton,
                in_block: false,
                locals: HashMap::new(),
                ..ctx.clone()
            };
            if let Some(parameters) = self.field(body, "parameters") {
                for local in self.binding_names(parameters) {
                    inner.locals.insert(local, None);
                }
            }
            if let Some(inner_body) = self.field(body, "body") {
                self.visit(inner_body, &mut inner);
            } else {
                self.visit(body, &mut inner);
            }
        }
        true
    }

    fn visit_alias(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let name = |node: Option<Node<'_>>| {
            node.filter(|n| matches!(n.kind.as_str(), "identifier" | "simple_symbol"))
                .map(|n| Self::text(n).trim_start_matches(':').to_string())
        };
        let (new_name, old_name) =
            (name(self.field(node, "name")), name(self.field(node, "alias")));
        if let (Some(new_name), Some(old_name), true, true) =
            (new_name, old_name, ctx.scope.is_some(), ctx.owner.is_none())
        {
            self.add_alias(node, &new_name, &old_name, ctx);
        }
    }

    /// `Struct.new` and `Data.define` generate a class with accessors.
    fn generated_base(&self, node: Node<'_>) -> Option<&'static str> {
        if node.kind != "call" {
            return None;
        }
        let receiver = self.field(node, "receiver").filter(|r| self.is_constant(r))?;
        let method = Self::text(self.field(node, "method")?);
        match (Self::text(receiver).trim_start_matches("::"), method) {
            ("Struct", "new") => Some("Struct"),
            ("Data", "define") => Some("Data"),
            _ => None,
        }
    }

    /// Declare the accessors of a generated class on `inner`'s scope and walk
    /// the generating call, with its block as the class body.
    fn visit_generated_class(
        &mut self,
        call: Node<'_>,
        base: &str,
        id: &str,
        ctx: &mut Ctx,
        inner: &mut Ctx,
    ) {
        let args = self.arguments(call);
        let owner = Ctx { scope: Some(id.to_string()), singleton: false, ..Ctx::default() };
        for name in self.literals(&args) {
            self.add_accessors(call, &owner, &name, true, base == "Struct", true);
        }
        if let Some(arguments) = self.field(call, "arguments") {
            self.visit(arguments, ctx);
        }
        if let Some(body) = self.field(call, "block").and_then(|block| self.field(block, "body")) {
            self.visit(body, inner);
        }
    }

    fn visit_assignment(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let (Some(left), Some(right)) = (self.field(node, "left"), self.field(node, "right"))
        else {
            return self.visit_children(node, ctx);
        };
        let plain = node.kind == "assignment";
        let or_assign = self.field(node, "operator").is_some_and(|op| op.kind == "||=");
        match left.kind.as_str() {
            "constant" | "scope_resolution"
                if ctx.owner.is_none() && (plain || or_assign) && self.is_constant(left) =>
            {
                let id = Self::qualify(Self::text(left), ctx);
                let (owner, name) = match id.rsplit_once("::") {
                    Some((owner, name)) => (owner.to_string(), name.to_string()),
                    None => (String::new(), id.clone()),
                };
                self.symbols.push(SymbolRecord {
                    id: id.clone(),
                    name,
                    kind: "constant".into(),
                    owner,
                    body_fingerprint: self.index.canonical_ast_fingerprint(right),
                    exported: true,
                    file: self.file.to_string(),
                    line: Self::line(node),
                    ..SymbolRecord::default()
                });
                if let Some(base) = self.generated_base(right) {
                    let mut inner =
                        self.open_scope(&id, "class", Some(base.to_string()), node, ctx);
                    let at = self.scopes.len() - 1;
                    self.visit_generated_class(right, base, &id, ctx, &mut inner);
                    self.close_scope(at, &inner);
                } else {
                    self.visit(right, ctx);
                }
            }
            "identifier" => {
                self.visit(right, ctx);
                let typed =
                    if plain || or_assign { self.constructed_constant(right) } else { None };
                ctx.locals.insert(Self::text(left).to_string(), typed);
            }
            "instance_variable" => {
                let typed =
                    if plain || or_assign { self.constructed_constant(right) } else { None };
                let key = (ctx.scope.clone(), ctx.self_singleton, Self::text(left).to_string());
                self.ivars.entry(key).or_default().insert(typed);
                self.visit(right, ctx);
            }
            "element_reference" => {
                // `receiver[key] = value` calls `[]=`; `receiver[key] += value` calls `[]` too.
                let object = self.field(left, "object");
                let keys = self.named_children(left).len() - usize::from(object.is_some());
                if !plain {
                    let shape = CallShape { positional: keys, keywords: vec![] };
                    self.record_plain_call(node, "[]", object, Some(shape), ctx);
                }
                let shape = CallShape { positional: keys + 1, keywords: vec![] };
                self.record_plain_call(node, "[]=", object, Some(shape), ctx);
                self.visit_except_constant_receiver(left, object, ctx);
                self.visit(right, ctx);
            }
            "call" if self.field(left, "arguments").is_none() => {
                // `receiver.name = value` calls `name=`; `receiver.name += value` calls `name` too.
                let receiver = self.field(left, "receiver");
                if let Some(method) = self.field(left, "method") {
                    let reader = Self::text(method);
                    if !plain {
                        let shape = CallShape::default();
                        self.record_plain_call(node, reader, receiver, Some(shape), ctx);
                    }
                    let shape = CallShape { positional: 1, keywords: vec![] };
                    self.record_plain_call(node, &format!("{reader}="), receiver, Some(shape), ctx);
                }
                if let Some(receiver) = receiver
                    && !self.is_constant(receiver)
                {
                    self.visit(receiver, ctx);
                }
                self.visit(right, ctx);
            }
            _ => {
                self.visit(left, ctx);
                self.visit(right, ctx);
            }
        }
    }

    fn visit_constant(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        if !self.is_constant(node) {
            if let Some(scope) = self.field(node, "scope") {
                self.visit(scope, ctx);
            }
            return;
        }
        let path = Self::text(node).to_string();
        let mut call = self.call_site(node, ctx);
        call.name = path.rsplit("::").next().unwrap_or_default().to_string();
        call.target = Some(path.trim_start_matches("::").to_string());
        call.dispatch = Dispatch::Constant;
        call.receiver_kind = ReceiverKind::Const;
        call.receiver_path = Some(path);
        self.calls.push(call);
    }

    /// Walk a node's children, skipping a constant receiver the recorded call already names.
    fn visit_except_constant_receiver(
        &mut self,
        node: Node<'_>,
        receiver: Option<Node<'_>>,
        ctx: &mut Ctx,
    ) {
        for child in self.children(node) {
            let is_receiver = receiver.is_some_and(|receiver| receiver.id == child.id);
            if !(is_receiver && self.is_constant(child)) {
                self.visit(child, ctx);
            }
        }
    }

    fn visit_identifier(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let name = Self::text(node);
        if name.is_empty()
            || ctx.locals.contains_key(name)
            || matches!(name, "__FILE__" | "__LINE__" | "__ENCODING__")
        {
            return;
        }
        if ctx.owner.is_none() && ctx.scope.is_some() {
            let state = &mut self.states[ctx.state];
            match name {
                "public" | "private" | "protected" => {
                    state.public = name == "public";
                    state.module_function = false;
                    return;
                }
                "module_function" => {
                    state.module_function = true;
                    return;
                }
                _ => {}
            }
        }
        // A bare identifier that is not a local is a call on the current object.
        self.record_plain_call(node, name, None, Some(CallShape::default()), ctx);
    }

    fn record_super(&mut self, node: Node<'_>, arguments: Option<CallShape>, ctx: &mut Ctx) {
        let Some(name) = ctx.owner_name.clone() else { return };
        let mut call = self.call_site(node, ctx);
        call.name = name;
        call.arguments = arguments;
        call.dispatch = Dispatch::Super;
        call.receiver_kind = ReceiverKind::Current;
        self.calls.push(call);
    }

    fn call_site(&self, node: Node<'_>, ctx: &Ctx) -> CallSite {
        CallSite {
            file: self.file.to_string(),
            line: Self::line(node),
            offset: node.span.range.start_byte,
            nesting: ctx.nesting.clone(),
            owner: ctx.owner.clone(),
            self_scope: ctx.scope.clone(),
            self_singleton: ctx.self_singleton,
            in_block: ctx.in_block,
            ..CallSite::default()
        }
    }

    /// Record a call with a statically classified receiver. Returns its index.
    fn record_plain_call(
        &mut self,
        node: Node<'_>,
        name: &str,
        receiver: Option<Node<'_>>,
        arguments: Option<CallShape>,
        ctx: &Ctx,
    ) -> usize {
        let mut call = self.call_site(node, ctx);
        call.name = name.to_string();
        call.arguments = arguments;
        call.qualifier = receiver.filter(|r| r.kind != "self").map(|r| Self::text(r).to_string());
        let mut ivar = None;
        let (kind, path) = self.receiver_info(receiver, ctx, &mut ivar);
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
        self.calls.push(call);
        let at = self.calls.len() - 1;
        if let Some(name) = ivar {
            self.ivar_calls.push((at, (ctx.scope.clone(), ctx.self_singleton, name)));
        }
        at
    }

    /// What is statically known about a receiver.
    fn receiver_info(
        &self,
        receiver: Option<Node<'_>>,
        ctx: &Ctx,
        ivar: &mut Option<String>,
    ) -> (ReceiverKind, Option<String>) {
        let Some(mut receiver) = receiver else {
            return (ReceiverKind::Current, None);
        };
        if receiver.kind == "parenthesized_statements"
            && let [only] = self.named_children(receiver).as_slice()
        {
            receiver = only;
        }
        match receiver.kind.as_str() {
            "self" => (ReceiverKind::Current, None),
            "identifier" => match ctx.locals.get(Self::text(receiver)) {
                Some(Some(path)) => (ReceiverKind::New, Some(path.clone())),
                _ => (ReceiverKind::Unknown, None),
            },
            "instance_variable" => {
                *ivar = Some(Self::text(receiver).to_string());
                (ReceiverKind::Unknown, None)
            }
            kind if LITERAL_KINDS.contains(&kind) => (ReceiverKind::Literal, None),
            _ if self.is_constant(receiver) => {
                (ReceiverKind::Const, Some(Self::text(receiver).to_string()))
            }
            _ => match self.constructed_constant(receiver) {
                Some(path) => (ReceiverKind::New, Some(path)),
                None => (ReceiverKind::Unknown, None),
            },
        }
    }

    /// Note the literal member a reflective call asks for.
    fn record_member(
        &mut self,
        node: Node<'_>,
        name: &str,
        member: String,
        receiver: Option<Node<'_>>,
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

    /// Record a method call. Returns false when the call was consumed as a
    /// dynamic declaration and its children must not be walked again.
    fn record_call(
        &mut self,
        node: Node<'_>,
        method: &str,
        receiver: Option<Node<'_>>,
        ctx: &mut Ctx,
    ) -> bool {
        let mut name = method.to_string();
        let mut args = self.arguments(node);
        let mut dynamic = None;
        let first_literal = args.first().and_then(|arg| self.literal(arg));
        if method == "const_get"
            && args.len() == 1
            && let Some(owner) = receiver.filter(|r| self.is_constant(r))
            && let Some(key) =
                first_literal.as_deref().filter(|k| k.starts_with(char::is_uppercase))
        {
            let path = format!("{}::{key}", Self::text(owner));
            let mut call = self.call_site(node, ctx);
            call.name = key.to_owned();
            call.target = Some(path.trim_start_matches("::").to_owned());
            call.dispatch = Dispatch::Constant;
            call.receiver_kind = ReceiverKind::Const;
            call.receiver_path = Some(path);
            self.calls.push(call);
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
            dynamic = args.iter().any(|arg| arg.kind != "block_argument").then_some(method);
        } else if LOOKUP_METHODS.contains(&method) {
            dynamic = (!args.is_empty() && first_literal.is_none()).then_some(method);
        } else if matches!(method, "define_method" | "define_singleton_method" | "alias_method") {
            self.escape(method, node, None, ctx.scope.clone(), None);
            return true;
        }
        if IGNORED_CALLS.contains(&name.as_str()) && receiver.is_none() {
            return true;
        }
        let shape = self.shape(&args);
        let at = self.record_plain_call(node, &name, receiver, shape, ctx);
        let member = args.first().and_then(|arg| self.literal(arg)).filter(|k| !k.contains('\\'));
        if let Some(member) = member {
            self.record_member(node, &name, member, receiver, at, ctx);
        }
        self.calls[at].bypass_visibility = matches!(method, "send" | "__send__");
        if let Some(kind) = dynamic {
            self.escape(kind, node, ctx.owner.clone(), ctx.scope.clone(), Some(at));
        }
        true
    }

    fn escape(
        &mut self,
        kind: &str,
        node: Node<'_>,
        owner: Option<String>,
        scope: Option<String>,
        call: Option<usize>,
    ) {
        self.escapes.push(DynamicEscape {
            kind: kind.to_string(),
            file: self.file.to_string(),
            line: Self::line(node),
            snippet: node.source_fragment.lines().next().unwrap_or("").trim().to_string(),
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
        assert_eq!(receiver("upcase"), (ReceiverKind::Literal, None));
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
