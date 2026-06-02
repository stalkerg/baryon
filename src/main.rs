// SPDX-License-Identifier: GPL-3.0-only

fn main() {
    let _log_guard = init_logging();
    tracing::info!("starting Baryon native client");
    authenticator_ui::run();
}

fn init_logging() -> Option<tracing_appender::non_blocking::WorkerGuard> {
    use tracing_subscriber::fmt::writer::MakeWriterExt as _;

    let env_filter = tracing_subscriber::EnvFilter::from_default_env();
    match authenticator_ui::log_dir() {
        Ok(log_dir) => {
            let file_appender = tracing_appender::rolling::never(log_dir, "baryon.log");
            let (file_writer, guard) = tracing_appender::non_blocking(file_appender);
            tracing_subscriber::fmt()
                .with_env_filter(env_filter)
                .with_target(false)
                .with_writer(std::io::stderr.and(file_writer))
                .init();
            Some(guard)
        }
        Err(err) => {
            eprintln!("failed to initialize file logging: {err}");
            tracing_subscriber::fmt()
                .with_env_filter(env_filter)
                .with_target(false)
                .init();
            None
        }
    }
}
