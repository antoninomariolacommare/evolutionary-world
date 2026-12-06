//! Loopback runtime for an explicitly selected permanent world archive.

use crate::{runtime::RuntimeControl, transport};
use axum::{
    extract::{Path as AxumPath, Query, Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    future::IntoFuture,
    io,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Instant,
};
use tokio::{
    net::TcpListener,
    sync::{Mutex, Notify},
    task,
};
use world_history::{Reader, Result, Session, SocialFilter};

const CHECKPOINT_INTERVAL: u64 = 600;
const BASE_TICK_MS: u64 = 100;
const IDLE_READER_MS: u64 = 120_000;

struct ArchiveRuntime {
    directory: PathBuf,
    session: Mutex<Option<Session>>,
    control: RuntimeControl,
    frame_clock: AtomicU64,
    last_request: AtomicU64,
    shutdown: Notify,
}

pub(super) async fn run(args: &[OsString]) -> Result<()> {
    match args {
        [command, directory] if command == "status" => {
            println!(
                "{}",
                serde_json::to_string(&observer_status(Path::new(directory))?)?
            );
            return Ok(());
        }
        [command, directory] if command == "conclude" => {
            let conclusion = world_history::conclude(Path::new(directory), "Concluded in Saecula")?;
            println!("{}", serde_json::to_string(&conclusion)?);
            return Ok(());
        }
        _ => {}
    }
    enum Mode {
        Create(u64),
        Resume,
        Observe,
    }
    let (directory, mode) = match args {
        [command, directory, seed] if command == "create" => {
            let seed = seed.to_str().and_then(|value| value.parse::<u64>().ok());
            (
                directory,
                Mode::Create(seed.ok_or_else(|| io::Error::other("invalid u64 seed"))?),
            )
        }
        [command, directory] if command == "resume" => (directory, Mode::Resume),
        [command, directory] if command == "observe" => (directory, Mode::Observe),
        _ => {
            return Err(io::Error::other(
                "usage: simulation-rs --archive create <new-directory> <seed> | resume <directory> | observe <directory>",
            )
            .into())
        }
    };
    let token = std::env::var("SAECULA_ARCHIVE_TOKEN").unwrap_or_default();
    if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(io::Error::other("SAECULA_ARCHIVE_TOKEN must be 32 random bytes encoded as hex").into());
    }
    let bearer = HeaderValue::from_str(&format!("Bearer {token}"))?;
    let port = match std::env::var("SAECULA_ARCHIVE_PORT") {
        Ok(port) => port.parse::<u16>()?,
        Err(std::env::VarError::NotPresent) => 0,
        Err(error) => return Err(error.into()),
    };
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    let directory = PathBuf::from(directory);
    let session = match mode {
        Mode::Create(seed) => {
            // Reserve a fresh directory atomically. Legacy saves are never opened for writing here.
            std::fs::create_dir(&directory)?;
            Some(Session::create(
                &directory,
                sim_core::sim::simulation::Simulation::new(seed),
            )?)
        }
        Mode::Resume => Some(Session::resume(&directory)?),
        Mode::Observe => {
            world_history::status(&directory)?;
            None
        }
    };
    let runtime = Arc::new(ArchiveRuntime {
        directory,
        session: Mutex::new(session),
        control: RuntimeControl::new(BASE_TICK_MS),
        frame_clock: AtomicU64::new(0),
        last_request: AtomicU64::new(transport::now_ms()),
        shutdown: Notify::new(),
    });
    let app = router(runtime.clone(), bearer);
    println!("Saecula archive listening on http://{}", listener.local_addr()?);
    let shutdown_runtime = runtime.clone();
    let server = axum::serve(listener, app).with_graceful_shutdown(async move {
        shutdown_runtime.shutdown.notified().await;
    });
    tokio::select! {
        result = server.into_future() => result?,
        result = runtime.advance() => result?,
        _ = crate::runtime::shutdown_signal() => {}
    }
    runtime.suspend().await?;
    Ok(())
}

fn router(runtime: Arc<ArchiveRuntime>, bearer: HeaderValue) -> Router {
    Router::new()
        .route("/saecula/v1/status", get(status))
        .route("/saecula/v1/snapshot", get(snapshot))
        .route("/saecula/v1/individuals", get(individuals))
        .route("/saecula/v1/individuals/{id}", get(person))
        .route("/saecula/v1/individuals/{id}/live", get(live_person))
        .route("/saecula/v1/individuals/{id}/children", get(children))
        .route("/saecula/v1/individuals/{id}/events", get(person_events))
        .route("/saecula/v1/communities", get(communities))
        .route("/saecula/v1/communities/{id}/events", get(community_events))
        .route("/saecula/v1/runtime", get(control_status).post(control))
        .route("/saecula/v1/suspend", post(suspend))
        .route("/saecula/v1/stop", post(stop))
        .layer(middleware::from_fn_with_state(
            (bearer, runtime.clone()),
            authorize,
        ))
        .with_state(runtime)
}

async fn authorize(
    State((bearer, runtime)): State<(HeaderValue, Arc<ArchiveRuntime>)>,
    request: Request,
    next: Next,
) -> Response {
    if request.headers().get(header::AUTHORIZATION) != Some(&bearer) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    runtime.last_request.store(transport::now_ms(), Ordering::Relaxed);
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

impl ArchiveRuntime {
    async fn advance(&self) -> Result<()> {
        loop {
            let started = Instant::now();
            {
                let mut session = self.session.lock().await;
                if session.is_none()
                    && transport::now_ms().saturating_sub(self.last_request.load(Ordering::Relaxed))
                        > IDLE_READER_MS
                {
                    return Ok(());
                }
                if let Some(session) = session.as_mut().filter(|_| !self.control.paused()) {
                    task::block_in_place(|| -> Result<()> {
                        for _ in 0..self.control.steps_per_period() {
                            session.step()?;
                            if session.position().is_multiple_of(CHECKPOINT_INTERVAL) {
                                session.checkpoint()?;
                            }
                        }
                        Ok(())
                    })?;
                }
            }
            crate::runtime::sleep_until_period_end(started, self.control.tick_ms()).await;
            // An over-budget tick must still yield to observers and shutdown.
            task::yield_now().await;
        }
    }

    async fn suspend(&self) -> Result<Option<world_history::Checkpoint>> {
        let mut guard = self.session.lock().await;
        guard
            .take()
            .map(|mut session| task::block_in_place(|| session.checkpoint()))
            .transpose()
    }
}

#[derive(Serialize)]
struct RuntimeStatus {
    active: bool,
    paused: bool,
    speed: f64,
}

impl ArchiveRuntime {
    fn control_status(&self, active: bool) -> RuntimeStatus {
        RuntimeStatus {
            active,
            paused: self.control.paused(),
            speed: self.control.speed(),
        }
    }
}

async fn control_status(State(runtime): State<Arc<ArchiveRuntime>>) -> Json<RuntimeStatus> {
    let session = runtime.session.lock().await;
    Json(runtime.control_status(session.is_some()))
}

#[derive(Deserialize)]
#[serde(tag = "control", rename_all = "snake_case", deny_unknown_fields)]
enum Control {
    Pause,
    Resume,
    Speed { mult: f64 },
}

async fn control(State(runtime): State<Arc<ArchiveRuntime>>, Json(command): Json<Control>) -> Response {
    let session = runtime.session.lock().await;
    if session.is_none() {
        return StatusCode::CONFLICT.into_response();
    }
    match command {
        Control::Pause => runtime.control.set_paused(true),
        Control::Resume => runtime.control.set_paused(false),
        Control::Speed { mult } => {
            if runtime.control.set_speed(mult).is_none() {
                return (StatusCode::BAD_REQUEST, "speed must be 0.25x to 50x").into_response();
            }
        }
    }
    Json(runtime.control_status(true)).into_response()
}

async fn suspend(State(runtime): State<Arc<ArchiveRuntime>>) -> Response {
    match runtime.suspend().await {
        Ok(Some(checkpoint)) => Json(checkpoint).into_response(),
        Ok(None) => StatusCode::CONFLICT.into_response(),
        Err(error) => archive_error(error.as_ref()),
    }
}

async fn stop(State(runtime): State<Arc<ArchiveRuntime>>) -> Response {
    match runtime.suspend().await {
        Ok(_) => {
            runtime.shutdown.notify_one();
            StatusCode::NO_CONTENT.into_response()
        }
        Err(error) => archive_error(error.as_ref()),
    }
}

async fn snapshot(State(runtime): State<Arc<ArchiveRuntime>>) -> Response {
    let mut guard = runtime.session.lock().await;
    let Some(session) = guard.as_mut() else {
        return StatusCode::CONFLICT.into_response();
    };
    let frame = task::block_in_place(|| session.observer_frame());
    let frame_id = transport::next_frame_id(&runtime.frame_clock);
    let captured_at = transport::now_ms();
    drop(guard);
    match task::block_in_place(|| transport::encode_frame(frame, frame_id, captured_at, "full")) {
        Some(bytes) => ([(header::CONTENT_TYPE, "application/msgpack")], bytes).into_response(),
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[derive(Serialize)]
struct ObserverStatus {
    #[serde(flatten)]
    archive: world_history::WorldStatus,
    seed: Option<String>,
}

fn observer_status(directory: &Path) -> Result<ObserverStatus> {
    let archive = world_history::status(directory)?;
    let seed = archive.initial.seed.map(|seed| seed.to_string());
    Ok(ObserverStatus { archive, seed })
}

async fn status(State(runtime): State<Arc<ArchiveRuntime>>) -> Response {
    read_archive(runtime, observer_status).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndividualsPage {
    after: Option<String>,
    limit: Option<usize>,
}

impl IndividualsPage {
    fn checked(self) -> Option<(String, usize)> {
        let after = self.after.unwrap_or_default();
        let limit = self.limit.unwrap_or(50);
        (after.len() <= 256 && (1..=100).contains(&limit)).then_some((after, limit))
    }
}

async fn individuals(
    State(runtime): State<Arc<ArchiveRuntime>>,
    Query(query): Query<IndividualsPage>,
) -> Response {
    let Some((after, limit)) = query.checked() else {
        return (
            StatusCode::BAD_REQUEST,
            "invalid individual cursor or page limit (1..=100)",
        )
            .into_response();
    };
    read_archive(runtime, move |directory| {
        Reader::open(directory)?.individuals(&after, limit)
    })
    .await
}

fn valid_individual(id: &str) -> bool {
    !id.is_empty() && id.len() <= 256
}

async fn live_person(State(runtime): State<Arc<ArchiveRuntime>>, AxumPath(id): AxumPath<String>) -> Response {
    if !valid_individual(&id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let active = runtime.session.lock().await;
    let detail = active.as_ref().and_then(|session| {
        let sim = session.simulation();
        let org = sim.organisms.iter().find(|org| org.id == id && org.alive)?;
        let mut detail = org.to_detail_json();
        detail.memories.truncate(20);
        Some(serde_json::json!({
            "tick": sim.tick_count, "health": detail.base.health, "energy": detail.base.energy,
            "hydration": detail.base.hydration, "personality": detail.base.personality,
            "memories": detail.memories, "friends": detail.base.friends,
            "partner_id": detail.base.partner_id,
        }))
    });
    Json(detail).into_response()
}

async fn person(State(runtime): State<Arc<ArchiveRuntime>>, AxumPath(id): AxumPath<String>) -> Response {
    if !valid_individual(&id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    read_archive(runtime, move |directory| {
        let reader = Reader::open(directory)?;
        let Some(first) = reader.individual(&id)? else {
            return Ok(serde_json::Value::Null);
        };
        Ok(serde_json::json!({"first": first, "parents": reader.parents(&id)?}))
    })
    .await
}

async fn children(
    State(runtime): State<Arc<ArchiveRuntime>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<IndividualsPage>,
) -> Response {
    let Some((after, limit)) = query.checked() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !valid_individual(&id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    read_archive(runtime, move |directory| {
        Reader::open(directory)?.children(&id, &after, limit)
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum EventDomain {
    Vital,
    Social,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EventPage {
    domain: EventDomain,
    after_sequence: Option<u64>,
    after_ordinal: Option<u64>,
    limit: Option<usize>,
}

async fn communities(
    State(runtime): State<Arc<ArchiveRuntime>>,
    Query(query): Query<IndividualsPage>,
) -> Response {
    let Some((after, limit)) = query.checked() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    read_archive(runtime, move |directory| {
        let reader = Reader::open(directory)?;
        Ok(serde_json::json!({"available": reader.social_available()?, "items": reader.communities(&after, limit)?}))
    }).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommunityPage {
    after_sequence: Option<u64>,
    after_ordinal: Option<u64>,
    limit: Option<usize>,
    #[serde(default)]
    conflicts: bool,
}

async fn community_events(
    State(runtime): State<Arc<ArchiveRuntime>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<CommunityPage>,
) -> Response {
    let after = query.after_sequence.zip(query.after_ordinal);
    let limit = query.limit.unwrap_or(25);
    if !valid_individual(&id)
        || !(1..=100).contains(&limit)
        || query.after_sequence.is_some() != query.after_ordinal.is_some()
        || after.is_some_and(|(sequence, ordinal)| {
            i64::try_from(sequence).is_err() || i64::try_from(ordinal).is_err()
        })
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    read_archive(runtime, move |directory| {
        let reader = Reader::open(directory)?;
        let filter = SocialFilter { community: Some(&id), conflicts: query.conflicts, ..Default::default() };
        Ok(serde_json::json!({"available": reader.social_available()?, "items": reader.social(filter, after, limit)?}))
    }).await
}

async fn person_events(
    State(runtime): State<Arc<ArchiveRuntime>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<EventPage>,
) -> Response {
    let after = query.after_sequence.zip(query.after_ordinal);
    let limit = query.limit.unwrap_or(25);
    if !valid_individual(&id)
        || !(1..=100).contains(&limit)
        || query.after_sequence.is_some() != query.after_ordinal.is_some()
        || after.is_some_and(|(sequence, ordinal)| {
            i64::try_from(sequence).is_err() || i64::try_from(ordinal).is_err()
        })
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    read_archive(runtime, move |directory| {
        let reader = Reader::open(directory)?;
        match query.domain {
            EventDomain::Vital => Ok(serde_json::json!({
                "available": true,
                "items": reader.events(Some(&id), after, limit)?,
            })),
            EventDomain::Social => {
                let available = reader.social_available()?;
                let filter = SocialFilter {
                    individual: Some(&id),
                    ..Default::default()
                };
                Ok(serde_json::json!({
                    "available": available,
                    "items": reader.social(filter, after, limit)?,
                }))
            }
        }
    })
    .await
}

async fn read_archive<T: Serialize + Send + 'static>(
    runtime: Arc<ArchiveRuntime>,
    read: impl FnOnce(&Path) -> Result<T> + Send + 'static,
) -> Response {
    match task::spawn_blocking(move || read(&runtime.directory)).await {
        Ok(Ok(value)) => Json(value).into_response(),
        Ok(Err(error)) => archive_error(error.as_ref()),
        Err(error) => archive_error(&error),
    }
}

fn archive_error(error: &dyn std::error::Error) -> Response {
    tracing::error!(target: "saecula", "{error}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "archive operation failed; check the runtime log",
    )
        .into_response()
}
