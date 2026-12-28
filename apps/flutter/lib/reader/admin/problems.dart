import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart' hide DeviceReports;
import '../../data/diagnostics/records_file.dart';
import '../../data/diagnostics/reports.dart';
import '../devices/words.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/pane.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'open_troubles.dart';
import 'problem_page.dart';

class OwnerProblems extends StatefulWidget {
  const OwnerProblems(this.api, {super.key});
  final Api api;

  @override
  State<OwnerProblems> createState() => _OwnerProblemsState();
}

class _OwnerProblemsState extends State<OwnerProblems> {
  static const _few = 12;
  bool _all = false;

  Widget _problem(ServerProblem problem) => PhoneRow(
    problem.text,
    subtitle: [
      deviceSaid(context.words, problem.device) ??
          context.words.diagnosticsServer,
      ?problem.reader,
      problemTime(context, problem.last),
      if (problem.count > 1) context.words.diagnosticsTimes(problem.count),
    ].join(' · '),
    onTap: () =>
        openPreference<void>(context, ProblemPage(widget.api, problem)),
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
    if (!await confirm(
      context,
      (w) => w.diagnosticsDeleteAllTitle,
      (w) => w.diagnosticsDeleteAllBody,
      (w) => w.diagnosticsDeleteAll,
      destructive: true,
    )) {
      return;
    }
    await page.change(() async {
      await ApiCalls(widget.api).deleteServerDiagnostics();
      await DeviceReports.of(widget.api)?.forget();
    });
  }

  @override
  Widget build(BuildContext context) =>
      OwnerSection(widget.api, Operation.serverDiagnostics, (context, data, p) {
        final w = context.words;
        final found = ServerDiagnostics.fromJson(data);
        final open = [
          if (displayOf(context).mobile) OpenTroubles(widget.api),
          if (found.paused)
            PhoneGroup([
              PhoneRow(w.diagnosticsPaused, subtitle: w.diagnosticsPausedNote),
            ]),
        ];
        final recent = _problems(found.problems);
        final kept = [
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
        ];
        return PaneFlow(
          [...open, recent, ...kept],
          head: const [],
          first: [recent],
          second: [...open, ...kept],
        );
      });
}
