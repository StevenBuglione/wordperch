import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/api.dart';
import '../data/wordperch_accounts.dart';
import '../domain/account_rules.dart';
import '../kit.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'password_field.dart';
import 'phone_sign_in.dart';
import 'session_host.dart';
import 'settings/heading.dart';
import 'settings/phone_rows.dart';
import 'settings/route.dart';
import 'setup/recovery_receipt.dart';

enum EnrollmentKind { owner, invitation, upgrade, code, recover }

Future<void> openEnrollment(
  BuildContext context,
  Access access,
  EnrollmentKind kind, {
  String? invitation,
}) => showPage<void>(
  context,
  AccountEnrollment(access, kind, invitation: invitation),
  allowSnapshotting: false,
);

class AccountEnrollment extends StatefulWidget {
  const AccountEnrollment(this.access, this.kind, {this.invitation, super.key});
  final String? invitation;
  final Access access;
  final EnrollmentKind kind;

  @override
  State<AccountEnrollment> createState() => _AccountEnrollmentState();
}

class _AccountEnrollmentState extends State<AccountEnrollment> {
  final name = TextEditingController();
  final password = TextEditingController();
  late final code = TextEditingController(text: widget.invitation);
  String? problem, savedCode;
  bool busy = false;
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

  Future<void> submit() async {
    if (busy || savedCode != null) return;
    FocusScope.of(context).unfocus();
    final username = name.text.trim();
    final secret = password.text;
    if (!validUsername(username)) {
      setState(
        () => problem =
            'Use 3–64 letters, numbers, periods, underscores or hyphens for your username.',
      );
      return;
    }
    if (!longEnoughPassword(secret)) {
      setState(
        () => problem = 'Use a longer password with at least 15 characters.',
      );
      return;
    }
    if (!owner && code.text.trim().isEmpty) {
      setState(
        () => problem = recovering
            ? 'Enter your recovery code.'
            : 'Enter the code from your invitation.',
      );
      return;
    }
    setState(() {
      busy = true;
      problem = null;
    });
    try {
      final accounts = WordPerchAccounts(widget.access.api);
      final proof = owner ? await accounts.invite(username) : code.text;
      if (!mounted) return;
      final replacement = recovering
          ? await accounts.recover(username, secret, proof)
          : await accounts.enroll(username, secret, proof);
      if (!mounted) return;
      TextInput.finishAutofillContext();
      code.clear();
      setState(() => savedCode = replacement);
    } on Object catch (error) {
      if (mounted) {
        setState(
          () => problem = switch (error) {
            ApiFailure(code: 'invalid_account_password') =>
              'Choose a different password of at least 15 characters.',
            ApiFailure(code: 'account_exists') =>
              'This reader already has an account or that username is taken.',
            ApiFailure(status: 429) =>
              'Too many attempts. Wait a minute and try again.',
            ApiFailure(status: 400 || 401 || 403 || 409 || 422) =>
              recovering
                  ? 'Check your username and recovery code.'
                  : 'Check your username and invitation. The code may have expired.',
            _ => humanError(error),
          },
        );
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final title = switch (widget.kind) {
      EnrollmentKind.owner => 'Create your account',
      EnrollmentKind.invitation => 'Accept invitation',
      EnrollmentKind.upgrade => 'Add WordPerch sign-in',
      EnrollmentKind.code => context.words.returnTitle,
      EnrollmentKind.recover => 'Reset password',
    };
    final message = switch (widget.kind) {
      EnrollmentKind.owner =>
        'Your reading account is separate from server administration. You can add books later.',
      EnrollmentKind.invitation =>
        'Use the username and invitation code the server owner shared with you.',
      EnrollmentKind.upgrade =>
        'Enter the invitation for this reader. You’ll keep your books, notes and reading progress.',
      EnrollmentKind.code => context.words.returnAbout,
      EnrollmentKind.recover =>
        'Use the code you saved. This signs you out everywhere, disconnects your TVs and removes any passkeys.',
    };
    if (savedCode case final receipt?) {
      return PopScope(
        canPop: false,
        child: RecoveryReceipt(
          name.text.trim(),
          password.text,
          receipt,
          saved: () => SessionHost.finish(context),
        ),
      );
    }
    return PopScope(
      canPop: !busy,
      child: _EnrollmentFrame(
        back: !busy,
        (context) => SingleChildScrollView(
          keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
          padding: flowInsets(context, const EdgeInsets.all(24)),
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 442),
              child: AutofillGroup(
                onDisposeAction: AutofillContextAction.cancel,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Semantics(
                      header: true,
                      child: text(title, 30, bold: true, tracking: -.7),
                    ),
                    gap(12),
                    Text(message),
                    gap(20),
                    PhoneGroup([
                      TextField(
                        controller: name,
                        enabled: !busy,
                        autocorrect: false,
                        autofillHints: const [AutofillHints.username],
                        textInputAction: TextInputAction.next,
                        decoration: phoneCredential(
                          context,
                          context.words.settingsUsername,
                        ),
                      ),
                      if (!owner)
                        TextField(
                          controller: code,
                          enabled: !busy,
                          obscureText: true,
                          autocorrect: false,
                          enableSuggestions: false,
                          autofillHints: null,
                          textInputAction: TextInputAction.next,
                          decoration: phoneCredential(
                            context,
                            switch (widget.kind) {
                              EnrollmentKind.recover => 'Recovery code',
                              EnrollmentKind.code => context.words.returnCode,
                              _ => 'Invitation code',
                            },
                          ),
                        ),
                      PasswordField(
                        password,
                        label: context.words.newPassword,
                        enabled: !busy,
                        onSubmitted: () => unawaited(submit()),
                      ),
                    ]),
                    gap(10),
                    text(
                      'Use at least 15 characters. Choose a unique password.',
                      15,
                      color: tone.secondary,
                    ),
                    if (problem case final error?) ...[
                      gap(8),
                      Semantics(
                        liveRegion: true,
                        child: text(error, 16, color: tone.notice),
                      ),
                    ],
                    gap(20),
                    PhoneSignInButton(busy: busy, label: title, submit: submit),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _EnrollmentFrame extends StatelessWidget {
  const _EnrollmentFrame(this.content, {required this.back});
  final WidgetBuilder content;
  final bool back;

  @override
  Widget build(BuildContext context) => displayOf(context).mobile
      ? Scaffold(
          backgroundColor: preferenceBackground(context),
          body: UnderHeading(
            SettingsHeading(
              '',
              leading: back ? null : const SizedBox(width: 44),
            ),
            Builder(builder: content),
          ),
        )
      : Scaffold(
          appBar: AppBar(automaticallyImplyLeading: back),
          body: SafeArea(child: Builder(builder: content)),
        );
}
