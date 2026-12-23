//! Immutable Core Fact Stream + Incremental View Maintenance (IVM) +
//! Stratified Bounded Datalog + Lossless Per-Project Migration Conservation.

use semantic_ir::{TimeRange, UnknownOr};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaymentSource {
    LegacyAggregate,
    UserInput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fact {
    CoreEventCreated {
        id: String,
        title: String,
        date: String,
        range: TimeRange,
        note: String,
    },
    ProjectRegistered {
        project_id: String,
        client: String,
        title: String,
        quoted_fen: u64,
        due_date: String,
    },
    /// Legacy v1 single-field cumulative payment snapshot.
    LegacyPaidRecorded {
        project_id: String,
        paid_fen: u64,
    },
    /// Evolved v2 itemized payment record.
    PaymentRecorded {
        payment_id: String,
        project_id: String,
        amount_fen: u64,
        received_at: UnknownOr<String>,
        source: PaymentSource,
    },
    /// Student spaced-repetition review outcome.
    ReviewItemUpdated {
        item_id: String,
        subject: String,
        topic: String,
        stage: u8,
        next_review: String,
        remembered: bool,
    },
    /// Project manager milestone & directed dependency edge.
    MilestoneCreated {
        milestone_id: String,
        title: String,
        deadline: String,
        done: bool,
    },
    MilestoneCompleted {
        milestone_id: String,
    },
    DependencyAdded {
        before: String,
        after: String,
    },
    /// Family guardian pickup record.
    PickupAssigned {
        pickup_id: String,
        child: String,
        guardian: String,
        date: String,
        range: TimeRange,
        title: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreEventView {
    pub id: String,
    pub title: String,
    pub date: String,
    pub start_min: u32,
    pub end_min: u32,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectView {
    pub project_id: String,
    pub client: String,
    pub title: String,
    pub quoted_fen: u64,
    pub due_date: String,
    /// Compatible cumulative view (works in both v1 and v2 via IVM projection).
    pub total_paid_fen: u64,
    pub migrated_to_payments: bool,
    pub payments: Vec<PaymentEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentEntry {
    pub payment_id: String,
    pub amount_fen: u64,
    pub received_at: UnknownOr<String>,
    pub source: PaymentSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewView {
    pub item_id: String,
    pub subject: String,
    pub topic: String,
    pub stage: u8,
    pub next_review: String,
    pub review_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MilestoneView {
    pub milestone_id: String,
    pub title: String,
    pub deadline: String,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickupView {
    pub pickup_id: String,
    pub child: String,
    pub guardian: String,
    pub date: String,
    pub range: TimeRange,
    pub title: String,
}

#[derive(Debug, Default, Clone)]
pub struct FactEngine {
    facts: Vec<Fact>,
    pub events: Vec<CoreEventView>,
    pub projects: BTreeMap<String, ProjectView>,
    pub reviews: BTreeMap<String, ReviewView>,
    pub milestones: BTreeMap<String, MilestoneView>,
    pub dependencies: Vec<(String, String)>,
    pub pickups: BTreeMap<String, PickupView>,
}

impl FactEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn fact_count(&self) -> usize {
        self.facts.len()
    }

    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }

    /// Append a validated fact and incrementally maintain all materialized views (IVM).
    pub fn append(&mut self, fact: Fact) -> Result<(), String> {
        match &fact {
            Fact::PaymentRecorded { project_id, amount_fen, .. } => {
                if *amount_fen == 0 {
                    return Err("INVALID_PAYMENT: amount_fen must be > 0".to_string());
                }
                let proj = self.projects.get(project_id).ok_or_else(|| {
                    format!("UNKNOWN_PROJECT: {project_id}")
                })?;
                if proj.total_paid_fen.saturating_add(*amount_fen) > proj.quoted_fen {
                    return Err(format!(
                        "INVARIANT_OVERPAY: {} + {} exceeds quoted {}",
                        proj.total_paid_fen, amount_fen, proj.quoted_fen
                    ));
                }
            }
            Fact::DependencyAdded { before, after } => {
                if before == after {
                    return Err("DAG_SELF_LOOP: milestone cannot depend on itself".to_string());
                }
                if self.is_reachable(after, before) {
                    return Err(format!(
                        "DAG_CYCLE_REJECTED: adding {before} -> {after} creates a cycle"
                    ));
                }
            }
            _ => {}
        }

        self.apply_ivm(&fact);
        self.facts.push(fact);
        Ok(())
    }

    fn apply_ivm(&mut self, fact: &Fact) {
        match fact {
            Fact::CoreEventCreated { id, title, date, range, note } => {
                self.events.push(CoreEventView {
                    id: id.clone(),
                    title: title.clone(),
                    date: date.clone(),
                    start_min: range.start_min(),
                    end_min: range.end_min(),
                    note: note.clone(),
                });
            }
            Fact::ProjectRegistered { project_id, client, title, quoted_fen, due_date } => {
                self.projects.insert(
                    project_id.clone(),
                    ProjectView {
                        project_id: project_id.clone(),
                        client: client.clone(),
                        title: title.clone(),
                        quoted_fen: *quoted_fen,
                        due_date: due_date.clone(),
                        total_paid_fen: 0,
                        migrated_to_payments: false,
                        payments: Vec::new(),
                    },
                );
            }
            Fact::LegacyPaidRecorded { project_id, paid_fen } => {
                if let Some(p) = self.projects.get_mut(project_id) {
                    if !p.migrated_to_payments {
                        p.total_paid_fen = *paid_fen;
                    }
                }
            }
            Fact::PaymentRecorded { payment_id, project_id, amount_fen, received_at, source } => {
                if let Some(p) = self.projects.get_mut(project_id) {
                    p.migrated_to_payments = true;
                    p.payments.push(PaymentEntry {
                        payment_id: payment_id.clone(),
                        amount_fen: *amount_fen,
                        received_at: received_at.clone(),
                        source: source.clone(),
                    });
                    p.total_paid_fen = p.payments.iter().map(|x| x.amount_fen).sum();
                }
            }
            Fact::ReviewItemUpdated { item_id, subject, topic, stage, next_review, .. } => {
                let entry = self.reviews.entry(item_id.clone()).or_insert(ReviewView {
                    item_id: item_id.clone(),
                    subject: subject.clone(),
                    topic: topic.clone(),
                    stage: *stage,
                    next_review: next_review.clone(),
                    review_count: 0,
                });
                entry.stage = *stage;
                entry.next_review = next_review.clone();
                entry.review_count += 1;
            }
            Fact::MilestoneCreated { milestone_id, title, deadline, done } => {
                self.milestones.insert(
                    milestone_id.clone(),
                    MilestoneView {
                        milestone_id: milestone_id.clone(),
                        title: title.clone(),
                        deadline: deadline.clone(),
                        done: *done,
                    },
                );
            }
            Fact::MilestoneCompleted { milestone_id } => {
                if let Some(m) = self.milestones.get_mut(milestone_id) {
                    m.done = true;
                }
            }
            Fact::DependencyAdded { before, after } => {
                self.dependencies.push((before.clone(), after.clone()));
            }
            Fact::PickupAssigned { pickup_id, child, guardian, date, range, title } => {
                self.pickups.insert(
                    pickup_id.clone(),
                    PickupView {
                        pickup_id: pickup_id.clone(),
                        child: child.clone(),
                        guardian: guardian.clone(),
                        date: date.clone(),
                        range: *range,
                        title: title.clone(),
                    },
                );
            }
        }
    }

    /// Idempotent, per-project conservation-checked migration from v1 `paid_fen`
    /// to v2 itemized `PaymentRecorded` facts with explicit `Unknown` dates.
    pub fn migrate_legacy_paid_to_payments(&mut self) -> Result<usize, String> {
        let before_obs: BTreeMap<String, u64> = self
            .projects
            .iter()
            .map(|(k, v)| (k.clone(), v.total_paid_fen))
            .collect();

        let mut to_append = Vec::new();
        for (pid, proj) in &self.projects {
            if !proj.migrated_to_payments && proj.total_paid_fen > 0 {
                to_append.push(Fact::PaymentRecorded {
                    payment_id: format!("pay_legacy_{pid}"),
                    project_id: pid.clone(),
                    amount_fen: proj.total_paid_fen,
                    received_at: UnknownOr::Unknown,
                    source: PaymentSource::LegacyAggregate,
                });
            }
        }

        // Apply on cloned sandbox first to guarantee atomic per-project conservation
        let mut sandbox = self.clone();
        for f in &to_append {
            if let Fact::PaymentRecorded { project_id, .. } = f {
                if let Some(p) = sandbox.projects.get_mut(project_id) {
                    p.total_paid_fen = 0; // Reset before injecting migrated payment
                }
            }
            sandbox.append(f.clone())?;
        }

        for (pid, old_paid) in &before_obs {
            let new_paid = sandbox
                .projects
                .get(pid)
                .map(|p| p.total_paid_fen)
                .unwrap_or(0);
            if new_paid != *old_paid {
                return Err(format!(
                    "CONSERVATION_VIOLATION: project {pid} old={old_paid}, new={new_paid}"
                ));
            }
        }

        *self = sandbox;
        Ok(to_append.len())
    }

    /// Stratified bounded Datalog fixpoint: blocked(T) :- dep(P,T), (incomplete(P) || blocked(P)).
    pub fn derived_blocked_milestones(&self) -> BTreeSet<String> {
        let mut blocked = BTreeSet::new();
        let max_iters = self.milestones.len() + 1;
        for _ in 0..max_iters {
            let mut changed = false;
            for (before, after) in &self.dependencies {
                let pre_incomplete = self
                    .milestones
                    .get(before)
                    .map(|m| !m.done)
                    .unwrap_or(false);
                if (pre_incomplete || blocked.contains(before)) && blocked.insert(after.clone()) {
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        blocked
    }

    fn is_reachable(&self, start: &str, target: &str) -> bool {
        let mut visited = BTreeSet::new();
        let mut stack = vec![start.to_string()];
        while let Some(node) = stack.pop() {
            if node == target {
                return true;
            }
            if visited.insert(node.clone()) {
                for (b, a) in &self.dependencies {
                    if b == &node {
                        stack.push(a.clone());
                    }
                }
            }
        }
        false
    }

    /// Detects guardian pickup collisions using RFC 5545 half-open intervals.
    pub fn pickup_conflicts(&self) -> Vec<(String, String)> {
        let items: Vec<&PickupView> = self.pickups.values().collect();
        let mut out = Vec::new();
        for i in 0..items.len() {
            for j in (i + 1)..items.len() {
                let a = items[i];
                let b = items[j];
                if a.guardian == b.guardian && a.date == b.date && a.range.overlaps(&b.range) {
                    out.push((a.pickup_id.clone(), b.pickup_id.clone()));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_is_per_project_conserved_and_idempotent() {
        let mut eng = FactEngine::new();
        eng.append(Fact::ProjectRegistered {
            project_id: "P1".into(),
            client: "星河".into(),
            title: "首页".into(),
            quoted_fen: 800_000,
            due_date: "2027-01-10".into(),
        }).unwrap();
        eng.append(Fact::LegacyPaidRecorded { project_id: "P1".into(), paid_fen: 300_000 }).unwrap();

        let count1 = eng.migrate_legacy_paid_to_payments().unwrap();
        let count2 = eng.migrate_legacy_paid_to_payments().unwrap();
        assert_eq!(count1, 1);
        assert_eq!(count2, 0);
        let p1 = eng.projects.get("P1").unwrap();
        assert_eq!(p1.total_paid_fen, 300_000);
        assert_eq!(p1.payments[0].received_at, UnknownOr::Unknown);
        assert_eq!(p1.payments[0].source, PaymentSource::LegacyAggregate);

        // Overpayment rejected
        let over = eng.append(Fact::PaymentRecorded {
            payment_id: "pay_bad".into(),
            project_id: "P1".into(),
            amount_fen: 600_000,
            received_at: UnknownOr::Known("2027-01-12".into()),
            source: PaymentSource::UserInput,
        });
        assert!(over.is_err());
    }

    #[test]
    fn dag_blocks_downstream_and_rejects_cycles() {
        let mut eng = FactEngine::new();
        eng.append(Fact::MilestoneCreated { milestone_id: "A".into(), title: "接口".into(), deadline: "2027-01-11".into(), done: false }).unwrap();
        eng.append(Fact::MilestoneCreated { milestone_id: "B".into(), title: "联调".into(), deadline: "2027-01-14".into(), done: false }).unwrap();
        eng.append(Fact::MilestoneCreated { milestone_id: "C".into(), title: "上线".into(), deadline: "2027-01-19".into(), done: false }).unwrap();
        eng.append(Fact::DependencyAdded { before: "A".into(), after: "B".into() }).unwrap();
        eng.append(Fact::DependencyAdded { before: "B".into(), after: "C".into() }).unwrap();

        assert!(eng.derived_blocked_milestones().contains("B"));
        assert!(eng.derived_blocked_milestones().contains("C"));

        // Cycle C -> A must be rejected
        assert!(eng.append(Fact::DependencyAdded { before: "C".into(), after: "A".into() }).is_err());

        // Completing A unblocks B (C still blocked by B)
        eng.append(Fact::MilestoneCompleted { milestone_id: "A".into() }).unwrap();
        assert!(!eng.derived_blocked_milestones().contains("B"));
        assert!(eng.derived_blocked_milestones().contains("C"));
    }
}
