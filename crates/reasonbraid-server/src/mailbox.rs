//! Private guarded mailbox services, not an authenticated delivery surface.
//!
//! Reservation data never recreates a node credential, current lease, original
//! producer or host-completion proof. Claim/exposure, shared spend, transfer and
//! explicit provisioning must be composed before automatic handling is enabled.

pub(crate) mod ancestry;
pub(crate) mod claim;
mod execution_key;
pub(crate) use execution_key::ExecutionNodeKey;
pub(crate) mod grants;
pub(crate) mod inspection;
pub(crate) mod ledger;
pub(crate) mod pending;
pub(crate) mod policy;
pub(crate) mod receipt;
pub(crate) mod reservation;
pub(crate) mod settlement;
pub(crate) mod transport;

#[cfg(test)]
#[path = "mailbox/tests/custody.rs"]
pub(crate) mod custody_tests;

#[cfg(test)]
#[path = "mailbox/tests/grant_request.rs"]
pub(crate) mod grant_request_tests;
