import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../domain/address_lines.dart';
import 'worded_end.dart';

const smallestWords = 11.0;

class Unbroken extends SingleChildRenderObjectWidget {
  const Unbroken({required Widget super.child, this.line = false, super.key});
  final bool line;

  static Widget of(BuildContext context, Widget words) =>
      stacksRows(context) ? Unbroken(child: words) : words;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderUnbroken(MediaQuery.textScalerOf(context), line: line);

  @override
  void updateRenderObject(BuildContext context, RenderObject renderObject) =>
      (renderObject as _RenderUnbroken).scaler = MediaQuery.textScalerOf(
        context,
      );
}

class _RenderUnbroken extends RenderProxyBox {
  _RenderUnbroken(this._scaler, {required this.line});
  final bool line;
  TextScaler _scaler;
  set scaler(TextScaler value) {
    if (value == _scaler) return;
    _scaler = value;
    markNeedsLayout();
  }

  InlineSpan? _whole, _parted;

  RenderParagraph? get _words {
    RenderObject? found = child;
    while (found != null && found is! RenderParagraph) {
      RenderObject? next;
      found.visitChildren((inner) => next ??= inner);
      found = next;
    }
    return found as RenderParagraph?;
  }

  double _widest(RenderParagraph words, TextScaler scaler) {
    invokeLayoutCallback<BoxConstraints>((_) => words.textScaler = scaler);
    if (line) return words.getMaxIntrinsicWidth(double.infinity);
    return _betweenBreaks(words) ?? words.getMinIntrinsicWidth(double.infinity);
  }

  double? _betweenBreaks(RenderParagraph words) {
    final span = words.text;
    if (span is! TextSpan || span.children != null) return null;
    final said = span.text ?? '';
    if (!said.contains(lineBreak)) return null;
    final painter = TextPainter(
      text: TextSpan(text: said.replaceAll(lineBreak, ' '), style: span.style),
      textDirection: words.textDirection,
      textScaler: words.textScaler,
    )..layout();
    final widest = painter.minIntrinsicWidth;
    painter.dispose();
    return widest;
  }

  void _say(RenderParagraph words, InlineSpan said) =>
      invokeLayoutCallback<BoxConstraints>((_) => words.text = said);

  void _fit(RenderParagraph words) {
    if (_whole case final whole? when identical(words.text, _parted)) {
      _say(words, whole);
    }
    _whole = _parted = null;
    final room = constraints.maxWidth;
    var wide = _widest(words, _scaler);
    if (wide <= room) return;
    final size = words.text.style?.fontSize ?? 14;
    var scale = _scaler.scale(size) / size;
    final least = math.min(
      scale,
      math.max(line ? 0.0 : 1.0, smallestWords / size),
    );
    for (var tries = 0; tries < 4 && wide > room && scale > least; tries++) {
      scale = math.max(least, scale * (room - .5) / wide);
      wide = _widest(words, TextScaler.linear(scale));
    }
    if (line || wide <= room) return;
    final whole = words.text;
    final parted = Hyphens(words, room).within(whole);
    if (parted == null) return;
    _whole = whole;
    _parted = parted;
    _say(words, parted);
  }

  @override
  void performLayout() {
    if (_words case final words?) _fit(words);
    final child = this.child!
      ..layout(constraints.copyWith(minHeight: 0), parentUsesSize: true);
    size = constraints.constrain(child.size);
  }
}

class Hyphens {
  Hyphens(RenderParagraph words, this.room)
    : _painter = TextPainter(
        textDirection: words.textDirection,
        textScaler: words.textScaler,
        maxLines: 1,
      );
  final double room;
  final TextPainter _painter;

  static const _fewest = 3;
  static final _word = RegExp(
    r"(?<![^\s(“‘\u200b-])[\p{L}\p{M}'’]{6,}(?=[\p{P}]*(?:\s|\u200b|$))",
    unicode: true,
  );

  TextSpan? within(InlineSpan span) {
    if (span is! TextSpan || span.children != null) return null;
    final words = span.text ?? '';
    final said = words.replaceAllMapped(
      _word,
      (word) => _parts(word[0]!, span.style).join('-\u200b'),
    );
    _painter.dispose();
    return said == words
        ? null
        : TextSpan(
            text: said,
            style: span.style,
            semanticsLabel: span.semanticsLabel ?? words,
          );
  }

  bool _fits(String words, TextStyle? style) {
    _painter
      ..text = TextSpan(text: words, style: style)
      ..layout();
    return _painter.width <= room - 1;
  }

  List<String> _parts(String word, TextStyle? style) {
    final parts = <String>[];
    var left = word.characters;
    while (left.length > _fewest && !_fits('$left,', style)) {
      var take = left.length - 1;
      while (take > 1 && !_fits('${left.take(take)}-', style)) {
        take--;
      }
      final short = _fewest - (left.length - take);
      if (short > 0 && take - short >= _fewest) take -= short;
      parts.add('${left.take(take)}');
      left = left.skip(take);
    }
    return [...parts, '$left'];
  }
}
