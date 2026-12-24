import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/server_care.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/fresh.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'address_words.dart';
import 'agent_program_row.dart';
import 'backups.dart';
import 'common.dart';
import 'phone_style.dart';
import 'place.dart';
import 'server_update.dart';

enum AlertCheck { looking, clear, failed }

class ServerAlerts extends StatefulWidget {
  const ServerAlerts(this.api, {required this.open, this.calm, super.key});
  final Api api;
  final ValueChanged<OwnerPlace> open;
  final Widget Function(AlertCheck check)? calm;

  @override
  State<ServerAlerts> createState() => _ServerAlertsState();
}

class _ServerAlertsState extends State<ServerAlerts>
    with KeepsFresh<ServerAlerts> {
  static const _pause = Duration(seconds: 45);

  List<ServerAlert> _alerts = const [], _setAside = const [];
  bool _reviewing = false;
  Timer? _timer;
  AlertCheck _check = AlertCheck.looking;
  bool _busy = false;
  int _turn = 0;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Future<void> look() => _look();

  Future<void> _look() async {
    _timer?.cancel();
    final turn = ++_turn;
    try {
      final data = await widget.api.get(Operation.serverAlerts);
      if (!mounted || turn != _turn) return;
      setState(() {
        _alerts = ServerAlert.all(data);
        _setAside = ServerAlert.setAside(data);
        _reviewing = _reviewing && _setAside.isNotEmpty;
        _check = AlertCheck.clear;
      });
    } on ApiFailure catch (e) {
      if (e.signedOut || e.status == 403) return;
      _missed(turn);
    } on Object catch (_) {
      _missed(turn);
    }
    if (mounted && turn == _turn) _timer = Timer(_pause, _look);
  }

  void _missed(int turn) {
    if (mounted && turn == _turn) setState(() => _check = AlertCheck.failed);
  }

  Future<void> _during(Future<void> Function() work) async {
    if (_busy) return;
    _turn++;
    setState(() => _busy = true);
    try {
      await work();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    if (!mounted) return;
    setState(() => _busy = false);
    await _look();
  }

  Future<void> _snooze(ServerAlert alert) => _during(
    () => widget.api.call(Operation.snoozeServerAlert, path: {'id': alert.id}),
  );

  Future<void> _fix(ServerFix fix) => _during(() async {
    switch (fix) {
      case ServerFix.backUp:
        await widget.api.call(Operation.startBackupJob);
        if (mounted) await BackupsPage.open(context, widget.api);
      case ServerFix.backups:
        await BackupsPage.open(context, widget.api);
      case ServerFix.libraries:
        widget.open(OwnerPlace.libraries);
      case ServerFix.plugins:
        widget.open(OwnerPlace.plugins);
      case ServerFix.address:
        widget.open(OwnerPlace.address);
      case ServerFix.update:
        final data = await widget.api.get(Operation.serverUpdate);
        if (mounted) await showServerUpdate(context, ServerUpdate.from(data));
    }
  });

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final fix = _busy ? null : _fix;
    final calm =
        _alerts.isEmpty && (_setAside.isEmpty || _check == AlertCheck.failed);
    return PhoneOwnerStyle(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (calm) ?widget.calm?.call(_check),
          if (_alerts.isNotEmpty) ...[
            section(w.careNeedsYou),
            for (final alert in _alerts)
              _AlertCard(
                alert,
                key: ValueKey(alert.id),
                fix: fix,
                later: _busy ? null : () => _snooze(alert),
              ),
            gap(16),
          ],
          if (_setAside.isNotEmpty) ...[
            Semantics(
              expanded: _reviewing,
              child: PhoneGroup([
                PhoneRow(
                  _setAside.length == 1
                      ? w.careSetAsideOne
                      : w.careSetAsideMany('${_setAside.length}'),
                  leading: WpGlyph(
                    Icons.schedule,
                    size: 28,
                    color: Tones.of(context).secondary,
                  ),
                  trailing: WpGlyph(
                    _reviewing
                        ? Icons.keyboard_arrow_up
                        : Icons.keyboard_arrow_down,
                    size: 22,
                    color: Tones.of(context).secondary,
                  ),
                  disclosure: false,
                  onTap: () => setState(() => _reviewing = !_reviewing),
                ),
              ]),
            ),
            if (_reviewing) ...[
              for (final alert in _setAside)
                _AlertCard(alert, key: ValueKey(alert.id), fix: fix),
              gap(16),
            ],
          ],
        ],
      ),
    );
  }
}

typedef _Words = ({String title, String note});

_Words _words(ReaderStrings w, ServerAlert alert) => switch (alert.kind) {
  'backup_failed' => (title: w.careBackupFailed, note: w.careBackupFailedNote),
  'backup_missing' => (
    title: w.careBackupMissing,
    note: w.careBackupFailedNote,
  ),
  'copy_failed' => (title: w.careCopyFailed, note: w.careCopyFailedNote),
  'copy_gone' => (title: w.careCopyGone, note: w.careCopyGoneNote),
  'disk_full' => (title: w.careDiskFull(alert.name), note: w.careDiskFullNote),
  'library_silent' => (
    title: w.careLibrarySilent(alert.name),
    note: w.careLibrarySilentNote,
  ),
  'approval_waiting' => (
    title: w.careApproval(alert.name),
    note: w.careApprovalNote,
  ),
  'address_trouble' => (
    title: w.careAddress,
    note: addressFault(w, alert.name) ?? w.addressFaultStopped,
  ),
  'sign_in_ends' => (
    title: switch (alert.name) {
      '0' => w.careSignInToday,
      '1' => w.careSignInTomorrow,
      final days => w.careSignInEnds(days),
    },
    note: w.addressAgainNote,
  ),
  _ => (title: w.careUpdate(alert.name), note: w.careUpdateNote),
};

String _fixLabel(ReaderStrings w, ServerFix fix) => switch (fix) {
  ServerFix.backUp => w.backupsNow,
  ServerFix.backups => w.careOpenBackups,
  ServerFix.libraries => w.careOpenLibrary,
  ServerFix.plugins => w.careOpenPlugins,
  ServerFix.update => w.careOpenUpdate,
  ServerFix.address => w.careOpenAddress,
};

class _AlertCard extends StatelessWidget {
  const _AlertCard(this.alert, {required this.fix, this.later, super.key});
  final ServerAlert alert;
  final ValueChanged<ServerFix>? fix;
  final VoidCallback? later;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = ProgramTones(context);
    final words = _words(w, alert);
    final calm = {
      'server_update',
      'approval_waiting',
      'sign_in_ends',
    }.contains(alert.kind);
    final since = dateAt(context, alert.since);
    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Semantics(
        container: true,
        explicitChildNodes: true,
        child: Material(
          color: preferenceSurface(context),
          borderRadius: BorderRadius.circular(24),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(20, 16, 20, 10),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    WpGlyph(
                      calm ? Icons.info_outline : Icons.error_outline,
                      size: 23,
                      color: calm ? Tones.of(context).accent : tones.bad,
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: text(
                        words.title,
                        PhoneType.row,
                        weight: FontWeight.w600,
                        tracking: -.12,
                      ),
                    ),
                  ],
                ),
                gap(6),
                text(
                  words.note,
                  PhoneType.detail,
                  color: muted,
                  tracking: -.1,
                  height: 1.35,
                ),
                if (!calm && since != null) ...[
                  gap(4),
                  text(
                    w.careSince(since),
                    PhoneType.detail,
                    color: muted,
                    tracking: -.1,
                  ),
                ],
                gap(4),
                Wrap(
                  spacing: 26,
                  children: [
                    if (alert.fix case final action?)
                      TextButton(
                        onPressed: fix == null ? null : () => fix!(action),
                        child: Text(_fixLabel(w, action)),
                      ),
                    if (later != null)
                      TextButton(
                        style: TextButton.styleFrom(
                          foregroundColor: Tones.of(context).secondary,
                        ),
                        onPressed: later,
                        child: Text(w.careNotNow),
                      ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
