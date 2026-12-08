//! Bounded exact-key indexes for settled wake receipts.

use crate::{state_store::MailboxRecord, CliError};
use reasonbraid_core::MailboxMessageRef;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};

const LEAF_CAPACITY: usize = 128;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum IndexLayout {
    IndexedV1,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Settlements {
    Inline(Vec<MailboxMessageRef>),
    Indexed(IndexLayout),
}

#[derive(Deserialize, Serialize)]
#[serde(transparent)]
pub(in crate::mailbox) struct SettledMessages(Settlements);

impl Default for SettledMessages {
    fn default() -> Self {
        Self(Settlements::Indexed(IndexLayout::IndexedV1))
    }
}

impl SettledMessages {
    /// Keep the old inline snapshot until its owner publishes the updated ledger.
    pub(in crate::mailbox) fn migrate(&mut self, root: &Path) -> Result<bool, CliError> {
        let Settlements::Inline(messages) = &self.0 else {
            return Ok(false);
        };
        import(
            root,
            messages
                .iter()
                .map(|message| (message.as_str().to_owned(), ()))
                .collect(),
        )?;
        *self = Self::default();
        Ok(true)
    }

    pub(in crate::mailbox) fn contains(
        root: &Path,
        message: &MailboxMessageRef,
    ) -> Result<bool, CliError> {
        Ok(get::<()>(root, message.as_str())?.is_some())
    }

    pub(in crate::mailbox) fn record(
        root: &Path,
        message: &MailboxMessageRef,
    ) -> Result<(), CliError> {
        insert(root, message.as_str(), ())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Node<V> {
    Entries(BTreeMap<String, V>),
    Branch,
}

fn invalid() -> CliError {
    CliError::state("Invalid settled wake receipt index.".into())
}

fn read<V: DeserializeOwned>(path: &Path) -> Result<Node<V>, CliError> {
    let node = MailboxRecord::read_current(path)?
        .map(|bytes| serde_json::from_slice(&bytes).map_err(|_| invalid()))
        .transpose()?
        .unwrap_or_else(|| Node::Entries(BTreeMap::new()));
    if matches!(&node, Node::Entries(entries) if entries.len() > LEAF_CAPACITY) {
        return Err(invalid());
    }
    Ok(node)
}

fn publish<V: Serialize>(path: &Path, node: &Node<V>) -> Result<(), CliError> {
    let bytes = serde_json::to_vec(node)
        .map_err(|_| CliError::state("Could not encode the settled wake receipts.".into()))?;
    MailboxRecord::open(path)?.publish(&bytes)
}

fn slot(digest: &[u8], depth: usize) -> Result<u8, CliError> {
    digest.get(depth).copied().ok_or_else(invalid)
}

pub(in crate::mailbox) fn get<V: DeserializeOwned>(
    root: &Path,
    key: &str,
) -> Result<Option<V>, CliError> {
    let digest = Sha256::digest(key);
    let mut path = root.to_path_buf();
    let mut depth = 0;
    loop {
        match read::<V>(&path)? {
            Node::Entries(mut entries) => return Ok(entries.remove(key)),
            Node::Branch => path.push(format!("{:02x}", slot(&digest, depth)?)),
        }
        depth += 1;
    }
}

fn write_tree<V: Serialize>(
    path: &Path,
    entries: BTreeMap<String, V>,
    depth: usize,
) -> Result<(), CliError> {
    if entries.len() <= LEAF_CAPACITY {
        publish(path, &Node::Entries(entries))
    } else {
        split(path, entries, depth)
    }
}

fn split<V: Serialize>(
    path: &Path,
    entries: BTreeMap<String, V>,
    depth: usize,
) -> Result<(), CliError> {
    let mut groups = BTreeMap::<u8, BTreeMap<String, V>>::new();
    for (key, value) in entries {
        let next = slot(&Sha256::digest(&key), depth)?;
        groups.entry(next).or_default().insert(key, value);
    }
    for (next, entries) in groups {
        write_tree(&path.join(format!("{next:02x}")), entries, depth + 1)?;
    }
    publish(path, &Node::<V>::Branch)
}

/// Import old settlements before the owning ledger publishes its new version.
/// Hold the owning ledger's writer lock during the import and version change.
pub(in crate::mailbox) fn import<V: Serialize>(
    root: &Path,
    entries: BTreeMap<String, V>,
) -> Result<(), CliError> {
    if entries.is_empty() {
        return Ok(());
    }
    write_tree(root, entries, 0)
}

/// Keep the owning ledger's writer lock until the settlement is recorded.
pub(in crate::mailbox) fn insert<V: DeserializeOwned + Serialize + PartialEq>(
    root: &Path,
    key: &str,
    value: V,
) -> Result<(), CliError> {
    let digest = Sha256::digest(key);
    let mut path = root.to_path_buf();
    let mut depth = 0;
    loop {
        if let Node::Entries(mut entries) = read::<V>(&path)? {
            if let Some(prior) = entries.get(key) {
                return if prior == &value {
                    Ok(())
                } else {
                    Err(invalid())
                };
            }
            if entries.len() < LEAF_CAPACITY {
                entries.insert(key.to_owned(), value);
                return publish(&path, &Node::Entries(entries));
            }
            // Only already published entries take part in the split. Until
            // the branch appears, the old leaf remains authoritative.
            split(&path, entries, depth)?;
        }
        let next = slot(&digest, depth)?;
        path.push(format!("{next:02x}"));
        depth += 1;
    }
}
