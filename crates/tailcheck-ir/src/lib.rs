//! Typed, language-independent execution model used by TailCheck frontends.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Validated identifier syntax: ASCII letters/digits plus underscore, dash and dot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidIdentifier(pub String);

impl std::fmt::Display for InvalidIdentifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid identifier {:?}", self.0)
    }
}

impl std::error::Error for InvalidIdentifier {}

macro_rules! identifier {
    ($name:ident) => {
        #[doc = concat!("A validated, strongly typed ", stringify!($name), ".")]
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);
        impl $name {
            /// Creates an identifier after checking its portable syntax.
            pub fn new(value: impl Into<String>) -> Result<Self, InvalidIdentifier> {
                let value = value.into();
                let valid = !value.is_empty()
                    && value.len() <= 128
                    && value.is_ascii()
                    && value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b));
                if valid {
                    Ok(Self(value))
                } else {
                    Err(InvalidIdentifier(value))
                }
            }
            /// Returns the identifier text.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
        impl TryFrom<String> for $name {
            type Error = InvalidIdentifier;
            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }
    };
}

identifier!(NodeId);
identifier!(EndpointId);
identifier!(DependencyId);
identifier!(ResourceGroupId);
identifier!(WorkloadId);

/// Source position. Lines and columns are one-based when present.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSpan {
    pub file: String,
    pub start_line: u32,
    pub start_column: u32,
    pub end_line: u32,
    pub end_column: u32,
}

/// Outcome labels retained alongside duration data throughout the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Success,
    RetryableError,
    TerminalError,
    Timeout,
    Cancelled,
}

/// A finite probability mass over an integer iteration count.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountPoint {
    pub count: u32,
    pub probability: f64,
}

/// Count source for a repeated operation; no mean substitution is implied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CountSpec {
    Fixed { value: u32 },
    Distribution { points: Vec<CountPoint> },
    BoundedUnknown { min: u32, max: u32 },
}

/// Execution policy for a repeat node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    Serial,
    ParallelAll,
}

/// Policy for work that loses a race or exceeds a deadline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CancelPolicy {
    Cancel,
    Continue,
}

/// Weighted arm reference. The weight is a probability in `[0, 1]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeightedNode {
    pub probability: f64,
    pub node: NodeId,
}

/// Operation represented by a node in the execution graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Operation {
    Call {
        contract: DependencyId,
    },
    Sequential {
        children: Vec<NodeId>,
    },
    ParallelAll {
        children: Vec<NodeId>,
    },
    Repeat {
        count: CountSpec,
        mode: RepeatMode,
        body: NodeId,
    },
    Branch {
        condition: String,
        yes: NodeId,
        no: NodeId,
    },
    Mixture {
        arms: Vec<WeightedNode>,
    },
    Retry {
        max_attempts: u32,
        backoff_ms: u64,
        retryable_outcomes: Vec<Outcome>,
        global_deadline_ms: Option<u64>,
        body: NodeId,
    },
    Timeout {
        deadline_ms: u64,
        body: NodeId,
        cancel: CancelPolicy,
    },
    Hedge {
        delay_ms: u64,
        primary: NodeId,
        backup: NodeId,
        cancel: CancelPolicy,
    },
    Unknown {
        reason: String,
    },
}

impl Operation {
    /// Returns child node identifiers in deterministic traversal order.
    pub fn child_ids(&self) -> Vec<&NodeId> {
        match self {
            Self::Call { .. } | Self::Unknown { .. } => Vec::new(),
            Self::Sequential { children } | Self::ParallelAll { children } => {
                children.iter().collect()
            }
            Self::Repeat { body, .. } | Self::Retry { body, .. } | Self::Timeout { body, .. } => {
                vec![body]
            }
            Self::Branch { yes, no, .. } => vec![yes, no],
            Self::Mixture { arms } => arms.iter().map(|a| &a.node).collect(),
            Self::Hedge {
                primary, backup, ..
            } => vec![primary, backup],
        }
    }
}

/// One operation and its stable source identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub source: Option<SourceSpan>,
    pub operation: Operation,
}

/// Typed edge relation for the execution graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    Sequence,
    Parallel,
    Repeat,
    BranchYes,
    BranchNo,
    Mixture,
    Retry,
    Timeout,
    HedgePrimary,
    HedgeBackup,
}

/// Structural edge in the execution graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEdge {
    pub from: NodeId,
    pub to: NodeId,
    pub kind: EdgeKind,
    pub ordinal: u32,
}

/// Reference from a call site to a dependency contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyUse {
    pub node: NodeId,
    pub dependency: DependencyId,
}

/// Endpoint root and its execution graph. Maps preserve stable output ordering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutionGraph {
    pub roots: BTreeMap<EndpointId, NodeId>,
    pub nodes: BTreeMap<NodeId, Node>,
    /// Shared condition probabilities, stored once and referenced by branch nodes.
    #[serde(default)]
    pub conditions: BTreeMap<String, f64>,
    pub edges: Vec<GraphEdge>,
    pub dependency_uses: Vec<DependencyUse>,
}

/// Structured diagnostic suitable for text and JSON output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,
    pub path: String,
    pub message: String,
}

/// Validates graph references and cycles without recursive traversal.
pub fn validate_graph(graph: &ExecutionGraph) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut referenced_conditions = BTreeSet::new();
    for (condition, probability) in &graph.conditions {
        if condition.trim().is_empty() || condition.trim() != condition {
            out.push(Diagnostic {
                code: "TCIR007".into(),
                path: format!("conditions.{condition}"),
                message: "condition identifiers must be non-empty and trimmed".into(),
            });
        }
        if !probability.is_finite() || !(0.0..=1.0).contains(probability) {
            out.push(Diagnostic {
                code: "TCIR008".into(),
                path: format!("conditions.{condition}.probability_yes"),
                message: "condition probability must be finite and in [0,1]".into(),
            });
        }
    }
    for (endpoint, root) in &graph.roots {
        if !graph.nodes.contains_key(root) {
            out.push(Diagnostic {
                code: "TCIR001".into(),
                path: format!("endpoints.{endpoint}"),
                message: format!("root node {root} does not exist"),
            });
        }
    }
    let mut adjacency: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    let mut outgoing: BTreeMap<NodeId, Vec<(NodeId, EdgeKind, u32)>> = BTreeMap::new();
    for (id, node) in &graph.nodes {
        if id != &node.id {
            out.push(Diagnostic {
                code: "TCIR002".into(),
                path: format!("nodes.{id}"),
                message: "map key does not match node identifier".into(),
            });
        }
        let children = node.operation.child_ids();
        if let Operation::Branch { condition, .. } = &node.operation {
            referenced_conditions.insert(condition.as_str());
            if !graph.conditions.contains_key(condition) {
                out.push(Diagnostic {
                    code: "TCIR009".into(),
                    path: format!("nodes.{id}.condition"),
                    message: format!("branch condition `{condition}` is not declared"),
                });
            }
        }
        for child in &children {
            if !graph.nodes.contains_key(*child) {
                out.push(Diagnostic {
                    code: "TCIR003".into(),
                    path: format!("nodes.{id}"),
                    message: format!("child node {child} does not exist"),
                });
            } else {
                adjacency
                    .entry((*id).clone())
                    .or_default()
                    .push((**child).clone());
            }
        }
    }
    for condition in graph.conditions.keys() {
        if !referenced_conditions.contains(condition.as_str()) {
            out.push(Diagnostic {
                code: "TCIR015".into(),
                path: format!("conditions.{condition}"),
                message: "condition declaration is not referenced by a branch".into(),
            });
        }
    }
    for edge in &graph.edges {
        outgoing.entry(edge.from.clone()).or_default().push((
            edge.to.clone(),
            edge.kind,
            edge.ordinal,
        ));
    }
    for (id, node) in &graph.nodes {
        let mut expected = Vec::new();
        for (ordinal, child) in node.operation.child_ids().into_iter().enumerate() {
            let relation = match &node.operation {
                Operation::Sequential { .. } => EdgeKind::Sequence,
                Operation::ParallelAll { .. } => EdgeKind::Parallel,
                Operation::Repeat { .. } => EdgeKind::Repeat,
                Operation::Branch { .. } if ordinal == 0 => EdgeKind::BranchYes,
                Operation::Branch { .. } => EdgeKind::BranchNo,
                Operation::Mixture { .. } => EdgeKind::Mixture,
                Operation::Retry { .. } => EdgeKind::Retry,
                Operation::Timeout { .. } => EdgeKind::Timeout,
                Operation::Hedge { .. } if ordinal == 0 => EdgeKind::HedgePrimary,
                Operation::Hedge { .. } => EdgeKind::HedgeBackup,
                Operation::Call { .. } | Operation::Unknown { .. } => continue,
            };
            if let Ok(ordinal) = u32::try_from(ordinal) {
                expected.push(((*child).clone(), relation, ordinal));
            }
        }
        let mut actual = outgoing.remove(id).unwrap_or_default();
        expected.sort_unstable();
        actual.sort_unstable();
        if expected != actual {
            out.push(Diagnostic {
                code: "TCIR010".into(),
                path: format!("nodes.{id}.children"),
                message: "operation children and ordered graph edges do not match".into(),
            });
        }
    }
    // Iterative three-color DFS avoids stack growth on manually constructed graphs.
    let mut color: BTreeMap<NodeId, u8> = BTreeMap::new();
    for start in graph.nodes.keys() {
        if color.get(start).copied().unwrap_or(0) != 0 {
            continue;
        }
        let mut stack = vec![(start.clone(), false)];
        while let Some((node, exiting)) = stack.pop() {
            if exiting {
                color.insert(node, 2);
                continue;
            }
            match color.get(&node).copied().unwrap_or(0) {
                2 => continue,
                1 => {
                    out.push(Diagnostic {
                        code: "TCIR004".into(),
                        path: format!("nodes.{node}"),
                        message: "operation graph contains a cycle".into(),
                    });
                    continue;
                }
                _ => {}
            }
            color.insert(node.clone(), 1);
            stack.push((node.clone(), true));
            if let Some(children) = adjacency.get(&node) {
                for child in children.iter().rev() {
                    match color.get(child).copied().unwrap_or(0) {
                        1 => out.push(Diagnostic {
                            code: "TCIR004".into(),
                            path: format!("nodes.{child}"),
                            message: "operation graph contains a cycle".into(),
                        }),
                        0 => stack.push((child.clone(), false)),
                        _ => {}
                    }
                }
            }
        }
    }
    let mut seen = BTreeSet::new();
    for edge in &graph.edges {
        if !graph.nodes.contains_key(&edge.from) || !graph.nodes.contains_key(&edge.to) {
            out.push(Diagnostic {
                code: "TCIR005".into(),
                path: "edges".into(),
                message: "edge refers to a missing node".into(),
            });
        }
        if !seen.insert((&edge.from, &edge.to, edge.kind, edge.ordinal)) {
            out.push(Diagnostic {
                code: "TCIR006".into(),
                path: "edges".into(),
                message: "duplicate graph edge".into(),
            });
        }
    }
    let mut dependency_nodes = BTreeMap::new();
    for usage in &graph.dependency_uses {
        if dependency_nodes
            .insert(usage.node.clone(), usage.dependency.clone())
            .is_some()
        {
            out.push(Diagnostic {
                code: "TCIR011".into(),
                path: format!("dependency_uses.{}", usage.node),
                message: "operation occurrence has multiple dependency records".into(),
            });
        }
        match graph.nodes.get(&usage.node).map(|node| &node.operation) {
            Some(Operation::Call { contract }) if contract == &usage.dependency => {}
            Some(Operation::Call { .. }) => out.push(Diagnostic {
                code: "TCIR012".into(),
                path: format!("dependency_uses.{}", usage.node),
                message: "dependency record does not match the call operation".into(),
            }),
            _ => out.push(Diagnostic {
                code: "TCIR013".into(),
                path: format!("dependency_uses.{}", usage.node),
                message: "dependency record must reference a call operation".into(),
            }),
        }
    }
    for (id, node) in &graph.nodes {
        if matches!(&node.operation, Operation::Call { .. }) && !dependency_nodes.contains_key(id) {
            out.push(Diagnostic {
                code: "TCIR014".into(),
                path: format!("nodes.{id}"),
                message: "call operation has no dependency occurrence record".into(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifiers_reject_empty_and_path_like_values() {
        assert!(EndpointId::new("").is_err());
        assert!(EndpointId::new("../secret").is_err());
        assert!(EndpointId::new("checkout.v1").is_ok());
    }
    #[test]
    fn graph_validator_finds_cycle_without_recursing() {
        let a = NodeId::new("a").unwrap();
        let b = NodeId::new("b").unwrap();
        let graph = ExecutionGraph {
            roots: BTreeMap::new(),
            nodes: BTreeMap::from([
                (
                    a.clone(),
                    Node {
                        id: a.clone(),
                        source: None,
                        operation: Operation::Sequential {
                            children: vec![b.clone()],
                        },
                    },
                ),
                (
                    b.clone(),
                    Node {
                        id: b.clone(),
                        source: None,
                        operation: Operation::Sequential {
                            children: vec![a.clone()],
                        },
                    },
                ),
            ]),
            conditions: BTreeMap::new(),
            edges: vec![],
            dependency_uses: vec![],
        };
        assert!(validate_graph(&graph).iter().any(|d| d.code == "TCIR004"));
    }
    #[test]
    fn graph_validator_rejects_edges_that_reorder_sequence_occurrences() {
        let root = NodeId::new("root").unwrap();
        let first = NodeId::new("first").unwrap();
        let second = NodeId::new("second").unwrap();
        let graph = ExecutionGraph {
            roots: BTreeMap::new(),
            nodes: BTreeMap::from([
                (
                    root.clone(),
                    Node {
                        id: root.clone(),
                        source: None,
                        operation: Operation::Sequential {
                            children: vec![first.clone(), second.clone()],
                        },
                    },
                ),
                (
                    first.clone(),
                    Node {
                        id: first.clone(),
                        source: None,
                        operation: Operation::Unknown {
                            reason: "first".into(),
                        },
                    },
                ),
                (
                    second.clone(),
                    Node {
                        id: second.clone(),
                        source: None,
                        operation: Operation::Unknown {
                            reason: "second".into(),
                        },
                    },
                ),
            ]),
            conditions: BTreeMap::new(),
            edges: vec![
                GraphEdge {
                    from: root.clone(),
                    to: second,
                    kind: EdgeKind::Sequence,
                    ordinal: 0,
                },
                GraphEdge {
                    from: root,
                    to: first,
                    kind: EdgeKind::Sequence,
                    ordinal: 1,
                },
            ],
            dependency_uses: vec![],
        };
        assert!(validate_graph(&graph).iter().any(|d| d.code == "TCIR010"));
    }
    #[test]
    fn graph_round_trip_keeps_sequence_occurrences_and_condition_table() {
        let first = NodeId::new("first").unwrap();
        let second = NodeId::new("second").unwrap();
        let root = NodeId::new("root").unwrap();
        let graph = ExecutionGraph {
            roots: BTreeMap::from([(EndpointId::new("ep").unwrap(), root.clone())]),
            nodes: BTreeMap::from([
                (
                    root.clone(),
                    Node {
                        id: root.clone(),
                        source: None,
                        operation: Operation::Sequential {
                            children: vec![first.clone(), second.clone()],
                        },
                    },
                ),
                (
                    first.clone(),
                    Node {
                        id: first.clone(),
                        source: None,
                        operation: Operation::Call {
                            contract: DependencyId::new("dep").unwrap(),
                        },
                    },
                ),
                (
                    second.clone(),
                    Node {
                        id: second.clone(),
                        source: None,
                        operation: Operation::Call {
                            contract: DependencyId::new("dep").unwrap(),
                        },
                    },
                ),
            ]),
            conditions: BTreeMap::from([("region".into(), 0.25)]),
            edges: vec![
                GraphEdge {
                    from: root.clone(),
                    to: first.clone(),
                    kind: EdgeKind::Sequence,
                    ordinal: 0,
                },
                GraphEdge {
                    from: root,
                    to: second.clone(),
                    kind: EdgeKind::Sequence,
                    ordinal: 1,
                },
            ],
            dependency_uses: vec![
                DependencyUse {
                    node: first,
                    dependency: DependencyId::new("dep").unwrap(),
                },
                DependencyUse {
                    node: second,
                    dependency: DependencyId::new("dep").unwrap(),
                },
            ],
        };
        let encoded = serde_json::to_string(&graph).unwrap();
        let decoded: ExecutionGraph = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, graph);
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;
    proptest! {
        #[test]
        fn valid_identifier_text_round_trips(value in "[a-zA-Z0-9_.-]{1,128}") {
            let id = EndpointId::new(value.clone()).unwrap();
            let encoded = serde_json::to_string(&id).unwrap();
            let decoded: EndpointId = serde_json::from_str(&encoded).unwrap();
            prop_assert_eq!(decoded.as_str(), value);
        }
        #[test]
        fn invalid_path_like_identifier_is_rejected(prefix in "[a-z]{1,32}") {
            let candidate = format!("{prefix}/child");
            prop_assert!(NodeId::new(candidate).is_err());
        }
    }
}
