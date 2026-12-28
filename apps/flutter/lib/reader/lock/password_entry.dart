import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../phone_sign_in.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'mark.dart';

class PasswordEntry extends StatefulWidget {
  const PasswordEntry({
    required this.code,
    required this.heading,
    required this.submit,
    required this.entered,
    this.message,
    this.semanticMessage,
    this.busy = false,
    this.blocked = false,
    this.links = const [],
    super.key,
  });
  final bool code, busy, blocked;
  final Widget heading;
  final String submit;
  final String? message, semanticMessage;
  final ValueChanged<String> entered;
  final List<Widget> links;

  @override
  State<PasswordEntry> createState() => PasswordEntryState();
}

class PasswordEntryState extends State<PasswordEntry> {
  static const _roomForLargerText = 140;
  final field = TextEditingController();
  final focus = FocusNode();
  String digits = '';

  void clear() {
    if (!mounted) return;
    setState(() {
      digits = '';
      field.clear();
    });
  }

  @override
  void dispose() {
    field.dispose();
    focus.dispose();
    super.dispose();
  }

  bool get _closed => widget.busy || widget.blocked;

  void _digit(String value) {
    if (_closed || digits.length >= 6) return;
    Haptics.press();
    setState(() => digits += value);
    if (digits.length == 6) widget.entered(digits);
  }

  void _delete() {
    if (_closed || digits.isEmpty) return;
    setState(() => digits = digits.substring(0, digits.length - 1));
  }

  void _submit() {
    if (_closed || field.text.isEmpty) return;
    widget.entered(field.text);
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    if (event.logicalKey == LogicalKeyboardKey.backspace) {
      _delete();
      return KeyEventResult.handled;
    }
    final typed = event.character;
    if (typed == null || !RegExp(r'^[0-9]$').hasMatch(typed)) {
      return KeyEventResult.ignored;
    }
    _digit(typed);
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, bounds) {
      final room =
          HeadingRoom.inset(context) +
          EdgeInsets.only(bottom: MediaQuery.paddingOf(context).bottom);
      final height = math.max(0.0, bounds.maxHeight - room.vertical);
      final wide = bounds.maxWidth > height && bounds.maxWidth >= 520;
      final intro = Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          widget.heading,
          if (widget.code) ...[gap(22), _dots(context)],
          _message(context),
        ],
      );
      final controls = Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (widget.code) _pad(context, height) else _text(context),
          gap(8),
          ...widget.links,
        ],
      );
      return SingleChildScrollView(
        keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
        padding:
            const EdgeInsets.symmetric(horizontal: 24, vertical: 16) + room,
        child: ConstrainedBox(
          constraints: BoxConstraints(minHeight: math.max(0, height - 32)),
          child: Center(
            child: wide
                ? Row(
                    children: [
                      Expanded(child: intro),
                      const SizedBox(width: 24),
                      Expanded(child: controls),
                    ],
                  )
                : ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 410),
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [intro, controls],
                    ),
                  ),
          ),
        ),
      );
    },
  );

  Widget _message(BuildContext context) => ConstrainedBox(
    constraints: const BoxConstraints(minHeight: 54),
    child: Center(
      child: widget.busy
          ? SizedBox.square(
              dimension: 20,
              child: CircularProgressIndicator.adaptive(
                strokeWidth: 2,
                valueColor: AlwaysStoppedAnimation(Tones.of(context).secondary),
                semanticsLabel: context.words.appLoading,
              ),
            )
          : widget.message == null
          ? null
          : Semantics(
              liveRegion: true,
              label: widget.semanticMessage ?? widget.message,
              excludeSemantics: true,
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: 10),
                child: MediaQuery.withClampedTextScaling(
                  maxScaleFactor: 1.8,
                  child: text(
                    widget.message!,
                    16,
                    align: TextAlign.center,
                    color: Tones.of(context).notice,
                    phone: PhoneText.body,
                  ),
                ),
              ),
            ),
    ),
  );

  Widget _dots(BuildContext context) {
    final tone = Tones.of(context);
    return Semantics(
      liveRegion: true,
      label: context.words.lockDigits(digits.length),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (var i = 0; i < 6; i++)
            AnimatedContainer(
              duration: motion(context, 120),
              width: 14,
              height: 14,
              margin: const EdgeInsets.symmetric(horizontal: 10),
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: i < digits.length
                    ? tone.ink
                    : tone.ink.withValues(alpha: 0),
                border: Border.all(color: tone.ink, width: 1.4),
              ),
            ),
        ],
      ),
    );
  }

  Widget _pad(BuildContext context, double height) {
    final larger = LockLink.grown(context) - 1;
    final needed = larger * _roomForLargerText;
    final (size, space) = larger > 0 && height < 520 + needed
        ? (52.0, 8.0)
        : height < 600 + needed
        ? (62.0, 10.0)
        : (76.0, 16.0);
    Widget key(String value) => _PadButton(
      value,
      size,
      () => _digit(value),
      enabled: !_closed,
      child: Text(
        value,
        style: type(
          size * .43,
          color: Tones.of(context).ink,
          height: 1,
          weight: FontWeight.w400,
        ),
      ),
    );
    final rows = <List<Widget>>[
      for (var start = 1; start < 10; start += 3)
        [for (var i = start; i < start + 3; i++) key('$i')],
      [
        SizedBox.square(dimension: size),
        key('0'),
        _PadButton(
          context.words.lockDeleteDigit,
          size,
          _delete,
          enabled: !_closed && digits.isNotEmpty,
          plain: true,
          child: WpGlyph(
            Icons.backspace_outlined,
            size: 25,
            color: Tones.of(context).ink,
          ),
        ),
      ],
    ];
    return Focus(
      autofocus: true,
      onKeyEvent: _key,
      child: MediaQuery.withClampedTextScaling(
        maxScaleFactor: 1.2,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (final (i, row) in rows.indexed)
              Padding(
                padding: EdgeInsets.only(top: i == 0 ? 0 : space),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  textDirection: TextDirection.ltr,
                  children: [
                    for (final (j, item) in row.indexed) ...[
                      if (j > 0) SizedBox(width: space + 8),
                      item,
                    ],
                  ],
                ),
              ),
          ],
        ),
      ),
    );
  }

  Widget _text(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      PhoneGroup([
        TextField(
          controller: field,
          focusNode: focus,
          autofocus: true,
          enabled: !widget.blocked,
          readOnly: widget.busy,
          obscureText: true,
          autocorrect: false,
          enableSuggestions: false,
          enableIMEPersonalizedLearning: false,
          keyboardType: TextInputType.visiblePassword,
          autofillHints: null,
          textInputAction: TextInputAction.go,
          onEditingComplete: _submit,
          style: type(17, color: Tones.of(context).ink),
          decoration: phoneCredential(context, context.words.lockPassword),
        ),
      ]),
      IgnorePointer(
        ignoring: widget.blocked,
        child: Opacity(
          opacity: widget.blocked ? .45 : 1,
          child: PhoneSignInButton(
            busy: false,
            submit: _submit,
            label: widget.submit,
          ),
        ),
      ),
    ],
  );
}

class _PadButton extends StatelessWidget {
  const _PadButton(
    this.label,
    this.size,
    this.run, {
    required this.enabled,
    required this.child,
    this.plain = false,
  });
  final String label;
  final double size;
  final VoidCallback run;
  final bool enabled, plain;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final face = Container(
      width: size,
      height: size,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: plain ? null : Tones.of(context).surface(context),
      ),
      child: child,
    );
    return enabled
        ? Press(label, run, face)
        : Semantics(
            button: true,
            enabled: false,
            label: label,
            excludeSemantics: true,
            child: Opacity(opacity: .35, child: face),
          );
  }
}

class LockLink extends StatelessWidget {
  const LockLink(this.label, this.run, {super.key});
  final String label;
  final VoidCallback? run;

  static const _largest = 1.8, _size = 17.0;
  static double grown(BuildContext context) =>
      (MediaQuery.textScalerOf(context).scale(_size) / _size).clamp(
        1,
        _largest,
      );

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: _largest,
    child: TextButton(
      onPressed: run,
      child: Text(
        label,
        textAlign: TextAlign.center,
        style: type(_size, color: Tones.of(context).accent),
      ),
    ),
  );
}

class LockHeading extends StatelessWidget {
  const LockHeading(this.title, {this.detail, this.mark = false, super.key});
  final String title;
  final String? detail;
  final bool mark;

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.5,
    child: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (mark) ...[const WordPerchMark(72), gap(20)],
        Semantics(
          header: true,
          child: text(
            title,
            24,
            weight: FontWeight.w600,
            tracking: -.3,
            align: TextAlign.center,
            phone: PhoneText.heading,
          ),
        ),
        if (detail case final note?) ...[
          gap(8),
          text(note, 17, color: muted, align: TextAlign.center),
        ],
      ],
    ),
  );
}
