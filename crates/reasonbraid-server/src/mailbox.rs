//! Private guarded mailbox services, not an authenticated delivery surface.
//!
//! Reservation data never recreates a node credential, current lease, original
//! producer or host-completion proof. Claim/exposure, shared spend, transfer and
//! explicit provisioning must be composed before automatic handling is enabled.

mod ledger;
pub(crate) mod reservation;
