import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/reader_link.dart';
import '../../data/setup.dart';
import '../../data/wordperch_accounts.dart';
import '../../domain/account_rules.dart';
import '../../kit.dart';
import '../../ui/scan_code.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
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
  late final Future<({bool local, bool kavita})> methods = accounts
      .invitationMethods();
  final name = TextEditingController();
  bool useKavita = false, busy = false;
  String? problem, link, invited;

  @override
  void dispose() {
    name.dispose();
    super.dispose();
  }

  Future<void> invite({required bool kavita}) async {
    final w = context.words;
    final who = name.text.trim();
    if (busy) return;
    if (!kavita && !validUsername(who)) {
      return setState(() => problem = w.setupPhoneNameRule);
    }
    if (who.length > 80) {
      return setState(() => problem = w.clientUseUpTo80Characters);
    }
    FocusScope.of(context).unfocus();
    setState(() {
      busy = true;
      problem = null;
    });
    try {
      final session = widget.session;
      final String url;
      if (kavita) {
        await session.invite(who);
        session.requireSuccess();
        url = invitationUrl(session.api, session.invitation!['code'] as String);
      } else {
        url = accountInvitationUrl(session.api, await accounts.invite(who));
      }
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
  Widget build(BuildContext context) => link == null
      ? FutureBuilder(
          future: methods,
          builder: (context, status) =>
              _form(context, status.data ?? (local: true, kavita: false)),
        )
      : _receipt(context, link!);

  Widget _form(BuildContext context, ({bool local, bool kavita}) ways) {
    final w = context.words;
    final kavita = !ways.local || useKavita;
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
          : () => invite(kavita: kavita),
      secondary: w.setupPhoneLater,
      onSecondary: widget.later,
      children: [
        PhoneGroup(
          [
            TextField(
              controller: name,
              enabled: !busy,
              autocorrect: false,
              textInputAction: TextInputAction.go,
              decoration: phoneCredential(context, w.settingsUsername),
              onChanged: (_) => setState(() => problem = null),
              onSubmitted: (_) => invite(kavita: kavita),
            ),
          ],
          footer: kavita
              ? w.setupPhonePeopleKavitaNote
              : w.setupPhonePeopleNameNote,
        ),
        if (ways.local && ways.kavita)
          PhoneGroup([
            for (final (label, value) in [
              (w.setupPhonePeopleOwn, false),
              (w.setupPhonePeopleKavita, true),
            ])
              PhoneRow(
                label,
                selected: useKavita == value,
                disclosure: false,
                trailing: PhoneCheck(useKavita == value),
                onTap: busy ? null : () => setState(() => useKavita = value),
              ),
          ]),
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
              color: Tones.of(context).accent,
            ),
            onTap: () => copy(url),
          ),
        ], indent: 64),
      ],
    );
  }
}
