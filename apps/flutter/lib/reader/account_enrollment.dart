import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/api.dart';
import '../data/wordperch_accounts.dart';
import '../domain/account_rules.dart';
import '../kit.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'phone_sign_in.dart';
import 'session_host.dart';
import 'settings/heading.dart';
import 'settings/phone_rows.dart';
import 'settings/route.dart';

enum EnrollmentKind { owner, invitation, upgrade, recover }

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
      password.clear();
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
      EnrollmentKind.recover => 'Reset password',
    };
    final message = switch (widget.kind) {
      EnrollmentKind.owner =>
        'Your reading account is separate from server administration. You can add books later.',
      EnrollmentKind.invitation =>
        'Use the username and invitation code the server owner shared with you.',
      EnrollmentKind.upgrade =>
        'Enter the invitation for this reader. You’ll keep your books, notes and reading progress.',
      EnrollmentKind.recover =>
        'Use the code you saved. This will sign you out on all devices and disconnect paired displays.',
    };
    final receipt = savedCode;
    return PopScope(
      canPop: !busy && receipt == null,
      child: _EnrollmentFrame(
        back: !busy && receipt == null,
        (context) => SingleChildScrollView(
          keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
          padding: flowInsets(
            context,
            EdgeInsets.all(onPhone(context, UiEdge.page, 24)),
          ),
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
                      child: text(
                        receipt == null ? title : 'Save your recovery code',
                        30,
                        bold: true,
                        tracking: -.7,
                        phone: PhoneText.title,
                      ),
                    ),
                    gap(12),
                    if (receipt != null) ...[
                      const Text(
                        'Save this code with your username in a password manager. It works once and won’t be shown again.',
                      ),
                      gap(22),
                      SelectableText(
                        name.text.trim(),
                        style: type(17, weight: FontWeight.w600),
                      ),
                      gap(10),
                      SelectableText(receipt, style: type(17)),
                      gap(32),
                      PhoneSignInButton(
                        busy: false,
                        label: 'I’ve saved my code',
                        submit: () => SessionHost.finish(context),
                      ),
                    ] else ...[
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
                              recovering ? 'Recovery code' : 'Invitation code',
                            ),
                          ),
                        TextField(
                          controller: password,
                          enabled: !busy,
                          autocorrect: false,
                          enableSuggestions: false,
                          obscureText: true,
                          autofillHints: const [AutofillHints.newPassword],
                          onSubmitted: (_) => submit(),
                          decoration: phoneCredential(
                            context,
                            'New WordPerch password',
                          ),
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
                          child: text(
                            error,
                            16,
                            color: tone.notice,
                            phone: PhoneText.body,
                          ),
                        ),
                      ],
                      gap(20),
                      PhoneSignInButton(
                        busy: busy,
                        label: title,
                        submit: submit,
                      ),
                    ],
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
