import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart';
import '../i18n/language.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'problem_page.dart' show problemTime;

class RecordsCollector extends StatefulWidget {
  const RecordsCollector(this.api, {super.key});
  final Api api;

  @override
  State<RecordsCollector> createState() => _RecordsCollectorState();
}

class _RecordsCollectorState extends State<RecordsCollector> {
  late final _calls = ApiCalls(widget.api);
  ServerDiagnostics? _found;
  bool _busy = false;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  Future<void> _look() async {
    try {
      final found = await _calls.serverDiagnostics();
      if (mounted) setState(() => _found = found);
    } on Object catch (_) {}
  }

  Future<void> _work(Future<ServerDiagnostics> Function() work) async {
    setState(() => _busy = true);
    try {
      final found = await work();
      if (mounted) setState(() => _found = found);
    } on Object catch (error) {
      if (mounted) toast(context, _reason(error) ?? humanError(error));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  String? _reason(Object error) {
    final w = context.words;
    return switch (error) {
      ApiFailure(code: 'collector_needs_https') => w.diagnosticsCollectorHttps,
      ApiFailure(code: 'collector_not_found') => w.diagnosticsCollectorMissing,
      ApiFailure(code: 'invalid_collector') => w.diagnosticsCollectorInvalid,
      _ => null,
    };
  }

  Future<void> _choose(String? address) async {
    final entered = await ownerForm(context, (w) => w.diagnosticsCollector, [
      OwnerField(
        'address',
        (w) => w.adminSpeechAddress,
        value: address ?? '',
        hint: (w) => w.diagnosticsCollectorHint,
      ),
      OwnerField(
        'key',
        (w) => w.diagnosticsCollectorKey,
        secret: true,
        optional: true,
        hint: (w) => w.diagnosticsCollectorKeyHint,
      ),
    ], detail: (w) => w.diagnosticsCollectorOffer);
    if (entered == null || !mounted) return;
    final key = entered['key'] ?? '';
    await _work(
      () => _calls.setTelemetryCollector(
        body: TelemetryCollectorInput(
          address: entered['address']!,
          key: key.isEmpty ? null : key,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final found = _found;
    if (found == null) return const SizedBox.shrink();
    final w = context.words;
    final kept = found.collector;
    return PhoneGroup(
      [
        PhoneRow(
          w.diagnosticsCollector,
          value: kept == null ? w.diagnosticsOff : null,
          subtitle: switch (kept) {
            null => null,
            TelemetryCollector(:final problem?) => '${kept.address}\n$problem',
            TelemetryCollector(:final sentAt?) =>
              '${kept.address}\n'
                  '${w.diagnosticsCollectorSent(problemTime(context, sentAt))}',
            _ => kept.address,
          },
          onTap: _busy ? null : () => _choose(kept?.address),
        ),
        if (kept != null)
          SettingsItem(
            w.diagnosticsCollectorStop,
            action: SettingAction.destructive,
            onTap: _busy ? null : () => _work(_calls.removeTelemetryCollector),
          ),
      ],
      footer: kept == null
          ? w.diagnosticsCollectorOffer
          : w.diagnosticsCollectorDetail,
    );
  }
}
