import 'dart:async';

import 'package:flutter/foundation.dart' show debugPrint;

import '../features/connection/connection_status.dart';
import '../features/player/player_source.dart';
import '../features/player/player_state.dart';
import '../shared_ui/server_reason.dart';
import 'generated/api.dart' as rust;
import 'server_reason_of.dart';

/// How many bytes the server has received of the upload with this id.
class UploadProgress {
  const UploadProgress({required this.uploadId, required this.receivedBytes});

  final String uploadId;
  final int receivedBytes;
}

/// Adapter: the one real-time session of the Rust client core, shared by the
/// connection and player sources. Keeps the latest values so a feature that
/// starts listening late still sees the current state.
class BridgeSession {
  BridgeSession({required this.serverUrl});

  final String serverUrl;
  StreamSubscription<rust.SessionUpdate>? _subscription;

  ConnectionStatus? _connection;
  PlayerState? _player;
  final _connections = StreamController<ConnectionStatus>.broadcast();
  final _players = StreamController<PlayerState>.broadcast();
  final _rejections = StreamController<ServerReason>.broadcast();
  final _audioOutputs = StreamController<bool>.broadcast();
  bool? _audioOutput;
  final _preparations = StreamController<AudioPreparation>.broadcast();
  AudioPreparation? _preparation;
  final _analysisChanges = StreamController<int>.broadcast();
  final _libraryChanges = StreamController<void>.broadcast();
  final _uploadProgress = StreamController<UploadProgress>.broadcast();
  final _bookmarkChanges = StreamController<int>.broadcast();
  final _regionColorChanges = StreamController<void>.broadcast();

  Stream<ConnectionStatus> connection() async* {
    final latest = _connection;
    if (latest != null) yield latest;
    yield* _connections.stream;
  }

  Stream<PlayerState> player() async* {
    final latest = _player;
    if (latest != null) yield latest;
    yield* _players.stream;
  }

  Stream<ServerReason> rejections() => _rejections.stream;

  /// Whether the server has an audio device; nothing until it tells.
  Stream<bool> audioOutput() async* {
    final latest = _audioOutput;
    if (latest != null) yield latest;
    yield* _audioOutputs.stream;
  }

  /// The server making the audio of a recording ready.
  Stream<AudioPreparation> audioPreparation() async* {
    final latest = _preparation;
    if (latest != null) yield latest;
    yield* _preparations.stream;
  }

  /// Ids of recordings whose analysis changed on the server.
  Stream<int> analysisChanges() => _analysisChanges.stream;

  /// Fires when recordings were added, renamed or removed on the server.
  Stream<void> libraryChanges() => _libraryChanges.stream;

  /// How many bytes the server has received of each upload, by upload id.
  Stream<UploadProgress> uploadProgress() => _uploadProgress.stream;

  /// Ids of recordings whose markers changed on the server.
  Stream<int> bookmarkChanges() => _bookmarkChanges.stream;

  /// Fires when the colours of regions by their name changed.
  Stream<void> regionColorChanges() => _regionColorChanges.stream;

  /// Replaces the channel by a new one that connects at once. The shared
  /// state arrives again with the first message of the new connection.
  Future<void> reconnect() => open();

  /// Opens the session with the access the Rust client core holds now,
  /// replacing an open one. Call it after signing in.
  Future<void> open() async {
    await _subscription?.cancel();
    _connection = null;
    _player = null;
    _audioOutput = null;
    _preparation = null;
    _subscription = _open();
  }

  /// Stops listening, for example when signing out.
  Future<void> close() async {
    // Cancelling a Rust stream can wait for the stream to end, which only the
    // channel's closing brings about; signing out must not wait for that.
    final subscription = _subscription;
    _subscription = null;
    if (subscription != null) unawaited(subscription.cancel());
    _connection = null;
    _player = null;
    _audioOutput = null;
    _preparation = null;
  }

  StreamSubscription<rust.SessionUpdate> _open() {
    _note('session opened');
    return rust
        .watchSession(serverUrl: serverUrl)
        .listen(
          _onUpdate,
          onError: (Object error) => _note('session stream failed: $error'),
          onDone: () => _note('session stream ended'),
        );
  }

  /// Sends a command; a failure is reported like a refusal by the server.
  Future<void> send(rust.PlayerCommand command) async {
    try {
      await rust.sendCommand(command: command);
    } on Object catch (error) {
      _rejections.add(ServerReason.plain(error.toString()));
    }
  }

  Future<void> dispose() async {
    await _subscription?.cancel();
    await _connections.close();
    await _players.close();
    await _rejections.close();
    await _audioOutputs.close();
    await _preparations.close();
    await _analysisChanges.close();
    await _libraryChanges.close();
    await _uploadProgress.close();
    await _bookmarkChanges.close();
    await _regionColorChanges.close();
  }

  void _onUpdate(rust.SessionUpdate update) {
    switch (update) {
      case rust.SessionUpdate_Connection(:final field0):
        _onConnection(field0);
      case rust.SessionUpdate_Playback(:final field0):
        _player = _playerState(field0);
        _players.add(_player!);
      case rust.SessionUpdate_Rejected(:final reason):
        _rejections.add(serverReasonOf(reason));
      case rust.SessionUpdate_AnalysisChanged(:final recordingId):
        _analysisChanges.add(recordingId.toInt());
      case rust.SessionUpdate_LibraryChanged():
        _libraryChanges.add(null);
      case rust.SessionUpdate_RegionColorsChanged():
        _regionColorChanges.add(null);
      case rust.SessionUpdate_UploadProgress(
        :final uploadId,
        :final receivedBytes,
      ):
        _uploadProgress.add(
          UploadProgress(
            uploadId: uploadId,
            receivedBytes: receivedBytes.toInt(),
          ),
        );
      case rust.SessionUpdate_BookmarksChanged(:final recordingId):
        _bookmarkChanges.add(recordingId.toInt());
      case rust.SessionUpdate_Rights():
        // Rights come from the sign-in; the channel repeats them.
        break;
      case rust.SessionUpdate_AudioOutput(:final available):
        _audioOutput = available;
        _audioOutputs.add(available);
      case rust.SessionUpdate_AudioPreparation(
        :final recordingId,
        :final percent,
        :final failure,
      ):
        _preparation = AudioPreparation(
          recordingId: recordingId.toInt(),
          percent: percent,
          failure: failure,
        );
        _preparations.add(_preparation!);
    }
  }

  void _onConnection(rust.ConnectionState state) {
    _note('connection $state');
    _connection = switch (state) {
      rust.ConnectionState.connected => ConnectionStatus.connected,
      rust.ConnectionState.disconnected => ConnectionStatus.disconnected,
    };
    _connections.add(_connection!);
  }

  static PlayerState _playerState(rust.PlaybackView view) => PlayerState(
    recordingId: view.recordingId?.toInt(),
    running: view.running,
    speed: view.speed,
    tuningHz: view.tuningHz,
    keyShiftSemitones: view.keyShiftSemitones,
    volumePercent: view.volumePercent,
    positionMs: view.positionMs.toInt(),
    playMode: switch (view.playMode) {
      rust.PlayModeChoice.toEnd => PlayMode.toEnd,
      rust.PlayModeChoice.toRegionEnd => PlayMode.toRegionEnd,
      rust.PlayModeChoice.loop => PlayMode.loop,
    },
    playRange: view.playRange.let(
      (range) => (startMs: range.startMs.toInt(), endMs: range.endMs.toInt()),
    ),
    stemsEnabled: view.stemsEnabled,
    stemChannels: [
      for (final channel in view.stemChannels)
        StemChannel(
          volumePercent: channel.volumePercent,
          muted: channel.muted,
          solo: channel.solo,
          audible: channel.audible,
        ),
    ],
  );
}

/// A line in the browser console for whoever debugs the connection; reasons only.
void _note(String text) => debugPrint('veltrunox: $text');

extension _Let<T> on T? {
  R? let<R>(R Function(T) transform) {
    final value = this;
    return value == null ? null : transform(value);
  }
}
