import 'dart:math' as math;

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import 'anchors.dart';
import 'glide.dart';
import 'look.dart';
import 'passage.dart';

typedef _Word = ({String text, Rect small, Offset large, TextPainter type});

class PassageType {
  PassageType({
    required this.look,
    required this.size,
    required TextScaler scaler,
    required String heading,
    required String words,
    required String quote,
    String? echo,
    String? echoFrom,
  }) {
    TextPainter lay(String text, TextStyle style, double wide) => TextPainter(
      text: TextSpan(text: text, style: style),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
    )..layout(maxWidth: wide);
    final wide = size.width - StageLook.margin * 2;
    title = lay(heading, look.spoken(34), wide);
    page = lay(words, look.page(), wide);
    final found = quote.isEmpty ? -1 : words.indexOf(quote);
    final parts = quote.split(' ').where((w) => w.isNotEmpty).toList();
    final room = echo == null ? size.height * .72 : size.height * .42;
    final large = fitted(quoteSize(quote.length), room, (at) {
      final probe = lay(quote, look.spoken(at), wide);
      final tall = probe.height;
      probe.dispose();
      return tall;
    });
    final set = lay(quote, look.spoken(large), wide);
    final top = echo == null
        ? math.max(8, (size.height * .46) - set.height / 2).toDouble()
        : 26.0;
    final Rect anchor;
    if (found >= 0) {
      final boxes = page.getBoxesForSelection(
        TextSelection(baseOffset: found, extentOffset: found + quote.length),
      );
      anchor = boxes
          .map((box) => box.toRect())
          .reduce((a, b) => a.expandToInclude(b));
    } else {
      anchor = Rect.fromLTWH(0, 0, wide, 40);
    }
    pageTop = title.height + 26;
    final wanted = size.height * .42 - anchor.center.dy;
    shift = math.min(0, wanted - pageTop);
    var at = 0;
    for (final part in parts) {
      final start = quote.indexOf(part, at);
      at = start + part.length;
      final place = set.getBoxesForSelection(
        TextSelection(baseOffset: start, extentOffset: at),
      );
      final small = found < 0
          ? const <TextBox>[]
          : page.getBoxesForSelection(
              TextSelection(
                baseOffset: found + start,
                extentOffset: found + at,
              ),
            );
      this.words.add((
        text: part,
        small: small.isEmpty
            ? anchor
            : small.first.toRect().shift(
                Offset(StageLook.margin, pageTop + shift),
              ),
        large:
            (place.isEmpty ? Offset.zero : place.first.toRect().topLeft) +
            Offset(StageLook.margin, top),
        type: lay(part, look.spoken(large), double.infinity),
      ));
    }
    quoteAnchor = (
      box: Offset(StageLook.margin, top) & set.size,
      text: quote,
      style: look.spoken(large),
      wide: wide,
    );
    ratio = look.page().fontSize! / large;
    set.dispose();
    if (echo != null) {
      this.echo = lay(echo, look.spoken(math.min(large, 28), look.first), wide);
      this.echoFrom = echoFrom == null
          ? null
          : lay(echoFrom, look.small(), wide);
      echoTop = math.min(
        size.height - this.echo!.height - 40,
        size.height * .56,
      );
    }
  }

  final StageLook look;
  final Size size;
  final words = <_Word>[];
  late final StageAnchor quoteAnchor;
  late final TextPainter title, page;
  TextPainter? echo, echoFrom;
  late final double ratio, pageTop, shift;
  double echoTop = 0;

  String? wordAt(Offset at, {required bool lifted}) {
    for (final word in words) {
      final area = lifted ? word.large & word.type.size : word.small;
      if (area.inflate(6).contains(at)) return word.text;
    }
    return null;
  }

  void dispose() {
    title.dispose();
    page.dispose();
    echo?.dispose();
    echoFrom?.dispose();
    for (final word in words) {
      word.type.dispose();
    }
  }
}

class PassagePainter extends CustomPainter {
  PassagePainter(
    this.set,
    this.glide,
    this.look, {
    required this.carried,
    required this.hint,
  }) : super(repaint: glide.clock);
  final bool carried;
  final String hint;
  final PassageType set;
  final Glide<Object> glide;
  final StageLook look;

  void _faded(
    Canvas canvas,
    Rect area,
    double alpha,
    VoidCallback draw, {
    bool apart = false,
  }) {
    if (alpha <= .004) return;
    if (alpha >= .996 && !apart) return draw();
    canvas.saveLayer(
      area,
      Paint()..color = Colors.white.withValues(alpha: alpha),
    );
    draw();
    canvas.restore();
  }

  @override
  void paint(Canvas canvas, Size size) {
    final page = glide.of('page'), dim = glide.of('dim');
    final lift = glide.of('lift'), echo = glide.of('echo');
    final whole = Offset.zero & size;
    canvas
      ..save()
      ..clipRect(whole);
    final rest = page * (1 - .74 * dim) * (1 - lift);
    _faded(canvas, whole, rest, () {
      set.title.paint(
        canvas,
        Offset(StageLook.margin, set.shift + 14 * (1 - page)),
      );
      set.page.paint(
        canvas,
        Offset(StageLook.margin, set.pageTop + set.shift + 14 * (1 - page)),
      );
    });
    if (dim > 0 && !carried) {
      for (final (i, word) in set.words.indexed) {
        final lag = i / math.max(1, set.words.length) * .3;
        final own = ((lift - lag * (1 - lift)) / 1).clamp(0.0, 1.0);
        final scale = set.ratio + (1 - set.ratio) * own;
        final small = Offset(
          word.small.left,
          word.small.center.dy - word.type.height * set.ratio / 2,
        );
        final at = Offset.lerp(small, word.large, own)!;
        final strong = glide.of(i, 1), marked = glide.of((i,));
        final alpha = dim * (1 - lift * (1 - strong));
        final area = at & (word.type.size * scale);
        _faded(canvas, area.inflate(8), alpha, () {
          canvas
            ..save()
            ..translate(at.dx, at.dy)
            ..scale(scale);
          word.type.paint(canvas, Offset.zero);
          if (marked > .01) {
            canvas.drawRect(
              (Offset.zero & word.type.size).inflate(6),
              Paint()
                ..blendMode = BlendMode.srcATop
                ..color = look.first.withValues(alpha: marked),
            );
          }
          canvas.restore();
        }, apart: marked > .01);
      }
    }
    if (set.echo case final other? when echo > 0) {
      _faded(canvas, whole, echo, () {
        final y = set.echoTop + 20 * (1 - echo);
        set.echoFrom?.paint(
          canvas,
          Offset(StageLook.margin, y - set.echoFrom!.height - 10),
        );
        other.paint(canvas, Offset(StageLook.margin, y));
      });
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(PassagePainter old) =>
      old.set != set || old.look != look || old.carried != carried;

  @override
  SemanticsBuilderCallback get semanticsBuilder =>
      (size) => [
        CustomPainterSemantics(
          rect: Offset.zero & size,
          properties: SemanticsProperties(
            label: set.words.map((w) => w.text).join(' '),
            hint: hint,
            textDirection: TextDirection.ltr,
          ),
        ),
      ];
}
