import 'dart:async';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../data/ai_accounts.dart';
import '../../kit.dart';
import '../../ui/scan_code.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'account_question.dart';
import 'account_terms.dart';
import 'account_words.dart';
import 'connect_sheet.dart';
import 'sign_in_controller.dart';
import 'sign_in_problem.dart';

Future<bool> connectAccount(
  BuildContext context,
  AiAccounts accounts,
  AiAccount account,
  String reader, {
  String? reference,
  bool qrOnly = false,
}) async {
  if (!account.canStart) return false;
  final d = displayOf(context);
  final surface = d.couch
      ? 'tv'
      : d.mobile
      ? 'phone'
      : d.name == 'pad' || d.name == 'tablet'
      ? 'tablet'
      : 'web';
  final flow = SignInController(
    accounts,
    account,
    surface,
    qrOnly: qrOnly || d.couch || accounts.api.isDisplay,
    reference: reference,
  );
  try {
    final sheet = AccountSignIn(flow, reader);
    if (d.mobile) {
      await showPanel<void>(context, ConnectSheet(flow, reader));
    } else {
      await showDialog<void>(
        context: context,
        builder: (c) => Dialog(
          backgroundColor: Tones.of(c).raised,
          insetPadding: const EdgeInsets.all(18),
          child: SizedBox(
            width: d.couch ? 740 : 520,
            child: SingleChildScrollView(
              padding: EdgeInsets.all(d.couch ? 42 : 24),
              child: sheet,
            ),
          ),
        ),
      );
    }
    return flow.linked;
  } finally {
    flow.dispose();
  }
}

Future<void> openProvider(
  BuildContext c,
  Uri url, {
  bool inside = false,
}) async {
  if (url.scheme != 'https' ||
      url.userInfo.isNotEmpty ||
      url.host.isEmpty ||
      url.port != 443) {
    return;
  }
  try {
    if (await launchUrl(
      url,
      mode: inside && !kIsWeb
          ? LaunchMode.inAppBrowserView
          : LaunchMode.externalApplication,
      webOnlyWindowName: '_blank',
    )) {
      return;
    }
  } on Object catch (_) {}
  if (c.mounted) toast(c, c.words.clientCouldnTOpenTheSignInPage);
}

Future<void> closeProvider() async {
  if (kIsWeb) return;
  try {
    if (await supportsCloseForLaunchMode(LaunchMode.inAppBrowserView)) {
      await closeInAppWebView();
    }
  } on Object catch (_) {}
}

class AccountSignIn extends StatefulWidget {
  const AccountSignIn(this.flow, this.reader, {super.key});
  final SignInController flow;
  final String reader;
  @override
  State<AccountSignIn> createState() => _AccountSignInState();
}

class _AccountSignInState extends State<AccountSignIn> {
  final field = TextEditingController();
  SignInController get flow => widget.flow;
  Timer? closing;
  @override
  void initState() {
    super.initState();
    flow.addListener(update);
  }

  void update() {
    if (!mounted) return;
    if (flow.step == ConnectionStep.connected) {
      closing ??= Timer(const Duration(milliseconds: 1600), () {
        if (mounted && ModalRoute.isCurrentOf(context) == true) {
          Navigator.pop(context);
        }
      });
    }
    setState(() {});
  }

  @override
  void dispose() {
    closing?.cancel();
    field.dispose();
    flow.removeListener(update);
    super.dispose();
  }

  void submit() {
    if (flow.saving || field.text.trim().isEmpty) return;
    final value = field.text.trim();
    field.clear();
    FocusManager.instance.primaryFocus?.unfocus();
    unawaited(flow.submit(value));
  }

  @override
  Widget build(BuildContext context) {
    final a = flow.account;
    final tv = displayOf(context).couch;
    final offer = flow.offer;
    final step = flow.step;
    final double size = tv ? 24 : 16;
    final done = step == ConnectionStep.connected;
    final qr = step == ConnectionStep.qr;
    final title = done
        ? 'Connected'
        : qr
        ? 'Scan to sign in'
        : step == ConnectionStep.question
        ? context.words.connectQuestionTitle(
            flow.account.question?.vendor ?? a.label,
          )
        : step == ConnectionStep.terms
        ? context.words.connectTermsTitle(a.label)
        : a.key
        ? '${a.action(context.words)} · ${a.label}'
        : 'Sign in to ${a.label}';
    return PopScope(
      canPop: !flow.saving,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        spacing: 16,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            header: true,
            child: text(title, tv ? 34 : 22, bold: true, phone: PhoneText.lead),
          ),
          if (step == ConnectionStep.confirm) ...[
            text(
              'Continue as ${widget.reader} to connect ${a.label} at ${a.domain}?',
              size,
            ),
            FilledButton(
              onPressed: () => flow.start(),
              child: Text(context.words.optionsDepartureChangeServerAction),
            ),
          ] else if (step == ConnectionStep.terms)
            AccountTerms(flow)
          else if (step == ConnectionStep.question)
            AccountQuestion(flow.accounts, flow.account, flow.finish)
          else if (step == ConnectionStep.starting)
            const Center(child: CircularProgressIndicator.adaptive())
          else if (done) ...[
            const WpGlyph(Icons.check_circle_outline, size: 48),
            Semantics(
              liveRegion: true,
              child: text(
                '${a.label} is connected. Your sign-in stays on your server.',
                size,
              ),
            ),
          ] else if (qr && flow.qr != null) ...[
            text(
              tv
                  ? 'Scan with your phone’s camera and sign in to ${a.label} there. This TV shows it once you’re done.'
                  : 'Scan with another phone or tablet and sign in to ${a.label} there. It connects on all your devices.',
              size,
            ),
            Center(
              child: ScanCode(
                flow.qr.toString(),
                'Code to scan with your phone’s camera',
                side: tv ? 320 : 206,
              ),
            ),
            text(
              context.words.optionsAiWaitingPhone,
              size,
              color: muted,
              align: TextAlign.center,
            ),
          ] else if (step == ConnectionStep.device ||
              step == ConnectionStep.paste ||
              step == ConnectionStep.key) ...[
            if (offer != null && step != ConnectionStep.key) ...[
              text(
                offer.code == null
                    ? 'Sign in at ${offer.domain}, then paste the code it shows you here.'
                    : 'Enter this code at ${offer.domain} to connect your account.',
                size,
              ),
              if (offer.code case final code?) ...[
                text(
                  code,
                  30,
                  bold: true,
                  align: TextAlign.center,
                  phone: PhoneText.title,
                ),
                OutlinedButton(
                  onPressed: () async {
                    try {
                      await Clipboard.setData(ClipboardData(text: code));
                      if (context.mounted) {
                        toast(context, context.words.optionsAiCopied);
                      }
                    } on Object catch (_) {
                      if (context.mounted) {
                        toast(context, context.words.clientCouldnTCopyTheCode);
                      }
                    }
                  },
                  child: Text(context.words.optionsAiCopyCode),
                ),
              ],
              FilledButton(
                onPressed: () => openProvider(context, offer.page),
                child: Text(context.words.optionsAiOpenPage),
              ),
            ],
            if (a.key && a.id == 'openrouter')
              OutlinedButton(
                onPressed: () => openProvider(
                  context,
                  Uri.https('openrouter.ai', '/settings/keys'),
                ),
                child: Text(context.words.clientGetAKeyAtOpenRouter),
              ),
            if (step != ConnectionStep.device)
              TextField(
                controller: field,
                obscureText: true,
                enabled: !flow.saving,
                autocorrect: false,
                enableSuggestions: false,
                enableIMEPersonalizedLearning: false,
                smartDashesType: SmartDashesType.disabled,
                smartQuotesType: SmartQuotesType.disabled,
                keyboardType: TextInputType.visiblePassword,
                autofillHints: null,
                decoration: InputDecoration(
                  labelText: a.key
                      ? context.words.optionsAiKeyField
                      : 'Paste the code from ${offer?.domain}',
                ),
                onSubmitted: (_) => submit(),
              ),
            if (a.cost != null) text(a.cost!, 15, color: muted),
            if (a.privacy != null) text(a.privacy!, 15, color: muted),
            if (flow.invalid)
              Semantics(
                liveRegion: true,
                child: text(
                  signInProblem(context.words, flow.problem) ??
                      context.words.clientCouldnTVerifyTheKeyCheckIt,
                  15,
                  color: Tones.of(context).notice,
                ),
              ),
            if (step == ConnectionStep.device)
              text(context.words.optionsAiWaiting, size, color: muted)
            else
              ValueListenableBuilder(
                valueListenable: field,
                builder: (c, v, _) => FilledButton(
                  onPressed: flow.saving || v.text.trim().isEmpty
                      ? null
                      : submit,
                  child: Text(
                    flow.saving
                        ? context.words.optionsChecking
                        : a.key
                        ? context.words.optionsAiCheckSave
                        : context.words.optionsAiConnectButton,
                  ),
                ),
              ),
            if (!a.key)
              TextButton(
                onPressed: flow.saving ? null : () => flow.start(scan: true),
                child: Text(context.words.optionsAiScanOther),
              ),
          ] else ...[
            Semantics(
              liveRegion: true,
              child: text(switch (step) {
                ConnectionStep.cancelled =>
                  'The sign-in was cancelled. Nothing was saved.',
                ConnectionStep.refused => '${a.domain} declined sign-in.',
                ConnectionStep.expired => 'This sign-in expired.',
                _ =>
                  signInProblem(context.words, flow.problem) ??
                      'Couldn’t complete sign-in. Try again.',
              }, size),
            ),
            FilledButton(
              onPressed: () => flow.start(),
              child: Text(context.words.commonTryAgain),
            ),
          ],
          if (!done)
            TextButton(
              autofocus: tv,
              onPressed: flow.saving ? null : () => Navigator.pop(context),
              child: text(context.words.commonCancel, size),
            ),
        ],
      ),
    );
  }
}
