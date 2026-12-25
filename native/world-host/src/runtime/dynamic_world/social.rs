//! Consented, budget-enforced multi-participant world contribution registry.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::contribution::WorldContribution;
use super::types::{MAX_TOTAL_SOCIAL_BYTES, MAX_TOTAL_SOCIAL_TRIS};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Consented, budget-enforced multi-participant world contribution registry with paraconsistent proposal retention.
#[derive(Clone, Debug, Default)]
pub struct SocialContributionRegistry {
    consented_identifiers: BTreeSet<String>,
    pinned_public_keys: BTreeMap<String, String>,
    contributions: BTreeMap<String, WorldContribution>,
    visible: BTreeMap<String, bool>,
    paraconsistent_pairs: BTreeSet<(String, String)>,
}

impl SocialContributionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn grant_consent(&mut self, contributor_id: &str) {
        if !contributor_id.trim().is_empty() {
            self.consented_identifiers
                .insert(contributor_id.trim().to_string());
        }
    }

    pub fn grant_consent_with_public_key(&mut self, contributor_id: &str, public_key_hex: &str) {
        let cid = contributor_id.trim();
        let pk = public_key_hex.trim().to_ascii_lowercase();
        if !cid.is_empty() && !pk.is_empty() {
            self.consented_identifiers.insert(cid.to_string());
            self.pinned_public_keys.insert(cid.to_string(), pk);
        }
    }

    pub fn revoke_consent(&mut self, contributor_id: &str) -> Vec<String> {
        self.consented_identifiers.remove(contributor_id.trim());
        self.pinned_public_keys.remove(contributor_id.trim());
        let to_remove: Vec<String> = self
            .contributions
            .iter()
            .filter(|(_, c)| c.contributor.identifier == contributor_id.trim())
            .map(|(id, _)| id.clone())
            .collect();
        for id in &to_remove {
            self.unmount(id);
        }
        to_remove
    }

    pub fn total_triangles(&self) -> u64 {
        self.contributions
            .values()
            .map(|c| c.budget_claim.total_triangles)
            .sum()
    }

    pub fn total_bytes(&self) -> u64 {
        self.contributions
            .values()
            .map(|c| c.budget_claim.total_bytes)
            .sum()
    }

    /// Mount a validated `world-contribution/v1` fragment.
    /// External/peer scopes require prior explicit contributor consent; competing proposals are
    /// preserved side-by-side in `paraconsistent_pairs` rather than overwriting each other.
    pub fn mount(&mut self, contribution: WorldContribution) -> Result<Value, String> {
        contribution.validate()?;
        let requires_consent = contribution.scope != "local-private";
        if requires_consent
            && !self
                .consented_identifiers
                .contains(contribution.contributor.identifier.as_str())
        {
            return Err(format!(
                "Consent gate refused '{}': contributor '{}' has not been explicitly subscribed",
                contribution.id, contribution.contributor.identifier
            ));
        }
        if let Some(pk_hex) = contribution.contributor.public_key_hex.as_deref() {
            let normalized_pk = pk_hex.trim().to_ascii_lowercase();
            if let Some(pinned) = self
                .pinned_public_keys
                .get(contribution.contributor.identifier.as_str())
            {
                if pinned != &normalized_pk {
                    return Err(format!(
                        "QECP key-pinning gate refused '{}': public key mismatch for contributor '{}'",
                        contribution.id, contribution.contributor.identifier
                    ));
                }
            } else {
                self.pinned_public_keys
                    .insert(contribution.contributor.identifier.clone(), normalized_pk);
            }
        }

        let existing_tris = self
            .contributions
            .get(&contribution.id)
            .map(|c| c.budget_claim.total_triangles)
            .unwrap_or(0);
        let existing_bytes = self
            .contributions
            .get(&contribution.id)
            .map(|c| c.budget_claim.total_bytes)
            .unwrap_or(0);

        let next_tris =
            self.total_triangles() - existing_tris + contribution.budget_claim.total_triangles;
        let next_bytes = self.total_bytes() - existing_bytes + contribution.budget_claim.total_bytes;
        if next_tris > MAX_TOTAL_SOCIAL_TRIS {
            return Err(format!(
                "Aggregate social triangle budget exceeded ({} > {})",
                next_tris, MAX_TOTAL_SOCIAL_TRIS
            ));
        }
        if next_bytes > MAX_TOTAL_SOCIAL_BYTES {
            return Err(format!(
                "Aggregate social byte budget exceeded ({} > {})",
                next_bytes, MAX_TOTAL_SOCIAL_BYTES
            ));
        }

        for peer_id in &contribution.stewardship.competes_with_ids {
            let pair = if contribution.id <= *peer_id {
                (contribution.id.clone(), peer_id.clone())
            } else {
                (peer_id.clone(), contribution.id.clone())
            };
            self.paraconsistent_pairs.insert(pair);
        }

        let id = contribution.id.clone();
        let receipt = json!({
            "id": id,
            "title": contribution.title,
            "contributor": contribution.contributor.display_name,
            "identifier": contribution.contributor.identifier,
            "scope": contribution.scope,
            "proposal_status": contribution.stewardship.proposal_status,
            "licence": contribution.provenance.licence,
            "triangles": contribution.budget_claim.total_triangles,
            "bytes": contribution.budget_claim.total_bytes,
            "paraconsistent_competitors": contribution.stewardship.competes_with_ids,
        });
        self.visible.insert(id.clone(), true);
        self.contributions.insert(id, contribution);
        Ok(receipt)
    }

    pub fn unmount(&mut self, contribution_id: &str) -> bool {
        self.visible.remove(contribution_id);
        self.paraconsistent_pairs
            .retain(|(a, b)| a != contribution_id && b != contribution_id);
        self.contributions.remove(contribution_id).is_some()
    }

    pub fn set_visible(&mut self, contribution_id: &str, visible: bool) -> bool {
        if self.contributions.contains_key(contribution_id) {
            self.visible.insert(contribution_id.to_string(), visible);
            true
        } else {
            false
        }
    }

    pub fn list_summary(&self) -> Vec<Value> {
        self.contributions
            .values()
            .map(|c| {
                json!({
                    "id": c.id,
                    "title": c.title,
                    "contributor": c.contributor.display_name,
                    "identifier": c.contributor.identifier,
                    "scope": c.scope,
                    "proposal_status": c.stewardship.proposal_status,
                    "visible": self.visible.get(&c.id).copied().unwrap_or(true),
                    "triangles": c.budget_claim.total_triangles,
                    "bytes": c.budget_claim.total_bytes,
                    "licence": c.provenance.licence,
                })
            })
            .collect()
    }

    pub fn paraconsistent_pairs(&self) -> Vec<[String; 2]> {
        self.paraconsistent_pairs
            .iter()
            .map(|(a, b)| [a.clone(), b.clone()])
            .collect()
    }
}
