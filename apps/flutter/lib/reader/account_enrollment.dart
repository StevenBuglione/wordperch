import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/api.dart';
import '../data/wordperch_accounts.dart';
import '../domain/account_rules.dart';
import '../ui/typography.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'password_field.dart';
import 'perch/look.dart';
import 'phone_sign_in.dart';
import 'session_host.dart';
import 'settings/phone_rows.dart';
import 'setup/code_field.dart';
import 'setup/problem.dart';
import 'setup/recovery_receipt.dart';
import 'setup/step_page.dart';

enum EnrollmentKind { owner, invitation, code, recover }

Future<void> openEnrollment(
  BuildContext context,
  Access access,
  EnrollmentKind kind, {
  String? invitation,
  VoidCallback? made,
}) => showPage<void>(
  context,
  AccountEnrollment(access, kind, invitation: invitation, made: made),
  allowSnapshotting: false,
);

class AccountEnrollment extends StatefulWidget {
  const AccountEnrollment(
    this.access,
    this.kind, {
    this.invitation,
    this.made,
    super.key,
  });
  final String? invitation;
  final VoidCallback? made;
  final Access access;
  final EnrollmentKind kind;

  @override
  State<AccountEnrollment> createState() => _AccountEnrollmentState();
}

class _AccountEnrollmentState extends State<AccountEnrollment> {
  final name = TextEditingController(), password = TextEditingController();
  late final code = TextEditingController(text: widget.invitation);
  late final accounts = WordPerchAccounts(widget.access.api);
  String? recovery;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);
  bool busy = false, proven = false;
  bool get recovering => widget.kind == EnrollmentKind.recover;
  bool get owner => widget.kind == EnrollmentKind.owner;

  @override
  void dispose() {
    for (final field in [name, password, code]) {
      field.clear();
      field.dispose();
    }
    super.dispose();
  }

  Retold? _refusal() => !validUsername(name.text.trim())
      ? (w) => w.setupPhoneNameRule
      : !owner && code.text.trim().isEmpty
      ? (w) => recovering ? w.resetCodeMissing : w.joinCodeMissing
      : !longEnoughPassword(password.text)
      ? (w) => w.setupPhonePasswordShort
      : null;

  Future<void> submit() async {
    if (busy || recovery != null) return;
    if (_refusal() case final refusal?) {
      return setState(() => problemSaid = refusal);
    }
    FocusScope.of(context).unfocus();
    setState(() {
      busy = true;
      problemSaid = null;
    });
    final username = name.text.trim();
    try {
      final proof = owner ? await accounts.invite(username) : code.text;
      final made = recovering
          ? await accounts.recover(username, password.text, proof)
          : await accounts.enroll(username, password.text, proof);
      if (!mounted) return;
      setState(() => proven = true);
      await WidgetsBinding.instance.endOfFrame;
      if (!mounted) return;
      code.clear();
      setState(() => recovery = made);
    } on Object catch (error) {
      if (mounted) setState(() => problemSaid = (w) => _problem(w, error));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  String _problem(ReaderStrings w, Object error) => switch (error) {
    ApiFailure(code: 'invalid_account_password' || 'account_exists') =>
      setupProblem(w, error),
    ApiFailure(status: 400 || 401 || 403 || 409 || 422) =>
      recovering ? w.resetRefused : w.joinRefused,
    _ => humanError(error),
  };

  void _leave(BuildContext context) {
    final made = widget.made;
    if (made == null) return SessionHost.finish(context);
    Navigator.pop(context);
    made();
  }

  @override
  Widget build(BuildContext context) => PerchLook(child: _guarded(context));

  Widget _guarded(BuildContext context) => PopScope(
    canPop: !busy && recovery == null,
    onPopInvokedWithResult: (left, _) {
      if (!left && recovery != null) {
        toast(context, context.words.finishAccountSaveFirst);
      }
    },
    child: switch (recovery) {
      final made? => RecoveryReceipt(
        name.text.trim(),
        password.text,
        made,
        saved: () => _leave(context),
      ),
      null => Builder(builder: _form),
    },
  );

  Widget _form(BuildContext context) {
    final w = context.words;
    final (title, about) = switch (widget.kind) {
      EnrollmentKind.owner => (w.ownAccountTitle, w.ownAccountAbout),
      EnrollmentKind.invitation => (w.joinTitle, w.joinAbout),
      EnrollmentKind.code => (w.returnTitle, w.returnAbout),
      EnrollmentKind.recover => (w.resetTitle, w.resetAbout),
    };
    final proof = switch (widget.kind) {
      EnrollmentKind.recover => w.setupRecoveryCode,
      EnrollmentKind.code => w.returnCode,
      _ => w.joinCode,
    };
    final ready =
        name.text.trim().isNotEmpty &&
        password.text.isNotEmpty &&
        (owner || code.text.trim().isNotEmpty);
    void typed(String _) => setState(() => problemSaid = null);
    return SetupStepPage(
      title: title,
      about: about,
      back: () => Navigator.maybePop(context),
      busy: busy,
      problem: problem,
      primary: w.setupContinue,
      onPrimary: ready ? () => unawaited(submit()) : null,
      children: [
        if (!owner)
          PhoneGroup([
            CodeField(
              code,
              label: proof,
              enabled: !busy,
              changed: () => typed(''),
            ),
          ]),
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
                onChanged: typed,
              ),
            ),
            PasswordField(
              password,
              label: w.newPassword,
              enabled: !busy,
              onChanged: typed,
              onSubmitted: () => unawaited(submit()),
            ),
          ], footer: w.setupPhonePasswordRule),
        ),
        if (widget.kind == EnrollmentKind.invitation &&
            !kIsWeb &&
            !(PerchLook.on(context) &&
                MediaQuery.viewInsetsOf(context).bottom > 0))
          Padding(
            padding: EdgeInsets.only(
              top: PerchLook.on(context) ? 0 : 16,
              bottom: PerchLook.on(context) ? 14 : 0,
            ),
            child: Text(
              serverPlace(widget.access.api.server),
              textAlign: TextAlign.center,
              style: type(13, color: PerchLook.quiet(context)),
            ),
          ),
      ],
    );
  }
}
