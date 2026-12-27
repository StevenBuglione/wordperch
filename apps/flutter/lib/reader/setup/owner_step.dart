import 'package:material_ui/material_ui.dart';

import '../../data/access.dart' show serverCode;
import '../../data/setup.dart';
import '../../domain/code_commands.dart';
import '../i18n/language.dart';
import '../perch/look.dart';
import '../settings/form_sheet.dart';
import '../settings/phone_rows.dart';
import 'code_field.dart';
import 'problem.dart';
import 'step_page.dart';

class OwnerStep extends StatefulWidget {
  const OwnerStep(
    this.session, {
    required this.entered,
    required this.back,
    this.code,
    super.key,
  });
  final SetupSession session;
  final VoidCallback entered, back;
  final String? code;
  @override
  State<OwnerStep> createState() => _OwnerStepState();
}

class _OwnerStepState extends State<OwnerStep> {
  late final code = TextEditingController(text: widget.code);
  final focus = FocusNode();
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);

  @override
  void dispose() {
    code.dispose();
    focus.dispose();
    super.dispose();
  }

  Future<void> submit() async {
    final entry = serverCode(code.text);
    if (entry == null) {
      setState(() => problemSaid = (w) => w.ownerCodeShape);
      return;
    }
    focus.unfocus();
    setState(() => problemSaid = null);
    await widget.session.enterOwner(entry);
    if (!mounted) return;
    if (widget.session.failure == null) {
      code.clear();
      widget.entered();
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final session = widget.session;
    final failure = session.failure;
    final commands = codeCommands(
      session.codeCommand,
      recover: session.needsOwner,
    );
    return SetupStepPage(
      title: w.setupBecomeOwner,
      about: session.needsOwner
          ? w.setupPhoneOwnerAgain
          : w.setupPhoneOwnerAbout,
      back: widget.back,
      busy: session.busy,
      problem: problem ?? (failure == null ? null : setupProblem(w, failure)),
      primary: w.setupContinue,
      onPrimary: code.text.trim().isEmpty ? null : submit,
      children: [
        PhoneGroup(
          [_field(context)],
          title: PerchLook.on(context) ? null : w.setupSetupCode,
          footer: [
            if (!session.needsOwner) w.setupPhoneOwnerWhere,
            commands.length == 1
                ? w.setupPhoneOwnerRun
                : w.setupPhoneOwnerRunOne,
            for (final (_, command) in commands) command,
          ].join('\n'),
        ),
      ],
    );
  }

  Widget _field(BuildContext context) {
    final w = context.words;
    final field = CodeField(
      code,
      label: w.setupSetupCode,
      focusNode: focus,
      enabled: !widget.session.busy,
      action: TextInputAction.go,
      decoration: PerchLook.on(context)
          ? null
          : preferenceInput(context, w.setupPhoneCodeHint),
      read: serverCode,
      changed: () => setState(() => problemSaid = null),
      submit: submit,
    );
    return PerchLook.on(context)
        ? field
        : Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(20, 2, 10, 2),
            child: field,
          );
  }
}
