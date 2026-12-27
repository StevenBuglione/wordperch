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
    final low = size.height < 430;
    final room = size.height * (echo == null ? .80 : .46);
    final from = echo == null || echoFrom == null
        ? null
        : lay(echoFrom, look.small(), wide);
    final between = from == null ? 14.0 : from.height + 24;
    double answered(double at) {
      if (echo == null) return 0;
      final probe = lay(echo, look.spoken(math.min(at, 36)), wide);
      final tall = probe.height;
      probe.dispose();
      return tall;
    }

    double most(double at) => echo == null
        ? room
        : math.min(room, size.height - 26 - between - answered(at));
    final large = fitted(
      echo == null ? heroSize(quote.length) : quoteSize(quote.length),
      0,
      (at) {
        final probe = lay(quote, look.spoken(at), wide);
        final tall = probe.minIntrinsicWidth > wide
            ? double.infinity
            : probe.height;
        probe.dispose();
        return tall - most(at);
      },
      least: low ? 13 : 18,
    );
    final set = lay(quote, look.spoken(large), wide);
    final top = echo == null
        ? math.max(8, (size.height * .48) - set.height / 2).toDouble()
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
            ? Rect.fromLTWH(
                StageLook.margin,
                anchor.top + pageTop + shift,
                0,
                anchor.height,
              )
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
      this.echo = lay(echo, look.spoken(math.min(large, 36), look.first), wide);
      this.echoFrom = from;
      echoTop = math.max(
        quoteAnchor.box.bottom + between,
        math.min(size.height - this.echo!.height - 40, size.height * .58),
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

  double pan(double Function(int word) marked) {
    if (echo != null) return 0;
    var sum = 0.0, middle = 0.0;
    for (final (i, word) in words.indexed) {
      final much = marked(i);
      sum += much;
      middle += much * (word.large.dy + word.type.height / 2);
    }
    if (sum <= .001) return 0;
    final box = quoteAnchor.box;
    final up = math.min(0.0, size.height - 8 - box.bottom);
    final free = math.max(0.0, box.top - 8);
    final wanted = size.height * .44 - middle / sum;
    return wanted.clamp(math.min(up, -free), free) * math.min(1, sum);
  }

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
    required this.ask,
  }) : super(repaint: glide.clock);
  final bool carried;
  final String? hint;
  final VoidCallback? ask;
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
    final whole = Rect.fromLTRB(0, -size.height, size.width, size.height * 2);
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
      final pan = set.pan((i) => glide.of((i,)));
      for (final (i, word) in set.words.indexed) {
        final lag = i / math.max(1, set.words.length) * .3;
        final own = ((lift - lag * (1 - lift)) / 1).clamp(0.0, 1.0);
        final tight = word.small.width > 0 && word.type.width > 0
            ? (word.small.width / word.type.width).clamp(.2, 1.0)
            : set.ratio;
        final scale = tight + (1 - tight) * own;
        final small = Offset(
          word.small.left,
          word.small.center.dy - word.type.height * tight / 2,
        );
        final at = Offset.lerp(small, word.large.translate(0, pan), own)!;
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
            button: ask != null,
            onTap: ask,
            textDirection: TextDirection.ltr,
          ),
        ),
      ];
}
