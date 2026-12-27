import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/access.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/heard_focus.dart';
import '../../ui/row_ring.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../phone_sign_in.dart';
import '../settings/form_sheet.dart';
import '../settings/phone_disclosure.dart';
import '../settings/phone_rows.dart';
import 'code_commands.dart';

class OwnerSignIn extends StatefulWidget {
  const OwnerSignIn(this.access, {required this.entered, super.key});
  final Access access;
  final VoidCallback entered;

  @override
  State<OwnerSignIn> createState() => _OwnerSignInState();
}

class _OwnerSignInState extends State<OwnerSignIn> {
  final code = TextEditingController();
  final focus = FocusNode();
  late bool remember = !widget.access.browser && displayOf(context).mobile;
  bool busy = false;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && displayOf(context).roomy) focus.requestFocus();
    });
  }

  @override
  void dispose() {
    code.dispose();
    focus.dispose();
    super.dispose();
  }

  Future<void> paste() async {
    try {
      final data = await Clipboard.getData(Clipboard.kTextPlain);
      if (!mounted) return;
      final entry = data?.text?.trim() ?? '';
      if (entry.isEmpty) {
        focus.requestFocus();
        return;
      }
      setState(() {
        code.text = serverCode(entry) ?? entry;
        problemSaid = null;
      });
    } on Object catch (_) {
      if (mounted) focus.requestFocus();
    }
  }

  Future<void> submit() async {
    if (busy) return;
    final entry = serverCode(code.text);
    if (entry == null) {
      setState(() => problemSaid = (w) => w.ownerCodeShape);
      return;
    }
    focus.unfocus();
    setState(() {
      busy = true;
      problemSaid = null;
    });
    Retold? failure;
    try {
      failure = switch (await widget.access.recover(
        entry,
        remember: remember,
      )) {
        OwnerEntry.entered => null,
        OwnerEntry.refused => (w) => w.ownerCodeWrong,
        OwnerEntry.unissued => (w) => w.ownerCodeNone,
        OwnerEntry.limited => (w) => w.ownerCodeLimit,
        OwnerEntry.malformed => (w) => w.ownerCodeShape,
      };
    } on Object catch (e) {
      failure = (_) => humanError(e);
    }
    if (!mounted) return;
    if (failure == null) {
      code.clear();
      Haptics.success();
      widget.entered();
      return;
    }
    setState(() {
      busy = false;
      problemSaid = failure;
    });
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final phone = defaultTargetPlatform == TargetPlatform.iOS;
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 520),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 0, 18, 24),
              child: text(
                w.ownerCodeAbout,
                PhoneType.row,
                tracking: -.12,
                height: 1.35,
                color: Tones.of(context).secondary,
              ),
            ),
            PhoneGroup([_entry(context)], title: w.clientServerCode),
            if (problem case final message?)
              Semantics(
                liveRegion: true,
                child: Padding(
                  padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 18, 4),
                  child: Transform.translate(
                    offset: const Offset(0, -20),
                    child: text(
                      message,
                      PhoneType.heading,
                      height: 1.3,
                      color: Tones.of(context).notice,
                    ),
                  ),
                ),
              ),
            PhoneGroup([
              PhoneToggle(
                phone && displayOf(context).mobile
                    ? w.ownerRememberPhone
                    : w.ownerRemember,
                remember,
                busy ? null : (next) => setState(() => remember = next),
              ),
            ], footer: w.ownerRememberNote),
            PhoneSignInButton(
              busy: busy,
              submit: submit,
              label: w.setupSignInAsOwner,
            ),
            gap(24),
            CodeCommands(
              widget.access.api,
              builder: (_, commands) => PhoneDisclosure(w.ownerCodeGet, [
                for (final (place, command) in commands)
                  _Command(place.label(w), command),
              ]),
            ),
          ],
        ),
      ),
    );
  }

  Widget _entry(BuildContext context) => Padding(
    padding: const EdgeInsetsDirectional.fromSTEB(20, 2, 18, 2),
    child: Row(
      children: [
        Expanded(
          child: TextField(
            controller: code,
            focusNode: focus,
            enabled: !busy,
            minLines: 1,
            maxLines: 3,
            autocorrect: false,
            enableSuggestions: false,
            enableIMEPersonalizedLearning: false,
            smartDashesType: SmartDashesType.disabled,
            smartQuotesType: SmartQuotesType.disabled,
            keyboardType: TextInputType.visiblePassword,
            textInputAction: TextInputAction.go,
            autofillHints: null,
            style: type(17, color: Tones.of(context).ink),
            decoration: preferenceInput(context, context.words.ownerCodeHint),
            onChanged: (_) => setState(() => problemSaid = null),
            onSubmitted: (_) => submit(),
          ),
        ),
        if (code.text.isEmpty) ...[
          const SizedBox(width: 10),
          TextButton(
            onPressed: busy ? null : paste,
            child: Text(MaterialLocalizations.of(context).pasteButtonLabel),
          ),
        ],
      ],
    ),
  );
}

class _Command extends StatelessWidget {
  const _Command(this.place, this.command);
  final String? place;
  final String command;

  Future<void> copy(BuildContext context) async {
    try {
      await Clipboard.setData(ClipboardData(text: command));
      Haptics.set();
      if (context.mounted) toast(context, context.words.setupCopied);
    } on Object catch (_) {
      if (context.mounted) {
        toast(context, context.words.clientCouldnTCopyTheCode);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Semantics(
      button: true,
      label: '${context.words.ownerCodeCopy}: $command',

      onTap: () => copy(context),
      child: HeardFocus(
        child: RowRing(
          (focused) => InkWell(
            onFocusChange: focused,
            onTap: () => copy(context),
            splashFactory: NoSplash.splashFactory,
            highlightColor: tone.ink.withValues(alpha: .1),
            child: Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(20, 11, 18, 12),
              child: Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        if (place case final place?) ...[
                          text(
                            place,
                            PhoneType.detail,
                            color: muted,
                            tracking: -.1,
                          ),
                          gap(3),
                        ],
                        Text(
                          command,
                          style: TextStyle(
                            fontFamily: 'Menlo',
                            fontFamilyFallback: const ['monospace'],
                            fontSize: 15,
                            height: 1.35,
                            color: tone.ink,
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(width: 14),
                  WpGlyph(Icons.content_copy, size: 21, color: tone.accent),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
