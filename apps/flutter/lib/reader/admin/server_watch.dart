import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../domain/owner_place.dart';
import '../../domain/server_backups.dart';
import '../../domain/server_care.dart';
import '../../domain/server_glance.dart';
import '../../domain/server_matter.dart';
import '../../domain/wire_values.dart';

enum AlertCheck { looking, clear, failed }

Future<int> unreadMessages(Api api) async => items(
  await api.get(Operation.adminFeedback),
  'items',
).where((item) => item['state'] == 'new').length;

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
  ServerGlance? _glance;
  int? messages;
  AlertCheck check = AlertCheck.looking;
  bool busy = false, backingUp = false;
  bool _glances = true, _lookedAtSetup = false, _gone = false;
  Timer? _timer, _backupTimer;
  int _alertTurn = 0, _setupTurn = 0;

  List<ServerMatter> get matters =>
      serverMatters(_alerts, serverNeeds(_overview, _progress));
  List<SetupPart> get partsLeft => setupLeft(_progress);
  bool get checking => check == AlertCheck.looking || !_lookedAtSetup;
  bool get aside => setAside.any((alert) => alert.troubling);
  int? get openProblems => check == AlertCheck.clear
      ? _alerts.followedBy(setAside).where((alert) => alert.troubling).length
      : null;
  bool get backupTrouble => _alerts.any((alert) => alert.aboutBackups);
  bool get backupFailed =>
      _alerts.any((alert) => alert.kind == 'backup_failed');

  ServerNights? get nights => _glance?.nights;
  bool get knowsBackups => nights != null || backups != null;
  int? get lastBackup => switch (nights) {
    final nights? => nights.last,
    null => backups?.last?.at,
  };

  int? get books => switch (_glance) {
    final glance? => glance.books,
    null => _overview['books'] as int?,
  };
  int? get people => _glance?.people ?? _overview['readers'] as int?;
  int? get plugins => _glance?.plugins ?? _overview['plugins'] as int?;
  int get invited => _glance?.invited ?? 0;
  int? get musicFolders => _glance?.musicFolders;

  void see(Json overview) {
    if (overview == _overview) return;
    _overview = overview;
    unawaited(_lookAtSetup());
  }

  Future<void> look() => Future.wait([_lookAround(), _lookAtSetup()]);

  Future<void> _lookAround() async {
    if (!_glances) return _lookPieceByPiece();
    _timer?.cancel();
    final turn = ++_alertTurn;
    try {
      final glance = ServerGlance.from(await api.get(Operation.serverGlance));
      if (_gone || turn != _alertTurn) return;
      _take(glance);
    } on Object catch (e) {
      if (_gone || turn != _alertTurn) return;
      if (_refused(e)) return;
      _glances = e is! ApiFailure || e.status != 404;
      return _lookPieceByPiece();
    }
    _timer = Timer(_pause, _lookAround);
  }

  void _take(ServerGlance glance) {
    _glance = glance;
    _alerts = glance.alerts;
    setAside = glance.setAside;
    messages = glance.messages;
    backingUp = glance.nights.running;
    check = AlertCheck.clear;
    notifyListeners();
    if (backingUp) unawaited(_lookAtBackups());
  }

  static bool _refused(Object e) =>
      e is ApiFailure && (e.signedOut || e.status == 403);

  Future<void> _lookPieceByPiece() =>
      Future.wait([_lookForAlerts(), _lookAtBackups(), _countMessages()]);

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
      if (_refused(e)) return;
      check = AlertCheck.failed;
    }
    notifyListeners();
    _timer = Timer(_pause, _glances ? _lookAround : _lookForAlerts);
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
      backingUp = found.running != null;
      notifyListeners();
      if (ended) unawaited(_lookAround());
    } on Object catch (_) {}
    if (!_gone && backingUp) _backupTimer = Timer(_working, _lookAtBackups);
  }

  Future<void> _countMessages() async {
    try {
      final unread = await unreadMessages(api);
      if (_gone) return;
      messages = unread;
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
    await _lookAround();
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
