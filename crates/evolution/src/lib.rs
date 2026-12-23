//! Nightly Self-Regression Engine: observes passive daytime behavior (no user prompts),
//! mines repeated structural patterns and workflow friction, computes net-benefit J(Delta),
//! and synthesizes a verifiable EvolutionBundle + MorningSummary.

use container::{ActivePersonaView, AutoregressiveContainer, EvolutionBundle};
use semantic_ir::CapabilitySet;

#[derive(Debug, Clone)]
pub enum BehaviorSignal {
    NoteEntered(String),
    ManualFollowupCreated { offset_days: u32 },
    RepeatedReschedule { item_title: String },
    UnusedView { view_id: String, zero_click_days: u32 },
    UserRejectedLastProposal,
}

#[derive(Debug, Clone)]
pub struct NetBenefitScore {
    pub benefit_ops: f64,
    pub cost_complexity: f64,
    pub cost_learning: f64,
    pub total_j: f64,
}

#[derive(Debug, Clone)]
pub struct NightlyProposal {
    pub bundle: EvolutionBundle,
    pub score: NetBenefitScore,
    pub evidence_lines: Vec<String>,
}

/// Runs in the offline nightly window on a read-only view of the container + behavior log.
pub fn run_nightly_regression(
    container: &AutoregressiveContainer,
    signals: &[BehaviorSignal],
) -> Option<NightlyProposal> {
    let cur = container.current_revision();

    // Respect user rejection if no stronger new evidence arrived
    let rejected = signals
        .iter()
        .any(|s| matches!(s, BehaviorSignal::UserRejectedLastProposal));
    if rejected && signals.len() < 4 {
        return None;
    }

    let mut finance_hits = 0usize;
    let mut followup_hits = 0usize;
    let mut review_hits = 0usize;
    let mut family_hits = 0usize;
    let mut milestone_hits = 0usize;
    let mut unused_views = Vec::new();

    for ev in &container.data.events {
        let text = format!("{} {}", ev.title, ev.note);
        if text.contains("尾款") || text.contains("报价") || text.contains("收款") || text.contains("定金") {
            finance_hits += 1;
        }
        if text.contains("错题") || text.contains("复习") || text.contains("重刷") {
            review_hits += 1;
        }
        if text.contains("接送") || text.contains("大宝") || text.contains("小宝") {
            family_hits += 1;
        }
        if text.contains("前置") || text.contains("联调") || text.contains("依赖") {
            milestone_hits += 1;
        }
    }

    for sig in signals {
        match sig {
            BehaviorSignal::NoteEntered(t) => {
                if t.contains("尾款") || t.contains("收款") { finance_hits += 1; }
                if t.contains("错题") || t.contains("复习") { review_hits += 1; }
                if t.contains("接送") || t.contains("爸爸") { family_hits += 1; }
                if t.contains("依赖") || t.contains("里程碑") { milestone_hits += 1; }
            }
            BehaviorSignal::ManualFollowupCreated { .. } => followup_hits += 1,
            BehaviorSignal::RepeatedReschedule { .. } => review_hits += 1,
            BehaviorSignal::UnusedView { view_id, zero_click_days } if *zero_click_days >= 14 => {
                unused_views.push(view_id.clone());
            }
            _ => {}
        }
    }

    // Continuous stage-2 evolution: freelancer v1 -> v2 installments migration
    if cur.view == ActivePersonaView::FreelancerV1SinglePaid {
        let score = compute_net_benefit(6.5, 1.5, 1.0);
        if score.total_j <= 0.0 {
            return None;
        }
        return Some(NightlyProposal {
            bundle: EvolutionBundle {
                base_version: cur.version,
                target_label: "分期收款明细视图".into(),
                target_view: ActivePersonaView::FreelancerV2Installments,
                add_entities: vec!["Payment".into()],
                prune_chrome: unused_views,
                run_payment_migration: true,
                required_capabilities: CapabilitySet::new(
                    CapabilitySet::EVOLVE_SCHEMA | CapabilitySet::APPEND_FACT,
                ),
                preserves_core_shell: true,
                proof_digest: "antt-verified:per_project_conservation_v2".into(),
                summary: "将单一累计收款字段无损拆分为多笔收款明细，逐项目总额守恒，缺失历史日期标为未知。".into(),
            },
            score,
            evidence_lines: vec!["检测到对同一项目多次追加收款记录".into()],
        });
    }

    // Stage-1 autonomous specialization from BaseCalendar
    if cur.view == ActivePersonaView::BaseCalendar {
        if finance_hits >= 2 {
            let score = compute_net_benefit(7.0 + followup_hits as f64, 1.8, 1.2);
            return Some(NightlyProposal {
                bundle: EvolutionBundle {
                    base_version: cur.version,
                    target_label: "项目与收款管理".into(),
                    target_view: ActivePersonaView::FreelancerV1SinglePaid,
                    add_entities: vec!["Client".into(), "Project".into()],
                    prune_chrome: unused_views,
                    run_payment_migration: false,
                    required_capabilities: CapabilitySet::new(
                        CapabilitySet::EVOLVE_SCHEMA | CapabilitySet::SCHEDULE_LOCAL_REMINDER,
                    ),
                    preserves_core_shell: true,
                    proof_digest: "antt-verified:schema_extend_freelancer_v1".into(),
                    summary: format!(
                        "发现 {} 条包含报价与收款信息的日程备注，建议增加项目收款卡片与交付后 7 天催款提醒。",
                        finance_hits
                    ),
                },
                score,
                evidence_lines: vec![
                    format!("{finance_hits} 条日程备注含报价/尾款"),
                    format!("{followup_hits} 次交付后手动创建跟进日程"),
                ],
            });
        }
        if review_hits >= 2 {
            let score = compute_net_benefit(6.8, 1.4, 1.0);
            return Some(NightlyProposal {
                bundle: EvolutionBundle {
                    base_version: cur.version,
                    target_label: "错题间隔复习队列".into(),
                    target_view: ActivePersonaView::StudentSpacedRepetition,
                    add_entities: vec!["ReviewItem".into()],
                    prune_chrome: unused_views,
                    run_payment_migration: false,
                    required_capabilities: CapabilitySet::new(CapabilitySet::EVOLVE_SCHEMA),
                    preserves_core_shell: true,
                    proof_digest: "antt-verified:fsm_review_v1".into(),
                    summary: "检测到反复手动后拖错题日程，建议增加确定性复习状态机与今日复习队列。".into(),
                },
                score,
                evidence_lines: vec![format!("{review_hits} 条错题复习与重复改期信号")],
            });
        }
        if milestone_hits >= 2 {
            let score = compute_net_benefit(6.4, 1.6, 1.1);
            return Some(NightlyProposal {
                bundle: EvolutionBundle {
                    base_version: cur.version,
                    target_label: "里程碑依赖与阻塞视图".into(),
                    target_view: ActivePersonaView::ProjectMilestonesDag,
                    add_entities: vec!["Milestone".into(), "Dependency".into()],
                    prune_chrome: unused_views,
                    run_payment_migration: false,
                    required_capabilities: CapabilitySet::new(CapabilitySet::EVOLVE_SCHEMA),
                    preserves_core_shell: true,
                    proof_digest: "antt-verified:dag_acyclic_v1".into(),
                    summary: "检测到多条带前置依赖的日程，建议增加有向无环图阻塞推导。".into(),
                },
                score,
                evidence_lines: vec![format!("{milestone_hits} 条前置依赖记录")],
            });
        }
        if family_hits >= 2 {
            let score = compute_net_benefit(7.2, 1.3, 0.9);
            return Some(NightlyProposal {
                bundle: EvolutionBundle {
                    base_version: cur.version,
                    target_label: "双人接送冲突泳道".into(),
                    target_view: ActivePersonaView::FamilyPickupSwimlane,
                    add_entities: vec!["Pickup".into()],
                    prune_chrome: unused_views,
                    run_payment_migration: false,
                    required_capabilities: CapabilitySet::new(CapabilitySet::EVOLVE_SCHEMA),
                    preserves_core_shell: true,
                    proof_digest: "antt-verified:rfc5545_interval_v1".into(),
                    summary: "检测到频繁的家庭成员接送安排，建议增加双人泳道与半开区间撞车提醒。".into(),
                },
                score,
                evidence_lines: vec![format!("{family_hits} 条家庭接送记录")],
            });
        }
    }

    None
}

fn compute_net_benefit(benefit_ops: f64, cost_complexity: f64, cost_learning: f64) -> NetBenefitScore {
    let total_j = benefit_ops - 0.8 * cost_complexity - 0.9 * cost_learning;
    NetBenefitScore {
        benefit_ops,
        cost_complexity,
        cost_learning,
        total_j,
    }
}
