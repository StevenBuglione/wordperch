import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/setup.dart';
import '../../data/wordperch_accounts.dart';
import '../../domain/account_rules.dart';
import '../i18n/language.dart';
import '../password_field.dart';
import '../perch/look.dart';
import '../phone_sign_in.dart';
import '../settings/phone_rows.dart';
import 'problem.dart';
import 'recovery_receipt.dart';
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
  bool busy = false, proven = false;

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
      setState(() => proven = true);
      await WidgetsBinding.instance.endOfFrame;
      if (!mounted) return;
      setState(() => recovery = code);
    } on Object catch (error) {
      if (mounted) {
        setState(() => problem = setupProblem(context.words, error));
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    if (recovery case final code?) {
      return RecoveryReceipt(
        name.text.trim(),
        password.text,
        code,
        saved: widget.done,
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
        LoginFields(
          proven: proven,
          child: PhoneGroup([
            FieldName(
              w.settingsUsername,
              TextField(
                controller: name,
                enabled: !busy,
                autocorrect: false,
                autofillHints: const [AutofillHints.username],
                textInputAction: TextInputAction.next,
                decoration: phoneCredential(context, w.settingsUsername),
                onChanged: (_) => setState(() => problem = null),
              ),
            ),
            PasswordField(
              password,
              label: w.settingsPassword,
              enabled: !busy,
              onChanged: (_) => setState(() => problem = null),
              onSubmitted: () => unawaited(submit()),
            ),
          ], footer: w.setupPhonePasswordRule),
        ),
      ],
    );
  }
}
