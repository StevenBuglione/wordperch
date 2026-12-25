import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/setup.dart';
import '../../data/setup_steps.dart';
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
  late final work = FirstAccount(widget.session.api);
  final name = TextEditingController(), password = TextEditingController();
  bool saved = false;

  @override
  void dispose() {
    work.dispose();
    name.dispose();
    password.dispose();
    super.dispose();
  }

  Future<void> submit() async {
    if (work.busy || work.proven) return;
    final username = name.text.trim();
    if (work.refuses(username, password.text) == null) {
      FocusScope.of(context).unfocus();
    }
    if (!await work.create(username, password.text)) return;
    await WidgetsBinding.instance.endOfFrame;
    if (mounted) setState(() => saved = true);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: work,
    builder: (context, _) => _step(context),
  );

  Widget _step(BuildContext context) {
    final w = context.words;
    final busy = work.busy || work.proven;
    if (work.recovery case final code? when saved) {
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
      problem: switch (work.failure) {
        final failure? => setupProblem(w, failure),
        null => null,
      },
      primary: w.setupContinue,
      onPrimary: name.text.trim().isEmpty || password.text.isEmpty
          ? null
          : submit,
      secondary: w.setupPhoneLater,
      onSecondary: widget.later,
      children: [
        LoginFields(
          proven: work.proven,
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
                onChanged: (_) => setState(work.forget),
              ),
            ),
            PasswordField(
              password,
              label: w.settingsPassword,
              enabled: !busy,
              onChanged: (_) => setState(work.forget),
              onSubmitted: () => unawaited(submit()),
            ),
          ], footer: w.setupPhonePasswordRule),
        ),
      ],
    );
  }
}
