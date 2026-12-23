import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/access.dart' show serverCode;
import '../../data/setup.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import '../settings/form_sheet.dart';
import '../settings/phone_rows.dart';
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
  String? problem;

  @override
  void dispose() {
    code.dispose();
    focus.dispose();
    super.dispose();
  }

  Future<void> paste() async {
    try {
      final data = await Clipboard.getData(Clipboard.kTextPlain);
      if (!mounted) return;
      final entry = data?.text?.trim() ?? '';
      if (entry.isEmpty) return focus.requestFocus();
      setState(() {
        code.text = serverCode(entry) ?? entry;
        problem = null;
      });
    } on Object catch (_) {
      if (mounted) focus.requestFocus();
    }
  }

  Future<void> submit() async {
    final entry = serverCode(code.text);
    if (entry == null) {
      setState(() => problem = context.words.ownerCodeShape);
      return;
    }
    focus.unfocus();
    setState(() => problem = null);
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
          title: w.setupSetupCode,
          footer: session.needsOwner
              ? w.setupPhoneOwnerAgainWhere
              : w.setupPhoneOwnerWhere,
        ),
      ],
    );
  }

  Widget _field(BuildContext context) => Padding(
    padding: const EdgeInsetsDirectional.fromSTEB(20, 2, 18, 2),
    child: Row(
      children: [
        Expanded(
          child: TextField(
            controller: code,
            focusNode: focus,
            enabled: !widget.session.busy,
            minLines: 1,
            maxLines: 3,
            autocorrect: false,
            enableSuggestions: false,
            enableIMEPersonalizedLearning: false,
            smartDashesType: SmartDashesType.disabled,
            smartQuotesType: SmartQuotesType.disabled,
            keyboardType: TextInputType.visiblePassword,
            textInputAction: TextInputAction.go,
            autofillHints: null,
            style: type(17, color: Tones.of(context).ink),
            decoration: preferenceInput(
              context,
              context.words.setupPhoneCodeHint,
            ),
            onChanged: (_) => setState(() => problem = null),
            onSubmitted: (_) => submit(),
          ),
        ),
        if (code.text.isEmpty)
          TextButton(
            onPressed: widget.session.busy ? null : paste,
            child: Text(MaterialLocalizations.of(context).pasteButtonLabel),
          ),
      ],
    ),
  );
}
