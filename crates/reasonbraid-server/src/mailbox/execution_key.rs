//! Private execution-key DATA, not registration, credentials or current binding.

use reasonbraid_core::{AgentRoleId, IdParseError, NodeId};
use std::{fmt, str::FromStr};

/// Local role-backed nodes use their rol_ key in role_execution. Existing nod_
/// command history retains its own family. Neither variant authenticates a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExecutionNodeKey {
    Node(NodeId),
    Role(AgentRoleId),
}

impl From<NodeId> for ExecutionNodeKey {
    fn from(node: NodeId) -> Self {
        Self::Node(node)
    }
}
impl From<AgentRoleId> for ExecutionNodeKey {
    fn from(role: AgentRoleId) -> Self {
        Self::Role(role)
    }
}
impl FromStr for ExecutionNodeKey {
    type Err = IdParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        // Each core parser still enforces its own complete identifier family.
        if value.starts_with("rol_") {
            value.parse().map(Self::Role)
        } else {
            value.parse().map(Self::Node)
        }
    }
}
impl fmt::Display for ExecutionNodeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Node(node) => fmt::Display::fmt(node, f),
            Self::Role(role) => fmt::Display::fmt(role, f),
        }
    }
}
