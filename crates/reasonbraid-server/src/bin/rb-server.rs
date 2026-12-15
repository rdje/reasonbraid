//! `rb-server` — the ReasonBraid control plane (`PHASE-0.6.1`).
//!
//! Serves the control API (the WP6 CLI surface) and the node channel on one
//! listener, applying the repository migrations on startup. Development profile:
//! `--database-url` (or `DATABASE_URL`) points at the control plane's PostgreSQL.

use std::sync::Arc;
use std::{net::SocketAddr, num::NonZeroU32};

use clap::Parser;
use reasonbraid_server::{
    app, ca::load_ca_set, health, publisher, r5r3rx_enabled, secret_store, sync_gated_entries,
};

#[derive(Debug, Parser)]
#[command(
    name = "rb-server",
    version,
    about = "ReasonBraid control plane (Phase 0)"
)]
struct Args {
    /// Bind host (loopback by default — the Phase 0 dev profile).
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    /// Bind port.
    #[arg(long, default_value_t = 4310)]
    port: u16,

    /// PostgreSQL URL for the control plane store (defaults to $DATABASE_URL).
    #[arg(long, env = "DATABASE_URL")]
    database_url: String,

    /// The DECLARED secret-store profile (`.1.4.2`): the configuration
    /// choice the key reads route through. An undeclared name refuses the
    /// boot — never a silent fallback to the dev rows.
    #[arg(long, default_value = secret_store::PROFILE_DEV_DATABASE)]
    secret_store_profile: String,

    /// The publication repository ROOT (`.9.2.1.1`): the one directory
    /// `POST /v1/policy-publications/{id}/publish` may write inside. Leaving
    /// it unset CLOSES that verb — the caller's `repo_path` is a location
    /// within this root, never a path the server will open on its word.
    #[arg(long)]
    publication_repo_root: Option<std::path::PathBuf>,

    /// The backup directory (`SIGNOFF-REPAIR.4.6.1.5.2`): where
    /// `scripts/backup.sh` writes its dumps and receipts (its `BACKUP_DIR`).
    /// `GET /v1/admin/backups` reports it; left unset, that route says no
    /// backup can be reported rather than implying there is none.
    #[arg(long)]
    backup_dir: Option<std::path::PathBuf>,

    /// Age and minimum repeat interval for opted-in unread mailbox reminders.
    #[arg(long, env = "RB_MAILBOX_REMINDER_SECONDS", default_value_t = app::MailboxReminderAge::default().0)]
    mailbox_reminder_seconds: NonZeroU32,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    // The declared publication root (`.9.2.1.1`): validated BEFORE anything
    // mutates, so a typo'd path refuses the boot instead of refusing it after
    // the schema has already moved. ⛔ This leaf adds this one argument and its
    // check; the secret-store ordering below and the `--host` gate are
    // `.11.12`'s to decide, and are deliberately left exactly where they are.
    let publication_repo_root = match args.publication_repo_root.as_deref() {
        Some(declared) => Some(publisher::validate_root(declared).map_err(|e| format!("{e}"))?),
        None => None,
    };

    // ⛔ EVERY declared-configuration refusal HAPPENS BEFORE ANY MUTATION
    // (`SIGNOFF-REPAIR.11.12`). The secret-store profile and the bind address
    // are both pure functions of the arguments — neither touches the database —
    // and both used to be checked AFTER `migrate!` had already moved the
    // schema. A typo'd profile against the wrong database left that database
    // changed and no service running: a refusal that has already acted is not a
    // refusal. Nothing below this line is allowed to be a check the boot could
    // have made first.
    //
    // The declared secret store (`.1.4.2`): resolved ONCE at boot — the
    // undeclared profile is the typed refusal, never a silent fallback.
    let store = secret_store::SecretStore::resolve(&args.secret_store_profile)
        .map_err(|e| format!("{e}"))?;
    // ⚠️ Named rather than propagated: `main` returns `Box<dyn Error>`, whose
    // `Termination` prints the DEBUG form, so the bare `?` here reported
    // `Error: AddrParseError(Socket)` — no argument, no value, nothing an
    // operator who typo'd `--host` could act on.
    let addr: SocketAddr = format!("{}:{}", args.host, args.port)
        .parse()
        .map_err(|_| {
            format!(
                "the bind address `{}:{}` is not a host and port",
                args.host, args.port
            )
        })?;

    let pool = sqlx::PgPool::connect(&args.database_url).await?;
    // ROADMAP §17.6's rollback window (`PHASE-8.6.6.2`): a database a newer
    // binary EXPANDED is tolerated and named; one it CONTRACTED is refused, since
    // a rollback across a contraction is a restore. The plain `migrate!().run()`
    // this replaces refused every newer schema, so no binary could roll back.
    let ahead = reasonbraid_server::schema_window::migrate(&pool)
        .await
        .map_err(|e| e.to_string())?;
    if !ahead.is_empty() {
        eprintln!(
            "rb-server: {}",
            reasonbraid_core::schema_window::expansions_notice("database", &ahead)
        );
    }

    // The workload-identity CA (`.1.2.1`, ADR-007): loaded from `server_ca` or
    // generated on first boot — it must survive restarts so issued leaves chain.
    // The material reads THROUGH the resolved store (the registry is the seam).
    // Every stored generation is loaded: the newest issues, any unexpired one
    // is trusted (`SIGNOFF-REPAIR.4.1.8.1`).
    let ca = Arc::new(load_ca_set(&pool, &store).await?);

    // The `.5.3` OPT-IN gate's startup sync: the R3/R5/RX registry rows
    // exist ONLY while the gate is open (the resolve never returns a
    // disabled pack — the disabled pack has no row).
    sync_gated_entries(&pool, r5r3rx_enabled()).await?;

    // §18.5's service and dependency health (`SIGNOFF-REPAIR.4.6.1.4`): every
    // runtime dependency, probed now and then every `PROBE_INTERVAL`. The first
    // round completes before the listener binds, so `GET /v1/health` never
    // answers for a server that has not looked yet.
    let mut dependencies = vec![
        health::Dependency::Postgres(pool.clone()),
        health::Dependency::SecretStore {
            store,
            pool: pool.clone(),
        },
        health::Dependency::ServerCa { cas: ca.clone() },
        health::Dependency::CaRenewal {
            cas: ca.clone(),
            pool: pool.clone(),
            store,
        },
    ];
    if let Some(root) = &publication_repo_root {
        dependencies.push(health::Dependency::PublicationRoot(root.clone()));
    }
    // Three missed probes make an observation stale: one late round is noise,
    // three is a prober that has stopped.
    let monitor = health::HealthMonitor::new(&dependencies, health::PROBE_INTERVAL * 3);
    health::spawn_prober(monitor.clone(), dependencies, health::PROBE_INTERVAL).await;

    // The whole surface, composed ONCE (`SIGNOFF-REPAIR.4.6.1.7`): the same
    // function `tests/operator_surfaces.rs` builds the app with, so a router
    // left out here is a router that test finds missing.
    let (stopping, service_status) = tokio::sync::watch::channel(false);
    let app = app::control_plane_app(app::ControlPlane {
        pool,
        ca,
        publication_repo_root,
        health: monitor,
        backup_dir: args.backup_dir,
    })
    .layer(axum::Extension(app::MailboxReminderAge(
        args.mailbox_reminder_seconds,
    )))
    .layer(axum::Extension(service_status));
    let app = if addr.ip().is_loopback() {
        match std::env::var_os("REASONBRAID_INSTANCE_LEASE") {
            Some(path) => {
                let url = url::Url::from_file_path(std::fs::canonicalize(path)?)
                    .map_err(|()| std::io::Error::other("Invalid local instance lifetime path"))?;
                let lease = app::MailboxInstanceLease(url.as_str().parse()?);
                app.layer(axum::Extension(lease))
            }
            None => app,
        }
    } else {
        app
    };
    let listener = tokio::net::TcpListener::bind(addr).await?;
    // The startup line NAMES the exposure it has taken. It used to say
    // "(Phase 0 dev profile)" for every bind, so a log could not tell a
    // loopback boot from one reachable by every host on the network —
    // and the trusted-LAN profile the book documents is exactly
    // `--host 0.0.0.0`. ⛔ A report, not a gate
    // (`docs/decisions/2026-09-16_rb-server-bind-exposure.md`).
    eprintln!(
        "rb-server listening on http://{addr} (Phase 0 dev profile; reachable from: {})",
        reasonbraid_server::bind_exposure(&addr)
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            stopping.send_replace(true);
        })
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("install Ctrl-C handler");
    };
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    eprintln!("rb-server shutting down");
}
