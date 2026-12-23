import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart' hide DeviceReports;
import '../../data/diagnostics/records_file.dart';
import '../../data/diagnostics/reports.dart';
import '../i18n/language.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'common.dart';

class OwnerProblems extends StatefulWidget {
  const OwnerProblems(this.api, {super.key});
  final Api api;

  @override
  State<OwnerProblems> createState() => _OwnerProblemsState();
}

class _OwnerProblemsState extends State<OwnerProblems> {
  static const _few = 12;
  bool _all = false;

  String _time(int milliseconds) =>
      dateAt(context, milliseconds ~/ Duration.millisecondsPerSecond)!;

  Widget _problem(ServerProblem problem) => PhoneRow(
    problem.text,
    subtitle: [
      problem.device ?? context.words.diagnosticsServer,
      ?problem.reader,
      _time(problem.last),
      if (problem.count > 1) context.words.diagnosticsTimes(problem.count),
    ].join(' · '),
  );

  Widget _problems(List<ServerProblem> found) {
    final w = context.words;
    if (found.isEmpty) {
      return PhoneGroup([
        PhoneRow(w.diagnosticsNone),
      ], footer: w.diagnosticsNoneNote);
    }
    return PhoneGroup([
      for (final problem in _all ? found : found.take(_few)) _problem(problem),
      if (!_all && found.length > _few)
        SettingsItem(
          w.diagnosticsShowAll(found.length),
          action: SettingAction.perform,
          onTap: () => setState(() => _all = true),
        ),
    ], title: w.diagnosticsRecent);
  }

  Future<void> _save(OwnerSectionState page) => page.change(
    () async =>
        keepRecordsFile(await ApiCalls(widget.api).serverDiagnosticsFile()),
  );

  Future<void> _delete(OwnerSectionState page) async {
    final w = context.words;
    if (!await confirm(
      context,
      w.diagnosticsDeleteAllTitle,
      w.diagnosticsDeleteAllBody,
      w.diagnosticsDeleteAll,
      destructive: true,
    )) {
      return;
    }
    await page.change(() async {
      await ApiCalls(widget.api).deleteServerDiagnostics();
      await DeviceReports.of(widget.api)?.forget();
    });
  }

  Future<void> _choose(OwnerSectionState page, String? address) async {
    final w = context.words;
    final entered = await ownerForm(context, w.diagnosticsCollector, [
      OwnerField(
        'address',
        w.adminSpeechAddress,
        value: address ?? '',
        hint: w.diagnosticsCollectorHint,
      ),
      OwnerField(
        'key',
        w.diagnosticsCollectorKey,
        secret: true,
        optional: true,
        hint: w.diagnosticsCollectorKeyHint,
      ),
    ], detail: w.diagnosticsCollectorDetail);
    if (entered == null || !mounted) return;
    final key = entered['key'] ?? '';
    await page.change(() async {
      try {
        await ApiCalls(widget.api).setTelemetryCollector(
          body: TelemetryCollectorInput(
            address: entered['address']!,
            key: key.isEmpty ? null : key,
          ),
        );
      } on ApiFailure catch (failure) {
        final reason = switch (failure.code) {
          'collector_needs_https' => w.diagnosticsCollectorHttps,
          'collector_not_found' => w.diagnosticsCollectorMissing,
          'invalid_collector' => w.diagnosticsCollectorInvalid,
          _ => null,
        };
        if (reason == null) rethrow;
        if (mounted) toast(context, reason);
      }
    });
  }

  Widget _collector(OwnerSectionState page, TelemetryCollector? kept) {
    final w = context.words;
    return PhoneGroup([
      PhoneRow(
        w.diagnosticsCollector,
        value: kept == null ? w.diagnosticsOff : null,
        subtitle: switch (kept) {
          null => null,
          TelemetryCollector(:final problem?) => '${kept.address}\n$problem',
          TelemetryCollector(:final sentAt?) =>
            '${kept.address}\n${w.diagnosticsCollectorSent(_time(sentAt))}',
          _ => kept.address,
        },
        onTap: () => _choose(page, kept?.address),
      ),
      if (kept != null)
        SettingsItem(
          w.diagnosticsCollectorStop,
          action: SettingAction.destructive,
          onTap: () => page.send(Operation.removeTelemetryCollector),
        ),
    ]);
  }

  @override
  Widget build(BuildContext context) => OwnerSection(
    widget.api,
    Operation.serverDiagnostics,
    (context, data, p) {
      final w = context.words;
      final found = ServerDiagnostics.fromJson(data);
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (found.paused)
            PhoneGroup([
              PhoneRow(w.diagnosticsPaused, subtitle: w.diagnosticsPausedNote),
            ]),
          _problems(found.problems),
          if (found.developmentReaders.isNotEmpty)
            PhoneGroup([
              PhoneRow(
                w.diagnosticsOn,
                subtitle: found.developmentReaders.join(', '),
              ),
            ], footer: w.diagnosticsOnNote),
          PhoneGroup([
            SettingsItem(
              w.diagnosticsSaveFile,
              action: SettingAction.perform,
              onTap: () => _save(p),
            ),
            SettingsItem(
              w.diagnosticsDeleteAll,
              action: SettingAction.destructive,
              onTap: () => _delete(p),
            ),
          ], footer: w.diagnosticsKept),
          _collector(p, found.collector),
        ],
      );
    },
  );
}
