import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart';
import '../../domain/problem_text.dart';
import '../devices/words.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'common.dart';

String problemTime(BuildContext context, int milliseconds) =>
    dateAt(context, milliseconds ~/ Duration.millisecondsPerSecond)!;

class ProblemPage extends StatefulWidget {
  const ProblemPage(this.api, this.listed, {super.key});
  final Api api;
  final ServerProblem listed;

  @override
  State<ProblemPage> createState() => _ProblemPageState();
}

class _ProblemPageState extends State<ProblemPage> {
  ServerProblemDetail? _found;
  Retold? _failureSaid;
  String? get _failure => _failureSaid?.call(shownWords);

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  Future<void> _look() async {
    if (_failure != null) setState(() => _failureSaid = null);
    try {
      final found = await ApiCalls(
        widget.api,
      ).serverProblem(problem: '${widget.listed.id}');
      if (mounted) setState(() => _found = found);
    } on Object catch (error) {
      if (!mounted) return;
      final gone = error is ApiFailure && error.code == 'problem_not_found';
      setState(
        () =>
            _failureSaid = (w) =>
                gone ? w.diagnosticsProblemGone : humanError(error),
      );
    }
  }

  Future<void> _copy(ServerProblemDetail found) async {
    await Clipboard.setData(ClipboardData(text: problemText(found)));
    if (mounted) toast(context, context.words.composerCopied);
  }

  String _often(int count) => count == 1
      ? context.words.diagnosticsOnce
      : context.words.diagnosticsTimes(count);

  Widget _facts(ServerProblem problem) {
    final w = context.words;
    return PhoneGroup([
      PhoneRow(w.diagnosticsLast, value: problemTime(context, problem.last)),
      if (problem.count > 1)
        PhoneRow(
          w.diagnosticsFirst,
          value: problemTime(context, problem.first),
        ),
      PhoneRow(w.diagnosticsHowOften, value: _often(problem.count)),
      PhoneRow(
        w.diagnosticsWhere,
        value: deviceSaid(w, problem.device) ?? w.diagnosticsServer,
      ),
      if (problem.reader case final reader?)
        PhoneRow(w.diagnosticsWhose, value: reader),
    ]);
  }

  List<Widget> _detail(ServerProblemDetail found) {
    final w = context.words;
    return [
      PhoneGroup([
        SettingsItem(
          w.composerCopyAnswer,
          action: SettingAction.perform,
          onTap: () => _copy(found),
        ),
      ], footer: w.diagnosticsCopyNote),
      PhoneGroup([
        if (found.appVersion case final version?)
          PhoneRow(w.diagnosticsAppVersion, value: version),
        PhoneRow(w.diagnosticsServerVersion, value: found.serverVersion),
        if (found.model case final model?)
          PhoneRow(w.diagnosticsModel, value: model),
        if (found.system case final system?)
          PhoneRow(w.diagnosticsSystem, value: system),
      ], title: w.diagnosticsVersions),
      PhoneGroup([
        for (final code in found.codes)
          _Code(
            code.code,
            note: found.codes.length > 1 ? _often(code.count) : null,
          ),
        if (found.places.isNotEmpty) _Code(found.places.join('\n')),
      ], title: w.diagnosticsCodes),
      if (found.before.isNotEmpty)
        PhoneGroup(
          [
            for (final step in found.before)
              PhoneRow(
                step.text,
                subtitle: '${problemTime(context, step.at)}\n${step.code}',
              ),
          ],
          title: w.diagnosticsBefore,
          footer: w.diagnosticsBeforeNote,
        ),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final problem = _found?.problem ?? widget.listed;
    return PhoneSettingsPage(context.words.diagnosticsProblem, [
      Padding(
        padding: const EdgeInsets.fromLTRB(20, 0, 20, 18),
        child: Semantics(
          header: true,
          child: text(problem.text, 23, bold: true, phone: PhoneText.heading),
        ),
      ),
      _facts(problem),
      ...switch ((_found, _failure)) {
        (final found?, _) => _detail(found),
        (_, final failure?) => [Notice(failure, retry: _look)],
        _ => [const Center(child: CircularProgressIndicator.adaptive())],
      },
    ]);
  }
}

class _Code extends StatelessWidget {
  const _Code(this.code, {this.note});
  final String code;
  final String? note;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(20, 12, 20, 12),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(code, PhoneType.heading, tracking: -.1, height: 1.4),
        if (note case final note?)
          text(note, PhoneType.detail, color: muted, tracking: -.1),
      ],
    ),
  );
}
