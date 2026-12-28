import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/ai_accounts.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/scan_code.dart';
import '../../ui/takes_keyboard.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/form_sheet.dart';
import 'account_question.dart';
import 'account_terms.dart';
import 'provider_tile.dart';
import 'sign_in.dart';
import 'sign_in_controller.dart';
import 'sign_in_problem.dart';

class ConnectSheet extends StatefulWidget {
  const ConnectSheet(this.flow, this.reader, {super.key});
  final SignInController flow;
  final String reader;
  @override
  State<ConnectSheet> createState() => _ConnectSheetState();
}

class _ConnectSheetState extends State<ConnectSheet> {
  final field = TextEditingController();
  Timer? closing;
  bool opened = false, nothing = false;
  SignInController get flow => widget.flow;
  AiAccount get account => flow.account;

  @override
  void initState() {
    super.initState();
    flow.addListener(update);
  }

  @override
  void dispose() {
    closing?.cancel();
    flow
      ..removeListener(update)
      ..dispose();
    field.dispose();
    super.dispose();
  }

  void update() {
    if (!mounted) return;
    if (flow.step == ConnectionStep.starting) opened = false;
    if (flow.linked && opened) {
      opened = false;
      unawaited(closeProvider());
    }
    if (flow.step == ConnectionStep.connected && closing == null) {
      Haptics.success();
      closing = Timer(const Duration(milliseconds: 1600), () {
        if (mounted && ModalRoute.isCurrentOf(context) == true) {
          Navigator.pop(context);
        }
      });
    }
    setState(() {});
  }

  Future<void> copy(String code) async {
    try {
      await Clipboard.setData(ClipboardData(text: code));
      Haptics.set();
      if (mounted) toast(context, context.words.optionsAiCopied);
    } on Object catch (_) {
      if (mounted) toast(context, context.words.clientCouldnTCopyTheCode);
    }
  }

  Future<void> proceed(SignInOffer offer) async {
    if (offer.code case final code?) await copy(code);
    if (!mounted) return;
    setState(() => opened = true);
    await openProvider(context, offer.page, inside: true);
  }

  void submit() {
    final value = field.text.trim();
    if (flow.saving || value.isEmpty) return;
    field.clear();
    FocusManager.instance.primaryFocus?.unfocus();
    unawaited(flow.submit(value));
  }

  Future<void> paste() async {
    String? copied;
    try {
      copied = (await Clipboard.getData(Clipboard.kTextPlain))?.text?.trim();
    } on Object catch (_) {}
    if (!mounted || flow.saving) return;
    setState(() => nothing = !pastedCode(copied));
    if (nothing) return;
    unawaited(flow.submit(copied!));
  }

  String get heading {
    final w = context.words;
    return switch (flow.step) {
      ConnectionStep.connected => w.optionsAiConnected,
      ConnectionStep.qr => w.optionsAiScanTitle,
      ConnectionStep.terms => w.connectTermsTitle(account.label),
      ConnectionStep.question => w.connectQuestionTitle(
        account.question?.vendor ?? account.label,
      ),
      _ => w.optionsAiConnect(account.label),
    };
  }

  String? get problem {
    final w = context.words;
    final a = account;
    return switch (flow.step) {
      ConnectionStep.cancelled => w.optionsAiCancelled,
      ConnectionStep.refused =>
        signInProblem(w, flow.problem) ?? w.optionsAiRefused(a.label),
      ConnectionStep.expired => w.optionsAiExpired,
      ConnectionStep.failed =>
        signInProblem(w, flow.problem) ?? w.optionsAiCodeFailed,
      _ => null,
    };
  }

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: !flow.saving,
    child: AnimatedSize(
      duration: motion(context, 260),
      curve: curve,
      alignment: Alignment.topCenter,
      child: Stack(
        children: [
          Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Center(child: _Emblem(account, done: flow.step.done)),
              gap(16),
              Semantics(
                header: true,
                child: text(
                  heading,
                  24,
                  weight: FontWeight.w700,
                  align: TextAlign.center,
                  phone: PhoneText.heading,
                ),
              ),
              gap(8),
              ...body(context),
            ],
          ),
          if (!flow.step.done)
            PositionedDirectional(
              top: 0,
              end: 0,
              child: circle(
                context.words.commonClose,
                Icons.close_rounded,
                () => Navigator.maybePop(context),
              ),
            ),
        ],
      ),
    ),
  );

  List<Widget> body(BuildContext context) {
    final w = context.words;
    final a = account;
    final offer = flow.offer;
    if (problem case final message?) {
      return [
        Semantics(liveRegion: true, child: _Line(message)),
        gap(24),
        FilledButton(
          onPressed: () => flow.start(),
          child: Text(w.commonTryAgain),
        ),
      ];
    }
    return switch (flow.step) {
      ConnectionStep.confirm => [
        _Line(w.optionsAiHandoffCheckReader(a.label, widget.reader, a.domain)),
        gap(24),
        FilledButton(
          onPressed: () => flow.start(),
          child: Text(w.optionsAiContinue),
        ),
      ],
      ConnectionStep.terms => [AccountTerms(flow)],
      ConnectionStep.question => [
        AccountQuestion(flow.accounts, account, flow.finish),
      ],
      ConnectionStep.connected => [
        Semantics(
          liveRegion: true,
          child: _Line(a.key ? w.optionsAiKeyIntro : w.optionsAiDone(a.label)),
        ),
        gap(12),
      ],
      ConnectionStep.qr when flow.qr != null => [
        _Line(w.optionsAiQrOther(a.label)),
        gap(24),
        Center(
          child: ClipRRect(
            borderRadius: BorderRadius.circular(20),
            child: ScanCode(
              flow.qr.toString(),
              w.optionsAiQrDescription,
              side: 220,
            ),
          ),
        ),
        gap(20),
        _Waiting(w.optionsAiWaitingOther),
      ],
      ConnectionStep.key => key(context),
      ConnectionStep.device || ConnectionStep.paste when offer != null => [
        _Line(offer.code == null ? w.connectPasteCode : w.connectEnterCode),
        if (offer.code case final code?) ...[
          gap(20),
          _Code(code, () => copy(code)),
        ],
        gap(20),
        if (opened && offer.code == null) ...[
          _Entry(
            field,
            w.optionsAiPasteField(offer.domain),
            enabled: !flow.saving,
            submit: submit,
          ),
          if (nothing) _Notice(w.connectPasteNothing),
          gap(16),
          _Confirm(
            field,
            flow.saving,
            w.optionsAiConnectButton,
            submit,
            paste: paste,
          ),
          TextButton(
            onPressed: flow.saving ? null : () => proceed(offer),
            child: Text(w.connectOpenAgain),
          ),
        ] else ...[
          FilledButton(
            onPressed: () => proceed(offer),
            child: Text(
              offer.code == null
                  ? w.optionsAiSignInTo(offer.domain)
                  : opened
                  ? w.connectOpenAgain
                  : w.connectCopyContinue,
              textAlign: TextAlign.center,
            ),
          ),
          if (opened) ...[
            gap(18),
            _Waiting(w.optionsAiWaiting),
          ] else
            TextButton(
              onPressed: () => flow.start(scan: true),
              child: Text(w.connectOtherDevice),
            ),
        ],
        _Facts(a),
      ],
      _ => [
        gap(20),
        const Center(child: CircularProgressIndicator.adaptive()),
        gap(28),
      ],
    };
  }

  List<Widget> key(BuildContext context) {
    final w = context.words;
    final a = account;
    final router = a.id == 'openrouter';
    return [
      _Line(router ? w.connectKeyHelp : w.optionsAiKeyIntro),
      gap(20),
      _Entry(field, w.optionsAiKeyField, enabled: !flow.saving, submit: submit),
      if (flow.invalid)
        _Notice(signInProblem(w, flow.problem) ?? w.optionsAiKeyFailed),
      gap(16),
      _Confirm(field, flow.saving, w.optionsAiConnectButton, submit),
      if (router)
        TextButton(
          onPressed: () => openProvider(
            context,
            Uri.https('openrouter.ai', '/settings/keys'),
            inside: true,
          ),
          child: Text(w.optionsAiGetKey),
        ),
      _Facts(a),
    ];
  }
}

bool pastedCode(String? copied) =>
    copied != null &&
    copied.length >= 6 &&
    copied.length <= 1024 &&
    !copied.contains(RegExp(r'\s')) &&
    !copied.contains('://');

extension on ConnectionStep {
  bool get done => this == ConnectionStep.connected;
}

class _Emblem extends StatelessWidget {
  const _Emblem(this.account, {required this.done});
  final AiAccount account;
  final bool done;
  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return SizedBox(
      width: 76,
      height: 70,
      child: Stack(
        children: [
          Align(
            alignment: Alignment.topCenter,
            child: ProviderTile(account, side: 64),
          ),
          Align(
            alignment: Alignment.bottomRight,
            child: AnimatedScale(
              scale: done ? 1 : 0,
              duration: motion(context, 320),
              curve: Curves.easeOutBack,
              child: Container(
                padding: const EdgeInsets.all(3),
                decoration: BoxDecoration(
                  color: tone.raised,
                  shape: BoxShape.circle,
                ),
                child: const DecoratedBox(
                  decoration: BoxDecoration(
                    color: Color(0xff248a3d),
                    shape: BoxShape.circle,
                  ),
                  child: Padding(
                    padding: EdgeInsets.all(3),
                    child: WpGlyph(Icons.check, size: 18, color: Colors.white),
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Line extends StatelessWidget {
  const _Line(this.message);
  final String message;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 8),
    child: text(
      message,
      16,
      color: muted,
      height: 1.35,
      align: TextAlign.center,
      phone: PhoneText.second,
    ),
  );
}

class _Notice extends StatelessWidget {
  const _Notice(this.message);
  final String message;
  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: true,
    child: Padding(
      padding: const EdgeInsets.fromLTRB(16, 10, 16, 0),
      child: text(message, 15, color: Tones.of(context).notice),
    ),
  );
}

class _Waiting extends StatelessWidget {
  const _Waiting(this.message);
  final String message;
  @override
  Widget build(BuildContext context) => Row(
    mainAxisAlignment: MainAxisAlignment.center,
    children: [
      const SizedBox.square(
        dimension: 18,
        child: CircularProgressIndicator.adaptive(strokeWidth: 2),
      ),
      const SizedBox(width: 10),
      Flexible(child: text(message, 15, color: muted)),
    ],
  );
}

class _Code extends StatelessWidget {
  const _Code(this.code, this.copy);
  final String code;
  final VoidCallback copy;
  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    label: context.words.optionsAiCopyCode,
    value: code,
    child: Material(
      color: Tones.of(context).control,
      borderRadius: BorderRadius.circular(20),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: copy,
        splashFactory: NoSplash.splashFactory,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(20, 18, 14, 18),
          child: ExcludeSemantics(
            child: Row(
              children: [
                const SizedBox(width: 24),
                Expanded(
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    child: text(
                      code,
                      30,
                      weight: FontWeight.w600,
                      tracking: 2,
                      phone: PhoneText.title,
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                WpGlyph(
                  Icons.content_copy,
                  size: 20,
                  color: Tones.of(context).secondary,
                ),
              ],
            ),
          ),
        ),
      ),
    ),
  );
}

class _Entry extends StatelessWidget {
  const _Entry(
    this.field,
    this.hint, {
    required this.enabled,
    required this.submit,
  });
  final TextEditingController field;
  final String hint;
  final bool enabled;
  final VoidCallback submit;
  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 2),
    decoration: BoxDecoration(
      color: Tones.of(context).control,
      borderRadius: BorderRadius.circular(18),
    ),
    child: TakesKeyboard(
      ready: enabled,
      builder: (focus) => TextField(
        controller: field,
        focusNode: focus,
        obscureText: true,
        enabled: enabled,
        autocorrect: false,
        enableSuggestions: false,
        enableIMEPersonalizedLearning: false,
        smartDashesType: SmartDashesType.disabled,
        smartQuotesType: SmartQuotesType.disabled,
        keyboardType: TextInputType.visiblePassword,
        textInputAction: TextInputAction.go,
        autofillHints: null,
        style: type(17, color: Tones.of(context).ink),
        decoration: preferenceInput(context, hint),
        onSubmitted: (_) => submit(),
      ),
    ),
  );
}

class _Confirm extends StatelessWidget {
  const _Confirm(
    this.field,
    this.saving,
    this.label,
    this.submit, {
    this.paste,
  });
  final TextEditingController field;
  final bool saving;
  final String label;
  final VoidCallback submit;
  final VoidCallback? paste;
  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: field,
    builder: (c, value, _) {
      final empty = value.text.trim().isEmpty;
      final w = context.words;
      return FilledButton(
        onPressed: saving
            ? null
            : empty
            ? paste
            : submit,
        child: Text(
          saving
              ? w.optionsChecking
              : empty && paste != null
              ? w.connectPasteTap
              : label,
        ),
      );
    },
  );
}

class _Facts extends StatelessWidget {
  const _Facts(this.account);
  final AiAccount account;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final facts = [
      if (account.privacy case final value?)
        (Icons.send_outlined, w.settingsWhatItReceives, value),
      if (account.cost case final value?)
        (Icons.person_outline, w.settingsWhoPays, value),
    ];
    if (facts.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.fromLTRB(4, 18, 4, 0),
      child: Column(
        spacing: 16,
        children: [
          for (final (icon, title, detail) in facts)
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                WpGlyph(icon, size: 24, color: Tones.of(context).accent),
                const SizedBox(width: 14),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 2,
                    children: [
                      text(title, 15, weight: FontWeight.w600),
                      text(detail, 15, color: muted, height: 1.3),
                    ],
                  ),
                ),
              ],
            ),
        ],
      ),
    );
  }
}
