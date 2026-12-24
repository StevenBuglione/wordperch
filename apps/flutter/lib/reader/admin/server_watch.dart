import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../domain/owner_place.dart';
import '../../domain/server_backups.dart';
import '../../domain/server_care.dart';
import '../../domain/server_matter.dart';
import '../../domain/wire_values.dart';

enum AlertCheck { looking, clear, failed }

class ServerWatch extends ChangeNotifier {
  ServerWatch(this.api, this._overview, {required this.failed});
  final Api api;
  final ValueChanged<Object> failed;

  static const _pause = Duration(seconds: 45), _working = Duration(seconds: 3);

  Json _overview;
  Json? _progress;
  List<ServerAlert> _alerts = const [];
  List<ServerAlert> setAside = const [];
  ServerBackups? backups;
  int? problems, messages;
  AlertCheck check = AlertCheck.looking;
  bool busy = false, _lookedAtSetup = false, _gone = false;
  Timer? _timer, _backupTimer;
  int _alertTurn = 0, _setupTurn = 0;

  List<ServerMatter> get matters =>
      serverMatters(_alerts, serverNeeds(_overview, _progress));
  List<SetupPart> get partsLeft => setupLeft(_progress);
  bool get checking => check == AlertCheck.looking || !_lookedAtSetup;
  bool get backingUp => backups?.running != null;
  bool get backupTrouble => _alerts.any((alert) => alert.aboutBackups);

  int? get books => _overview['books'] as int?;
  int? get people => _overview['readers'] as int?;
  int? get plugins => _overview['plugins'] as int?;

  void see(Json overview) {
    if (overview == _overview) return;
    _overview = overview;
    unawaited(_lookAtSetup());
  }

  Future<void> look() => Future.wait([
    _lookForAlerts(),
    _lookAtSetup(),
    _lookAtBackups(),
    _count(Operation.serverDiagnostics, 'problems', (n) => problems = n),
    _count(
      Operation.adminFeedback,
      'items',
      (n) => messages = n,
      only: (item) => item['state'] == 'new',
    ),
  ]);

  Future<void> _lookForAlerts() async {
    _timer?.cancel();
    final turn = ++_alertTurn;
    try {
      final data = await api.get(Operation.serverAlerts);
      if (_gone || turn != _alertTurn) return;
      _alerts = ServerAlert.all(data);
      setAside = ServerAlert.setAside(data);
      check = AlertCheck.clear;
    } on Object catch (e) {
      if (_gone || turn != _alertTurn) return;
      if (e is ApiFailure && (e.signedOut || e.status == 403)) return;
      check = AlertCheck.failed;
    }
    notifyListeners();
    _timer = Timer(_pause, _lookForAlerts);
  }

  Future<void> _lookAtSetup() async {
    final turn = ++_setupTurn;
    Json? found;
    try {
      found = await api.get(Operation.setupProgress);
    } on Object catch (_) {}
    if (_gone || turn != _setupTurn) return;
    _progress = found;
    _lookedAtSetup = true;
    notifyListeners();
  }

  Future<void> _lookAtBackups() async {
    _backupTimer?.cancel();
    try {
      final found = ServerBackups.from(await api.get(Operation.serverBackups));
      if (_gone) return;
      final ended = backingUp && found.running == null;
      backups = found;
      notifyListeners();
      if (ended) unawaited(_lookForAlerts());
    } on Object catch (_) {}
    if (!_gone && backingUp) _backupTimer = Timer(_working, _lookAtBackups);
  }

  Future<void> _count(
    Operation operation,
    String list,
    ValueChanged<int> keep, {
    bool Function(Json item)? only,
  }) async {
    try {
      final found = items(await api.get(operation), list);
      if (_gone) return;
      keep(only == null ? found.length : found.where(only).length);
      notifyListeners();
    } on Object catch (_) {}
  }

  Future<void> during(Future<void> Function() work) async {
    if (busy) return;
    _alertTurn++;
    busy = true;
    notifyListeners();
    try {
      await work();
    } on Object catch (e) {
      if (!_gone) failed(e);
    }
    if (_gone) return;
    busy = false;
    notifyListeners();
    await Future.wait([_lookForAlerts(), _lookAtBackups()]);
  }

  Future<void> snooze(ServerAlert alert) => during(
    () => api.call(Operation.snoozeServerAlert, path: {'id': alert.id}),
  );

  Future<void> finishSetup() => during(() async {
    await api.call(Operation.changeSetup, body: {'action': 'dismiss'});
    await _lookAtSetup();
  });

  @override
  void dispose() {
    _gone = true;
    _timer?.cancel();
    _backupTimer?.cancel();
    super.dispose();
  }
}
