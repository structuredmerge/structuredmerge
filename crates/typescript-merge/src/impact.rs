//! TypeScript/JavaScript fact extraction for `ast_merge::impact`, built on
//! `tree_haver::parse_normalized_with_language_pack` (TSLP) and
//! `NormalizedTreeIndex::canonical_ast_fingerprint`.
//!
//! The model is syntactic. Ids are `Class.member` or a bare top-level name,
//! without the module path, so imports are matched by name. Signatures compare
//! parameter and return types, not parameter names. Receivers are typed only
//! when a local is bound from `new Class(..)`. Structural typing, re-exports,
//! declaration merging and values passed around as callbacks are not followed.

use ast_merge::impact::{
    CallSite, Dispatch, DynamicEscape, FileFacts, ReceiverKind, ScopeRecord, SymbolRecord,
};
use std::collections::HashMap;
use tree_haver::{
    NormalizedTreeIndex, NormalizedTreeNode, ParserRequest, parse_normalized_with_language_pack,
};

/// Extract TypeScript/TSX/JS scopes, symbols, call sites and dynamic escapes
/// using TreeHaver's normalized tree.
pub fn extract_symbol_facts(source: &str, file: &str, is_tsx: bool) -> FileFacts {
    let language = if is_tsx { "tsx" } else { "typescript" };
    let parsed = parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: language.to_string(),
        dialect: Some(language.to_string()),
    });

    let mut facts =
        FileFacts { file: file.to_string(), language: language.to_string(), ..Default::default() };

    if !parsed.ok {
        facts.parse_errors.extend(parsed.diagnostics.iter().cloned());
        if facts.parse_errors.is_empty() {
            facts.parse_errors.push(format!("TreeHaver could not parse {language} source"));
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

/// Where the walk currently is. `class` is the enclosing class, `owner` the
/// enclosing callable, and `locals` maps a local to the class it was
/// constructed from.
#[derive(Clone, Default)]
struct Ctx {
    class: Option<String>,
    owner: Option<String>,
    owner_static: bool,
    exported: bool,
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

    fn line(node: Node<'_>) -> usize {
        node.span.start_point.row + 1
    }

    fn visit_children(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        for child in self.children(node) {
            self.visit(child, ctx);
        }
    }

    fn visit(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        match node.kind.as_str() {
            "export_statement" => {
                let mut inner = Ctx { exported: true, ..ctx.clone() };
                self.visit_children(node, &mut inner);
                ctx.locals = inner.locals;
            }
            "class_declaration" | "abstract_class_declaration" => self.visit_class(node, ctx),
            "function_declaration" | "generator_function_declaration" | "method_definition" => {
                if let Some(name) = self.field(node, "name") {
                    self.visit_callable(node, &Self::text(name), ctx);
                }
            }
            "interface_declaration" | "type_alias_declaration" | "enum_declaration" => {
                self.declare_type(node, ctx);
                for child in self.children(node) {
                    if child.field_name.as_deref() != Some("name") {
                        self.visit(child, ctx);
                    }
                }
            }
            "variable_declarator" => self.visit_declarator(node, ctx),
            "call_expression" => self.visit_call(node, ctx),
            "new_expression" => {
                if let Some(constructor) = self.field(node, "constructor")
                    && constructor.kind == "identifier"
                {
                    let class = Self::text(constructor);
                    let mut call = self.call_site(node, "constructor", ctx);
                    call.qualifier = Some(class.clone());
                    call.target = Some(format!("{class}.constructor"));
                    call.receiver_kind = ReceiverKind::New;
                    call.receiver_path = Some(class);
                    self.facts.calls.push(call);
                }
                for child in self.children(node) {
                    if child.field_name.as_deref() != Some("constructor")
                        || child.kind != "identifier"
                    {
                        self.visit(child, ctx);
                    }
                }
            }
            "jsx_opening_element" | "jsx_self_closing_element" => {
                // A capitalized JSX tag is a use of that component.
                if let Some(name) = self.field(node, "name")
                    && Self::text(name).starts_with(char::is_uppercase)
                {
                    self.reference(name, ctx);
                }
                for child in self.children(node) {
                    if child.field_name.as_deref() != Some("name") {
                        self.visit(child, ctx);
                    }
                }
            }
            "type_identifier" => self.reference(node, ctx),
            "comment" | "string" => {}
            _ => self.visit_children(node, ctx),
        }
    }

    fn visit_class(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let Some(name) = self.field(node, "name") else {
            return self.visit_children(node, ctx);
        };
        let id = Self::text(name);
        let mut superclass = None;
        for heritage in self.children(node).into_iter().filter(|c| c.kind == "class_heritage") {
            for clause in self.children(heritage) {
                if clause.kind == "extends_clause"
                    && let Some(value) = self.field(clause, "value")
                {
                    superclass = Some(Self::text(value));
                }
                self.visit(clause, ctx);
            }
        }
        self.facts.scopes.push(ScopeRecord {
            id: id.clone(),
            kind: "class".into(),
            superclass,
            file: self.file.to_string(),
            line: Self::line(node),
            ..ScopeRecord::default()
        });
        let mut inner = Ctx { class: Some(id), exported: ctx.exported, ..Ctx::default() };
        if let Some(body) = self.field(node, "body") {
            self.visit_children(body, &mut inner);
        }
    }

    /// Interfaces, type aliases and enums are symbols whose whole definition is the body.
    fn declare_type(&mut self, node: Node<'_>, ctx: &Ctx) {
        let Some(name) = self.field(node, "name") else { return };
        let name = Self::text(name);
        self.facts.symbols.push(SymbolRecord {
            id: name.clone(),
            name,
            kind: "constant".into(),
            body_fingerprint: self.index.canonical_ast_fingerprint(node),
            exported: ctx.exported,
            file: self.file.to_string(),
            line: Self::line(node),
            ..SymbolRecord::default()
        });
    }

    /// `const f = (..) => ..` declares a callable; `const x = new C(..)` types the local.
    fn visit_declarator(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let name = self.field(node, "name").filter(|n| n.kind == "identifier").map(Self::text);
        let value = self.field(node, "value");
        match (name, value) {
            (Some(name), Some(value))
                if matches!(value.kind.as_str(), "arrow_function" | "function_expression") =>
            {
                if ctx.owner.is_none() && ctx.class.is_none() {
                    self.visit_callable(value, &name, ctx);
                } else {
                    self.visit(value, ctx);
                }
            }
            (Some(name), Some(value)) => {
                self.visit(value, ctx);
                let constructed = (value.kind == "new_expression")
                    .then(|| self.field(value, "constructor"))
                    .flatten()
                    .filter(|constructor| constructor.kind == "identifier")
                    .map(Self::text);
                match constructed {
                    Some(class) => ctx.locals.insert(name, class),
                    None => ctx.locals.remove(&name),
                };
            }
            _ => {}
        }
        for child in self.children(node) {
            if !matches!(child.field_name.as_deref(), Some("name" | "value")) {
                self.visit(child, ctx);
            }
        }
    }

    /// Parameter and return types without parameter names.
    fn signature(&self, node: Node<'_>, prefix: &str) -> (String, Vec<String>) {
        let mut trailing = 0;
        let mut types = Vec::new();
        if let Some(parameters) = self.field(node, "parameters") {
            for parameter in self.children(parameters).into_iter().filter(|p| p.named) {
                let annotation = self
                    .field(parameter, "type")
                    .map(|annotation| {
                        Self::text(annotation).trim_start_matches(':').trim().to_string()
                    })
                    .unwrap_or_else(|| "_".into());
                let rest = self
                    .field(parameter, "pattern")
                    .is_some_and(|pattern| pattern.kind == "rest_pattern");
                let optional = parameter.kind == "optional_parameter"
                    || self.field(parameter, "value").is_some();
                trailing = if optional { trailing + 1 } else { 0 };
                types.push(format!(
                    "{}{annotation}{}",
                    if rest { "..." } else { "" },
                    if optional { "?" } else { "" }
                ));
            }
        } else if self.field(node, "parameter").is_some() {
            types.push("_".into());
        }
        let generics = self.field(node, "type_parameters").map(Self::text).unwrap_or_default();
        let returns = self.field(node, "return_type").map(Self::text).unwrap_or_default();
        let render =
            |count: usize| format!("{prefix}{generics}({}){returns}", types[..count].join(", "));
        let compatible = (types.len() - trailing..types.len()).map(render).collect();
        (render(types.len()), compatible)
    }

    fn visit_callable(&mut self, node: Node<'_>, name: &str, ctx: &mut Ctx) {
        let modifiers: Vec<String> = self
            .children(node)
            .into_iter()
            .filter(|c| !c.named || c.kind == "accessibility_modifier")
            .map(Self::text)
            .collect();
        let is_static = modifiers.iter().any(|m| m == "static");
        let private = modifiers.iter().any(|m| m == "private") || name.starts_with('#');
        let id = match &ctx.class {
            Some(class) => format!("{class}.{name}"),
            None => name.to_string(),
        };
        let body = self.field(node, "body");
        let prefix: String = modifiers
            .iter()
            .filter(|m| matches!(m.as_str(), "static" | "async" | "get" | "set" | "*"))
            .map(|m| format!("{m} "))
            .collect();
        let (signature, compatible_signatures) = self.signature(node, &prefix);
        self.facts.symbols.push(SymbolRecord {
            id: id.clone(),
            name: name.to_string(),
            kind: node.kind.clone(),
            owner: ctx.class.clone().unwrap_or_default(),
            singleton: is_static,
            signature,
            compatible_signatures,
            parameters: None,
            body_fingerprint: ast_merge::impact::positional_body_fingerprint(
                self.index,
                self.field(node, "parameters"),
                body,
            ),
            exported: ctx.exported && !private,
            file: self.file.to_string(),
            line: Self::line(node),
            alias_of: None,
        });
        let mut inner =
            Ctx { owner: Some(id), owner_static: is_static, locals: HashMap::new(), ..ctx.clone() };
        for child in self.children(node) {
            if child.field_name.as_deref() != Some("name") {
                self.visit(child, &mut inner);
            }
        }
    }

    fn call_site(&self, node: Node<'_>, name: &str, ctx: &Ctx) -> CallSite {
        CallSite {
            name: name.to_string(),
            file: self.file.to_string(),
            line: Self::line(node),
            offset: node.span.range.start_byte,
            owner: ctx.owner.clone(),
            ..CallSite::default()
        }
    }

    fn reference(&mut self, node: Node<'_>, ctx: &Ctx) {
        let name = Self::text(node);
        let mut call = self.call_site(node, &name, ctx);
        call.dispatch = Dispatch::Constant;
        call.receiver_kind = ReceiverKind::Const;
        call.target = Some(name.clone());
        call.receiver_path = Some(name);
        self.facts.calls.push(call);
    }

    fn escape(&mut self, kind: &str, node: Node<'_>, ctx: &Ctx) {
        self.facts.dynamic_escapes.push(DynamicEscape {
            kind: kind.to_string(),
            file: self.file.to_string(),
            line: Self::line(node),
            snippet: node.source_fragment.lines().next().unwrap_or("").trim().to_string(),
            owner: ctx.owner.clone(),
            scope: ctx.class.clone(),
            call: Some(self.call_site(node, kind, ctx)),
        });
    }

    fn visit_call(&mut self, node: Node<'_>, ctx: &mut Ctx) {
        let function = self.field(node, "function");
        let mut receiver = None;
        if let Some(function) = function {
            match function.kind.as_str() {
                "member_expression" => {
                    let object = self.field(function, "object");
                    receiver = object;
                    if let Some(property) = self.field(function, "property") {
                        let name = Self::text(property);
                        let mut call = self.call_site(node, &name, ctx);
                        let object_text = object.map(Self::text).unwrap_or_default();
                        match object.map(|o| o.kind.as_str()) {
                            Some("new_expression") => {
                                if let Some(class) = object
                                    .and_then(|o| self.field(o, "constructor"))
                                    .filter(|n| n.kind == "identifier")
                                {
                                    let class = Self::text(class);
                                    call.receiver_kind = ReceiverKind::New;
                                    call.target = Some(format!("{class}.{name}"));
                                    call.receiver_path = Some(class);
                                }
                            }
                            Some("this") => {
                                call.receiver_kind = ReceiverKind::Current;
                                call.self_scope = ctx.class.clone();
                                call.self_singleton = ctx.owner_static;
                            }
                            Some("identifier") => {
                                call.qualifier = Some(object_text.clone());
                                if let Some(class) = ctx.locals.get(&object_text) {
                                    call.receiver_kind = ReceiverKind::New;
                                    call.target = Some(format!("{class}.{name}"));
                                    call.receiver_path = Some(class.clone());
                                } else if object_text.starts_with(char::is_uppercase) {
                                    call.receiver_kind = ReceiverKind::Const;
                                    call.target = Some(format!("{object_text}.{name}"));
                                    call.receiver_path = Some(object_text);
                                }
                            }
                            Some(
                                "string" | "number" | "array" | "object" | "template_string"
                                | "regex",
                            ) => call.receiver_kind = ReceiverKind::Literal,
                            _ => call.qualifier = Some(object_text),
                        }
                        self.facts.calls.push(call);
                    }
                }
                "subscript_expression" => {
                    receiver = Some(function);
                    self.escape("dynamic_bracket_call", node, ctx);
                }
                "identifier" => {
                    let name = Self::text(function);
                    if matches!(name.as_str(), "eval" | "Function") {
                        self.escape(&name, node, ctx);
                    }
                    let mut call = self.call_site(node, &name, ctx);
                    call.receiver_kind = ReceiverKind::Current;
                    self.facts.calls.push(call);
                }
                "super" => {}
                _ => receiver = Some(function),
            }
        }
        if let Some(receiver) = receiver
            && !matches!(receiver.kind.as_str(), "identifier" | "this")
        {
            self.visit(receiver, ctx);
        }
        for child in self.children(node) {
            if child.field_name.as_deref() != Some("function") {
                self.visit(child, ctx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extract(source: &str) -> FileFacts {
        let facts = extract_symbol_facts(source, "index.ts", false);
        assert!(facts.parse_errors.is_empty(), "{:?}", facts.parse_errors);
        facts
    }

    fn symbol<'f>(facts: &'f FileFacts, id: &str) -> &'f SymbolRecord {
        facts.symbols.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("missing {id}"))
    }

    #[test]
    fn signatures_ignore_parameter_names_but_not_types() {
        let before = extract("export function calc(x: number, y?: string): number { return 1; }");
        let renamed = extract("export function calc(a: number, b?: string): number { return 1; }");
        let retyped = extract("export function calc(x: string, y?: string): number { return 1; }");
        assert_eq!(symbol(&before, "calc").signature, "(number, string?): number");
        assert_eq!(symbol(&renamed, "calc").signature, symbol(&before, "calc").signature);
        assert_ne!(symbol(&retyped, "calc").signature, symbol(&before, "calc").signature);
    }

    #[test]
    fn records_classes_members_types_and_arrow_functions() {
        let facts = extract(
            "export class A extends B {\n  static make(x: number): A { return new A(x); }\n  constructor(private x: number) { super(); }\n  private hidden() {}\n  get(k?: string): number { return this.helper(); }\n}\nexport interface I { a: number }\nexport type T = I | null;\nexport enum E { X }\nexport const f = (a: number) => a;\nfunction local() {}\n",
        );
        let ids: Vec<&str> = facts.symbols.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            ["A.make", "A.constructor", "A.hidden", "A.get", "I", "T", "E", "f", "local"]
        );
        assert!(symbol(&facts, "A.make").singleton && symbol(&facts, "A.make").exported);
        assert!(!symbol(&facts, "A.hidden").exported);
        assert!(!symbol(&facts, "local").exported);
        assert_eq!(facts.scopes[0].superclass.as_deref(), Some("B"));
    }

    #[test]
    fn classifies_calls_constructors_and_type_references() {
        let facts = extract(
            "class C {\n  run(arg: I) {\n    this.helper();\n    const v = new A(1);\n    v.get();\n    A.make(2);\n    arg.go();\n    bare(1);\n    obj[k]();\n  }\n}\n",
        );
        let call = |name: &str| {
            facts
                .calls
                .iter()
                .find(|call| call.name == name)
                .unwrap_or_else(|| panic!("missing call {name}"))
        };
        assert_eq!(call("helper").receiver_kind, ReceiverKind::Current);
        assert_eq!(call("helper").self_scope.as_deref(), Some("C"));
        assert_eq!(call("constructor").receiver_kind, ReceiverKind::New);
        assert_eq!(call("constructor").receiver_path.as_deref(), Some("A"));
        assert_eq!(call("get").receiver_kind, ReceiverKind::New);
        assert_eq!(call("make").receiver_kind, ReceiverKind::Const);
        assert_eq!(call("go").receiver_kind, ReceiverKind::Unknown);
        assert_eq!(call("bare").receiver_kind, ReceiverKind::Current);
        assert_eq!(call("I").dispatch, Dispatch::Constant);
        assert_eq!(facts.dynamic_escapes[0].kind, "dynamic_bracket_call");
        assert_eq!(facts.dynamic_escapes[0].owner.as_deref(), Some("C.run"));
    }

    #[test]
    fn capitalized_jsx_tags_reference_their_component() {
        let facts =
            extract_symbol_facts("const el = <Foo a={1}><bar /><Baz /></Foo>;", "a.tsx", true);
        assert!(facts.parse_errors.is_empty(), "{:?}", facts.parse_errors);
        let references: Vec<&str> = facts
            .calls
            .iter()
            .filter(|call| call.dispatch == Dispatch::Constant)
            .map(|call| call.name.as_str())
            .collect();
        assert_eq!(references, ["Foo", "Baz"]);
    }
}
