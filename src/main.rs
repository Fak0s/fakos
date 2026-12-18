mod app;
mod event;
mod fuzzy;
mod k8s;
mod model;
mod term;
mod theme;
mod ui;

use std::fs::OpenOptions;
use std::io::Write;
use std::sync::{Arc, Mutex};

use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        term::restore_stdio();
        previous(info);
    }));
    let mut terminal = term::enter()?;
    let result = event::run(&mut terminal).await;
    term::leave(&mut terminal);
    result
}

fn init_tracing() {
    let Some(file) = log_file() else {
        return;
    };
    let shared = SharedFile {
        file: Arc::new(Mutex::new(file)),
    };
    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new("fakos=info,kube=warn"))
        .unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_env_filter(filter)
        .with_writer(move || shared.clone())
        .try_init();
}

fn log_file() -> Option<std::fs::File> {
    let dir = dirs::data_local_dir()
        .or_else(|| Some(std::env::temp_dir()))?
        .join("fakos");
    std::fs::create_dir_all(&dir).ok()?;
    restrict_dir(&dir);
    let path = dir.join("fakos.log");
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(&path).ok()?;
    restrict_file(&path);
    Some(file)
}

fn restrict_file(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn restrict_dir(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

#[derive(Clone)]
struct SharedFile {
    file: Arc<Mutex<std::fs::File>>,
}

impl Write for SharedFile {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self.file.lock() {
            Ok(mut guard) => guard.write(buf),
            Err(_) => Ok(0),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self.file.lock() {
            Ok(mut guard) => guard.flush(),
            Err(_) => Ok(()),
        }
    }
}
