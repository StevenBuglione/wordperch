import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/notebook/marks.dart';

const penEnd = 3.0;

StrutStyle penStrut(TextStyle style) =>
    StrutStyle.fromTextStyle(style, forceStrutHeight: false);

TextStyle markedStyle(TextStyle base, Map<String, dynamic> look, Color link) =>
    base.copyWith(
      fontWeight: look['bold'] == true ? FontWeight.w700 : null,
      fontVariations: look['bold'] == true && base.fontVariations != null
          ? const [FontVariation('wght', 700)]
          : null,
      fontStyle: look['italic'] == true ? FontStyle.italic : null,
      color: look['href'] is String ? link : null,
      decoration: TextDecoration.combine([
        if (look['underline'] == true) TextDecoration.underline,
        if (look['strikethrough'] == true) TextDecoration.lineThrough,
      ]),
      decorationColor: base.color,
      letterSpacing: base.letterSpacing,
    );

List<TextSpan> markedSpans(
  String text,
  List<Mark> marks,
  TextStyle base,
  Color link, {
  TextRange composing = TextRange.empty,
}) {
  final cuts = <int>{
    0,
    text.length,
    for (final mark in marks) mark.end.clamp(0, text.length),
    if (composing.isValid) ...[
      composing.start.clamp(0, text.length),
      composing.end.clamp(0, text.length),
    ],
  }.toList()..sort();
  return [
    for (var i = 0; i + 1 < cuts.length; i++)
      if (cuts[i] < cuts[i + 1])
        TextSpan(
          text: text.substring(cuts[i], cuts[i + 1]),
          style: () {
            final mark = marks.where((mark) => mark.end > cuts[i]).firstOrNull;
            final look = mark == null || mark.look.isEmpty
                ? null
                : markedStyle(base, mark.look, link);
            final writing =
                composing.isValid &&
                cuts[i] >= composing.start &&
                cuts[i + 1] <= composing.end;
            return writing
                ? (look ?? base).copyWith(decoration: TextDecoration.underline)
                : look;
          }(),
        ),
  ];
}

class PenController extends TextEditingController {
  static const _guard = '. ';
  int _hidden = _guard.length;
  List<Mark> marks = const [];
  Color link = const Color(0xffffffff);

  int get hidden => _hidden;
  String get words => text.length < _hidden ? '' : text.substring(_hidden);
  int get caret => math.max(0, selection.extentOffset - _hidden);
  TextRange get chosen => !selection.isValid || selection.isCollapsed
      ? TextRange.empty
      : TextRange(
          start: selection.start - _hidden,
          end: selection.end - _hidden,
        );

  void load(
    String next,
    List<Mark> nextMarks, {
    int? caret,
    bool guarded = true,
  }) {
    _hidden = guarded ? _guard.length : 0;
    marks = nextMarks;
    final at = (caret ?? next.length).clamp(0, next.length) + _hidden;
    value = TextEditingValue(
      text: '${guarded ? _guard : ''}$next',
      selection: TextSelection.collapsed(offset: at),
    );
  }

  bool guards(String next) => next.startsWith(_guard.substring(0, _hidden));

  TextEditingValue mended(TextEditingValue old, TextEditingValue next) {
    final int tail = math.min(
      next.text.length,
      math.max(0, old.text.length - math.max(old.selection.end, _hidden)),
    );
    var from = 0;
    while (from < _hidden &&
        from < next.text.length - tail &&
        next.text.codeUnitAt(from) == _guard.codeUnitAt(from)) {
      from++;
    }
    final kept = next.text.substring(from);
    return TextEditingValue(
      text: '${_guard.substring(0, _hidden)}$kept',
      selection: TextSelection.collapsed(
        offset: math.max(0, kept.length - tail) + _hidden,
      ),
    );
  }

  @override
  set value(TextEditingValue next) {
    final chosen = next.selection;
    super.value = _hidden > 0 && chosen.isValid && chosen.start < _hidden
        ? next.copyWith(
            selection: chosen.copyWith(
              baseOffset: math.max(
                chosen.baseOffset,
                math.min(_hidden, next.text.length),
              ),
              extentOffset: math.max(
                chosen.extentOffset,
                math.min(_hidden, next.text.length),
              ),
            ),
          )
        : next;
  }

  @override
  TextSpan buildTextSpan({
    required BuildContext context,
    TextStyle? style,
    required bool withComposing,
  }) {
    final base = style ?? const TextStyle();
    final writing = value.composing;
    return TextSpan(
      style: base,
      children: [
        if (_hidden > 0)
          TextSpan(
            text: _guard,
            style: base.copyWith(
              fontSize: .01,
              letterSpacing: 0,
              color: const Color(0x00000000),
            ),
          ),
        ...markedSpans(
          words,
          marks,
          base,
          link,
          composing:
              withComposing && writing.isValid && writing.start >= _hidden
              ? TextRange(
                  start: writing.start - _hidden,
                  end: writing.end - _hidden,
                )
              : TextRange.empty,
        ),
      ],
    );
  }
}

class PenKeys extends TextInputFormatter {
  PenKeys(this.pen, {required this.back, required this.lines});
  final PenController pen;
  final VoidCallback back;
  final ValueChanged<String> lines;

  @override
  TextEditingValue formatEditUpdate(
    TextEditingValue old,
    TextEditingValue next,
  ) {
    if (!pen.guards(next.text)) {
      final atStart =
          old.selection.isCollapsed &&
          old.selection.start <= pen.hidden &&
          next.text.length < old.text.length;
      if (atStart) {
        scheduleMicrotask(back);
        return old.copyWith(composing: TextRange.empty);
      }
      return pen.mended(old, next);
    }
    if (next.text.contains('\n') || next.text.contains('\r')) {
      final written = next.text.substring(pen.hidden);
      scheduleMicrotask(() => lines(written));
      return old.copyWith(composing: TextRange.empty);
    }
    return next;
  }
}

typedef PenLook = ({
  TextStyle style,
  TextAlign align,
  String hint,
  Color hintColor,
  Color ink,
});

class PenField extends StatelessWidget {
  const PenField({
    required this.fieldKey,
    required this.pen,
    required this.focus,
    required this.look,
    required this.changed,
    required this.back,
    required this.lines,
    required this.room,
    this.most,
    this.label,
    this.menu,
    super.key,
  });
  final GlobalKey fieldKey;
  final PenController pen;
  final FocusNode focus;
  final PenLook look;
  final ValueChanged<String> changed, lines;
  final VoidCallback back;
  final EdgeInsets room;
  final int? most;
  final String? label;
  final List<ContextMenuButtonItem> Function(EditableTextState field)? menu;

  static EditableTextState? stateOf(GlobalKey key) =>
      switch (key.currentState) {
        final TextSelectionGestureDetectorBuilderDelegate field =>
          field.editableTextKey.currentState,
        _ => null,
      };

  @override
  Widget build(BuildContext context) => Stack(
    children: [
      Semantics(
        container: kIsWeb,
        label: label,
        child: TextField(
          key: fieldKey,
          controller: pen,
          focusNode: focus,
          onChanged: (_) => changed(pen.words),
          style: look.style,
          strutStyle: penStrut(look.style),
          textAlign: look.align,
          cursorColor: look.ink,
          cursorWidth: 2,
          cursorRadius: const Radius.circular(2),
          cursorHeight: (look.style.fontSize ?? 18) * 1.16,
          keyboardType: TextInputType.multiline,
          textInputAction: TextInputAction.newline,
          textCapitalization: TextCapitalization.sentences,
          maxLines: null,
          scrollPhysics: const NeverScrollableScrollPhysics(),
          scrollPadding: room,
          inputFormatters: [
            PenKeys(pen, back: back, lines: lines),
            LengthLimitingTextInputFormatter((most ?? 20000) + pen.hidden),
          ],
          contextMenuBuilder: (context, field) =>
              AdaptiveTextSelectionToolbar.buttonItems(
                anchors: field.contextMenuAnchors,
                buttonItems: [
                  ...field.contextMenuButtonItems,
                  ...?menu?.call(field),
                ],
              ),
          decoration: const InputDecoration.collapsed(hintText: null),
        ),
      ),
      Positioned.fill(
        child: IgnorePointer(
          child: ExcludeSemantics(
            child: ListenableBuilder(
              listenable: pen,
              builder: (context, _) => pen.words.isEmpty
                  ? Text(
                      look.hint,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      textAlign: look.align,
                      style: look.style.copyWith(color: look.hintColor),
                      strutStyle: penStrut(look.style),
                    )
                  : const SizedBox.shrink(),
            ),
          ),
        ),
      ),
    ],
  );
}

class StillWords extends StatelessWidget {
  const StillWords(
    this.text,
    this.marks,
    this.look, {
    required this.link,
    this.tap,
    super.key,
  });
  final String text;
  final List<Mark> marks;
  final PenLook look;
  final Color link;
  final void Function(int offset, String? href)? tap;

  void _tapped(BuildContext context, TapUpDetails details) {
    RenderObject? box = context.findRenderObject();
    while (box is! RenderParagraph && box != null) {
      RenderObject? child;
      box.visitChildren((next) => child ??= next);
      box = child;
    }
    if (box is! RenderParagraph) return tap?.call(text.length, null);
    final offset = box
        .getPositionForOffset(box.globalToLocal(details.globalPosition))
        .offset
        .clamp(0, text.length);
    final mark = marks.where((mark) => mark.end > offset).firstOrNull;
    tap?.call(offset, switch (mark?.look['href']) {
      final String href => href,
      _ => null,
    });
  }

  @override
  Widget build(BuildContext context) {
    final words = Padding(
      padding: const EdgeInsets.only(right: penEnd),
      child: SizedBox(
        width: double.infinity,
        child: text.isEmpty
            ? Text(
                look.hint,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                textAlign: look.align,
                style: look.style.copyWith(color: look.hintColor),
                strutStyle: penStrut(look.style),
              )
            : Text.rich(
                TextSpan(
                  style: look.style,
                  children: markedSpans(text, marks, look.style, link),
                ),
                textAlign: look.align,
                strutStyle: penStrut(look.style),
              ),
      ),
    );
    if (tap == null) return words;
    return Builder(
      builder: (context) => GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTapUp: (details) => _tapped(context, details),
        child: words,
      ),
    );
  }
}
