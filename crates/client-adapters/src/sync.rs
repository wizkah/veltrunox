//! Requests about the library sync with another server (ADR-019).

use crate::HttpServerLink;
use veltrunox_client_app::{
    ConflictKind, ItemOutcome, ItemReport, LastRun, LinkError, PeerInfo, PeerSetup, PreviewItem,
    PreviewKind, SyncChoice, SyncConflict, SyncCounterpart, SyncLink, SyncPreview, SyncProgress,
    SyncReport, SyncSide, SyncStatus,
};
use veltrunox_protocol::{
    ChoiceDto, ChoicesDto, ConflictKindDto, CounterpartListDto, OutcomeDto, PeerSetupDto,
    PeerStatusDto, PreviewDto, PreviewKindDto, ReportDto, SYNC_CANCEL_PATH, SYNC_CHOICES_PATH,
    SYNC_COUNTERPART_PATH, SYNC_COUNTERPARTS_PATH, SYNC_PEER_PATH, SYNC_PREVIEW_PATH,
    SYNC_RUN_PATH, SYNC_STATUS_PATH, SideDto, SyncConflictDto, SyncStatusDto,
};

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
    async fn fetch_peer(&self) -> Result<Option<PeerInfo>, LinkError> {
        let status: PeerStatusDto =
            Self::account_json(self.get(self.sync_url(SYNC_PEER_PATH))).await?;
        Ok(status.peer.map(|peer| PeerInfo {
            name: peer.name,
            url: peer.url,
            has_certificate: peer.has_certificate,
        }))
    }

    async fn set_peer(&self, setup: &PeerSetup) -> Result<(), LinkError> {
        let body = PeerSetupDto {
            name: setup.name.clone(),
            url: setup.url.clone(),
            token: setup.token.clone(),
            ca_pem: setup.ca_pem.clone(),
        };
        let request = self.put(self.sync_url(SYNC_PEER_PATH)).json(&body);
        Self::account_call(request).await.map(|_| ())
    }

    async fn clear_peer(&self) -> Result<(), LinkError> {
        let request = self.delete(self.sync_url(SYNC_PEER_PATH));
        Self::account_call(request).await.map(|_| ())
    }

    async fn make_sync_preview(&self) -> Result<SyncPreview, LinkError> {
        let request = self.post(self.sync_url(SYNC_PREVIEW_PATH));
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
