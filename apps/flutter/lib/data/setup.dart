import 'package:flutter/foundation.dart';
import 'api.dart';
import 'api/models.g.dart'
    show InviteReaderRequest, LibraryConfiguration, SetupChange;
import 'access.dart';
import 'catalog.dart';
import 'discovery.dart';

const setupSteps = {
  'owner': 'Owner',
  'library': 'Library',
  'preview': 'Preview',
  'invite': 'Invite',
  'read': 'Read',
};

/// Only the existing setup state is kept on the server. Never write
/// connection credentials, invitations or claim codes to local storage.
class SetupSession extends ChangeNotifier {
  SetupSession(this.access, {required this.reading});
  final Access access;
  final bool reading;
  Api get api => access.api;
  String step = 'loading';
  String? _key, address, problem;
  bool busy = false, closed = false;
  Json progress = {}, overview = {};
  Json? found, invitation;
  int invitations = 0;
  bool get linked => overview['kavitaOrigin'] != null;
  bool get canStart => _key != null;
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
    step = next;
    notifyListeners();
  }

  Future<void> _run(Future<void> Function() action) async {
    if (closed || busy) return;
    busy = true;
    problem = null;
    notifyListeners();
    try {
      if (!access.browser || api.isDisplay) {
        throw const ApiFailure(403, 'browser_required');
      }
      await action();
    } catch (e) {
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
    connect(address!, _key!);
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
