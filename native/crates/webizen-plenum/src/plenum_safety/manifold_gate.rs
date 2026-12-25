//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Epistemic manifold quarantine and pre-GPU zero-leakage credential gating.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::OBJECTIVE_CONTEXT_IRI;

/// Epistemic classification of a semantic manifold or `.hmc` scene payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EpistemicKind {
    Empirical,
    Allegorical,
    Fictional,
    Promotional,
    CanonLore,
    Clinical,
    CivicsEducation,
}

impl EpistemicKind {
    /// Returns `true` if this epistemic class is strictly prohibited from entering
    /// `OBJECTIVE_CONTEXT` (`manifold:CivicEmpirical` / empirical vaults).
    pub fn is_quarantined_from_objective_context(self) -> bool {
        matches!(
            self,
            Self::Fictional | Self::Promotional | Self::CanonLore
        )
    }

    /// Returns `true` if a locked manifold of this kind requires an explicit valid
    /// credential prior to any GPU buffer allocation.
    pub fn requires_pre_gpu_credential_when_locked(self) -> bool {
        matches!(self, Self::Clinical | Self::CanonLore)
    }
}

/// Credential proof presented to unlock a gated `Clinical` or `CanonLore` manifold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifoldCredential {
    pub credential_id: String,
    pub issuer_did: String,
    pub authorized_manifold_iri: String,
    pub verified: bool,
}

/// Admission request evaluated by `ManifoldGatePolicy` before any GPU allocation occurs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifoldAdmissionRequest {
    pub manifold_iri: String,
    pub epistemic_kind: EpistemicKind,
    pub target_context_iri: String,
    pub locked: bool,
    pub credential: Option<ManifoldCredential>,
}

/// Decision returned by `ManifoldGatePolicy::evaluate`.
///
/// Any `Deny` decision guarantees `allocated_gpu_bytes == 0` (pre-GPU zero-leakage gate).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ManifoldAdmissionDecision {
    Admit {
        manifold_iri: String,
        epistemic_kind: EpistemicKind,
        context_iri: String,
    },
    Deny {
        manifold_iri: String,
        reason: String,
        allocated_gpu_bytes: u64,
    },
}

/// Epistemic quarantine and pre-GPU credential gate policy.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ManifoldGatePolicy {
    pub objective_contexts: BTreeSet<String>,
    pub denied_count: u64,
    pub admitted_count: u64,
}

impl Default for ManifoldGatePolicy {
    fn default() -> Self {
        let mut objective_contexts = BTreeSet::new();
        objective_contexts.insert(OBJECTIVE_CONTEXT_IRI.to_string());
        objective_contexts.insert("OBJECTIVE_CONTEXT".to_string());
        Self {
            objective_contexts,
            denied_count: 0,
            admitted_count: 0,
        }
    }
}

impl ManifoldGatePolicy {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register an additional empirical vault IRI as an objective context.
    pub fn register_objective_context(&mut self, context_iri: impl Into<String>) {
        self.objective_contexts.insert(context_iri.into());
    }

    pub fn is_objective_context(&self, context_iri: &str) -> bool {
        self.objective_contexts.contains(context_iri)
    }

    /// Evaluate manifold admission strictly prior to GPU resource allocation.
    pub fn evaluate(&mut self, req: &ManifoldAdmissionRequest) -> ManifoldAdmissionDecision {
        // 1. Epistemic quarantine: Fictional, Promotional, and CanonLore can NEVER enter
        //    OBJECTIVE_CONTEXT (manifold:CivicEmpirical / empirical vaults).
        if self.is_objective_context(&req.target_context_iri)
            && req.epistemic_kind.is_quarantined_from_objective_context()
        {
            self.denied_count += 1;
            return ManifoldAdmissionDecision::Deny {
                manifold_iri: req.manifold_iri.clone(),
                reason: format!(
                    "Epistemic quarantine breach: {:?} manifold cannot be admitted into {}",
                    req.epistemic_kind, req.target_context_iri
                ),
                allocated_gpu_bytes: 0,
            };
        }

        // 2. Pre-GPU zero-leakage gate for locked Clinical / CanonLore manifolds.
        if req.locked && req.epistemic_kind.requires_pre_gpu_credential_when_locked() {
            let credential_valid = req.credential.as_ref().map_or(false, |cred| {
                cred.verified
                    && !cred.credential_id.is_empty()
                    && !cred.issuer_did.is_empty()
                    && cred.authorized_manifold_iri == req.manifold_iri
            });
            if !credential_valid {
                self.denied_count += 1;
                return ManifoldAdmissionDecision::Deny {
                    manifold_iri: req.manifold_iri.clone(),
                    reason: format!(
                        "Locked {:?} manifold denied prior to GPU allocation: valid credential required",
                        req.epistemic_kind
                    ),
                    allocated_gpu_bytes: 0,
                };
            }
        }

        self.admitted_count += 1;
        ManifoldAdmissionDecision::Admit {
            manifold_iri: req.manifold_iri.clone(),
            epistemic_kind: req.epistemic_kind,
            context_iri: req.target_context_iri.clone(),
        }
    }
}
