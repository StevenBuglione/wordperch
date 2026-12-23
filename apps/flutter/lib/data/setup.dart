import 'dart:async';

import 'package:flutter/foundation.dart';

import '../domain/setup_plan.dart';
import 'access.dart';
import 'api.dart';
import 'api/models.g.dart'
    show InviteReaderRequest, LibraryConfiguration, SetupChange;
import 'catalog.dart';
import 'discovery.dart';
import 'wordperch_accounts.dart';

const setupSteps = {
  'owner': 'Owner',
  'library': 'Library',
  'preview': 'Preview',
  'invite': 'Invite',
  'read': 'Read',
};

class SetupSession extends ChangeNotifier {
  SetupSession(this.access, {required this.reading, this.code});
  final String? code;
  final Access access;
  final bool reading;
  Api get api => access.api;
  String step = 'loading';
  String? _key, address, problem;
  Object? failure;
  ReaderIdentity? reader;
  bool busy = false, closed = false, ownAccounts = true;
  Json progress = {}, overview = {};
  Json? found, invitation;
  int invitations = 0;
  bool get linked => overview['kavitaOrigin'] != null;
  bool get canStart => _key != null;
  bool get unclaimed => step == 'welcome' || step == 'owner';
  bool get needsOwner => step == 'recover';
  bool get hasAccount =>
      reading || reader != null || (overview['readers'] as int? ?? 0) > 0;
  SetupPlan get plan => overview.isEmpty
      ? SetupPlan.fresh
      : SetupPlan.read(progress, hasAccount: !needsAccount);
  bool get needsAccount => ownAccounts && !hasAccount;
  List<Json> get steps => items(progress, 'steps');
  String? status(String id) =>
      steps.where((s) => s['id'] == id).firstOrNull?['state'] as String?;
  @override
  void dispose() {
    closed = true;
    _key = null;
    invitation = null;
    super.dispose();
  }

  void show(String next) {
    if (closed) return;
    problem = null;
    failure = null;
    step = next;
    notifyListeners();
  }

  Future<void> _run(Future<void> Function() action) async {
    if (closed || busy) return;
    busy = true;
    problem = null;
    failure = null;
    notifyListeners();
    try {
      if (!access.holdsOwner) {
        throw const ApiFailure(403, 'reader_required');
      }
      await action();
    } on Object catch (e) {
      failure = e;
      problem = e is ApiFailure
          ? switch (e.status) {
              401 || 403 => 'Check the address, credentials and server code.',
              409 => 'This step has changed. Check the server setup again.',
              422 => 'Check the values and try again.',
              429 => 'Too many attempts. Wait before trying again.',
              _ => 'Could not complete this step. Check your server.',
            }
          : 'Could not reach your server.';
    } finally {
      if (!closed) {
        busy = false;
        notifyListeners();
      }
    }
  }

  ServerKeyMissing? get keyMissing => switch (ServerKey.read(progress)) {
    ServerKey.ready => null,
    final key => ServerKeyMissing(lost: key == ServerKey.lost),
  };

  void requireSuccess() {
    if (failure case final Object problem) {
      Error.throwWithStackTrace(problem, StackTrace.current);
    }
  }

  Future<void> refresh() => _run(_load);
  Future<void> _load({String? select}) async {
    if (await Accounts(api).status() == 'claim_required') {
      step = 'welcome';
      return;
    }
    final owner = await access.owner();
    if (owner == null) {
      step = 'recover';
      return;
    }
    overview = owner;
    reader = await access.restore();
    if (!hasAccount) ownAccounts = await WordPerchAccounts(api).supported();
    progress = await api.get(Operation.setupProgress);
    found ??= progress['found'] as Json?;
    step =
        select ??
        (!linked && status('library') != 'skipped'
            ? 'library'
            : progress['next'] as String? ?? 'ready');
  }

  Future<void> claim(String name, String code) => _run(() async {
    await access.claim(name, code);
    if (!closed) await _load();
  });
  Future<void> connect(String host, String secret) => _run(() async {
    final result = await api.get(
      Operation.connectKavita,
      body: LibraryConfiguration(
        origin: host.trim(),
        authKey: secret.trim(),
      ).toJson(),
    );
    if (closed) return;
    _key = secret.trim();
    address = host.trim();
    found = result['found'] as Json?;
    await _load(select: 'preview');
  });
  void check() {
    if (_key == null || address == null) {
      show('library');
      return;
    }
    unawaited(connect(address!, _key!));
  }

  Future<void> move(String action, [String? id]) => _run(() async {
    await api.call(
      Operation.changeSetup,
      body: SetupChange(step: id, action: action).toJson(),
    );
    if (!closed) {
      await _load(
        select: action == 'resume'
            ? id
            : action == 'dismiss'
            ? 'ready'
            : null,
      );
    }
  });
  Future<void> enterOwner(String code) => _run(() async {
    final entry = await access.recover(code, remember: !access.browser);
    if (closed) return;
    if (entry != OwnerEntry.entered) throw OwnerRefused(entry);
    await _load();
  });
  Future<void> invite(String name) => _run(() async {
    final result = await api.get(
      Operation.inviteReader,
      body: InviteReaderRequest(upstreamName: name.trim()).toJson(),
    );
    if (!closed) {
      invitation = result;
      invitations++;
    }
  });
  Future<void> start(ValueChanged<ReaderIdentity> enter) => _run(() async {
    final key = _key;
    if (key == null) return;
    _key = null;
    final identity = await Accounts(api).signIn(key: key);
    if (!closed) enter(identity);
  });
}

class OwnerRefused implements Exception {
  const OwnerRefused(this.entry);
  final OwnerEntry entry;
}
