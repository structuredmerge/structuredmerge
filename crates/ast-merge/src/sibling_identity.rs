//! Which children of the merged sides are one child, where a key alone does
//! not tell: a name declared under a condition, and a child known by a
//! second identity.

use std::collections::HashMap;

use crate::recursive_merge::{MergeNode, MergeShape};

/// Marks, in [`MergeNode::names`], a second identity. Two children whose keys
/// differ, each without a counterpart on the other side, are one child when
/// they share it.
pub const ALIAS: &str = "\u{0}alias:";

/// Divides a name from the condition it is declared under. The alternatives
/// of a condition, the settings of an alternative and the fields of a setting
/// are divided by the characters after it.
const CONDITION: char = '\u{1}';
const ALTERNATIVE: char = '\u{2}';
const SETTING: char = '\u{3}';
const FIELD: char = '\u{4}';

/// What a condition asks of one setting: that it has a value, or has not. A
/// setting has one value at a time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Setting {
    pub name: String,
    pub value: String,
    pub holds: bool,
}

/// `name` as declared under a condition: any one of `alternatives`, each of
/// which asks for all its settings.
pub fn under_condition(name: &str, alternatives: &[Vec<Setting>]) -> String {
    let mut out = format!("{name}{CONDITION}");
    for (index, settings) in alternatives.iter().enumerate() {
        if index > 0 {
            out.push(ALTERNATIVE);
        }
        for (index, setting) in settings.iter().enumerate() {
            if index > 0 {
                out.push(SETTING);
            }
            let holds = if setting.holds { "" } else { "!" };
            out.push_str(&format!("{}{FIELD}{}{FIELD}{holds}", setting.name, setting.value));
        }
    }
    out
}

/// A name or key without the condition it is under.
pub fn unconditioned(name: &str) -> &str {
    name.split(CONDITION).next().unwrap_or(name)
}

/// Whether two declarations can hold one name at once. They can not when
/// their conditions exclude each other.
pub(crate) fn same_name(left: &str, right: &str) -> bool {
    match (left.split_once(CONDITION), right.split_once(CONDITION)) {
        (Some((left, under)), Some((right, other))) => left == right && !excludes(under, other),
        _ => unconditioned(left) == unconditioned(right),
    }
}

fn excludes(left: &str, right: &str) -> bool {
    let contradicts = |left: &str, right: &str| {
        let fields = |setting: &str| {
            let mut fields = setting.split(FIELD).map(str::to_owned);
            Some((fields.next()?, fields.next()?, fields.next()? != "!"))
        };
        let (Some(left), Some(right)) = (fields(left), fields(right)) else { return false };
        left.0 == right.0 && if left.1 == right.1 { left.2 != right.2 } else { left.2 && right.2 }
    };
    left.split(ALTERNATIVE).all(|one| {
        right.split(ALTERNATIVE).all(|other| {
            one.split(SETTING)
                .any(|held| other.split(SETTING).any(|asked| contradicts(held, asked)))
        })
    })
}

fn condition(node: &MergeNode) -> Option<&str> {
    node.names.iter().find_map(|name| name.split_once(CONDITION)).map(|(_, under)| under)
}

fn needs_aligning(node: &MergeNode) -> bool {
    node.names.iter().any(|name| name.starts_with(ALIAS) || name.contains(CONDITION))
        || matches!(&node.shape, MergeShape::Group { children, .. }
            if children.iter().any(needs_aligning))
}

/// Give the children that are one child in several trees one key, and those
/// that are not different keys. The first tree's keys are the ones kept.
/// `None` when the keys already say it.
pub(crate) fn aligned<const N: usize>(trees: [&MergeNode; N]) -> Option<[MergeNode; N]> {
    if !trees.iter().any(|tree| needs_aligning(tree)) {
        return None;
    }
    let mut trees = trees.map(Clone::clone);
    align(trees.iter_mut().collect());
    Some(trees)
}

fn align(nodes: Vec<&mut MergeNode>) {
    let mut sides: Vec<&mut Vec<MergeNode>> = nodes
        .into_iter()
        .filter_map(|node| match &mut node.shape {
            MergeShape::Group { children, .. } => Some(children),
            _ => None,
        })
        .collect();
    if sides.len() < 2 {
        return;
    }
    split_conditions(&mut sides);
    let (first, others) = sides.split_first_mut().expect("two sides");
    for other in others {
        join_aliases(first, other);
    }
    let mut same: HashMap<(String, usize), Vec<&mut MergeNode>> = HashMap::new();
    for side in sides {
        let mut seen = HashMap::<String, usize>::new();
        for child in side {
            let Some(key) = child.key.clone() else { continue };
            let occurrence = seen.entry(key.clone()).or_default();
            *occurrence += 1;
            same.entry((key, *occurrence)).or_default().push(child);
        }
    }
    same.into_values().for_each(align);
}

/// One item written for several conditions that exclude each other is several
/// items. An item also written without a condition is one that gained it.
fn split_conditions(sides: &mut [&mut Vec<MergeNode>]) {
    let mut under = HashMap::<String, Vec<Option<String>>>::new();
    for child in sides.iter().flat_map(|side| side.iter()) {
        if let Some(key) = &child.key {
            under.entry(key.clone()).or_default().push(condition(child).map(str::to_owned));
        }
    }
    under.retain(|_, conditions| {
        let known = conditions.iter().flatten().collect::<Vec<_>>();
        known.len() == conditions.len()
            && known.iter().any(|one| known.iter().any(|other| excludes(one, other)))
    });
    for child in sides.iter_mut().flat_map(|side| side.iter_mut()) {
        if let (Some(key), Some(condition)) = (&child.key, condition(child))
            && under.contains_key(key)
        {
            child.key = Some(format!("{key}{CONDITION}{condition}"));
        }
    }
}

fn join_aliases(first: &[MergeNode], other: &mut [MergeNode]) {
    let holds = |side: &[MergeNode], key: &Option<String>| side.iter().any(|it| it.key == *key);
    for at in 0..other.len() {
        if other[at].key.is_none() || holds(first, &other[at].key) {
            continue;
        }
        let twin = first.iter().find(|child| {
            let shared = |name: &String| {
                name.starts_with(ALIAS) && other[at].names.iter().any(|held| same_name(held, name))
            };
            child.key.is_some() && child.names.iter().any(shared) && !holds(other, &child.key)
        });
        if let Some(twin) = twin {
            other[at].key.clone_from(&twin.key);
        }
    }
}
