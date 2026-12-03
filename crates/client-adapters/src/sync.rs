//! Requests about the library sync with another server (ADR-019).

use crate::HttpServerLink;
use veltrunox_client_app::{
    ConflictKind, FoundServer, ItemOutcome, ItemReport, LastRun, LinkError, NetworkVisibility,
    PairRequest, PeerEntry, PeerState, PreviewItem, PreviewKind, ProbedServer, SyncChoice,
    SyncConflict, SyncCounterpart, SyncLink, SyncPreview, SyncProgress, SyncReport, SyncSide,
    SyncStatus, Transport,
};
use veltrunox_protocol::{
    ChoiceDto, ChoicesDto, ConflictKindDto, CounterpartListDto, FoundServerListDto, OutcomeDto,
    PairRequestDto, PeerCheckDto, PeerEntryDto, PeerListDto, PeerStateDto, PreviewDto,
    PreviewKindDto, PreviewRequestDto, ProbeDto, ProbeRequestDto, ReportDto, SYNC_CANCEL_PATH,
    SYNC_CHOICES_PATH, SYNC_COUNTERPART_PATH, SYNC_COUNTERPARTS_PATH, SYNC_PAIR_PATH,
    SYNC_PEER_CHECK_PATH, SYNC_PEER_ITEM_PATH, SYNC_PEER_TRUST_PATH, SYNC_PEERS_PATH,
    SYNC_PREVIEW_PATH, SYNC_PROBE_PATH, SYNC_RUN_PATH, SYNC_SEARCH_PATH, SYNC_STATUS_PATH,
    SYNC_VISIBILITY_PATH, SideDto, SyncConflictDto, SyncStatusDto, TransportDto, TrustRequestDto,
    VisibilityDto, VisibilitySetDto,
};

fn peer_from(dto: PeerEntryDto) -> PeerEntry {
    PeerEntry {
        id: dto.id,
        name: dto.name,
        url: dto.url,
        has_certificate: dto.has_certificate,
        allow_plain: dto.allow_plain,
        last_sync_ms: dto.last_sync_ms,
    }
}

fn state_from(dto: PeerCheckDto) -> PeerState {
    match dto.state {
        PeerStateDto::Ready => PeerState::Ready,
        PeerStateDto::Unreachable => PeerState::Unreachable(dto.detail),
        PeerStateDto::PairAgain => PeerState::PairAgain,
        PeerStateDto::TooOld => PeerState::TooOld,
        PeerStateDto::CertificateChanged => PeerState::CertificateChanged,
        PeerStateDto::NameMismatch => PeerState::NameMismatch,
        PeerStateDto::OtherServer => PeerState::OtherServer,
    }
}

fn visibility_from(dto: VisibilityDto) -> NetworkVisibility {
    NetworkVisibility {
        visible: dto.visible,
        announced: dto.announced,
        fingerprint: dto.fingerprint,
    }
}

fn probed_from(dto: ProbeDto) -> ProbedServer {
    ProbedServer {
        url: dto.url,
        instance_id: dto.identity.instance_id,
        name: dto.identity.name,
        transport: match dto.transport {
            TransportDto::Plain => Transport::Plain,
            TransportDto::SystemTrusted => Transport::SystemTrusted,
            TransportDto::Untrusted {
                authority_name,
                fingerprint,
            } => Transport::Untrusted {
                authority_name,
                fingerprint,
            },
        },
    }
}

fn side_from(side: SideDto) -> SyncSide {
    match side {
        SideDto::Local => SyncSide::Local,
        SideDto::Remote => SyncSide::Remote,
    }
}

fn side_to(side: SyncSide) -> SideDto {
    match side {
        SyncSide::Local => SideDto::Local,
        SyncSide::Remote => SideDto::Remote,
    }
}

fn kind_from(kind: ConflictKindDto) -> ConflictKind {
    match kind {
        ConflictKindDto::Title => ConflictKind::Title,
        ConflictKindDto::Settings => ConflictKind::Settings,
        ConflictKindDto::Label => ConflictKind::Label,
        ConflictKindDto::Region => ConflictKind::Region,
    }
}

fn kind_to(kind: ConflictKind) -> ConflictKindDto {
    match kind {
        ConflictKind::Title => ConflictKindDto::Title,
        ConflictKind::Settings => ConflictKindDto::Settings,
        ConflictKind::Label => ConflictKindDto::Label,
        ConflictKind::Region => ConflictKindDto::Region,
    }
}

fn conflict_from(dto: SyncConflictDto) -> SyncConflict {
    SyncConflict {
        kind: kind_from(dto.kind),
        uid: dto.uid,
        local: dto.local,
        remote: dto.remote,
        local_changed_ms: dto.local_changed_ms,
        remote_changed_ms: dto.remote_changed_ms,
        preselected: dto.preselected.map(side_from),
        chosen: dto.chosen.map(side_from),
    }
}

fn preview_from(dto: PreviewDto) -> SyncPreview {
    SyncPreview {
        peer_name: dto.peer_name,
        first_sync: dto.first_sync,
        clock_offset_ms: dto.clock_offset_ms,
        clock_large: dto.clock_large,
        unchanged: dto.unchanged,
        removals_here: dto.removals_here,
        removals_on_peer: dto.removals_on_peer,
        undecided: dto.undecided,
        items: dto
            .items
            .into_iter()
            .map(|item| PreviewItem {
                hash: item.hash,
                title: item.title,
                kind: match item.kind {
                    PreviewKindDto::ToPeer => PreviewKind::ToPeer,
                    PreviewKindDto::FromPeer => PreviewKind::FromPeer,
                    PreviewKindDto::RemovedHere => PreviewKind::RemovedHere,
                    PreviewKindDto::RemovedOnPeer => PreviewKind::RemovedOnPeer,
                    PreviewKindDto::Changes => PreviewKind::Changes,
                },
                to_peer: item.to_peer,
                from_peer: item.from_peer,
                conflicts: item.conflicts.into_iter().map(conflict_from).collect(),
                stem_sets_differ: item.stem_sets_differ,
            })
            .collect(),
    }
}

fn report_from(dto: ReportDto) -> SyncReport {
    SyncReport {
        items: dto
            .items
            .into_iter()
            .map(|item| ItemReport {
                hash: item.hash,
                title: item.title,
                outcome: match item.outcome {
                    OutcomeDto::Done => ItemOutcome::Done,
                    OutcomeDto::Skipped => ItemOutcome::Skipped,
                    OutcomeDto::Failed => ItemOutcome::Failed,
                },
                reason: item.reason,
            })
            .collect(),
        cancelled: dto.cancelled,
        completed: dto.completed,
        closing_error: dto.closing_error,
    }
}

impl HttpServerLink {
    fn sync_url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}

impl SyncLink for HttpServerLink {
    async fn fetch_peers(&self) -> Result<Vec<PeerEntry>, LinkError> {
        let list: PeerListDto =
            Self::account_json(self.get(self.sync_url(SYNC_PEERS_PATH))).await?;
        Ok(list.peers.into_iter().map(peer_from).collect())
    }

    async fn remove_peer(&self, id: u64) -> Result<(), LinkError> {
        let url = self.sync_url(&SYNC_PEER_ITEM_PATH.replace("{id}", &id.to_string()));
        Self::account_call(self.delete(url)).await.map(|_| ())
    }

    async fn check_peer(&self, id: u64) -> Result<PeerState, LinkError> {
        let url = self.sync_url(&SYNC_PEER_CHECK_PATH.replace("{id}", &id.to_string()));
        Ok(state_from(Self::account_json(self.post(url)).await?))
    }

    async fn trust_peer(&self, id: u64, fingerprint: &str) -> Result<PeerEntry, LinkError> {
        let url = self.sync_url(&SYNC_PEER_TRUST_PATH.replace("{id}", &id.to_string()));
        let body = TrustRequestDto {
            fingerprint: fingerprint.to_owned(),
        };
        Ok(peer_from(
            Self::account_json(self.post(url).json(&body)).await?,
        ))
    }

    async fn search_servers(&self) -> Result<Vec<FoundServer>, LinkError> {
        let list: FoundServerListDto =
            Self::account_json(self.post(self.sync_url(SYNC_SEARCH_PATH))).await?;
        Ok(list
            .servers
            .into_iter()
            .map(|server| FoundServer {
                instance_id: server.instance_id,
                name: server.name,
                url: server.url,
            })
            .collect())
    }

    async fn probe_server(&self, url: &str) -> Result<ProbedServer, LinkError> {
        let body = ProbeRequestDto {
            url: url.to_owned(),
        };
        let request = self.post(self.sync_url(SYNC_PROBE_PATH)).json(&body);
        Ok(probed_from(Self::account_json(request).await?))
    }

    async fn pair(&self, request: &PairRequest) -> Result<PeerEntry, LinkError> {
        let body = PairRequestDto {
            url: request.url.clone(),
            fingerprint: request.fingerprint.clone(),
            allow_plain: request.allow_plain,
            user_name: request.user_name.clone(),
            password: request.password.clone(),
        };
        let request = self.post(self.sync_url(SYNC_PAIR_PATH)).json(&body);
        Ok(peer_from(Self::account_json(request).await?))
    }

    async fn fetch_visibility(&self) -> Result<NetworkVisibility, LinkError> {
        let dto: VisibilityDto =
            Self::account_json(self.get(self.sync_url(SYNC_VISIBILITY_PATH))).await?;
        Ok(visibility_from(dto))
    }

    async fn set_visibility(&self, visible: bool) -> Result<NetworkVisibility, LinkError> {
        let request = self
            .put(self.sync_url(SYNC_VISIBILITY_PATH))
            .json(&VisibilitySetDto { visible });
        Ok(visibility_from(Self::account_json(request).await?))
    }

    async fn make_sync_preview(&self, peer_id: u64) -> Result<SyncPreview, LinkError> {
        let request = self
            .post(self.sync_url(SYNC_PREVIEW_PATH))
            .json(&PreviewRequestDto { peer_id });
        Ok(preview_from(Self::account_json(request).await?))
    }

    async fn decide_conflicts(&self, choices: &[SyncChoice]) -> Result<SyncPreview, LinkError> {
        let body = ChoicesDto {
            choices: choices
                .iter()
                .map(|choice| ChoiceDto {
                    hash: choice.hash.clone(),
                    kind: kind_to(choice.kind),
                    uid: choice.uid.clone(),
                    side: side_to(choice.side),
                })
                .collect(),
        };
        let request = self.put(self.sync_url(SYNC_CHOICES_PATH)).json(&body);
        Ok(preview_from(Self::account_json(request).await?))
    }

    async fn start_sync(&self) -> Result<(), LinkError> {
        let request = self.post(self.sync_url(SYNC_RUN_PATH));
        Self::account_call(request).await.map(|_| ())
    }

    async fn fetch_sync_status(&self) -> Result<SyncStatus, LinkError> {
        let dto: SyncStatusDto =
            Self::account_json(self.get(self.sync_url(SYNC_STATUS_PATH))).await?;
        Ok(SyncStatus {
            running: dto.running,
            progress: SyncProgress {
                total: dto.progress.total,
                done: dto.progress.done,
                current: dto.progress.current,
            },
            has_preview: dto.has_preview,
            last: dto.last.map(|last| LastRun {
                report: last.report.map(report_from),
                error: last.error,
            }),
        })
    }

    async fn cancel_sync(&self) -> Result<(), LinkError> {
        let request = self.post(self.sync_url(SYNC_CANCEL_PATH));
        Self::account_call(request).await.map(|_| ())
    }

    async fn fetch_counterparts(&self) -> Result<Vec<SyncCounterpart>, LinkError> {
        let list: CounterpartListDto =
            Self::account_json(self.get(self.sync_url(SYNC_COUNTERPARTS_PATH))).await?;
        Ok(list
            .counterparts
            .into_iter()
            .map(|counterpart| SyncCounterpart {
                instance_id: counterpart.instance_id,
                name: counterpart.name,
                synced_until_ms: counterpart.synced_until_ms,
            })
            .collect())
    }

    async fn forget_counterpart(&self, instance_id: &str) -> Result<(), LinkError> {
        let url = self.sync_url(&SYNC_COUNTERPART_PATH.replace("{id}", instance_id));
        Self::account_call(self.delete(url)).await.map(|_| ())
    }
}
