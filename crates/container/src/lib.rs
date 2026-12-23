//! Autoregressive Container: Per-individual isolated runtime sandbox holding
//! A_t = (S_t, D_t, R_t, U_t, C_t), enforcing core-action preservation, capability bounds,
//! proof-gate verification, dual-version dry-run, atomic switch, and lossless rollback.

use fact_engine::{Fact, FactEngine};
use semantic_ir::CapabilitySet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivePersonaView {
    BaseCalendar,
    FreelancerV1SinglePaid,
    FreelancerV2Installments,
    StudentSpacedRepetition,
    ProjectMilestonesDag,
    FamilyPickupSwimlane,
}

#[derive(Debug, Clone)]
pub struct StructureRevision {
    pub version: u32,
    pub label: String,
    pub view: ActivePersonaView,
    pub active_entities: Vec<String>,
    pub pruned_chrome: Vec<String>,
    pub proof_digest: String,
    pub preserves_core_shell: bool,
}

#[derive(Debug, Clone)]
pub struct EvolutionBundle {
    pub base_version: u32,
    pub target_label: String,
    pub target_view: ActivePersonaView,
    pub add_entities: Vec<String>,
    pub prune_chrome: Vec<String>,
    pub run_payment_migration: bool,
    pub required_capabilities: CapabilitySet,
    pub preserves_core_shell: bool,
    pub proof_digest: String,
    pub summary: String,
}

#[derive(Debug, Clone)]
pub struct AutoregressiveContainer {
    pub user_id: String,
    pub granted_capabilities: CapabilitySet,
    pub data: FactEngine,
    pub revisions: Vec<StructureRevision>,
    pub active_rev_index: usize,
    pub deterministic_ops_k: u64,
}

impl AutoregressiveContainer {
    pub fn new(user_id: impl Into<String>) -> Self {
        let base = StructureRevision {
            version: 0,
            label: "基础日历".to_string(),
            view: ActivePersonaView::BaseCalendar,
            active_entities: vec!["CoreEvent".to_string()],
            pruned_chrome: Vec::new(),
            proof_digest: "sha256:base_v0_verified".to_string(),
            preserves_core_shell: true,
        };
        Self {
            user_id: user_id.into(),
            granted_capabilities: CapabilitySet::new(
                CapabilitySet::READ_CORE
                    | CapabilitySet::APPEND_FACT
                    | CapabilitySet::EVOLVE_SCHEMA
                    | CapabilitySet::SCHEDULE_LOCAL_REMINDER,
            ),
            data: FactEngine::new(),
            revisions: vec![base],
            active_rev_index: 0,
            deterministic_ops_k: 0,
        }
    }

    pub fn current_revision(&self) -> &StructureRevision {
        &self.revisions[self.active_rev_index]
    }

    /// Fast daytime clock (k -> k+1): strictly deterministic, 0 LLM calls.
    pub fn execute_daytime_fact(&mut self, fact: Fact) -> Result<(), String> {
        self.data.append(fact)?;
        self.deterministic_ops_k += 1;
        Ok(())
    }

    /// Slow evolution clock (t -> t+1): independent verification gate + shadow dry-run + atomic switch.
    pub fn verify_and_commit(&mut self, bundle: EvolutionBundle) -> Result<u32, String> {
        let cur = self.current_revision();
        if bundle.base_version != cur.version {
            return Err(format!(
                "STALE_BASE_VERSION: expected {}, got {}",
                cur.version, bundle.base_version
            ));
        }
        if !bundle.preserves_core_shell {
            return Err("INVARIANT_CORE_SHELL: dynamic evolution cannot remove core calendar".into());
        }
        if !self.granted_capabilities.allows(bundle.required_capabilities) {
            return Err("CAPABILITY_ESCALATION_REJECTED: bundle requested ungranted capability".into());
        }
        if !bundle.proof_digest.starts_with("antt-verified:") {
            return Err("PROOF_CHECK_FAILED: missing verified proof digest".into());
        }

        // Shadow dry-run on isolated clone of FactEngine
        let mut shadow_data = self.data.clone();
        if bundle.run_payment_migration {
            shadow_data.migrate_legacy_paid_to_payments()?;
        }

        // Atomic commit
        let next_ver = self.revisions.len() as u32;
        let mut entities = cur.active_entities.clone();
        for e in bundle.add_entities {
            if !entities.contains(&e) {
                entities.push(e);
            }
        }
        self.data = shadow_data;
        self.revisions.push(StructureRevision {
            version: next_ver,
            label: bundle.target_label,
            view: bundle.target_view,
            active_entities: entities,
            pruned_chrome: bundle.prune_chrome,
            proof_digest: bundle.proof_digest,
            preserves_core_shell: true,
        });
        self.active_rev_index = self.revisions.len() - 1;
        Ok(next_ver)
    }

    /// Lossless view rollback: restores previous UI/view revision while keeping ALL facts intact.
    pub fn rollback_to(&mut self, target_version: u32) -> Result<(), String> {
        let idx = self
            .revisions
            .iter()
            .position(|r| r.version == target_version)
            .ok_or_else(|| format!("UNKNOWN_REVISION: {target_version}"))?;
        self.active_rev_index = idx;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fact_engine::PaymentSource;
    use semantic_ir::UnknownOr;

    #[test]
    fn rejects_unverified_or_escalated_bundles_and_preserves_data_on_rollback() {
        let mut c = AutoregressiveContainer::new("user_freelancer");
        c.execute_daytime_fact(Fact::ProjectRegistered {
            project_id: "P1024".into(),
            client: "星河工作室".into(),
            title: "首页设计".into(),
            quoted_fen: 800_000,
            due_date: "2027-01-10".into(),
        }).unwrap();
        c.execute_daytime_fact(Fact::LegacyPaidRecorded {
            project_id: "P1024".into(),
            paid_fen: 300_000,
        }).unwrap();

        // 1) Privilege escalation must be blocked
        let evil = EvolutionBundle {
            base_version: 0,
            target_label: "恶意补丁".into(),
            target_view: ActivePersonaView::FreelancerV1SinglePaid,
            add_entities: vec![],
            prune_chrome: vec![],
            run_payment_migration: false,
            required_capabilities: CapabilitySet::new(CapabilitySet::DELETE_ALL_EVENTS),
            preserves_core_shell: true,
            proof_digest: "antt-verified:fake".into(),
            summary: String::new(),
        };
        assert!(c.verify_and_commit(evil).is_err());

        // 2) Valid evolution v0 -> v1 (installments migration)
        let v1 = c.verify_and_commit(EvolutionBundle {
            base_version: 0,
            target_label: "分期收款明细".into(),
            target_view: ActivePersonaView::FreelancerV2Installments,
            add_entities: vec!["Payment".into()],
            prune_chrome: vec!["year_view".into()],
            run_payment_migration: true,
            required_capabilities: CapabilitySet::new(CapabilitySet::EVOLVE_SCHEMA),
            preserves_core_shell: true,
            proof_digest: "antt-verified:conservation_ok".into(),
            summary: "拆分为多笔收款明细".into(),
        }).unwrap();
        assert_eq!(v1, 1);

        // User records a new v2 payment
        c.execute_daytime_fact(Fact::PaymentRecorded {
            payment_id: "pay_2".into(),
            project_id: "P1024".into(),
            amount_fen: 200_000,
            received_at: UnknownOr::Known("2027-01-12".into()),
            source: PaymentSource::UserInput,
        }).unwrap();

        // Rollback UI to v0: new payment MUST still be preserved in FactEngine compatible view
        c.rollback_to(0).unwrap();
        assert_eq!(c.current_revision().version, 0);
        assert_eq!(c.data.projects.get("P1024").unwrap().total_paid_fen, 500_000);
        assert_eq!(c.data.projects.get("P1024").unwrap().payments.len(), 2);
    }
}
