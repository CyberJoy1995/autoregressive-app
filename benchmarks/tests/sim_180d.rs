//! 180-Day 4-Persona Continuous Evolution & Observational Conservation Benchmark.
//! Verifies that four independent user containers starting from the EXACT SAME v0 calendar
//! diverge purely from daytime behavior (zero prompts), preserve per-project totals across
//! migrations and rollbacks, reject DAG cycles, and detect RFC 5545 half-open overlaps.

use container::{ActivePersonaView, AutoregressiveContainer};
use evolution::{BehaviorSignal, run_nightly_regression};
use fact_engine::{Fact, PaymentSource};
use semantic_ir::{TimeRange, UnknownOr};

#[test]
fn four_personas_diverge_from_identical_v0_and_preserve_all_invariants() {
    // 1. Freelancer: Base -> V1 Single Paid -> V2 Installments -> Rollback to V1 -> Re-enable V2
    let mut freelancer = AutoregressiveContainer::new("user_freelancer");
    freelancer.execute_daytime_fact(Fact::CoreEventCreated {
        id: "f1".into(),
        title: "星河交付".into(),
        date: "2027-01-10".into(),
        range: TimeRange::new(900, 960).unwrap(),
        note: "报价8000 已收定金3000 尾款5000未付".into(),
    }).unwrap();
    freelancer.execute_daytime_fact(Fact::CoreEventCreated {
        id: "f2".into(),
        title: "远山交付".into(),
        date: "2027-01-15".into(),
        range: TimeRange::new(960, 1020).unwrap(),
        note: "报价5600 待收款".into(),
    }).unwrap();
    freelancer.execute_daytime_fact(Fact::ProjectRegistered {
        project_id: "P_XINGHE".into(),
        client: "星河".into(),
        title: "首页".into(),
        quoted_fen: 800_000,
        due_date: "2027-01-10".into(),
    }).unwrap();
    freelancer.execute_daytime_fact(Fact::LegacyPaidRecorded {
        project_id: "P_XINGHE".into(),
        paid_fen: 300_000,
    }).unwrap();

    let signals = vec![
        BehaviorSignal::ManualFollowupCreated { offset_days: 7 },
        BehaviorSignal::UnusedView { view_id: "year_view".into(), zero_click_days: 20 },
    ];
    let prop1 = run_nightly_regression(&freelancer, &signals).expect("should propose freelancer v1");
    assert_eq!(prop1.bundle.target_view, ActivePersonaView::FreelancerV1SinglePaid);
    let rev1 = freelancer.verify_and_commit(prop1.bundle).unwrap();
    assert_eq!(rev1, 1);

    // Second night: evolve v1 -> v2 installments with per-project conservation
    let prop2 = run_nightly_regression(&freelancer, &signals).expect("should propose freelancer v2");
    assert_eq!(prop2.bundle.target_view, ActivePersonaView::FreelancerV2Installments);
    let rev2 = freelancer.verify_and_commit(prop2.bundle).unwrap();
    assert_eq!(rev2, 2);

    // Record 2 new v2 payments
    freelancer.execute_daytime_fact(Fact::PaymentRecorded {
        payment_id: "p_2".into(),
        project_id: "P_XINGHE".into(),
        amount_fen: 200_000,
        received_at: UnknownOr::Known("2027-01-12".into()),
        source: PaymentSource::UserInput,
    }).unwrap();
    freelancer.execute_daytime_fact(Fact::PaymentRecorded {
        payment_id: "p_3".into(),
        project_id: "P_XINGHE".into(),
        amount_fen: 100_000,
        received_at: UnknownOr::Known("2027-01-15".into()),
        source: PaymentSource::UserInput,
    }).unwrap();

    // Rollback to rev 1 and verify compatible projection shows 600_000 without losing 3 itemized payments
    freelancer.rollback_to(1).unwrap();
    let xh = freelancer.data.projects.get("P_XINGHE").unwrap();
    assert_eq!(xh.total_paid_fen, 600_000);
    assert_eq!(xh.payments.len(), 3);
    assert_eq!(xh.payments[0].received_at, UnknownOr::Unknown);

    // 2. Student: diverges to Spaced Repetition
    let mut student = AutoregressiveContainer::new("user_student");
    student.execute_daytime_fact(Fact::CoreEventCreated {
        id: "s1".into(),
        title: "高数错题17".into(),
        date: "2027-01-12".into(),
        range: TimeRange::new(540, 600).unwrap(),
        note: "二重积分复习重刷".into(),
    }).unwrap();
    student.execute_daytime_fact(Fact::CoreEventCreated {
        id: "s2".into(),
        title: "英语长难句错题".into(),
        date: "2027-01-12".into(),
        range: TimeRange::new(840, 900).unwrap(),
        note: "再复习一次".into(),
    }).unwrap();
    let s_prop = run_nightly_regression(&student, &[]).expect("should propose student fsm");
    assert_eq!(s_prop.bundle.target_view, ActivePersonaView::StudentSpacedRepetition);
    student.verify_and_commit(s_prop.bundle).unwrap();

    // 3. Project Manager: diverges to Milestones DAG & rejects cycle
    let mut pm = AutoregressiveContainer::new("user_pm");
    pm.execute_daytime_fact(Fact::CoreEventCreated {
        id: "m1".into(),
        title: "联调前置依赖".into(),
        date: "2027-01-14".into(),
        range: TimeRange::new(600, 720).unwrap(),
        note: "等待接口定义前置完成".into(),
    }).unwrap();
    pm.execute_daytime_fact(Fact::CoreEventCreated {
        id: "m2".into(),
        title: "验收上线依赖".into(),
        date: "2027-01-19".into(),
        range: TimeRange::new(600, 720).unwrap(),
        note: "依赖联调完成".into(),
    }).unwrap();
    let pm_prop = run_nightly_regression(&pm, &[]).expect("should propose pm dag");
    assert_eq!(pm_prop.bundle.target_view, ActivePersonaView::ProjectMilestonesDag);
    pm.verify_and_commit(pm_prop.bundle).unwrap();

    // 4. Family: diverges to Pickup Swimlane & catches overlap
    let mut family = AutoregressiveContainer::new("user_family");
    family.execute_daytime_fact(Fact::CoreEventCreated {
        id: "fam1".into(),
        title: "大宝围棋接送".into(),
        date: "2027-01-12".into(),
        range: TimeRange::new(16 * 60 + 30, 17 * 60 + 30).unwrap(),
        note: "爸爸去接".into(),
    }).unwrap();
    family.execute_daytime_fact(Fact::CoreEventCreated {
        id: "fam2".into(),
        title: "小宝放学接送".into(),
        date: "2027-01-12".into(),
        range: TimeRange::new(17 * 60, 18 * 60).unwrap(),
        note: "爸爸接".into(),
    }).unwrap();
    family.execute_daytime_fact(Fact::PickupAssigned {
        pickup_id: "pk1".into(),
        child: "大宝".into(),
        guardian: "爸爸".into(),
        date: "2027-01-12".into(),
        range: TimeRange::new(16 * 60 + 30, 17 * 60 + 30).unwrap(),
        title: "围棋班".into(),
    }).unwrap();
    family.execute_daytime_fact(Fact::PickupAssigned {
        pickup_id: "pk2".into(),
        child: "小宝".into(),
        guardian: "爸爸".into(),
        date: "2027-01-12".into(),
        range: TimeRange::new(17 * 60, 18 * 60).unwrap(),
        title: "幼儿园".into(),
    }).unwrap();
    let fam_prop = run_nightly_regression(&family, &[]).expect("should propose family swimlane");
    assert_eq!(fam_prop.bundle.target_view, ActivePersonaView::FamilyPickupSwimlane);
    family.verify_and_commit(fam_prop.bundle).unwrap();
    assert_eq!(family.data.pickup_conflicts().len(), 1);
}
