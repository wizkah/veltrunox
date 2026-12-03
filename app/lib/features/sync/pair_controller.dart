import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../shared_ui/server_reason.dart';
import 'sync_models.dart';
import 'sync_source.dart';

/// Where the pairing stands; one step at a time.
sealed class PairStep {
  const PairStep();
}

/// Find the server: by a search of the local network or by its address.
class PairFind extends PairStep {
  const PairFind({this.found, this.searching = false, this.failure});

  /// `null` before the first search.
  final List<FoundServer>? found;
  final bool searching;

  /// Why the search or the check of a server failed.
  final ServerReason? failure;
}

/// The server is asked who it is and how it can be trusted.
class PairChecking extends PairStep {
  const PairChecking(this.url);

  final String url;
}

/// Its certificate authority is to be compared, or the plain connection
/// confirmed.
class PairTrust extends PairStep {
  const PairTrust(
    this.server, {
    this.changed = false,
    this.busy = false,
    this.failure,
  });

  final ProbedServer server;

  /// The authority of a known peer changed; accepting keeps its pairing.
  final bool changed;
  final bool busy;
  final ServerReason? failure;
}

/// An admin of the other server signs in.
class PairSignIn extends PairStep {
  const PairSignIn(
    this.server, {
    this.fingerprint,
    this.plain = false,
    this.busy = false,
    this.failure,
  });

  final ProbedServer server;

  /// The fingerprint the person compared, for an untrusted authority.
  final String? fingerprint;

  /// The person confirmed the plain connection.
  final bool plain;
  final bool busy;
  final ServerReason? failure;

  PairSignIn copyWith({required bool busy, ServerReason? failure}) =>
      PairSignIn(
        server,
        fingerprint: fingerprint,
        plain: plain,
        busy: busy,
        failure: failure,
      );
}

/// Paired, or the changed authority accepted.
class PairDone extends PairStep {
  const PairDone(this.peer, {this.trusted = false});

  final SyncPeer peer;

  /// Only the authority was accepted again; the pairing stays.
  final bool trusted;
}

final pairControllerProvider =
    NotifierProvider.autoDispose<PairController, PairStep>(PairController.new);

/// Pairs with another server: find, trust, sign in. Also takes up a peer that
/// is to be paired again or whose authority changed. The password is passed on
/// to the server and not kept.
class PairController extends Notifier<PairStep> {
  SyncSource get _source => ref.read(syncSourceProvider);

  /// The peer whose changed authority is to be accepted.
  SyncPeer? _changedPeer;
  List<FoundServer>? _found;

  @override
  PairStep build() => const PairFind();

  Future<void> search() async {
    if (state case PairFind(searching: true)) return;
    state = PairFind(found: _found, searching: true);
    try {
      final found = await _source.search();
      _found = found;
      if (ref.mounted) state = PairFind(found: found);
    } on SyncFailure catch (error) {
      if (ref.mounted) state = PairFind(found: _found, failure: error.reason);
    }
  }

  /// Asks the server at [url] who it is. A peer paired before is paired again
  /// this way and keeps its sync state.
  Future<void> check(String url) async {
    _changedPeer = null;
    state = PairChecking(url);
    try {
      final server = await _source.probe(url);
      if (!ref.mounted) return;
      state = server.transport == ServerTransport.systemTrusted
          ? PairSignIn(server)
          : PairTrust(server);
    } on SyncFailure catch (error) {
      if (ref.mounted) state = PairFind(found: _found, failure: error.reason);
    }
  }

  /// Shows the authority a known peer offers now, to be compared.
  Future<void> checkChanged(SyncPeer peer) async {
    _changedPeer = peer;
    state = PairChecking(peer.url);
    try {
      final server = await _source.probe(peer.url);
      if (!ref.mounted) return;
      state = PairTrust(server, changed: true);
    } on SyncFailure catch (error) {
      if (ref.mounted) state = PairFind(found: _found, failure: error.reason);
    }
  }

  /// The person compared the fingerprint, or confirmed the plain connection.
  Future<void> trust() async {
    final current = state;
    if (current is! PairTrust || current.busy) return;
    final server = current.server;
    final peer = _changedPeer;
    if (!current.changed || peer == null) {
      state = PairSignIn(
        server,
        fingerprint: server.fingerprint,
        plain: server.transport == ServerTransport.plain,
      );
      return;
    }
    state = PairTrust(server, changed: true, busy: true);
    try {
      final trusted = await _source.trustPeer(
        peer.id,
        server.fingerprint ?? '',
      );
      if (ref.mounted) state = PairDone(trusted, trusted: true);
    } on SyncFailure catch (error) {
      if (ref.mounted) {
        state = PairTrust(server, changed: true, failure: error.reason);
      }
    }
  }

  /// Signs in with an admin of the other server.
  Future<void> signIn(String userName, String password) async {
    final current = state;
    if (current is! PairSignIn || current.busy) return;
    state = current.copyWith(busy: true);
    try {
      final peer = await _source.pair(
        PairRequest(
          url: current.server.url,
          userName: userName,
          password: password,
          fingerprint: current.fingerprint,
          allowPlain: current.plain,
        ),
      );
      if (ref.mounted) state = PairDone(peer);
    } on SyncFailure catch (error) {
      if (ref.mounted) {
        state = current.copyWith(busy: false, failure: error.reason);
      }
    }
  }

  /// Back to finding a server.
  void back() {
    _changedPeer = null;
    state = PairFind(found: _found);
  }
}
