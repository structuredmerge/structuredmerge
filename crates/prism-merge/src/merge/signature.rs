//! Structural signatures: the identity a statement is matched by.
//!
//! Mirrors `FileAnalysis#compute_node_signature` and
//! `Prism::Merge.ruby_dsl_signature_generator` in the Ruby gem. Symbols and
//! strings are kept apart because the gem compares Ruby values.

use ruby_prism::{CallNode, DefNode, Location, Node};

use super::{MergeError, Signatures};
use crate::prism_tree::kind;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) enum Part {
    Sym(String),
    Str(String),
    Nil,
    Line(usize),
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) struct Signature(&'static str, Vec<Part>);

pub(super) struct SignatureContext<'a> {
    pub(super) signatures: Signatures,
    /// The `X` of `Gem::Specification.new do |X|`.
    pub(super) gemspec_var: Option<&'a str>,
}

pub(super) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn slice(location: &Location<'_>) -> Part {
    Part::Str(text(location.as_slice()))
}

fn sym(bytes: &[u8]) -> Part {
    Part::Sym(text(bytes))
}

fn preview(node: Option<Node<'_>>) -> Part {
    Part::Str(node.map_or_else(String::new, |node| {
        text(node.location().as_slice()).chars().take(30).collect()
    }))
}

pub(super) fn line(value: i32) -> usize {
    usize::try_from(value).unwrap_or_default()
}

pub(super) fn is_block(node: Option<&Node<'_>>) -> bool {
    node.is_some_and(|node| node.as_block_node().is_some())
}

impl SignatureContext<'_> {
    pub(super) fn of(&self, node: &Node<'_>) -> Result<Signature, MergeError> {
        if self.signatures == Signatures::RubyDsl
            && let Some(signature) = dsl_signature(node)
        {
            return Ok(signature);
        }
        self.structural(node)
    }

    fn receiver(&self, receiver: Option<Node<'_>>) -> Part {
        let Some(receiver) = receiver else {
            return Part::Nil;
        };
        let source = text(receiver.location().as_slice());
        if self.gemspec_var == Some(source.as_str()) {
            Part::Sym("__gemspec_var__".to_string())
        } else {
            Part::Str(source)
        }
    }

    #[allow(clippy::too_many_lines)]
    fn structural(&self, node: &Node<'_>) -> Result<Signature, MergeError> {
        Ok(match node {
            Node::DefNode { .. } => {
                let node = node.as_def_node().unwrap();
                let mut parts = vec![sym(node.name().as_slice())];
                parts.extend(parameters(&node)?);
                Signature("def", parts)
            }
            Node::ClassNode { .. } => {
                let path = node.as_class_node().unwrap().constant_path();
                Signature("class", vec![slice(&path.location())])
            }
            Node::ModuleNode { .. } => {
                let path = node.as_module_node().unwrap().constant_path();
                Signature("module", vec![slice(&path.location())])
            }
            Node::SingletonClassNode { .. } => {
                let expression = node.as_singleton_class_node().unwrap().expression();
                Signature("singleton_class", vec![slice(&expression.location())])
            }
            Node::ConstantWriteNode { .. } => {
                let node = node.as_constant_write_node().unwrap();
                Signature("const", vec![sym(node.name().as_slice())])
            }
            Node::ConstantPathWriteNode { .. } => {
                let node = node.as_constant_path_write_node().unwrap();
                Signature("const", vec![slice(&node.target().location())])
            }
            Node::LocalVariableWriteNode { .. } => {
                let node = node.as_local_variable_write_node().unwrap();
                Signature("local_var", vec![sym(node.name().as_slice())])
            }
            Node::InstanceVariableWriteNode { .. } => {
                let node = node.as_instance_variable_write_node().unwrap();
                Signature("ivar", vec![sym(node.name().as_slice())])
            }
            Node::ClassVariableWriteNode { .. } => {
                let node = node.as_class_variable_write_node().unwrap();
                Signature("cvar", vec![sym(node.name().as_slice())])
            }
            Node::GlobalVariableWriteNode { .. } => {
                let node = node.as_global_variable_write_node().unwrap();
                Signature("gvar", vec![sym(node.name().as_slice())])
            }
            Node::MultiWriteNode { .. } => {
                let node = node.as_multi_write_node().unwrap();
                let targets = node.lefts().iter().map(|target| match target {
                    Node::LocalVariableTargetNode { .. }
                    | Node::InstanceVariableTargetNode { .. }
                    | Node::ClassVariableTargetNode { .. }
                    | Node::GlobalVariableTargetNode { .. } => sym(target.location().as_slice()),
                    _ => slice(&target.location()),
                });
                Signature("multi_write", targets.collect())
            }
            Node::IfNode { .. } => {
                let predicate = node.as_if_node().unwrap().predicate();
                Signature("if", vec![slice(&predicate.location())])
            }
            Node::UnlessNode { .. } => {
                let predicate = node.as_unless_node().unwrap().predicate();
                Signature("unless", vec![slice(&predicate.location())])
            }
            Node::CaseNode { .. } => {
                Signature("case", vec![subject(node.as_case_node().unwrap().predicate())])
            }
            Node::CaseMatchNode { .. } => {
                let predicate = node.as_case_match_node().unwrap().predicate();
                Signature("case_match", vec![subject(predicate)])
            }
            Node::WhileNode { .. } => {
                let predicate = node.as_while_node().unwrap().predicate();
                Signature("while", vec![slice(&predicate.location())])
            }
            Node::UntilNode { .. } => {
                let predicate = node.as_until_node().unwrap().predicate();
                Signature("until", vec![slice(&predicate.location())])
            }
            Node::ForNode { .. } => {
                let node = node.as_for_node().unwrap();
                let parts = [node.index(), node.collection()];
                Signature("for", parts.iter().map(|part| slice(&part.location())).collect())
            }
            Node::BeginNode { .. } => {
                let statements = node.as_begin_node().unwrap().statements();
                let first = statements.and_then(|statements| statements.body().iter().next());
                Signature("begin", vec![preview(first)])
            }
            Node::CallNode { .. } => {
                let node = node.as_call_node().unwrap();
                let name = node.name().as_slice();
                let identifier = if name.ends_with(b"=") {
                    self.receiver(node.receiver())
                } else {
                    first_argument(&node)
                };
                let label = if node.block().is_some() { "call_with_block" } else { "call" };
                Signature(label, vec![sym(name), identifier])
            }
            Node::SuperNode { .. } => {
                let block = node.as_super_node().unwrap().block().is_some();
                Signature(if block { "super_block" } else { "super" }, vec![])
            }
            Node::ForwardingSuperNode { .. } => {
                let block = node.as_forwarding_super_node().unwrap().block().is_some();
                let label = if block { "forwarding_super_block" } else { "forwarding_super" };
                Signature(label, vec![])
            }
            Node::CallOperatorWriteNode { .. } => {
                let node = node.as_call_operator_write_node().unwrap();
                let parts = vec![sym(node.write_name().as_slice()), self.receiver(node.receiver())];
                Signature("call_op_write", parts)
            }
            Node::LambdaNode { .. } => {
                Signature("lambda", vec![subject(node.as_lambda_node().unwrap().parameters())])
            }
            Node::ParenthesesNode { .. } => {
                let body = node.as_parentheses_node().unwrap().body();
                let first = body.and_then(|body| body.as_statements_node()?.body().iter().next());
                Signature("parens", vec![preview(first)])
            }
            Node::PreExecutionNode { .. } => positional("pre_execution", node),
            Node::PostExecutionNode { .. } => positional("post_execution", node),
            // Anything else only matches itself at the same line.
            _ => positional(kind(node), node),
        })
    }
}

fn positional(label: &'static str, node: &Node<'_>) -> Signature {
    Signature(label, vec![Part::Line(line(node.location().start_line()))])
}

fn subject(node: Option<Node<'_>>) -> Part {
    node.map_or_else(|| Part::Str(String::new()), |node| slice(&node.location()))
}

fn first_argument(call: &CallNode<'_>) -> Part {
    let first = call.arguments().and_then(|arguments| arguments.arguments().iter().next());
    match first {
        None => Part::Nil,
        Some(Node::StringNode { .. }) => {
            Part::Str(text(first.unwrap().as_string_node().unwrap().unescaped()))
        }
        Some(Node::SymbolNode { .. }) => sym(first.unwrap().as_symbol_node().unwrap().unescaped()),
        Some(other) => slice(&other.location()),
    }
}

/// Parameter names in the gem's order. Names only: defaults do not count.
fn parameters(node: &DefNode<'_>) -> Result<Vec<Part>, MergeError> {
    let Some(parameters) = node.parameters() else {
        return Ok(vec![]);
    };
    let named = |name: Option<ruby_prism::ConstantId<'_>>| {
        name.map_or(Part::Nil, |name| sym(name.as_slice()))
    };
    let mut parts = vec![];
    for parameter in parameters.requireds().iter().chain(parameters.optionals().iter()) {
        parts.push(positional_parameter(&parameter)?);
    }
    if let Some(rest) = parameters.rest().and_then(|rest| rest.as_rest_parameter_node()) {
        parts.push(named(rest.name()));
    }
    for parameter in parameters.posts().iter() {
        parts.push(positional_parameter(&parameter)?);
    }
    for parameter in parameters.keywords().iter() {
        if let Some(keyword) = parameter.as_required_keyword_parameter_node() {
            parts.push(sym(keyword.name().as_slice()));
        } else if let Some(keyword) = parameter.as_optional_keyword_parameter_node() {
            parts.push(sym(keyword.name().as_slice()));
        }
    }
    if let Some(rest) = parameters.keyword_rest() {
        if let Some(rest) = rest.as_keyword_rest_parameter_node() {
            parts.push(named(rest.name()));
        } else if rest.as_forwarding_parameter_node().is_some() {
            parts.push(Part::Sym("forwarding".to_string()));
        }
    }
    if let Some(block) = parameters.block().and_then(|block| block.as_block_parameter_node()) {
        parts.push(named(block.name()));
    }
    Ok(parts)
}

fn positional_parameter(node: &Node<'_>) -> Result<Part, MergeError> {
    if let Some(node) = node.as_required_parameter_node() {
        return Ok(sym(node.name().as_slice()));
    }
    if let Some(node) = node.as_optional_parameter_node() {
        return Ok(sym(node.name().as_slice()));
    }
    // The gem raises here: a destructured parameter has no name.
    Err(MergeError::unsupported("destructured parameter", line(node.location().start_line())))
}

fn dsl_signature(node: &Node<'_>) -> Option<Signature> {
    // `gem "x" if cond` is the same declaration as `gem "x"`.
    let statements = match node {
        Node::CallNode { .. } => return dsl_call(&node.as_call_node()?),
        Node::IfNode { .. } => node.as_if_node()?.statements()?,
        Node::UnlessNode { .. } => node.as_unless_node()?.statements()?,
        _ => return None,
    };
    let mut body = statements.body().iter();
    let only = body.next()?;
    if body.next().is_some() {
        return None;
    }
    dsl_call(&only.as_call_node()?)
}

fn dsl_call(call: &CallNode<'_>) -> Option<Signature> {
    let name = call.name().as_slice();
    Some(match name {
        b"source" | b"gemspec" => Signature("ruby_dsl_singleton", vec![sym(name)]),
        b"require" => Signature("call", vec![sym(name), first_argument(call)]),
        b"git_source" | b"gem" | b"eval_gemfile" | b"platform" | b"group" | b"task" => {
            Signature("ruby_dsl_call", vec![sym(name), first_argument(call)])
        }
        b"desc" => {
            let arguments = call.arguments().map(|arguments| arguments.arguments());
            let only = arguments.filter(|arguments| arguments.iter().count() == 1);
            let plain = only.and_then(|arguments| {
                arguments.iter().next()?.as_string_node().map(|s| text(s.unescaped()))
            });
            let description = match plain {
                Some(plain) if call.receiver().is_none() && call.block().is_none() => {
                    Part::Str(plain)
                }
                _ => slice(&call.location()),
            };
            Signature("ruby_dsl_desc", vec![description])
        }
        _ => return None,
    })
}
