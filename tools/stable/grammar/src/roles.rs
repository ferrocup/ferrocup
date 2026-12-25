//! Works out the roles of a node's children from its rule, and where an accessor looks for each.

use crate::description::{Description, Error, Sort, error};
use crate::kinds::snake_case;
use crate::rule::{Element, Rule};

/// A role: what an accessor gives.
#[derive(Debug)]
pub(crate) struct Role {
    /// The name of the accessor.
    pub(crate) name: String,
    /// The kind, the set or the choice that it gives.
    pub(crate) target: String,
    /// Whether there may be more than one.
    pub(crate) repeats: bool,
    /// The token that an accessor looks after, when another role before it takes a kind in common.
    pub(crate) after: Option<Anchor>,
    /// The tokens that an accessor looks before, whichever comes first, one for each role after it
    /// that does.
    pub(crate) before: Vec<Anchor>,
}

/// A token of a node that keeps two roles apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Anchor {
    /// Its kind, or the set it is one of.
    pub(crate) target: String,
    /// How many tokens of those kinds the node has before it.
    pub(crate) nth: usize,
}

/// An element of a rule, with where it stands.
struct Place<'d> {
    element: &'d Element,
    sort: Sort,
    kinds: Vec<&'d str>,
    /// The parts around it that may be missing, the outermost first, each by a number of its own. An
    /// element is always there when an element whose parts start with these is.
    may_miss: Vec<usize>,
    /// The parts around it that may repeat, the same way.
    repeats: Vec<usize>,
}

impl Place<'_> {
    fn is_token(&self) -> bool {
        matches!(self.sort, Sort::Token | Sort::Set)
    }

    fn shares_a_kind(&self, other: &Self) -> bool {
        self.kinds.iter().any(|kind| other.kinds.contains(kind))
    }

    /// Whether both can repeat together, so that either comes after the other.
    fn repeats_with(&self, other: &Self) -> bool {
        matches!((self.repeats.first(), other.repeats.first()), (Some(a), Some(b)) if a == b)
    }
}

/// The words that Rust keeps for itself, and the names that every view has.
const TAKEN: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "can_cast", "cast", "const",
    "continue", "crate", "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for",
    "gen", "if", "impl", "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override",
    "priv", "pub", "ref", "return", "self", "static", "struct", "super", "syntax", "trait", "true",
    "try", "type", "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// The roles of a node with this whole rule, in the order that they first appear in.
pub(crate) fn roles(description: &Description, whole: &Rule) -> Result<Vec<Role>, Error> {
    let mut places = Vec::new();
    place(description, whole, &mut Around::default(), &mut places);

    // Each role, and the places it is at.
    let mut roles: Vec<(Role, Vec<usize>)> = Vec::new();
    for (index, found) in places.iter().enumerate() {
        let Element {
            line, label, name, ..
        } = found.element;
        let role = match label {
            Some(label) => label.clone(),
            None if found.is_token() => continue,
            None => snake_case(name),
        };
        // An accessor could not tell a token with a role from one without.
        if found.is_token()
            && places.iter().any(|other| {
                other.is_token() && other.element.label.is_none() && other.shares_a_kind(found)
            })
        {
            return error(
                *line,
                format!("a token of the role {role} is also there without the role"),
            );
        }
        if let Some((known, at)) = roles.iter_mut().find(|(known, _)| known.name == role) {
            if known.target != *name {
                return error(
                    *line,
                    format!("the role {role} is for a {} and for a {name}", known.target),
                );
            }
            known.repeats = true;
            at.push(index);
        } else {
            let role = Role {
                name: role,
                target: name.clone(),
                repeats: !found.repeats.is_empty(),
                after: None,
                before: Vec::new(),
            };
            roles.push((role, vec![index]));
        }
    }

    for index in 0..roles.len() {
        let (after, before) = anchors(description, &places, &roles, index)?;
        if let Some((role, _)) = roles.get_mut(index) {
            role.after = after;
            role.before = before;
        }
    }
    let mut named: Vec<Role> = Vec::new();
    for (mut role, at) in roles {
        let Some(element) = at.first().and_then(|&at| places.get(at)) else {
            continue;
        };
        if role.repeats && element.element.label.is_none() {
            role.name.push('s');
        }
        if TAKEN.contains(&role.name.as_str()) || named.iter().any(|known| known.name == role.name)
        {
            return error(
                element.element.line,
                format!("the role {} needs another name", role.name),
            );
        }
        named.push(role);
    }
    Ok(named)
}

/// The parts around an element while a rule is read, each by a number of its own.
#[derive(Default)]
struct Around {
    parts: usize,
    may_miss: Vec<usize>,
    repeats: Vec<usize>,
}

/// Lists the elements of a rule in order.
fn place<'d>(
    description: &'d Description,
    rule: &'d Rule,
    around: &mut Around,
    places: &mut Vec<Place<'d>>,
) {
    let mut part = |rule, may_miss: bool, repeats: bool| {
        around.parts += 1;
        let part = around.parts;
        let (missing, repeated) = (around.may_miss.len(), around.repeats.len());
        around.may_miss.extend(may_miss.then_some(part));
        around.repeats.extend(repeats.then_some(part));
        place(description, rule, around, places);
        around.may_miss.truncate(missing);
        around.repeats.truncate(repeated);
    };
    match rule {
        Rule::Sequence(rules) => {
            for rule in rules {
                part(rule, false, false);
            }
        }
        Rule::Alternatives(rules) => {
            for rule in rules {
                part(rule, true, false);
            }
        }
        Rule::Optional(rule) => part(rule, true, false),
        Rule::Repeated(rule, once) => part(rule, !once, true),
        Rule::Element(element) => {
            // Every name is declared, or reading the description would have failed.
            if let Some(sort) = description.sort(&element.name) {
                places.push(Place {
                    element,
                    sort,
                    kinds: description.kinds(&element.name),
                    may_miss: around.may_miss.clone(),
                    repeats: around.repeats.clone(),
                });
            }
        }
    }
}

/// The tokens that keep a role apart from every other that takes a kind in common with it: the one
/// after the nearest such role before it, and one before each such role after it. Each of those after
/// it needs its own, because the nearest may be missing with its token.
fn anchors(
    description: &Description,
    places: &[Place<'_>],
    roles: &[(Role, Vec<usize>)],
    index: usize,
) -> Result<(Option<Anchor>, Vec<Anchor>), Error> {
    let mut nearest = None;
    let mut before = Vec::new();
    let Some((role, at)) = roles.get(index) else {
        return Ok((None, before));
    };
    let (Some(&first), Some(&last)) = (at.first(), at.last()) else {
        return Ok((None, before));
    };
    for (other, other_at) in roles.iter().filter(|(other, _)| other.name != role.name) {
        for &there in other_at {
            let shares = at.iter().any(|&here| {
                matches!(
                    (places.get(here), places.get(there)),
                    (Some(here), Some(there)) if here.shares_a_kind(there)
                )
            });
            if !shares {
                continue;
            }
            if there < first {
                nearest = nearest
                    .filter(|&(nearest, _)| nearest > there)
                    .or(Some((there, other)));
            } else if there > last {
                match anchor(description, places, last, there) {
                    None => return not_apart(places, first, role, other),
                    Some(anchor) if before.contains(&anchor) => {}
                    Some(anchor) => before.push(anchor),
                }
            } else {
                return not_apart(places, first, role, other);
            }
        }
    }
    let after = match nearest {
        None => None,
        Some((there, other)) => match anchor(description, places, there, first) {
            None => return not_apart(places, first, role, other),
            anchor => anchor,
        },
    };
    Ok((after, before))
}

fn not_apart<T>(places: &[Place<'_>], at: usize, role: &Role, other: &Role) -> Result<T, Error> {
    error(
        places.get(at).map_or(0, |place| place.element.line),
        format!(
            "nothing keeps the roles {} and {} apart",
            role.name, other.name
        ),
    )
}

/// The first token between two places that keeps them apart: whenever something is at the second,
/// the token is there, nothing is at the first after it, and it can be told from every token before
/// it.
fn anchor(
    description: &Description,
    places: &[Place<'_>],
    first: usize,
    second: usize,
) -> Option<Anchor> {
    let earlier = places.get(first)?;
    let later = places.get(second)?;
    (first + 1..second).find_map(|at| {
        let token = places.get(at)?;
        if !token.is_token()
            || !later.may_miss.starts_with(&token.may_miss)
            || token.repeats_with(earlier)
        {
            return None;
        }
        let mut nth = 0;
        for counted in places.get(..at)? {
            if !counted.is_token() || !counted.shares_a_kind(token) {
                continue;
            }
            let is_counted = counted.repeats.is_empty()
                && token.may_miss.starts_with(&counted.may_miss)
                && counted.kinds.iter().all(|kind| token.kinds.contains(kind))
                // A keyword such as `non-sealed` is more than one token of a tree.
                && !counted
                    .kinds
                    .iter()
                    .any(|kind| description.is_many_tokens(kind));
            if !is_counted {
                return None;
            }
            nth += 1;
        }
        Some(Anchor {
            target: token.element.name.clone(),
            nth,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::description;

    const HEAD: &str = "token Lt '<'\ntoken Gt '>'\ntoken Name\ntoken Minus '-'\n\
        contextual Whole 'non-sealed'\ntokens Mark = '<' | 'non-sealed'\nnode B\n";

    /// A child of a node: its role, if it has one, and the name of what it is.
    type Child = (Option<String>, String);

    /// Every list of children that a rule allows, with each repeated part there at most twice.
    fn children(rule: &Rule) -> Vec<Vec<Child>> {
        let then = |first: &[Vec<Child>], second: &[Vec<Child>]| -> Vec<Vec<Child>> {
            first
                .iter()
                .flat_map(|a| second.iter().map(move |b| [a.clone(), b.clone()].concat()))
                .collect()
        };
        match rule {
            Rule::Element(element) => vec![vec![(element.label.clone(), element.name.clone())]],
            Rule::Optional(rule) => [vec![Vec::new()], children(rule)].concat(),
            Rule::Alternatives(rules) => rules.iter().flat_map(children).collect(),
            Rule::Sequence(rules) => rules
                .iter()
                .fold(vec![Vec::new()], |all, rule| then(&all, &children(rule))),
            Rule::Repeated(rule, once) => {
                let single = children(rule);
                let none = if *once { Vec::new() } else { vec![Vec::new()] };
                [none, single.clone(), then(&single, &single)].concat()
            }
        }
    }

    /// The children that the accessor of a role finds, by their places.
    fn found(children: &[Child], role: &Role) -> Vec<usize> {
        let find = |anchor: &Anchor| {
            (0..children.len())
                .filter(|&at| children[at].1 == anchor.target)
                .nth(anchor.nth)
        };
        let start = match &role.after {
            None => 0,
            Some(anchor) => find(anchor).map_or(children.len(), |at| at + 1),
        };
        let end = role.before.iter().filter_map(find).min();
        (start..end.unwrap_or(children.len()))
            .filter(|&at| children[at].1 == role.target)
            .take(if role.repeats { usize::MAX } else { 1 })
            .collect()
    }

    /// Checks each accessor on every list of children, and on each with any of its nodes left out.
    fn finds_its_own(text: &str) {
        let description = description::read(&format!("{HEAD}node A = {text}\n")).unwrap();
        let whole = description.nodes[1].rule.as_ref().unwrap();
        let roles = roles(&description, whole).unwrap();
        for all in children(whole) {
            let nodes: Vec<_> = (0..all.len()).filter(|&at| all[at].1 == "B").collect();
            for left_out in 0..1_u32 << nodes.len() {
                let is_there = |at: usize| {
                    let node = nodes.iter().position(|&node| node == at);
                    node.is_none_or(|node| left_out & (1 << node) == 0)
                };
                let kept: Vec<_> = (0..all.len())
                    .filter(|&at| is_there(at))
                    .map(|at| all[at].clone())
                    .collect();
                for role in &roles {
                    let own: Vec<_> = (0..kept.len())
                        .filter(|&at| kept[at].0.as_ref() == Some(&role.name))
                        .collect();
                    assert_eq!(found(&kept, role), own, "{text}: {} of {kept:?}", role.name);
                }
            }
        }
    }

    #[test]
    fn an_accessor_never_finds_the_child_of_another_role() {
        for rule in [
            "x:B '<' y:B",
            "x:B ('<' y:B)?",
            "x:B ('<' y:B)*",
            "x:B* '<' y:B*",
            "x:B '<' y:B '<' z:B",
            "x:B '<' y:B ('<' z:B)?",
            "x:B ('<' y:B)? '>' z:B",
            "x:B ('<' y:B)? ('>' z:B)?",
            "x:B* ('<' y:B)? ('>' z:B)?",
            "x:B? ('<' y:B)? ('>' z:B)?",
            "x:B ('<' y:B | '>' z:B)",
            "('<' x:B)* '>' y:B",
            "('<' x:B)+ ('>' y:B)?",
            "'<'? x:B '>' y:B",
            "(x:B '<')* '>' y:B",
            "x:B ('<' y:B)* ('>' z:B)*",
        ] {
            finds_its_own(rule);
        }
    }

    #[test]
    fn a_rule_that_an_accessor_could_read_wrongly_is_refused() {
        for rule in [
            "(x:B '<')+ y:B",
            "('<' x:B '>')+ y:B",
            "(x:B '<' y:B)*",
            "(x:B '<' y:B)+",
            "x:B ('<' y:B '>' z:B)*",
            // `non-sealed` would be counted as one token and is three.
            "Mark x:B Mark y:B",
        ] {
            let description = description::read(&format!("{HEAD}node A = {rule}\n")).unwrap();
            let whole = description.nodes[1].rule.as_ref().unwrap();
            assert!(roles(&description, whole).is_err(), "{rule}");
        }
    }
}
