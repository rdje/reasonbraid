//! Bounded exact-key indexes for settled wake receipts.

use crate::{state_store::MailboxRecordScope, CliError};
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
    pub(in crate::mailbox) fn migrate(&mut self, index: Index<'_>) -> Result<bool, CliError> {
        let Settlements::Inline(messages) = &self.0 else {
            return Ok(false);
        };
        index.import(
            messages
                .iter()
                .map(|message| (message.as_str().to_owned(), ()))
                .collect(),
        )?;
        *self = Self::default();
        Ok(true)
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

fn slot(digest: &[u8], depth: usize) -> Result<u8, CliError> {
    digest.get(depth).copied().ok_or_else(invalid)
}

#[derive(Clone, Copy)]
pub(in crate::mailbox) struct Index<'a> {
    scope: MailboxRecordScope<'a>,
    root: &'static str,
}

impl<'a> Index<'a> {
    pub(in crate::mailbox) fn new(scope: MailboxRecordScope<'a>, root: &'static str) -> Self {
        Self { scope, root }
    }

    fn read<V: DeserializeOwned>(self, path: &Path) -> Result<Node<V>, CliError> {
        let node = self
            .scope
            .read_child(path)?
            .map(|bytes| serde_json::from_slice(&bytes).map_err(|_| invalid()))
            .transpose()?
            .unwrap_or_else(|| Node::Entries(BTreeMap::new()));
        if matches!(&node, Node::Entries(entries) if entries.len() > LEAF_CAPACITY) {
            return Err(invalid());
        }
        Ok(node)
    }

    fn publish<V: Serialize>(self, path: &Path, node: &Node<V>) -> Result<(), CliError> {
        let bytes = serde_json::to_vec(node)
            .map_err(|_| CliError::state("Could not encode the settled wake receipts.".into()))?;
        self.scope.open_child(path)?.publish(&bytes)
    }

    pub(in crate::mailbox) fn get<V: DeserializeOwned>(
        self,
        key: &str,
    ) -> Result<Option<V>, CliError> {
        let digest = Sha256::digest(key);
        let mut path = Path::new(self.root).to_path_buf();
        let mut depth = 0;
        loop {
            match self.read::<V>(&path)? {
                Node::Entries(mut entries) => return Ok(entries.remove(key)),
                Node::Branch => path.push(format!("{:02x}", slot(&digest, depth)?)),
            }
            depth += 1;
        }
    }

    pub(in crate::mailbox) fn contains_message(
        self,
        message: &MailboxMessageRef,
    ) -> Result<bool, CliError> {
        Ok(self.get::<()>(message.as_str())?.is_some())
    }

    pub(in crate::mailbox) fn record_message(
        self,
        message: &MailboxMessageRef,
    ) -> Result<(), CliError> {
        self.insert(message.as_str(), ())
    }

    fn write_tree<V: Serialize>(
        self,
        path: &Path,
        entries: BTreeMap<String, V>,
        depth: usize,
    ) -> Result<(), CliError> {
        if entries.len() <= LEAF_CAPACITY {
            self.publish(path, &Node::Entries(entries))
        } else {
            self.split(path, entries, depth)
        }
    }

    fn split<V: Serialize>(
        self,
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
            self.write_tree(&path.join(format!("{next:02x}")), entries, depth + 1)?;
        }
        self.publish(path, &Node::<V>::Branch)
    }

    /// Import old settlements before the owning ledger publishes its new version.
    pub(in crate::mailbox) fn import<V: Serialize>(
        self,
        entries: BTreeMap<String, V>,
    ) -> Result<(), CliError> {
        if entries.is_empty() {
            return Ok(());
        }
        self.write_tree(Path::new(self.root), entries, 0)
    }

    pub(in crate::mailbox) fn insert<V: DeserializeOwned + Serialize + PartialEq>(
        self,
        key: &str,
        value: V,
    ) -> Result<(), CliError> {
        let digest = Sha256::digest(key);
        let mut path = Path::new(self.root).to_path_buf();
        let mut depth = 0;
        loop {
            if let Node::Entries(mut entries) = self.read::<V>(&path)? {
                if let Some(prior) = entries.get(key) {
                    return if prior == &value {
                        Ok(())
                    } else {
                        Err(invalid())
                    };
                }
                if entries.len() < LEAF_CAPACITY {
                    entries.insert(key.to_owned(), value);
                    return self.publish(&path, &Node::Entries(entries));
                }
                // Only already published entries take part in the split. Until
                // the branch appears, the old leaf remains authoritative.
                self.split(&path, entries, depth)?;
            }
            let next = slot(&digest, depth)?;
            path.push(format!("{next:02x}"));
            depth += 1;
        }
    }
}
