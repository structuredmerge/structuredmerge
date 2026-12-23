//! Rust fact extraction for `ast_merge::impact`, built on
//! `tree_haver::parse_normalized_with_language_pack` (TSLP) and
//! `NormalizedTreeIndex::canonical_ast_fingerprint`.
//!
//! The model is syntactic. Ids are `Type::function` or a bare function name,
//! with inline `mod` paths but without the file's module path; a qualified call
//! therefore matches by path suffix. Signatures compare parameter and return
//! types, not parameter names. Receivers are typed only when a local is bound
//! from `Type::constructor(..)` or a struct literal. Trait dispatch through
//! generics and `dyn`, glob imports and macro-generated items are not followed.

use ast_merge::impact::{CallSite, Dispatch, FileFacts, ReceiverKind, ScopeRecord, SymbolRecord};
use std::collections::HashMap;
use tree_haver::{
    NormalizedTreeIndex, NormalizedTreeNode, ParserRequest, parse_normalized_with_language_pack,
};

/// Extract Rust scopes, symbols and call sites using TreeHaver's normalized tree.
pub fn extract_symbol_facts(source: &str, file: &str) -> FileFacts {
    let parsed = parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: "rust".to_string(),
        dialect: Some("rust".to_string()),
    });

    let mut facts =
        FileFacts { file: file.to_string(), language: "rust".to_string(), ..Default::default() };

    if !parsed.ok {
        facts.parse_errors.extend(parsed.diagnostics.iter().cloned());
        if facts.parse_errors.is_empty() {
            facts.parse_errors.push("TreeHaver could not parse Rust source".to_string());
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

    let mut walker = Walker { index: &index, file, facts: &mut facts };
    walker.visit(root, &mut Ctx::default());
    facts
}

type Node<'a> = &'a NormalizedTreeNode;

/// Where the walk currently is. `scope` is the enclosing module path or impl
/// target, `self_type` the impl target when inside one, and `locals` maps a
/// local to the type it was constructed from.
#[derive(Clone, Default)]
struct Ctx {
    scope: Vec<String>,
    self_type: Option<String>,
    owner: Option<String>,
    in_trait: bool,
    locals: HashMap<String, String>,
}

struct Walker<'a, 'f> {
    index: &'a NormalizedTreeIndex<'a>,
    file: &'a str,
    facts: &'f mut FileFacts,
}

impl<'a> Walker<'a, '_> {
    fn children(&self, node: Node<'_>) -> Vec<Node<'a>> {
        self.index.children(node)
    }

    fn field(&self, node: Node<'_>, field: &str) -> Option<Node<'a>> {
        self.children(node).into_iter().find(|c| c.field_name.as_deref() == Some(field))
    }

    fn text(node: Node<'_>) -> String {
        node.source_fragment.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// A type or path without generic arguments: `a::Foo<T>` is `a::Foo`.
    fn path(node: Node<'_>) -> String {
        let text = Self::text(node);
        let mut out = String::new();
        let mut depth = 0usize;
        for ch in text.chars() {
            match ch {
                '<' => depth += 1,
                '>' => depth = depth.saturating_sub(1),
                _ if depth == 0 && !ch.is_whitespace() => out.push(ch),
                _ => {}
            }
        }
        out.trim_end_matches("::").trim_start_matches('&').to_string()
    }

    fn qualified(scope: &[String], name: &str) -> String {
        if scope.is_empty() { name.to_string() } else { format!("{}::{name}", scope.join("::")) }
    }

    fn exported(&self, node: Node<'_>) -> bool {
        self.children(node)
            .iter()
            .any(|c| c.kind == "visibility_modifier" && Self::text(c) == "pub")
    }

    fn visit_children(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        for child in self.children(node) {
            self.visit(child, ctx);
        }
    }

    fn visit(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        match node.kind.as_str() {
            "function_item" | "function_signature_item" => self.visit_function(node, ctx),
            "impl_item" => self.visit_impl(node, ctx),
            "trait_item" | "mod_item" => self.visit_named_scope(node, ctx),
            "struct_item" | "enum_item" | "union_item" | "type_item" | "const_item"
            | "static_item" => {
                self.declare_item(node, ctx);
                self.visit_children(node, ctx);
            }
            "call_expression" => self.visit_call(node, ctx),
            "let_declaration" => {
                self.visit_children(node, ctx);
                self.bind_local(node, ctx);
            }
            "macro_invocation" => {
                for child in self.children(node) {
                    if child.kind == "token_tree" {
                        self.visit_token_tree(child, ctx);
                    }
                }
            }
            "type_identifier" => self.reference(node, ctx),
            "line_comment" | "block_comment" | "string_literal" | "raw_string_literal" => {}
            _ => self.visit_children(node, ctx),
        }
    }

    fn open_scope(&mut self, node: Node<'_>, id: &str, kind: &str, includes: Vec<String>) {
        self.facts.scopes.push(ScopeRecord {
            id: id.to_string(),
            kind: kind.to_string(),
            includes,
            file: self.file.to_string(),
            line: node.span.start_point.row + 1,
            ..ScopeRecord::default()
        });
    }

    fn visit_impl(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let Some(target) = self.field(node, "type") else {
            return self.visit_children(node, ctx);
        };
        let id = Self::qualified(&ctx.scope, &Self::path(target));
        // Trait default methods are reachable through the implementing type.
        let includes = self.field(node, "trait").map(|t| vec![Self::path(t)]).unwrap_or_default();
        self.open_scope(node, &id, "class", includes);
        // Methods of `impl Trait for T` carry the trait's visibility, not their own.
        let in_trait = self.field(node, "trait").is_some();
        let mut inner =
            Ctx { scope: vec![id.clone()], self_type: Some(id), in_trait, ..Ctx::default() };
        if let Some(body) = self.field(node, "body") {
            self.visit_children(body, &mut inner);
        }
    }

    fn visit_named_scope(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let Some(name) = self.field(node, "name") else {
            return self.visit_children(node, ctx);
        };
        let id = Self::qualified(&ctx.scope, &Self::text(name));
        let is_trait = node.kind == "trait_item";
        if is_trait {
            self.declare_item(node, ctx);
        }
        self.open_scope(node, &id, "module", Vec::new());
        let mut inner = Ctx {
            scope: vec![id.clone()],
            self_type: is_trait.then_some(id),
            in_trait: is_trait,
            ..Ctx::default()
        };
        if let Some(body) = self.field(node, "body") {
            self.visit_children(body, &mut inner);
        }
    }

    /// Types, constants and statics are symbols whose whole definition is the body.
    fn declare_item(&mut self, node: Node<'_>, ctx: &Ctx) {
        let Some(name) = self.field(node, "name") else { return };
        let name = Self::text(name);
        self.facts.symbols.push(SymbolRecord {
            id: Self::qualified(&ctx.scope, &name),
            name,
            kind: "constant".into(),
            owner: ctx.scope.join("::"),
            body_fingerprint: self.index.canonical_ast_fingerprint(node),
            exported: self.exported(node),
            file: self.file.to_string(),
            line: node.span.start_point.row + 1,
            ..SymbolRecord::default()
        });
    }

    /// Parameter and return types without parameter names.
    fn signature(&self, node: Node<'_>) -> (String, bool) {
        let mut types = Vec::new();
        let mut has_self = false;
        if let Some(parameters) = self.field(node, "parameters") {
            for parameter in self.children(parameters).into_iter().filter(|p| p.named) {
                match parameter.kind.as_str() {
                    "self_parameter" => {
                        has_self = true;
                        types.push(Self::text(parameter));
                    }
                    "parameter" => types.push(
                        self.field(parameter, "type").map(Self::text).unwrap_or_else(|| "_".into()),
                    ),
                    "line_comment" | "block_comment" | "attribute_item" => {}
                    _ => types.push(Self::text(parameter)),
                }
            }
        }
        let generics = self.field(node, "type_parameters").map(Self::text).unwrap_or_default();
        let returns = self
            .field(node, "return_type")
            .map(|r| format!(" -> {}", Self::text(r)))
            .unwrap_or_default();
        let modifiers = self
            .children(node)
            .into_iter()
            .find(|c| c.kind == "function_modifiers")
            .map(|m| format!("{} ", Self::text(m)))
            .unwrap_or_default();
        let constraints = self
            .children(node)
            .into_iter()
            .find(|n| n.kind == "where_clause")
            .map(|n| format!(" {}", Self::text(n)))
            .unwrap_or_default();
        (format!("{modifiers}{generics}({}){returns}{constraints}", types.join(", ")), has_self)
    }

    fn visit_function(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let Some(name) = self.field(node, "name") else { return };
        let name = Self::text(name);
        let id = Self::qualified(&ctx.scope, &name);
        let (signature, has_self) = self.signature(node);
        let body = self.field(node, "body");
        self.facts.symbols.push(SymbolRecord {
            id: id.clone(),
            name,
            kind: "function".into(),
            owner: ctx.scope.join("::"),
            singleton: !has_self,
            signature,
            parameters: None,
            body_fingerprint: ast_merge::impact::positional_body_fingerprint(
                self.index,
                self.field(node, "parameters"),
                body,
            ),
            exported: ctx.in_trait || self.exported(node),
            file: self.file.to_string(),
            line: node.span.start_point.row + 1,
            compatible_signatures: vec![],
            alias_of: None,
        });
        let mut inner = Ctx { owner: Some(id), locals: HashMap::new(), ..ctx.clone() };
        for child in self.children(node) {
            if child.field_name.as_deref() != Some("name") {
                self.visit(child, &mut inner);
            }
        }
    }

    /// `let x = Type::constructor(..)` and `let x = Type { .. }` type the local.
    fn bind_local(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let (Some(pattern), Some(value)) = (self.field(node, "pattern"), self.field(node, "value"))
        else {
            return;
        };
        if pattern.kind != "identifier" {
            return;
        }
        let constructed = match value.kind.as_str() {
            "struct_expression" => self.field(value, "name").map(Self::path),
            "call_expression" => self
                .field(value, "function")
                .filter(|function| function.kind == "scoped_identifier")
                .and_then(|function| self.field(function, "path"))
                .map(Self::path)
                .filter(|path| {
                    path.rsplit("::")
                        .next()
                        .is_some_and(|last| last.starts_with(char::is_uppercase))
                }),
            _ => None,
        };
        let name = Self::text(pattern);
        match constructed.map(|path| self.resolve_self(path, ctx)) {
            Some(path) => ctx.locals.insert(name, path),
            None => ctx.locals.remove(&name),
        };
    }

    fn resolve_self(&self, path: String, ctx: &Ctx) -> String {
        match (&ctx.self_type, path.strip_prefix("Self")) {
            (Some(target), Some(rest)) if rest.is_empty() || rest.starts_with("::") => {
                format!("{target}{rest}")
            }
            _ => path,
        }
    }

    fn call_site(&self, node: Node<'_>, name: &str, ctx: &Ctx) -> CallSite {
        CallSite {
            name: name.to_string(),
            file: self.file.to_string(),
            line: node.span.start_point.row + 1,
            offset: node.span.range.start_byte,
            nesting: ctx.scope.clone(),
            owner: ctx.owner.clone(),
            ..CallSite::default()
        }
    }

    fn reference(&mut self, node: Node<'_>, ctx: &Ctx) {
        let name = Self::text(node);
        if name == "Self" {
            return;
        }
        let mut call = self.call_site(node, &name, ctx);
        call.dispatch = Dispatch::Constant;
        call.receiver_kind = ReceiverKind::Const;
        call.target = Some(name.clone());
        call.receiver_path = Some(name);
        self.facts.calls.push(call);
    }

    fn qualified_call(&mut self, node: Node<'_>, path: String, name: &str, ctx: &Ctx) {
        let path = self.resolve_self(path, ctx);
        let mut call = self.call_site(node, name, ctx);
        call.qualifier = Some(path.clone());
        call.target = Some(format!("{path}::{name}"));
        call.receiver_kind = ReceiverKind::Const;
        call.receiver_path = Some(path);
        self.facts.calls.push(call);
    }

    fn method_call(&mut self, node: Node<'_>, receiver: &str, name: &str, ctx: &Ctx) {
        let mut call = self.call_site(node, name, ctx);
        if receiver == "self" {
            call.receiver_kind = ReceiverKind::Current;
            call.self_scope = ctx.self_type.clone();
        } else if let Some(path) = ctx.locals.get(receiver) {
            call.qualifier = Some(receiver.to_string());
            call.receiver_kind = ReceiverKind::New;
            call.target = Some(format!("{path}::{name}"));
            call.receiver_path = Some(path.clone());
        } else {
            call.qualifier = Some(receiver.to_string());
            call.receiver_kind = ReceiverKind::Unknown;
        }
        self.facts.calls.push(call);
    }

    fn bare_call(&mut self, node: Node<'_>, name: &str, ctx: &Ctx) {
        let mut call = self.call_site(node, name, ctx);
        call.receiver_kind = ReceiverKind::Current;
        self.facts.calls.push(call);
    }

    fn visit_call(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let mut function = self.field(node, "function");
        if let Some(generic) = function.filter(|f| f.kind == "generic_function") {
            function = self.field(generic, "function");
        }
        if let Some(function) = function {
            match function.kind.as_str() {
                "field_expression" => {
                    let receiver =
                        self.field(function, "value").map(Self::text).unwrap_or_default();
                    if let Some(name) = self.field(function, "field") {
                        self.method_call(node, &receiver, &Self::text(name), ctx);
                    }
                }
                "scoped_identifier" => {
                    let path = self.field(function, "path").map(Self::path).unwrap_or_default();
                    if let Some(name) = self.field(function, "name") {
                        self.qualified_call(node, path, &Self::text(name), ctx);
                    }
                }
                "identifier" => self.bare_call(node, &Self::text(function), ctx),
                _ => {}
            }
        }
        for child in self.children(node) {
            match child.field_name.as_deref() {
                // The callee was recorded above; only a receiver expression can hold more calls.
                Some("function") => {
                    let callee = if child.kind == "generic_function" {
                        self.field(child, "function").unwrap_or(child)
                    } else {
                        child
                    };
                    if callee.kind == "field_expression"
                        && let Some(value) = self.field(callee, "value")
                    {
                        self.visit(value, ctx);
                    }
                }
                _ => self.visit(child, ctx),
            }
        }
    }

    /// Macro arguments are unparsed tokens: recover `name(..)`, `path::name(..)`
    /// and `receiver.name(..)` shapes so calls inside `assert_eq!` and friends count.
    fn visit_token_tree(&mut self, tree: Node<'_>, ctx: &mut Ctx) {
        let tokens = self.children(tree);
        for (at, token) in tokens.iter().enumerate() {
            if token.kind == "token_tree" {
                self.visit_token_tree(token, ctx);
                continue;
            }
            let called = tokens.get(at + 1).is_some_and(|next| {
                next.kind == "token_tree" && next.source_fragment.trim_start().starts_with('(')
            });
            if token.kind != "identifier" || !called {
                continue;
            }
            let name = Self::text(token);
            let previous = at.checked_sub(1).map(|i| tokens[i].kind.as_str());
            let before = at.checked_sub(2).map(|i| tokens[i]);
            match (previous, before) {
                (Some("."), Some(receiver)) => {
                    self.method_call(token, &Self::text(receiver), &name, ctx);
                }
                (Some("::"), Some(path)) => {
                    self.qualified_call(token, Self::text(path), &name, ctx)
                }
                _ => self.bare_call(token, &name, ctx),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extract(source: &str) -> FileFacts {
        let facts = extract_symbol_facts(source, "lib.rs");
        assert!(facts.parse_errors.is_empty(), "{:?}", facts.parse_errors);
        facts
    }

    fn symbol<'f>(facts: &'f FileFacts, id: &str) -> &'f SymbolRecord {
        facts.symbols.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("missing {id}"))
    }

    #[test]
    fn signatures_ignore_parameter_names_but_not_types() {
        let before = extract("pub fn greet(name: &str, loud: bool) -> String { String::new() }");
        let renamed = extract("pub fn greet(n: &str, l: bool) -> String { String::new() }");
        let retyped = extract("pub fn greet(name: String, loud: bool) -> String { String::new() }");
        assert_eq!(symbol(&before, "greet").signature, "(&str, bool) -> String");
        assert_eq!(symbol(&renamed, "greet").signature, symbol(&before, "greet").signature);
        assert_ne!(symbol(&retyped, "greet").signature, symbol(&before, "greet").signature);
    }

    #[test]
    fn records_types_impls_traits_and_modules() {
        let facts = extract(
            "pub struct Foo<T> { a: T }\nimpl<T> Foo<T> {\n    pub fn new(a: T) -> Self { Self { a } }\n    fn get(&self) -> u8 { 1 }\n}\ntrait Tr { fn d(&self) -> u8 { 1 } fn s(&self); }\nimpl Tr for Foo<u8> { fn s(&self) {} }\nmod m { pub fn inner() {} }\npub const K: u8 = 1;\n",
        );
        let ids: Vec<&str> = facts.symbols.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            ["Foo", "Foo::new", "Foo::get", "Tr", "Tr::d", "Tr::s", "Foo::s", "m::inner", "K"]
        );
        assert!(symbol(&facts, "Foo::new").singleton && symbol(&facts, "Foo::new").exported);
        assert!(!symbol(&facts, "Foo::get").singleton && !symbol(&facts, "Foo::get").exported);
        assert!(symbol(&facts, "Tr::d").exported);
        let implementing: Vec<&ScopeRecord> =
            facts.scopes.iter().filter(|scope| scope.id == "Foo").collect();
        assert_eq!(implementing.len(), 2);
        assert_eq!(implementing[1].includes, ["Tr"]);
    }

    #[test]
    fn classifies_calls_including_those_inside_macros() {
        let facts = extract(
            "impl Foo {\n    fn run(&self) {\n        self.helper();\n        dep::free(1);\n        Bar::make::<u8>(2);\n        let x = Foo::new(1);\n        x.get();\n        other.go();\n        assert_eq!(greet(\"x\"), y.walk());\n    }\n}\n",
        );
        let call = |name: &str| {
            facts
                .calls
                .iter()
                .find(|call| call.name == name && call.dispatch == Dispatch::Method)
                .unwrap_or_else(|| panic!("missing call {name}"))
        };
        assert_eq!(call("helper").receiver_kind, ReceiverKind::Current);
        assert_eq!(call("helper").self_scope.as_deref(), Some("Foo"));
        assert_eq!(call("free").receiver_path.as_deref(), Some("dep"));
        assert_eq!(call("make").receiver_path.as_deref(), Some("Bar"));
        assert_eq!(call("get").receiver_kind, ReceiverKind::New);
        assert_eq!(call("get").receiver_path.as_deref(), Some("Foo"));
        assert_eq!(call("go").receiver_kind, ReceiverKind::Unknown);
        assert_eq!(call("greet").receiver_kind, ReceiverKind::Current);
        assert_eq!(call("walk").receiver_kind, ReceiverKind::Unknown);
        assert!(facts.calls.iter().all(|call| call.owner.as_deref() == Some("Foo::run")));
    }
}
