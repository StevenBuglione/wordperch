import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/address_lines.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../password_field.dart';
import '../settings/phone_rows.dart';
import 'step_page.dart';

class RecoveryReceipt extends StatefulWidget {
  const RecoveryReceipt(
    this.username,
    this.password,
    this.code, {
    required this.saved,
    super.key,
  });
  final String username, password, code;
  final VoidCallback saved;

  @override
  State<RecoveryReceipt> createState() => _RecoveryReceiptState();
}

class _RecoveryReceiptState extends State<RecoveryReceipt> {
  bool shown = false;

  Future<void> _copy(String value) async {
    final w = context.words;
    String said;
    try {
      await Clipboard.setData(ClipboardData(text: value));
      said = w.setupCopied;
    } on Object catch (_) {
      said = w.clientCouldnTCopyTheCode;
    }
    if (mounted) toast(context, said);
  }

  Widget _secret(
    String title,
    String value,
    String copy, {
    String? face,
    Widget? eye,
  }) => PhoneRow(
    breakable(face ?? value),
    subtitle: title,
    trailing: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        ?eye,
        PhoneGlyphButton(
          copy,
          Icons.content_copy,
          () => unawaited(_copy(value)),
        ),
      ],
    ),
  );

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SetupStepPage(
      title: w.setupPhoneSaveCode,
      about: w.setupPhoneSaveCodeAbout,
      primary: w.setupPhoneSavedCode,
      onPrimary: widget.saved,
      secondary: w.saveCopyAll,
      onSecondary: () => unawaited(
        _copy('${widget.username}\n${widget.password}\n${widget.code}'),
      ),
      children: [
        PhoneGroup([
          PhoneRow(w.settingsUsername, value: widget.username),
          _secret(
            w.settingsPassword,
            widget.password,
            w.passwordCopy,
            face: shown ? null : '•' * 12,
            eye: PasswordEye(
              shown: shown,
              onTap: () => setState(() => shown = !shown),
            ),
          ),
          _secret(w.setupRecoveryCode, widget.code, w.recoveryCopy),
        ]),
      ],
    );
  }
}
