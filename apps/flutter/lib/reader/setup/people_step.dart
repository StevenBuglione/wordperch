import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/reader_link.dart';
import '../../data/setup.dart';
import '../../data/wordperch_accounts.dart';
import '../../domain/account_rules.dart';
import '../../ui/scan_code.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../perch/look.dart';
import '../phone_sign_in.dart';
import '../settings/phone_rows.dart';
import 'problem.dart';
import 'step_page.dart';

Future<bool> shareInvitation(String link) async {
  if (kIsWeb) return false;
  try {
    return await const MethodChannel(
          'wordperch/installation',
        ).invokeMethod<bool>('shareText', link) ??
        false;
  } on MissingPluginException {
    return false;
  } on PlatformException {
    return false;
  }
}

class PeopleStep extends StatefulWidget {
  const PeopleStep(
    this.session, {
    required this.next,
    required this.later,
    required this.back,
    super.key,
  });
  final SetupSession session;
  final ValueChanged<bool> next;
  final VoidCallback later, back;
  @override
  State<PeopleStep> createState() => _PeopleStepState();
}

class _PeopleStepState extends State<PeopleStep> {
  late final accounts = WordPerchAccounts(widget.session.api);
  final name = TextEditingController();
  bool busy = false;
  String? problem, link, invited;

  @override
  void dispose() {
    name.dispose();
    super.dispose();
  }

  Future<void> invite() async {
    final w = context.words;
    final who = name.text.trim();
    if (busy) return;
    if (!validUsername(who)) {
      return setState(() => problem = w.setupPhoneNameRule);
    }
    FocusScope.of(context).unfocus();
    setState(() {
      busy = true;
      problem = null;
    });
    try {
      final url = accountInvitationUrl(
        widget.session.api,
        await accounts.invite(who),
      );
      if (!mounted) return;
      setState(() {
        link = url;
        invited = who;
        name.clear();
      });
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

  Future<void> share(String value) async {
    if (!await shareInvitation(value) && mounted) await copy(value);
  }

  @override
  Widget build(BuildContext context) => switch (link) {
    null => _form(context),
    final url => _receipt(context, url),
  };

  Widget _form(BuildContext context) {
    final w = context.words;
    return SetupStepPage(
      title: w.setupPhonePeople,
      about: w.setupPhonePeopleAbout,
      back: widget.back,
      busy: busy || widget.session.busy,
      problem: problem,
      primary: name.text.trim().isEmpty
          ? w.setupContinue
          : w.setupPhoneMakeLink,
      onPrimary: name.text.trim().isEmpty
          ? () => widget.next(invited != null)
          : invite,
      secondary: w.setupPhoneLater,
      onSecondary: widget.later,
      children: [
        PhoneGroup([
          FieldName(
            w.settingsUsername,
            TextField(
              controller: name,
              enabled: !busy,
              autocorrect: false,
              textInputAction: TextInputAction.go,
              decoration: phoneCredential(context, w.settingsUsername),
              onChanged: (_) => setState(() => problem = null),
              onSubmitted: (_) => invite(),
            ),
          ),
        ], footer: w.setupPhonePeopleNameNote),
      ],
    );
  }

  Widget _receipt(BuildContext context, String url) {
    final w = context.words;
    return SetupStepPage(
      title: w.setupPhoneInvited(invited!),
      about: w.setupPhoneInvitedAbout,
      busy: widget.session.busy,
      primary: w.setupContinue,
      onPrimary: () => widget.next(true),
      secondary: w.setupPhoneInviteAnother,
      onSecondary: () => setState(() => link = null),
      children: [
        Center(
          child: Padding(
            padding: const EdgeInsets.only(bottom: 24),
            child: ScanCode(url, w.setupPhoneInviteQr, side: 196),
          ),
        ),
        PhoneGroup([
          PhoneRow(
            w.setupPhoneShare,
            leading: const PreferenceIcon('connections', Icons.ios_share),
            onTap: () => share(url),
          ),
          PhoneRow(
            w.setupPhoneCopyLink,
            leading: const PreferenceIcon('identity', Icons.content_copy),
            disclosure: false,
            trailing: WpGlyph(
              Icons.content_copy,
              size: 21,
              color: PerchLook.accent(context),
            ),
            onTap: () => copy(url),
          ),
        ], indent: 64),
      ],
    );
  }
}
