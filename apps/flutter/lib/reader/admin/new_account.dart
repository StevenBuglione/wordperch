import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/admin_door.dart';
import '../../data/api.dart' show ApiFailure;
import '../../domain/account_rules.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../phone_sign_in.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import '../setup/problem.dart';
import '../setup/step_page.dart';

enum NewAccountResult { made, later, newCode }

Future<NewAccountResult> openNewAccount(
  BuildContext context,
  AdminDoor door,
  String name, {
  bool afterCode = false,
}) async {
  final result = await Navigator.of(context).push<NewAccountResult>(
    SettingsDetail<NewAccountResult>(
      title: context.words.finishAccountTitle,
      sheet: staysInSettingsSheet(context),
      reduced: MediaQuery.disableAnimationsOf(context),
      builder: (_) => NewAccountPage(door, name, afterCode: afterCode),
    ),
  );
  return result ?? NewAccountResult.later;
}

class NewAccountPage extends StatefulWidget {
  const NewAccountPage(
    this.door,
    this.name, {
    this.afterCode = false,
    super.key,
  });
  final AdminDoor door;
  final String name;
  final bool afterCode;

  @override
  State<NewAccountPage> createState() => _NewAccountPageState();
}

class _NewAccountPageState extends State<NewAccountPage> {
  late final name = TextEditingController(text: suggestedUsername(widget.name));
  final password = TextEditingController();
  String? problem, recovery;
  bool busy = false, ended = false;

  @override
  void dispose() {
    name.dispose();
    password.dispose();
    super.dispose();
  }

  void leave(NewAccountResult result) => Navigator.pop(context, result);

  Future<void> submit() async {
    final w = context.words;
    final username = name.text.trim();
    final refusal = !validUsername(username)
        ? w.setupPhoneNameRule
        : !longEnoughPassword(password.text)
        ? w.setupPhonePasswordShort
        : null;
    if (busy || ended) return;
    if (refusal != null) return setState(() => problem = refusal);
    FocusScope.of(context).unfocus();
    setState(() {
      busy = true;
      problem = null;
    });
    String? code, failure;
    var already = false;
    try {
      code = await widget.door.createAccount(
        username,
        password.text,
        afterCode: widget.afterCode,
      );
    } on ApiFailure catch (error) {
      if (const {
        'admin_not_appointed',
        'admin_code_needed',
        'owner_required',
      }.contains(error.code)) {
        already = await _already();
        ended = !already;
        failure = widget.afterCode ? w.newAdminLate : w.finishAccountEnded;
      } else {
        failure = switch (error.code) {
          'invalid_account_name' => w.setupPhoneNameRule,
          'admin_linked_elsewhere' => w.adminLinkElsewhere,
          _ => setupProblem(w, error),
        };
      }
    } on Object catch (error) {
      failure = humanError(error);
    }
    if (!mounted) return;
    if (already) return leave(NewAccountResult.made);
    if (code != null) {
      TextInput.finishAutofillContext();
      password.clear();
      Haptics.success();
    }
    setState(() {
      busy = false;
      recovery = code;
      problem = code == null ? failure : null;
    });
  }

  Future<bool> _already() async {
    try {
      return (await widget.door.access())?.trusted ?? false;
    } on Object catch (_) {
      return false;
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
  Widget build(BuildContext context) => PopScope(
    canPop: !busy && recovery == null,
    onPopInvokedWithResult: (left, _) {
      if (!left && recovery != null) {
        toast(context, context.words.finishAccountSaveFirst);
      }
    },
    child: switch (recovery) {
      final code? => _receipt(context, code),
      null => _form(context),
    },
  );

  Widget _receipt(BuildContext context, String code) {
    final w = context.words;
    final username = name.text.trim();
    return SetupStepPage(
      key: const ValueKey('receipt'),
      title: w.setupPhoneSaveCode,
      about: w.setupPhoneSaveCodeAbout,
      primary: w.setupPhoneSavedCode,
      onPrimary: () => leave(NewAccountResult.made),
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

  Widget _form(BuildContext context) {
    final w = context.words;
    final ready = name.text.trim().isNotEmpty && password.text.isNotEmpty;
    final again = ended && widget.afterCode;
    return SetupStepPage(
      key: const ValueKey('form'),
      title: w.finishAccountTitle,
      about: w.finishAccountAbout,
      back: () => leave(NewAccountResult.later),
      busy: busy,
      problem: problem,
      primary: again ? w.adminDoorUseCode : w.finishAccountCreate,
      onPrimary: again
          ? () => leave(NewAccountResult.newCode)
          : ready && !ended
          ? () => unawaited(submit())
          : null,
      children: [
        AutofillGroup(
          onDisposeAction: AutofillContextAction.cancel,
          child: PhoneGroup([
            TextField(
              controller: name,
              enabled: !busy && !ended,
              autocorrect: false,
              autofillHints: const [AutofillHints.username],
              textInputAction: TextInputAction.next,
              decoration: phoneCredential(context, w.settingsUsername),
              onChanged: (_) => setState(() => problem = null),
            ),
            TextField(
              controller: password,
              enabled: !busy && !ended,
              obscureText: true,
              autocorrect: false,
              enableSuggestions: false,
              autofillHints: const [AutofillHints.newPassword],
              textInputAction: TextInputAction.go,
              decoration: phoneCredential(context, w.settingsPassword),
              onChanged: (_) => setState(() => problem = null),
              onSubmitted: (_) => unawaited(submit()),
            ),
          ], footer: w.setupPhonePasswordRule),
        ),
      ],
    );
  }
}
