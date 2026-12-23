//! Autoregressive Server: hosts per-user isolated AutoregressiveContainers,
//! exposes versioned fact-sync & nightly-evolution HTTP endpoints, and serves apps/calendar/index.html.

use container::{ActivePersonaView, AutoregressiveContainer};
use evolution::{BehaviorSignal, NightlyProposal, run_nightly_regression};
use fact_engine::{Fact, PaymentSource};
use semantic_ir::{TimeRange, UnknownOr};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

const CALENDAR_HTML: &str = include_str!("../../../apps/calendar/index.html");

struct UserSlot {
    container: AutoregressiveContainer,
    signals: Vec<BehaviorSignal>,
    pending: Option<NightlyProposal>,
}

impl UserSlot {
    fn new(user_id: &str) -> Self {
        let mut c = AutoregressiveContainer::new(user_id);
        let _ = c.execute_daytime_fact(Fact::CoreEventCreated {
            id: "evt_01".into(),
            title: "牙科复诊".into(),
            date: "2027-01-12".into(),
            range: TimeRange::new(10 * 60, 11 * 60).unwrap(),
            note: "带医保卡".into(),
        });
        Self {
            container: c,
            signals: vec![BehaviorSignal::UnusedView {
                view_id: "year_view".into(),
                zero_click_days: 14,
            }],
            pending: None,
        }
    }
}

type ServerState = Arc<Mutex<BTreeMap<String, UserSlot>>>;

fn main() {
    let addr = "127.0.0.1:8787";
    let listener = TcpListener::bind(addr).expect("failed to bind 127.0.0.1:8787");
    let state: ServerState = Arc::new(Mutex::new(BTreeMap::new()));
    println!("ar-server listening on http://{addr}");
    println!("Endpoints: GET /, GET /api/state?user=default, POST /api/seed-freelancer, POST /api/nightly, POST /api/commit, POST /api/pay, POST /api/rollback?rev=0");

    for stream in listener.incoming().flatten() {
        let st = Arc::clone(&state);
        std::thread::spawn(move || handle_connection(stream, st));
    }
}

fn handle_connection(mut stream: TcpStream, state: ServerState) {
    let mut buf = [0u8; 8192];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let target = parts.next().unwrap_or("/");

    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let user = query_param(query, "user").unwrap_or_else(|| "default".to_string());

    if method == "GET" && path == "/" {
        send_response(&mut stream, "200 OK", "text/html; charset=utf-8", CALENDAR_HTML);
        return;
    }

    let mut guard = state.lock().unwrap();
    let slot = guard.entry(user.clone()).or_insert_with(|| UserSlot::new(&user));

    let (status, body) = match (method, path) {
        ("GET", "/api/state") => ("200 OK", serialize_slot(slot)),
        ("POST", "/api/seed-freelancer") => {
            let _ = slot.container.execute_daytime_fact(Fact::CoreEventCreated {
                id: "evt_f1".into(),
                title: "星河工作室首页交付".into(),
                date: "2027-01-10".into(),
                range: TimeRange::new(15 * 60, 16 * 60).unwrap(),
                note: "报价 8000 元，已收定金 3000 元，尾款 5000 未付".into(),
            });
            let _ = slot.container.execute_daytime_fact(Fact::CoreEventCreated {
                id: "evt_f2".into(),
                title: "远山科技交互第一版".into(),
                date: "2027-01-15".into(),
                range: TimeRange::new(16 * 60, 17 * 60).unwrap(),
                note: "报价 5600 元，交付后 7 天催收尾款".into(),
            });
            let _ = slot.container.execute_daytime_fact(Fact::ProjectRegistered {
                project_id: "P1024".into(),
                client: "星河工作室".into(),
                title: "首页设计".into(),
                quoted_fen: 800_000,
                due_date: "2027-01-10".into(),
            });
            let _ = slot.container.execute_daytime_fact(Fact::LegacyPaidRecorded {
                project_id: "P1024".into(),
                paid_fen: 300_000,
            });
            slot.signals.push(BehaviorSignal::ManualFollowupCreated { offset_days: 7 });
            ("200 OK", serialize_slot(slot))
        }
        ("POST", "/api/nightly") => {
            slot.pending = run_nightly_regression(&slot.container, &slot.signals);
            ("200 OK", serialize_slot(slot))
        }
        ("POST", "/api/commit") => {
            if let Some(prop) = slot.pending.take() {
                match slot.container.verify_and_commit(prop.bundle) {
                    Ok(_) => ("200 OK", serialize_slot(slot)),
                    Err(e) => ("400 Bad Request", format!(r#"{{"error":"{}"}}"#, esc(&e))),
                }
            } else {
                ("400 Bad Request", r#"{"error":"NO_PENDING_PROPOSAL"}"#.into())
            }
        }
        ("POST", "/api/pay") => {
            let pid = query_param(query, "project").unwrap_or_else(|| "P1024".into());
            let fen: u64 = query_param(query, "fen")
                .and_then(|v| v.parse().ok())
                .unwrap_or(200_000);
            let fact = Fact::PaymentRecorded {
                payment_id: format!("pay_{}", slot.container.deterministic_ops_k + 1),
                project_id: pid,
                amount_fen: fen,
                received_at: UnknownOr::Known("2027-01-12".into()),
                source: PaymentSource::UserInput,
            };
            match slot.container.execute_daytime_fact(fact) {
                Ok(_) => ("200 OK", serialize_slot(slot)),
                Err(e) => ("400 Bad Request", format!(r#"{{"error":"{}"}}"#, esc(&e))),
            }
        }
        ("POST", "/api/rollback") => {
            let rev: u32 = query_param(query, "rev")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            match slot.container.rollback_to(rev) {
                Ok(_) => ("200 OK", serialize_slot(slot)),
                Err(e) => ("400 Bad Request", format!(r#"{{"error":"{}"}}"#, esc(&e))),
            }
        }
        _ => ("404 Not Found", r#"{"error":"NOT_FOUND"}"#.into()),
    };

    send_response(&mut stream, status, "application/json; charset=utf-8", &body);
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn view_name(v: &ActivePersonaView) -> &'static str {
    match v {
        ActivePersonaView::BaseCalendar => "BaseCalendar",
        ActivePersonaView::FreelancerV1SinglePaid => "FreelancerV1SinglePaid",
        ActivePersonaView::FreelancerV2Installments => "FreelancerV2Installments",
        ActivePersonaView::StudentSpacedRepetition => "StudentSpacedRepetition",
        ActivePersonaView::ProjectMilestonesDag => "ProjectMilestonesDag",
        ActivePersonaView::FamilyPickupSwimlane => "FamilyPickupSwimlane",
    }
}

fn serialize_slot(slot: &UserSlot) -> String {
    let cur = slot.container.current_revision();
    let events_json: Vec<String> = slot
        .container
        .data
        .events
        .iter()
        .map(|e| {
            format!(
                r#"{{"id":"{}","title":"{}","date":"{}","note":"{}"}}"#,
                esc(&e.id),
                esc(&e.title),
                esc(&e.date),
                esc(&e.note)
            )
        })
        .collect();
    let projects_json: Vec<String> = slot
        .container
        .data
        .projects
        .values()
        .map(|p| {
            format!(
                r#"{{"id":"{}","client":"{}","title":"{}","quotedFen":{},"paidFen":{},"paymentCount":{}}}"#,
                esc(&p.project_id),
                esc(&p.client),
                esc(&p.title),
                p.quoted_fen,
                p.total_paid_fen,
                p.payments.len()
            )
        })
        .collect();
    let pending_json = match &slot.pending {
        Some(p) => format!(
            r#"{{"label":"{}","summary":"{}","proof":"{}","netBenefit":{:.2}}}"#,
            esc(&p.bundle.target_label),
            esc(&p.bundle.summary),
            esc(&p.bundle.proof_digest),
            p.score.total_j
        ),
        None => "null".to_string(),
    };
    format!(
        r#"{{"user":"{}","revision":{},"label":"{}","view":"{}","deterministicOpsK":{},"factCount":{},"events":[{}],"projects":[{}],"pendingProposal":{}}}"#,
        esc(&slot.container.user_id),
        cur.version,
        esc(&cur.label),
        view_name(&cur.view),
        slot.container.deterministic_ops_k,
        slot.container.data.fact_count(),
        events_json.join(","),
        projects_json.join(","),
        pending_json
    )
}

fn send_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
}
