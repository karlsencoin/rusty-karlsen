use super::protocol::GhostdagManager;
use crate::model::stores::ghostdag::GhostdagStoreReader;
use crate::model::stores::relations::RelationsStoreReader;
use crate::model::{services::reachability::ReachabilityService, stores::headers::HeaderStoreReader};
use crate::processes::reachability::ReachabilityError;
use karlsen_consensus_core::{BlockHashSet, HashMapCustomHasher};
use karlsen_hashes::Hash;
use std::collections::VecDeque;

pub fn unordered_mergeset_without_selected_parent<S: RelationsStoreReader + ?Sized, U: ReachabilityService + ?Sized>(
    relations: &S,
    reachability: &U,
    selected_parent: Hash,
    parents: &[Hash],
) -> BlockHashSet {
    let mut queue: VecDeque<_> = parents.iter().copied().filter(|p| p != &selected_parent).collect();
    let mut mergeset: BlockHashSet = queue.iter().copied().collect();
    let mut past = BlockHashSet::new();

    while let Some(current) = queue.pop_front() {
        let current_parents = relations.get_parents(current).unwrap();

        // For each parent of the current block we check whether it is in the past of the selected parent. If not,
        // we add it to the resulting merge-set and queue it for further processing.
        for parent in current_parents.iter() {
            if mergeset.contains(parent) || past.contains(parent) {
                continue;
            }

            if reachability.is_dag_ancestor_of(*parent, selected_parent) {
                past.insert(*parent);
                continue;
            }

            mergeset.insert(*parent);
            queue.push_back(*parent);
        }
    }

    mergeset
}

/// Why a checked merge-set walk rejected a block's declared parents.
#[derive(Debug)]
pub(crate) enum CheckedMergesetError {
    /// Duplicate hashes, or the edge that exposes a relation between declared parents.
    RelatedParents(Hash, Hash),
    /// A reachability query failed. The walk handles untrusted parents, so it reports this rather than panicking.
    Reachability(ReachabilityError),
}

/// Builds the ordinary merge set while verifying that the declared parents form an antichain.
/// All reachability queries concern blocks already in the DAG; the new block has no reachability entry yet.
/// A non-selected parent in the selected parent's past is caught at the start. Any other
/// ancestor relation between declared parents is exposed by an edge in the backward walk.
fn checked_unordered_mergeset_without_selected_parent<S: RelationsStoreReader + ?Sized, U: ReachabilityService + ?Sized>(
    relations: &S,
    reachability: &U,
    selected_parent: Hash,
    parents: &[Hash],
) -> Result<BlockHashSet, CheckedMergesetError> {
    let mut declared_parents = BlockHashSet::new();
    for &parent in parents {
        if !declared_parents.insert(parent) {
            return Err(CheckedMergesetError::RelatedParents(parent, parent));
        }
    }

    // The walk starts at each non-selected parent, so it cannot discover that a starting
    // parent is itself in the selected parent's past. Reject those relations before seeding the queue.
    for parent in parents.iter().copied().filter(|p| p != &selected_parent) {
        if reachability.is_dag_ancestor_of_result(parent, selected_parent).map_err(CheckedMergesetError::Reachability)? {
            return Err(CheckedMergesetError::RelatedParents(parent, selected_parent));
        }
    }

    let mut queue: VecDeque<_> = parents.iter().copied().filter(|p| p != &selected_parent).collect();
    let mut mergeset: BlockHashSet = queue.iter().copied().collect();
    let mut past = BlockHashSet::new();

    while let Some(current) = queue.pop_front() {
        let current_parents = relations.get_parents(current).unwrap();

        for parent in current_parents.iter() {
            // An edge into a declared parent proves that it is an ancestor of one of the starting parents.
            if declared_parents.contains(parent) {
                return Err(CheckedMergesetError::RelatedParents(*parent, current));
            }
            if mergeset.contains(parent) || past.contains(parent) {
                continue;
            }

            if reachability.is_dag_ancestor_of_result(*parent, selected_parent).map_err(CheckedMergesetError::Reachability)? {
                past.insert(*parent);
                continue;
            }

            mergeset.insert(*parent);
            queue.push_back(*parent);
        }
    }

    Ok(mergeset)
}

impl<T: GhostdagStoreReader, S: RelationsStoreReader, U: ReachabilityService, V: HeaderStoreReader> GhostdagManager<T, S, U, V> {
    pub fn ordered_mergeset_without_selected_parent(&self, selected_parent: Hash, parents: &[Hash]) -> Vec<Hash> {
        self.sort_blocks(self.unordered_mergeset_without_selected_parent(selected_parent, parents))
    }

    pub fn unordered_mergeset_without_selected_parent(&self, selected_parent: Hash, parents: &[Hash]) -> BlockHashSet {
        unordered_mergeset_without_selected_parent(&self.relations_store, &self.reachability_service, selected_parent, parents)
    }

    pub(crate) fn checked_unordered_mergeset_without_selected_parent(
        &self,
        selected_parent: Hash,
        parents: &[Hash],
    ) -> Result<BlockHashSet, CheckedMergesetError> {
        checked_unordered_mergeset_without_selected_parent(&self.relations_store, &self.reachability_service, selected_parent, parents)
    }
}
