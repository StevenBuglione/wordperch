import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/setup.dart';
import '../../data/wordperch_accounts.dart';
import '../../domain/account_rules.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../phone_sign_in.dart';
import '../settings/phone_rows.dart';
import 'problem.dart';
import 'step_page.dart';

class AccountStep extends StatefulWidget {
  const AccountStep(
    this.session, {
    required this.done,
    required this.later,
    super.key,
  });
  final SetupSession session;
  final VoidCallback done, later;
  @override
  State<AccountStep> createState() => _AccountStepState();
}

class _AccountStepState extends State<AccountStep> {
  late final accounts = WordPerchAccounts(widget.session.api);
  final name = TextEditingController(), password = TextEditingController();
  String? problem, recovery;
  bool busy = false;

  @override
  void dispose() {
    name.dispose();
    password.dispose();
    super.dispose();
  }

  Future<void> submit() async {
    final w = context.words;
    final username = name.text.trim();
    final refusal = !validUsername(username)
        ? w.setupPhoneNameRule
        : !longEnoughPassword(password.text)
        ? w.setupPhonePasswordShort
        : null;
    if (busy || refusal != null) {
      return setState(() => problem = refusal ?? problem);
    }
    FocusScope.of(context).unfocus();
    setState(() {
      busy = true;
      problem = null;
    });
    try {
      final invitation = await accounts.invite(username);
      final code = await accounts.enroll(username, password.text, invitation);
      if (!mounted) return;
      TextInput.finishAutofillContext();
      password.clear();
      setState(() => recovery = code);
    } on Object catch (error) {
      if (mounted) {
        setState(() => problem = setupProblem(context.words, error));
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> copy(String value) async {
    try {
      await Clipboard.setData(ClipboardData(text: value));
      if (mounted) toast(context, context.words.setupCopied);
    } on Object catch (_) {
      if (mounted) toast(context, context.words.clientCouldnTCopyTheCode);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    if (recovery case final code?) {
      final username = name.text.trim();
      return SetupStepPage(
        title: w.setupPhoneSaveCode,
        about: w.setupPhoneSaveCodeAbout,
        primary: w.setupPhoneSavedCode,
        onPrimary: widget.done,
        children: [
          PhoneGroup([
            PhoneRow(w.settingsUsername, value: username),
            PhoneRow(
              code,
              subtitle: w.setupRecoveryCode,
              disclosure: false,
              onTap: () => copy('$username\n$code'),
              trailing: WpGlyph(
                Icons.content_copy,
                size: 21,
                color: Tones.of(context).accent,
              ),
            ),
          ]),
        ],
      );
    }
    return SetupStepPage(
      title: w.setupPhoneAccount,
      about: w.setupPhoneAccountAbout,
      busy: busy,
      problem: problem,
      primary: w.setupContinue,
      onPrimary: name.text.trim().isEmpty || password.text.isEmpty
          ? null
          : submit,
      secondary: w.setupPhoneLater,
      onSecondary: widget.later,
      children: [
        AutofillGroup(
          onDisposeAction: AutofillContextAction.cancel,
          child: PhoneGroup([
            TextField(
              controller: name,
              enabled: !busy,
              autocorrect: false,
              autofillHints: const [AutofillHints.newUsername],
              textInputAction: TextInputAction.next,
              decoration: phoneCredential(context, w.settingsUsername),
              onChanged: (_) => setState(() => problem = null),
            ),
            TextField(
              controller: password,
              enabled: !busy,
              obscureText: true,
              autocorrect: false,
              enableSuggestions: false,
              autofillHints: const [AutofillHints.newPassword],
              textInputAction: TextInputAction.go,
              decoration: phoneCredential(context, w.settingsPassword),
              onChanged: (_) => setState(() => problem = null),
              onSubmitted: (_) => submit(),
            ),
          ], footer: w.setupPhonePasswordRule),
        ),
      ],
    );
  }
}
