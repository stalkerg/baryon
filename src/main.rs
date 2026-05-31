// SPDX-License-Identifier: GPL-3.0-only

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_target(false)
        .init();
    tracing::info!("starting native Proton Authenticator GPUI client");
    authenticator_ui::run();
}
