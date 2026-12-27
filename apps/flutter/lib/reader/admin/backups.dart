import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/server_backups.dart';
import '../../domain/server_glance.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/fresh.dart';
import '../settings/heading.dart';
import '../settings/pane.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'agent_program_row.dart';
import 'backup_card.dart';
import 'backup_copies.dart';
import 'backup_details.dart';
import 'common.dart';
import 'copy_words.dart';
import 'decision_sheet.dart';
import 'phone_style.dart';
import 'place.dart';
import 'restore_progress.dart';

class BackupsPage extends StatefulWidget {
  const BackupsPage(this.api, {this.framed = true, super.key});
  final Api api;
  final bool framed;

  static Future<void> open(BuildContext context, Api api) =>
      Navigator.of(context).push<void>(
        SettingsDetail<void>(
          title: context.words.backupsTitle,
          settings: RouteSettings(
            arguments: SettingsPane.holds(context)
                ? OwnerPlace.backups.location(context.words)
                : null,
          ),
          sheet: inSettingsSheet(context),
          reduced: MediaQuery.disableAnimationsOf(context),
          builder: (_) => BackupsPage(api),
        ),
      );

  @override
  State<BackupsPage> createState() => _BackupsPageState();
}

class _BackupsPageState extends State<BackupsPage>
    with KeepsFresh<BackupsPage> {
  static const _pause = Duration(seconds: 2);

  Timer? _timer;
  ServerBackups? _found;
  ServerNights? _nights;
  RestoreWatch? _watch;
  Retold? _failureSaid;
  String? get _failure => _failureSaid?.call(shownWords);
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

  Future<void> _lookAtNights() async {
    try {
      final data = await widget.api.get(Operation.serverGlance);
      if (mounted) setState(() => _nights = ServerNights.from(data));
    } on Object catch (_) {}
  }

  Future<void> _look() async {
    _timer?.cancel();
    final turn = ++_turn;
    try {
      final data = await widget.api.get(Operation.serverBackups);
      if (!mounted || turn != _turn) return;
      setState(() => _take(data));
    } on Object catch (e) {
      if (!mounted || turn != _turn) return;
      setState(() => _missed(e));
    }
    final following = _watch != null && !_watch!.ended;
    if (following || (_found?.busy ?? false)) _timer = Timer(_pause, _look);
  }

  void _take(Json data) {
    final found = ServerBackups.from(data);
    if (found.last?.at != _found?.last?.at || _found == null) {
      unawaited(_lookAtNights());
    }
    if (_watch == null && found.restoring) {
      _watch = RestoreWatch(found.restore!['backup'] as String, DateTime.now());
    }
    if (_watch == null && found.bringing) {
      _watch = RestoreWatch.ofCopy(found.restore, DateTime.now());
    }
    _found = found;
    _failureSaid = null;
    _watch
      ?..fetching(found)
      ..heard(found.restore);
  }

  void _missed(Object failure) {
    if (_watch?.missed(failure, DateTime.now()) ?? false) return;
    _watch = null;
    _failureSaid = (_) => humanError(failure);
  }

  Future<void> _bringBack(Json chosen) async {
    _timer?.cancel();
    _turn++;
    setState(() => _busy = true);
    final earlier = _found?.restore;
    try {
      final reply = await widget.api.call(
        Operation.restoreBackupCopy,
        body: chosen,
      );
      if (!mounted) return;
      setState(() {
        _watch = RestoreWatch.ofCopy(earlier, DateTime.now());
        _take(reply.object);
      });
    } on Object catch (e) {
      if (mounted) toast(context, copyRefusal(context.words, e));
    }
    if (!mounted) return;
    setState(() => _busy = false);
    await _look();
  }

  void _changed(Json data) {
    if (!mounted) return;
    setState(() => _take(data));
    unawaited(_look());
  }

  Future<void> _send(
    Operation operation, {
    SavedBackup? backup,
    bool answers = true,
  }) async {
    if (_busy) return;
    _timer?.cancel();
    _turn++;
    setState(() => _busy = true);
    try {
      final reply = await widget.api.call(
        operation,
        path: {if (backup != null) 'name': backup.name},
      );
      if (mounted && answers) setState(() => _take(reply.object));
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    if (!mounted) return;
    setState(() => _busy = false);
    await _look();
  }

  Future<SignInChanges> _changes(SavedBackup backup) async {
    setState(() => _busy = true);
    try {
      final reply = await widget.api.call(
        Operation.serverBackupEffects,
        path: {'name': backup.name},
      );
      return SignInChanges.from(reply.object);
    } on Object {
      return const SignInChanges();
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  String _date(int seconds) => dateAt(context, seconds) ?? '';

  Future<void> _open(SavedBackup backup) async {
    final choice = await showPanel<BackupChoice>(
      context,
      BackupDetails(backup),
    );
    if (!mounted || choice == null) return;
    final date = _date(backup.at);
    switch (choice) {
      case BackupChoice.restore:
        final changes = await _changes(backup);
        if (!mounted) return;
        final agreed = await showDecision(
          context,
          (w) => w.backupsRestoreTitle,
          (w) => restoreWarning(w, date, changes),
          (w) => w.backupsRestoreConfirm,
        );
        if (agreed && mounted) {
          await _send(Operation.restoreServerBackup, backup: backup);
        }
      case BackupChoice.delete:
        if (await confirm(
              context,
              (w) => w.backupsDeleteTitle,
              (w) => w.backupsDeleteBody(date),
              (w) => w.backupsDeleteConfirm,
              destructive: true,
            ) &&
            mounted) {
          await _send(Operation.deleteServerBackup, backup: backup);
        }
    }
  }

  List<Widget> _content() {
    final watch = _watch;
    if (watch != null) {
      return [
        RestoreProgress(watch, () {
          setState(() => _watch = null);
          unawaited(_look());
        }, copying: _found?.storage != null),
      ];
    }
    final found = _found;
    if (found == null) {
      return [
        if (_failure case final failure?)
          Notice(failure, retry: _look)
        else
          const Center(
            child: Padding(
              padding: EdgeInsets.all(40),
              child: CircularProgressIndicator.adaptive(),
            ),
          ),
      ];
    }
    final phone = displayOf(context).mobile;
    if (!phone) {
      return [_summary(found), if (found.saved.isNotEmpty) _saved(found)];
    }
    final copying = found.storage?.on == true && found.storagePlugin == null;
    final w = context.words;
    final paned = SettingsPane.holds(context);
    final backUp = _busy ? null : () => unawaited(_backUp(copying: copying));
    final card = BackupCard(
      found,
      nights: _nights,
      now: paned && found.running == null
          ? (words: copying ? w.copiesNow : w.backupsNow, run: backUp)
          : null,
    );
    final now = BackupActions(
      found,
      copying: copying,
      failure: _failure,
      again: _look,
      told: !paned,
      backUp: backUp,
    );
    final copies = [
      if (found.copies)
        BackupCopiesGroup(
          widget.api,
          found,
          busy: _busy,
          changed: _changed,
          restore: _bringBack,
        ),
    ];
    final saved = [
      if (found.saved.isNotEmpty)
        SavedBackups(
          found,
          _busy ? null : _open,
          note: paned ? BackupActions.keepingNote(w, found) : null,
        ),
    ];
    return [
      PaneFlow(
        [card, now, ...copies, ...saved],
        head: [card, now],
        first: saved,
        second: copies,
      ),
    ];
  }

  Future<void> _backUp({bool copying = false}) => _send(
    copying ? Operation.copyBackupNow : Operation.startBackupJob,
    answers: false,
  );

  Widget _summary(ServerBackups found) {
    final w = context.words;
    final accent = Tones.of(context).accent;
    final last = found.last;
    return PhoneGroup([
      if (_failure case final failure?) PhoneRow(failure, onTap: _look),
      PhoneRow(
        last == null ? w.backupsNone : w.backupsLast,
        value: last == null ? null : _date(last.at),
        subtitle: last != null
            ? null
            : found.nightly
            ? w.backupsNoneNightly
            : w.backupsNoneManual,
      ),
      if (found.failed case final failed? when found.running == null)
        PhoneRow(
          w.backupsFailed,
          tint: ProgramTones(context).bad,
          subtitle: failed['advice'] as String?,
        ),
      if (found.unrestored(DateTime.now()) case final failed?)
        PhoneRow(
          w.backupsStageFailed,
          tint: ProgramTones(context).bad,
          subtitle: [
            w.backupsStageFailedNote,
            failed['advice'] as String?,
          ].nonNulls.join(' '),
        ),
      if (found.running != null)
        BackupRunning(found)
      else
        PhoneRow(
          w.backupsNow,
          leading: WpGlyph(
            Icons.download_outlined,
            size: 23,
            color: _busy ? muted : accent,
          ),
          tint: _busy ? muted : accent,
          disclosure: false,
          onTap: _busy ? null : _backUp,
        ),
    ], footer: found.nightly ? w.backupsNightlyNote : w.backupsNoNightlyNote);
  }

  Widget _saved(ServerBackups found) => PhoneGroup([
    for (final backup in found.saved)
      PhoneRow(
        _date(backup.at),
        subtitle:
            '${backupOrigin(context.words, backup.origin)} · '
            '${context.words.figures(fileSize(backup.bytes))}',
        onTap: _busy ? null : () => _open(backup),
      ),
  ], title: context.words.backupsSaved);

  @override
  Widget build(BuildContext context) => !widget.framed
      ? Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: _content(),
        )
      : PhoneOwnerStyle(
          child: PhoneSettingsPage(
            _watch == null
                ? context.words.backupsTitle
                : context.words.backupsRestoring,
            [
              Align(
                alignment: Alignment.topCenter,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 760),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: _content(),
                  ),
                ),
              ),
            ],
            pictured: _watch == null && displayOf(context).mobile,
          ),
        );
}
