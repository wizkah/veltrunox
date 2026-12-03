import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../shared_ui/server_reason.dart';
import 'sync_models.dart';
import 'sync_source.dart';

/// Where a sync stands from the point of view of the person who runs it.
sealed class SyncState {
  const SyncState();
}

/// Nothing is going on.
class SyncIdle extends SyncState {
  const SyncIdle();
}

/// Both libraries are being read.
class SyncReading extends SyncState {
  const SyncReading();
}

/// The preview is there; conflicts can be decided and the sync started.
class SyncPreviewing extends SyncState {
  const SyncPreviewing(
    this.preview, {
    this.busy = false,
    this.leaveUndecided = false,
  });

  final SyncPreview preview;

  /// A request about the preview is under way.
  final bool busy;

  /// Conflicts nobody chose are to be left as they are.
  final bool leaveUndecided;

  /// Whether "Apply" may be pressed: every conflict is decided, or the person
  /// said that open ones stay as they are.
  bool get canStart =>
      !busy && !preview.isEmpty && (preview.undecided == 0 || leaveUndecided);

  SyncPreviewing copyWith({
    SyncPreview? preview,
    bool? busy,
    bool? leaveUndecided,
  }) => SyncPreviewing(
    preview ?? this.preview,
    busy: busy ?? this.busy,
    leaveUndecided: leaveUndecided ?? this.leaveUndecided,
  );
}

class SyncRunning extends SyncState {
  const SyncRunning(this.progress, {this.stopping = false});

  final SyncProgress progress;

  /// Stopping was asked for; it happens after the recording in progress.
  final bool stopping;
}

/// The run ended; there is a report, or the reason it has none.
class SyncFinished extends SyncState {
  const SyncFinished({this.report, this.error});

  final SyncReport? report;
  final String? error;
}

/// The preview could not be made, or the sync could not be started.
class SyncFailed extends SyncState {
  const SyncFailed(this.reason);

  final ServerReason reason;
}

final syncControllerProvider = NotifierProvider<SyncController, SyncState>(
  SyncController.new,
);

/// One sync at a time: read the libraries, decide conflicts, run, follow the
/// run, show how it ended. The server keeps the preview and the run, so a
/// person who closes the dialog finds them again with [resume].
class SyncController extends Notifier<SyncState> {
  /// How often a running sync is asked how far it is.
  static const pace = Duration(milliseconds: 500);

  Timer? _timer;

  /// The peer of the sync started here; `null` for one taken up with [resume].
  int? get peerId => _peerId;
  int? _peerId;

  SyncSource get _source => ref.read(syncSourceProvider);

  @override
  SyncState build() {
    ref.onDispose(() => _timer?.cancel());
    return const SyncIdle();
  }

  /// Takes up a sync that is going on or waits in its preview on the server;
  /// with [finished] also the report of one that has ended.
  Future<void> resume({bool finished = true}) async {
    if (state is! SyncIdle) return;
    try {
      final status = await _source.status();
      if (!ref.mounted || state is! SyncIdle) return;
      if (status.running) {
        _follow(status);
      } else if (status.hasLastRun && finished) {
        state = SyncFinished(report: status.report, error: status.error);
      } else if (status.hasPreview) {
        final preview = await _source.decide(const []);
        if (ref.mounted && state is SyncIdle) state = SyncPreviewing(preview);
      }
    } on SyncFailure {
      // Nothing to take up.
    }
  }

  /// Reads both libraries and shows what a sync with the peer would do.
  Future<void> preview(int peerId) async {
    if (state is SyncReading || state is SyncRunning) return;
    _peerId = peerId;
    state = const SyncReading();
    try {
      final preview = await _source.makePreview(peerId);
      if (ref.mounted) state = SyncPreviewing(preview);
    } on SyncFailure catch (error) {
      if (ref.mounted) state = SyncFailed(error.reason);
    }
  }

  /// Makes the preview with the same peer again.
  Future<void> retry() async {
    final peerId = _peerId;
    if (peerId != null) await preview(peerId);
  }

  /// Decides one conflict; the server answers the preview as it is then.
  Future<ServerReason?> choose(SyncChoice choice) async {
    final current = state;
    if (current is! SyncPreviewing || current.busy) return null;
    state = current.copyWith(busy: true);
    try {
      final preview = await _source.decide([choice]);
      if (ref.mounted) state = current.copyWith(preview: preview, busy: false);
      return null;
    } on SyncFailure catch (error) {
      if (ref.mounted) state = current.copyWith(busy: false);
      return error.reason;
    }
  }

  void leaveUndecided(bool leave) {
    final current = state;
    if (current is SyncPreviewing) {
      state = current.copyWith(leaveUndecided: leave);
    }
  }

  /// Runs the preview.
  Future<void> start() async {
    final current = state;
    if (current is! SyncPreviewing || !current.canStart) return;
    state = current.copyWith(busy: true);
    try {
      await _source.start();
      if (!ref.mounted) return;
      _follow(const SyncStatus(running: true));
    } on SyncFailure catch (error) {
      if (ref.mounted) state = SyncFailed(error.reason);
    }
  }

  Future<void> cancel() async {
    final current = state;
    if (current is! SyncRunning || current.stopping) return;
    state = SyncRunning(current.progress, stopping: true);
    try {
      await _source.cancel();
    } on SyncFailure {
      // The run goes on; the next status shows it.
    }
  }

  /// Leaves a finished or failed sync, or a preview that is not wanted.
  void close() {
    if (state is SyncRunning || state is SyncReading) return;
    _timer?.cancel();
    _peerId = null;
    state = const SyncIdle();
  }

  void _follow(SyncStatus status) {
    state = SyncRunning(status.progress);
    _timer?.cancel();
    _timer = Timer.periodic(pace, (_) => _poll());
  }

  bool _polling = false;

  Future<void> _poll() async {
    if (_polling) return;
    _polling = true;
    try {
      final status = await _source.status();
      if (!ref.mounted) return;
      final current = state;
      if (status.running) {
        state = SyncRunning(
          status.progress,
          stopping: current is SyncRunning && current.stopping,
        );
      } else if (status.hasLastRun) {
        _timer?.cancel();
        state = SyncFinished(report: status.report, error: status.error);
      }
    } on SyncFailure {
      // A missed answer: the next one shows how far it is.
    } finally {
      _polling = false;
    }
  }
}
