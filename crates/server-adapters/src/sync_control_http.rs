//! HTTP endpoints for the interface of the server that runs a library sync (ADR-019): the peer,
//! the preview and its conflicts, the run and how it goes. Every endpoint needs the capability to
//! sync, which only an admin has.

use crate::{
    access::Caller,
    http::{ApiError, blocking},
    peer_link::{PeerError, PeerLink},
    peer_pairing::{self, AdminSignIn, Consent},
    peer_trust::{self, Transport},
    state::AppState,
    sync_run::{Outcome, PlanItem, Preview, Report, SyncError, own_name},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post, put},
};
use veltrunox_core::{
    Capability, Conflict, ConflictRef, Effect, ItemAction, MergePlan, Reason, RecordingAction,
    Side, StemSetAction,
};
use veltrunox_protocol::{
    ChoicesDto, ConflictKindDto, CounterpartDto, CounterpartListDto, ItemReportDto, LastRunDto,
    OutcomeDto, PairRequestDto, PeerDto, PeerSetupDto, PeerStatusDto, PreviewDto, PreviewItemDto,
    PreviewKindDto, ProbeDto, ProbeRequestDto, ProgressDto, ReportDto, SYNC_CANCEL_PATH,
    SYNC_CHOICES_PATH, SYNC_COUNTERPART_PATH, SYNC_COUNTERPARTS_PATH, SYNC_FORMAT_VERSION,
    SYNC_IDENTITY_PATH, SYNC_PAIR_PATH, SYNC_PEER_PATH, SYNC_PREVIEW_PATH, SYNC_PROBE_PATH,
    SYNC_RUN_PATH, SYNC_STATUS_PATH, ServerIdentityDto, SideDto, SyncConflictDto, SyncStatusDto,
    TransportDto,
};
use veltrunox_server_app::PeerConfig;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(SYNC_PEER_PATH, get(peer).put(set_peer).delete(clear_peer))
        .route(SYNC_PREVIEW_PATH, post(make_preview).get(kept_preview))
        .route(SYNC_CHOICES_PATH, put(choose))
        .route(SYNC_RUN_PATH, post(start))
        .route(SYNC_STATUS_PATH, get(status))
        .route(SYNC_CANCEL_PATH, post(cancel))
        .route(SYNC_COUNTERPARTS_PATH, get(counterparts))
        .route(SYNC_COUNTERPART_PATH, delete(forget))
        .route(SYNC_IDENTITY_PATH, get(identity))
        .route(SYNC_PROBE_PATH, post(probe))
        .route(SYNC_PAIR_PATH, post(pair))
}

fn refused(status: StatusCode, code: &str, message: &str) -> ApiError {
    ApiError::Refused(status, Reason::coded(code, message))
}

fn peer_refusal(error: &PeerError) -> ApiError {
    let (status, code) = match error {
        PeerError::Unreachable(_) => (StatusCode::BAD_GATEWAY, "peer_unreachable"),
        PeerError::CertificateUntrusted(_) => (StatusCode::BAD_GATEWAY, "peer_certificate"),
        PeerError::CertificateWrongName => (StatusCode::BAD_GATEWAY, "peer_certificate_name"),
        PeerError::CertificateChanged => (StatusCode::BAD_GATEWAY, "peer_certificate_changed"),
        PeerError::SignInRefused => (StatusCode::BAD_REQUEST, "peer_sign_in_refused"),
        PeerError::PasswordRefused => (StatusCode::BAD_REQUEST, "peer_password_refused"),
        PeerError::NotAdmin => (StatusCode::BAD_REQUEST, "peer_not_admin"),
        PeerError::TooManyAttempts(_) => (StatusCode::BAD_REQUEST, "peer_too_many_attempts"),
        PeerError::PlainNotConfirmed => (StatusCode::BAD_REQUEST, "peer_plain_not_confirmed"),
        PeerError::NotAllowed => (StatusCode::BAD_REQUEST, "peer_not_allowed"),
        PeerError::TooOld => (StatusCode::BAD_GATEWAY, "peer_too_old"),
        PeerError::OtherVersion(..) => (StatusCode::BAD_GATEWAY, "peer_version"),
        PeerError::Config(_) => (StatusCode::BAD_REQUEST, "peer_config_invalid"),
        PeerError::ChangedMeanwhile
        | PeerError::Refused { .. }
        | PeerError::BadAnswer(_)
        | PeerError::File(_) => (StatusCode::BAD_GATEWAY, "peer_refused"),
    };
    refused(status, code, &error.to_string())
}

fn sync_refusal(error: &SyncError) -> ApiError {
    match error {
        SyncError::NotConfigured => refused(
            StatusCode::CONFLICT,
            "sync_not_set_up",
            "no other server is set up",
        ),
        SyncError::Itself => refused(
            StatusCode::BAD_REQUEST,
            "sync_with_itself",
            "a server cannot sync with itself",
        ),
        SyncError::Busy => refused(StatusCode::CONFLICT, "sync_busy", "a sync is running"),
        SyncError::NoPreview => refused(
            StatusCode::CONFLICT,
            "sync_no_preview",
            "there is no preview to run",
        ),
        SyncError::Peer(error) => peer_refusal(error),
        SyncError::Storage(_) => ApiError::Internal,
    }
}

async fn peer(
    State(app): State<AppState>,
    caller: Caller,
) -> Result<Json<PeerStatusDto>, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    let config =
        blocking(move || app.sync_state.peer_config().map_err(|_| ApiError::Internal)).await?;
    Ok(Json(PeerStatusDto {
        peer: config.map(|config| PeerDto {
            name: config.name,
            url: config.url,
            has_certificate: config.ca_pem.is_some(),
        }),
    }))
}

/// Sets the peer up once it has answered with the token. Nothing is kept before.
async fn set_peer(
    State(app): State<AppState>,
    caller: Caller,
    Json(body): Json<PeerSetupDto>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    let name = body.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "peer_config_invalid",
            "the name must have 1 to 64 characters",
        ));
    }
    let config = PeerConfig {
        name,
        url: body.url.trim().to_owned(),
        token: body.token.trim().to_owned(),
        ca_pem: body.ca_pem.filter(|pem| !pem.trim().is_empty()),
    };
    blocking(move || {
        let link = PeerLink::new(&config).map_err(|error| peer_refusal(&error))?;
        let manifest = link.manifest().map_err(|error| peer_refusal(&error))?;
        let own = app.sync.instance_id().map_err(|_| ApiError::Internal)?;
        if manifest.instance_id == own {
            return Err(sync_refusal(&SyncError::Itself));
        }
        app.sync_state
            .save_peer_config(&config)
            .map_err(|_| ApiError::Internal)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn clear_peer(State(app): State<AppState>, caller: Caller) -> Result<StatusCode, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    blocking(move || {
        if app.sync_session.status().running {
            return Err(sync_refusal(&SyncError::Busy));
        }
        app.sync_state
            .clear_peer_config()
            .map_err(|_| ApiError::Internal)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Who this server is. Public: a server that wants to pair learns it before anybody signs in;
/// the same is announced on the network (ADR-020).
async fn identity(State(app): State<AppState>) -> Result<Json<ServerIdentityDto>, ApiError> {
    let instance_id =
        blocking(move || app.sync.instance_id().map_err(|_| ApiError::Internal)).await?;
    Ok(Json(ServerIdentityDto {
        instance_id,
        name: own_name(),
        format_version: SYNC_FORMAT_VERSION,
    }))
}

/// Checks a server before pairing: who it is and how its certificate can be trusted.
async fn probe(
    State(app): State<AppState>,
    caller: Caller,
    Json(body): Json<ProbeRequestDto>,
) -> Result<Json<ProbeDto>, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    blocking(move || {
        let found = peer_trust::probe(&body.url).map_err(|error| peer_refusal(&error))?;
        let own = app.sync.instance_id().map_err(|_| ApiError::Internal)?;
        if found.identity.instance_id == own {
            return Err(sync_refusal(&SyncError::Itself));
        }
        Ok(Json(ProbeDto {
            url: found.url,
            identity: found.identity,
            transport: match found.transport {
                Transport::Plain => TransportDto::Plain,
                Transport::SystemTrusted => TransportDto::SystemTrusted,
                Transport::Untrusted(authority) => TransportDto::Untrusted {
                    authority_name: authority.name,
                    fingerprint: authority.fingerprint,
                },
            },
        }))
    })
    .await
}

/// Pairs with a server: checks it again, compares with what the person accepted, signs in with
/// the admin account given, makes a sync token there and keeps the server as the peer with that
/// token. The password is used for this one sign-in only. Nothing is kept on a failure.
async fn pair(
    State(app): State<AppState>,
    caller: Caller,
    Json(body): Json<PairRequestDto>,
) -> Result<Json<PeerDto>, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    blocking(move || {
        if app.sync_session.status().running {
            return Err(sync_refusal(&SyncError::Busy));
        }
        let found = peer_trust::probe(&body.url).map_err(|error| peer_refusal(&error))?;
        let own = app.sync.instance_id().map_err(|_| ApiError::Internal)?;
        if found.identity.instance_id == own {
            return Err(sync_refusal(&SyncError::Itself));
        }
        let consent = Consent {
            fingerprint: body.fingerprint.as_deref(),
            plain: body.allow_plain,
        };
        let admin = AdminSignIn {
            user_name: &body.user_name,
            password: &body.password,
        };
        let config = peer_pairing::pair(&found, consent, &admin, &own_name())
            .map_err(|error| peer_refusal(&error))?;
        app.sync_state
            .save_peer_config(&config)
            .map_err(|_| ApiError::Internal)?;
        Ok(Json(PeerDto {
            name: config.name,
            url: config.url,
            has_certificate: config.ca_pem.is_some(),
        }))
    })
    .await
}

/// Reads both libraries and keeps what a sync would do.
async fn make_preview(
    State(app): State<AppState>,
    caller: Caller,
) -> Result<Json<PreviewDto>, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    blocking(move || {
        app.sync_session
            .preview(&app)
            .map_err(|error| sync_refusal(&error))?;
        app.sync_session
            .with_preview(|preview| preview_to_dto(preview))
            .map(Json)
            .ok_or(ApiError::Internal)
    })
    .await
}

async fn kept_preview(
    State(app): State<AppState>,
    caller: Caller,
) -> Result<Json<PreviewDto>, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    app.sync_session
        .with_preview(|preview| preview_to_dto(preview))
        .map(Json)
        .ok_or_else(|| sync_refusal(&SyncError::NoPreview))
}

/// Decides conflicts of the kept preview.
async fn choose(
    State(app): State<AppState>,
    caller: Caller,
    Json(body): Json<ChoicesDto>,
) -> Result<Json<PreviewDto>, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    let found = app.sync_session.with_preview(|preview| {
        for choice in &body.choices {
            let side = match choice.side {
                SideDto::Local => Side::Local,
                SideDto::Remote => Side::Remote,
            };
            let mut decided = false;
            for item in preview
                .items
                .iter_mut()
                .filter(|item| item.hash == choice.hash)
            {
                if let RecordingAction::Merge(plan) = &mut item.action {
                    plan.for_each_conflict(|conflict| {
                        decided |=
                            match_conflict(conflict, choice.kind, choice.uid.as_deref(), side);
                    });
                }
            }
            if !decided {
                return Err(refused(
                    StatusCode::NOT_FOUND,
                    "sync_conflict_unknown",
                    "the preview has no such conflict",
                ));
            }
        }
        Ok(preview_to_dto(preview))
    });
    match found {
        Some(Ok(preview)) => Ok(Json(preview)),
        Some(Err(error)) => Err(error),
        None => Err(sync_refusal(&SyncError::NoPreview)),
    }
}

/// Chooses `side` if the conflict is the one the choice names.
fn match_conflict(
    conflict: ConflictRef<'_>,
    kind: ConflictKindDto,
    uid: Option<&str>,
    side: Side,
) -> bool {
    match (conflict, kind) {
        (ConflictRef::Title(conflict), ConflictKindDto::Title) => {
            conflict.choose(side);
            true
        }
        (ConflictRef::Settings(conflict), ConflictKindDto::Settings) => {
            conflict.choose(side);
            true
        }
        (ConflictRef::Label(found, conflict), ConflictKindDto::Label)
            if uid == Some(found.as_str()) =>
        {
            conflict.choose(side);
            true
        }
        (ConflictRef::Region(found, conflict), ConflictKindDto::Region)
            if uid == Some(found.as_str()) =>
        {
            conflict.choose(side);
            true
        }
        _ => false,
    }
}

async fn start(State(app): State<AppState>, caller: Caller) -> Result<StatusCode, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    app.sync_session
        .start(&app)
        .map_err(|error| sync_refusal(&error))?;
    Ok(StatusCode::ACCEPTED)
}

async fn status(
    State(app): State<AppState>,
    caller: Caller,
) -> Result<Json<SyncStatusDto>, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    let status = app.sync_session.status();
    Ok(Json(SyncStatusDto {
        running: status.running,
        progress: ProgressDto {
            total: count(status.progress.total),
            done: count(status.progress.done),
            current: status.progress.current,
        },
        has_preview: status.has_preview,
        last: status.last.map(|last| match last {
            Ok(report) => LastRunDto {
                report: Some(report_to_dto(&report)),
                error: None,
            },
            Err(error) => LastRunDto {
                report: None,
                error: Some(error),
            },
        }),
    }))
}

async fn cancel(State(app): State<AppState>, caller: Caller) -> Result<StatusCode, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    app.sync_session.cancel();
    Ok(StatusCode::NO_CONTENT)
}

async fn counterparts(
    State(app): State<AppState>,
    caller: Caller,
) -> Result<Json<CounterpartListDto>, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    let found = blocking(move || {
        app.sync_state
            .counterparts()
            .map_err(|_| ApiError::Internal)
    })
    .await?;
    Ok(Json(CounterpartListDto {
        counterparts: found
            .into_iter()
            .map(|counterpart| CounterpartDto {
                instance_id: counterpart.instance_id,
                name: counterpart.name,
                synced_until_ms: counterpart.synced_until_ms,
            })
            .collect(),
    }))
}

async fn forget(
    State(app): State<AppState>,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    let forgotten = blocking(move || {
        app.sync_state
            .forget_counterpart(&id)
            .map_err(|_| ApiError::Internal)
    })
    .await?;
    if forgotten {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn side_to_dto(side: Side) -> SideDto {
    match side {
        Side::Local => SideDto::Local,
        Side::Remote => SideDto::Remote,
    }
}

fn conflict_to_dto<T>(
    kind: ConflictKindDto,
    uid: Option<&str>,
    conflict: &Conflict<T>,
    describe: impl Fn(&T) -> String,
    times: (Option<u64>, Option<u64>),
) -> SyncConflictDto {
    SyncConflictDto {
        kind,
        uid: uid.map(str::to_owned),
        local: describe(&conflict.local),
        remote: describe(&conflict.remote),
        local_changed_ms: times.0,
        remote_changed_ms: times.1,
        preselected: conflict.preselected.map(side_to_dto),
        chosen: conflict.chosen.map(side_to_dto),
    }
}

fn conflicts_of(item: &PlanItem, plan: &MergePlan) -> Vec<SyncConflictDto> {
    let mut found = Vec::new();
    if let Some(ItemAction::Conflict(conflict)) = &plan.title {
        found.push(conflict_to_dto(
            ConflictKindDto::Title,
            None,
            conflict,
            |title| title.as_str().to_owned(),
            (None, None),
        ));
    }
    if let Some(ItemAction::Conflict(conflict)) = &plan.settings {
        found.push(conflict_to_dto(
            ConflictKindDto::Settings,
            None,
            conflict,
            |settings| {
                let playback = &settings.playback;
                let stems = settings
                    .selected_stems
                    .as_ref()
                    .map(|source| format!(", stems {}", source.as_str()))
                    .unwrap_or_default();
                format!(
                    "speed {:.2}, tuning {:.1} Hz, key {:+}{stems}",
                    playback.speed.factor(),
                    playback.tuning.hertz(),
                    playback.key.semitones()
                )
            },
            (item.local.times.settings, item.remote.times.settings),
        ));
    }
    for (uid, action) in &plan.labels {
        if let ItemAction::Conflict(conflict) = action {
            found.push(conflict_to_dto(
                ConflictKindDto::Label,
                Some(uid.as_str()),
                conflict,
                |label| format!("{} at {} ms", label.name.as_str(), label.position.value()),
                (
                    item.local.times.labels.get(uid).copied(),
                    item.remote.times.labels.get(uid).copied(),
                ),
            ));
        }
    }
    for (uid, action) in &plan.regions {
        if let ItemAction::Conflict(conflict) = action {
            found.push(conflict_to_dto(
                ConflictKindDto::Region,
                Some(uid.as_str()),
                conflict,
                |region| {
                    format!(
                        "{} from {} to {} ms",
                        region.name.as_str(),
                        region.range.start().value(),
                        region.range.end().value()
                    )
                },
                (
                    item.local.times.regions.get(uid).copied(),
                    item.remote.times.regions.get(uid).copied(),
                ),
            ));
        }
    }
    found
}

fn preview_item_to_dto(item: &PlanItem) -> PreviewItemDto {
    let (kind, to_peer, from_peer, conflicts, differ) = match &item.action {
        RecordingAction::Create { on: Side::Remote } => {
            (PreviewKindDto::ToPeer, 0, 0, Vec::new(), Vec::new())
        }
        RecordingAction::Create { on: Side::Local } => {
            (PreviewKindDto::FromPeer, 0, 0, Vec::new(), Vec::new())
        }
        RecordingAction::Remove { from: Side::Local } => {
            (PreviewKindDto::RemovedHere, 0, 0, Vec::new(), Vec::new())
        }
        RecordingAction::Remove { from: Side::Remote } => {
            (PreviewKindDto::RemovedOnPeer, 0, 0, Vec::new(), Vec::new())
        }
        RecordingAction::Merge(plan) => {
            let (mut to_peer, mut from_peer) = (0, 0);
            for change in plan.changes() {
                let side = match &change {
                    veltrunox_core::Change::Title(effect) => effect_side(effect),
                    veltrunox_core::Change::Settings(effect) => effect_side(effect),
                    veltrunox_core::Change::Label(_, effect) => effect_side(effect),
                    veltrunox_core::Change::Region(_, effect) => effect_side(effect),
                    veltrunox_core::Change::StemSet(_, effect) => effect_side(effect),
                };
                match side {
                    Side::Remote => to_peer += 1,
                    Side::Local => from_peer += 1,
                }
            }
            let differ = plan
                .stem_sets
                .iter()
                .filter(|(_, action)| matches!(action, StemSetAction::Differs { .. }))
                .map(|(source, _)| source.as_str().to_owned())
                .collect();
            (
                PreviewKindDto::Changes,
                to_peer,
                from_peer,
                conflicts_of(item, plan),
                differ,
            )
        }
    };
    PreviewItemDto {
        hash: item.hash.clone(),
        title: item.title.clone(),
        kind,
        to_peer,
        from_peer,
        conflicts,
        stem_sets_differ: differ,
    }
}

/// The side an effect changes: where something is added or updated, or removed from.
fn effect_side<T>(effect: &Effect<T>) -> Side {
    match effect {
        Effect::Add { to, .. } | Effect::Update { to, .. } => *to,
        Effect::Remove { from } => *from,
    }
}

fn preview_to_dto(preview: &Preview) -> PreviewDto {
    let removals = preview.removals();
    PreviewDto {
        peer_name: preview.peer.name.clone(),
        first_sync: preview.first_sync,
        clock_offset_ms: preview.clock.offset_ms(),
        clock_large: preview.clock.is_large(),
        unchanged: count(preview.unchanged),
        removals_here: count(removals.local),
        removals_on_peer: count(removals.remote),
        undecided: count(preview.undecided_count()),
        items: preview.items.iter().map(preview_item_to_dto).collect(),
    }
}

fn report_to_dto(report: &Report) -> ReportDto {
    ReportDto {
        items: report
            .items
            .iter()
            .map(|item| {
                let (outcome, reason) = match &item.outcome {
                    Outcome::Done => (OutcomeDto::Done, None),
                    Outcome::Skipped(reason) => (OutcomeDto::Skipped, Some(reason.clone())),
                    Outcome::Failed(reason) => (OutcomeDto::Failed, Some(reason.clone())),
                };
                ItemReportDto {
                    hash: item.hash.clone(),
                    title: item.title.clone(),
                    outcome,
                    reason,
                }
            })
            .collect(),
        cancelled: report.cancelled,
        completed: report.completed,
        closing_error: report.closing_error.clone(),
    }
}
