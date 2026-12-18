use std::{
    collections::{HashMap, HashSet},
    hint::black_box,
    sync::Arc,
    time::{Duration, Instant},
};

use tokio::sync::{mpsc, Mutex};
use tunly::SessionState;

const ITERATIONS: usize = 20;

#[tokio::main]
async fn main() {
    for session_count in [100, 1_000, 10_000] {
        let sessions = create_sessions(session_count);
        let blocking = measure_blocking(&sessions).await;
        let asynchronous = measure_asynchronous(&sessions).await;
        let observations = ITERATIONS * session_count;

        println!(
            "sessions={session_count} observations={observations} blocking_us={:.2} async_us={:.2} improvement={:.1}%",
            blocking.as_secs_f64() * 1_000_000.0 / observations as f64,
            asynchronous.as_secs_f64() * 1_000_000.0 / observations as f64,
            (1.0 - asynchronous.as_secs_f64() / blocking.as_secs_f64()) * 100.0,
        );
    }
}

fn create_sessions(count: usize) -> Vec<Arc<SessionState>> {
    (0..count)
        .map(|_| {
            let (outbound_tx, _receiver) = mpsc::channel(1);
            Arc::new(SessionState {
                outbound_tx,
                permissions: HashSet::new(),
                pending: Mutex::new(HashMap::new()),
                _created_at: Instant::now(),
                last_seen: Mutex::new(Instant::now()),
                access_log: Mutex::new(Vec::new()),
                request_count: std::sync::atomic::AtomicU64::new(0),
                bytes_in: std::sync::atomic::AtomicU64::new(0),
                bytes_out: std::sync::atomic::AtomicU64::new(0),
            })
        })
        .collect()
}

async fn measure_blocking(sessions: &[Arc<SessionState>]) -> Duration {
    let sessions = sessions.to_vec();
    tokio::task::spawn_blocking(move || {
        let start = Instant::now();
        for _ in 0..ITERATIONS {
            for session in &sessions {
                black_box(futures::executor::block_on(async {
                    session.last_seen.lock().await.elapsed().as_secs()
                }));
            }
        }
        start.elapsed()
    })
    .await
    .expect("blocking benchmark task panicked")
}

async fn measure_asynchronous(sessions: &[Arc<SessionState>]) -> Duration {
    let start = Instant::now();
    for _ in 0..ITERATIONS {
        for session in sessions {
            black_box(session.last_seen.lock().await.elapsed().as_secs());
        }
    }
    start.elapsed()
}
