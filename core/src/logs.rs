use std::{
    collections::VecDeque,
    io::{self, Write},
    sync::{Mutex, Once},
    time::{Duration, Instant},
};

use tracing::error;
use tracing_subscriber::EnvFilter;

const FILTER: &str = "ggrs_ffi=info,matchbox_socket=warn";
const MAX_PENDING_LINES: usize = 500;
const REPEAT_INTERVAL: Duration = Duration::from_secs(1);

static INIT: Once = Once::new();
static PENDING: Mutex<PendingLines> = Mutex::new(PendingLines {
    lines: VecDeque::new(),
    recent: VecDeque::new(),
});

struct PendingLines {
    lines: VecDeque<String>,
    recent: VecDeque<(Instant, String)>,
}

impl PendingLines {
    fn push(&mut self, line: String) {
        while self
            .recent
            .front()
            .is_some_and(|(kept_at, _)| kept_at.elapsed() >= REPEAT_INTERVAL)
        {
            self.recent.pop_front();
        }

        if line.is_empty() || self.recent.iter().any(|(_, recent)| *recent == line) {
            return;
        }

        if self.lines.len() >= MAX_PENDING_LINES {
            self.lines.pop_front();
        }

        self.recent.push_back((Instant::now(), line.clone()));
        self.lines.push_back(line);
    }
}

struct PendingWriter;

impl Write for PendingWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let line = String::from_utf8_lossy(bytes).trim().replace('\0', "");

        PENDING
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(line);

        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn init() {
    INIT.call_once(|| {
        let _ = tracing_subscriber::fmt()
            .compact()
            .without_time()
            .with_ansi(false)
            .with_thread_names(true)
            .with_target(false)
            .with_env_filter(EnvFilter::new(FILTER))
            .with_writer(|| PendingWriter)
            .try_init();

        std::panic::set_hook(Box::new(|panic| error!("{panic}")));
    });
}

pub fn take() -> Vec<String> {
    PENDING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .lines
        .drain(..)
        .collect()
}
