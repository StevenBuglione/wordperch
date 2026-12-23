import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart' hide DeviceReports;
import '../../data/diagnostics/records_file.dart';
import '../../data/diagnostics/reports.dart';
import '../../domain/settings_map.dart';
import '../admin/common.dart' show confirm, dateAt;
import '../admin/decision.dart';
import '../admin/decision_sheet.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'item.dart';
import 'phone_rows.dart';

class DiagnosticsSettings extends StatefulWidget {
  const DiagnosticsSettings(this.api, {super.key});
  final Api api;

  @override
  State<DiagnosticsSettings> createState() => _DiagnosticsSettingsState();
}

class _DiagnosticsSettingsState extends State<DiagnosticsSettings> {
  late final _calls = ApiCalls(widget.api);
  DeviceReports? get _reports => DeviceReports.of(widget.api);
  ReaderDiagnostics? _found;
  bool _missing = false, _busy = false;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  void _take(ReaderDiagnostics found) {
    _reports?.developing(on: found.development.on);
    if (mounted) setState(() => _found = found);
  }

  Future<void> _look() async {
    try {
      _take(await _calls.readerDiagnostics());
    } on ApiFailure catch (failure) {
      if (mounted && const {404, 405}.contains(failure.status)) {
        setState(() => _missing = true);
      }
    } on Object catch (_) {}
  }

  Future<void> _work(Future<void> Function() work) async {
    if (_busy) return;
    setState(() => _busy = true);
    try {
      await work();
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _turnOn() async {
    final w = context.words;
    final agreed = await showDecision(
      context,
      w.diagnosticsTurnOnTitle,
      [w.diagnosticsTurnOnLead],
      w.diagnosticsTurnOn,
      points: [
        (title: w.diagnosticsRecords, text: w.diagnosticsRecordsBody),
        (title: w.diagnosticsSecrets, text: w.diagnosticsSecretsBody),
        (title: w.diagnosticsWho, text: w.diagnosticsWhoBody),
      ],
    );
    if (!agreed || !mounted) return;
    await _work(() async => _take(await _calls.startDevelopmentMode()));
  }

  Future<void> _turnOff() async {
    final w = context.words;
    final delete = await ownerDecision(
      context,
      w.diagnosticsTurnOffTitle,
      w.diagnosticsTurnOffBody,
      w.diagnosticsTurnOffDelete,
      alternative: w.diagnosticsTurnOffKeep,
      destructive: true,
    );
    if (delete == null || !mounted) return;
    await _work(() async {
      _take(await _calls.endDevelopmentMode(delete: delete ? 'true' : null));
      if (delete) await _reports?.forget();
    });
  }

  Future<void> _save() async {
    final w = context.words;
    if (!await confirm(
          context,
          w.diagnosticsFileTitle,
          w.diagnosticsFileBody,
          w.commonSave,
        ) ||
        !mounted) {
      return;
    }
    await _work(
      () async => keepRecordsFile(await _calls.readerDiagnosticsFile()),
    );
  }

  Future<void> _delete() async {
    final w = context.words;
    if (!await confirm(
          context,
          w.diagnosticsDeleteTitle,
          w.diagnosticsDeleteBody,
          w.diagnosticsDelete,
          destructive: true,
        ) ||
        !mounted) {
      return;
    }
    await _work(() async {
      await _calls.deleteReaderDiagnostics();
      await _reports?.forget();
      _take(await _calls.readerDiagnostics());
    });
  }

  String? _until(DevelopmentMode mode) {
    final w = context.words;
    if (mode.fixed) return w.diagnosticsFixed;
    if (!mode.on) return null;
    final until = mode.until;
    if (until == null) return null;
    final at = DateTime.fromMillisecondsSinceEpoch(until);
    final now = DateTime.now();
    final time = MaterialLocalizations.of(
      context,
    ).formatTimeOfDay(TimeOfDay.fromDateTime(at));
    if (DateUtils.isSameDay(at, now)) return w.diagnosticsUntilToday(time);
    return DateUtils.isSameDay(at, DateUtils.addDaysToDate(now, 1))
        ? w.diagnosticsUntilTomorrow(time)
        : w.diagnosticsUntil(
            dateAt(context, until ~/ Duration.millisecondsPerSecond)!,
          );
  }

  @override
  Widget build(BuildContext context) {
    if (_missing) return const SizedBox.shrink();
    final w = context.words;
    final mode = _found?.development;
    final on = mode?.on ?? false;
    final able = !_busy && mode != null && !mode.fixed;
    return PhoneGroup([
      PhoneToggle(
        w.diagnosticsDevelopment,
        on,
        able ? (next) => next ? _turnOn() : _turnOff() : null,
        key: const ValueKey(PhoneSetting.development),
        subtitle: mode == null ? null : _until(mode),
      ),
      if (on || (_found?.developmentRecords ?? 0) > 0) ...[
        SettingsItem(
          w.diagnosticsSave,
          action: SettingAction.perform,
          onTap: _busy ? null : _save,
        ),
        SettingsItem(
          w.diagnosticsDelete,
          action: SettingAction.destructive,
          onTap: _busy ? null : _delete,
        ),
      ],
    ], footer: on ? w.diagnosticsNoteOn : w.diagnosticsNote);
  }
}
