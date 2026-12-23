import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'step_page.dart';

class RecoveryReceipt extends StatelessWidget {
  const RecoveryReceipt(
    this.username,
    this.code, {
    required this.saved,
    super.key,
  });
  final String username, code;
  final VoidCallback saved;

  Future<void> _copy(BuildContext context) async {
    try {
      await Clipboard.setData(ClipboardData(text: '$username\n$code'));
      if (context.mounted) toast(context, context.words.setupCopied);
    } on Object catch (_) {
      if (context.mounted) {
        toast(context, context.words.clientCouldnTCopyTheCode);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SetupStepPage(
      title: w.setupPhoneSaveCode,
      about: w.setupPhoneSaveCodeAbout,
      primary: w.setupPhoneSavedCode,
      onPrimary: saved,
      children: [
        PhoneGroup([
          PhoneRow(w.settingsUsername, value: username),
          PhoneRow(
            code,
            subtitle: w.setupRecoveryCode,
            disclosure: false,
            onTap: () => _copy(context),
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
}
