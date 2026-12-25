import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../domain/text_anchor.dart';
import '../../../kit.dart';
import '../../focus/word.dart';
import '../said.dart';

typedef PausedWord = ({String text, WordMetrics metrics, bool phrase});

class PauseScene {
  PauseScene({
    required this.text,
    required this.sentences,
    required this.index,
    required this.word,
    required this.area,
    required this.scaler,
    required this.ink,
    this.golden = gold,
  }) {
    _set();
  }

  final String text;
  final List<ReadRange> sentences;
  final int index;
  final ReadRange? word;
  final Rect area;
  final TextScaler scaler;
  final Color ink, golden;

  static const _near = 44.0, _between = 34.0;
  static final _edge = RegExp(r'[\p{L}\p{N}]', unicode: true);

  late final TextPainter _now;
  TextPainter? _before, _after, _gold;
  late final double _top;
  Offset _goldAt = Offset.zero;
  Rect _box = Rect.zero;
  double _line = 0;

  String _said(ReadRange range) =>
      text.substring(range.start, range.end).replaceAll('\n', ' ').trimRight();

  ReadRange? _marked(ReadRange now) {
    final word = this.word;
    if (word == null || word.start < now.start || word.end > now.end) {
      return null;
    }
    var from = word.start, to = word.end;
    while (from < to && !_edge.hasMatch(text[from])) {
      from++;
    }
    while (to > from && !_edge.hasMatch(text[to - 1])) {
      to--;
    }
    return from < to
        ? (start: from - now.start, end: to - now.start)
        : (start: word.start - now.start, end: word.end - now.start);
  }

  TextPainter _lay(InlineSpan span) => TextPainter(
    text: span,
    textDirection: TextDirection.ltr,
    textScaler: scaler,
  )..layout(maxWidth: area.width);

  void _set() {
    final range = sentences[index];
    final said = _said(range);
    final mark = _marked(range);
    var points = TvSaid.size(said.length).clamp(0.0, 88.0);
    TextStyle style() => type(
      points,
      book: true,
      weight: FontWeight.w500,
      height: 1.2,
      tracking: -.8,
      color: ink,
    );
    TextSpan sentence() => TextSpan(
      style: style(),
      children: [
        if (mark == null)
          TextSpan(text: said)
        else ...[
          TextSpan(text: said.substring(0, mark.start)),
          TextSpan(
            text: said.substring(mark.start, mark.end),
            style: const TextStyle(color: Color(0x00000000)),
          ),
          TextSpan(text: said.substring(mark.end)),
        ],
      ],
    );
    var now = _lay(sentence());
    while (now.height > area.height && points > 30) {
      points -= 4;
      now.dispose();
      now = _lay(sentence());
    }
    _now = now;
    _top = area.top + math.max(0, (area.height - _now.height) / 2);
    final above = _top - area.top - _between;
    final below = area.bottom - _top - _now.height - _between;
    if (index > 0) {
      _before = _beside(_said(sentences[index - 1]), above, fromEnd: true);
    }
    if (index + 1 < sentences.length) {
      _after = _beside(_said(sentences[index + 1]), below, fromEnd: false);
    }
    if (mark == null) return;
    final box = _now
        .getBoxesForSelection(
          TextSelection(baseOffset: mark.start, extentOffset: mark.end),
        )
        .first
        .toRect();
    final one = _lay(
      TextSpan(
        text: said.substring(mark.start, mark.end),
        style: style().copyWith(color: golden),
      ),
    );
    _gold = one;
    _line = one.computeDistanceToActualBaseline(TextBaseline.alphabetic);
    final lines = _now.computeLineMetrics();
    final line = lines.firstWhere(
      (line) => box.center.dy < line.baseline + line.descent,
      orElse: () => lines.last,
    );
    _goldAt = Offset(box.left, line.baseline - _line);
    _box = box.shift(Offset(area.left, _top));
  }

  TextPainter? _beside(String said, double room, {required bool fromEnd}) {
    final style = type(
      _near,
      book: true,
      height: 1.3,
    ).copyWith(color: ink.withValues(alpha: TvSaid.waiting));
    var words = said.split(' ');
    var cut = false;
    while (words.length > 2) {
      final line = words.join(' ');
      final painter = _lay(
        TextSpan(
          text: !cut
              ? line
              : fromEnd
              ? '… $line'
              : '$line …',
          style: style,
        ),
      );
      if (painter.height <= room) return painter;
      painter.dispose();
      cut = true;
      words = fromEnd ? words.sublist(1) : words.sublist(0, words.length - 1);
    }
    return null;
  }

  Offset get heart => _gold == null ? area.center : _box.center;

  void paintWords(Canvas canvas) {
    _before?.paint(
      canvas,
      Offset(area.left, _top - _between - (_before?.height ?? 0)),
    );
    _now.paint(canvas, Offset(area.left, _top));
    _after?.paint(canvas, Offset(area.left, _top + _now.height + _between));
  }

  void paintGold(Canvas canvas) =>
      _gold?.paint(canvas, Offset(area.left, _top) + _goldAt);

  void dispose() {
    for (final one in [_now, _before, _after, _gold]) {
      one?.dispose();
    }
  }
}

typedef _Letter = ({
  TextPainter from,
  TextPainter to,
  Offset start,
  Offset end,
});

class PausedFlight {
  PausedFlight(PausedWord word, Size screen, this.scene) {
    final metrics = word.metrics;
    final points = metrics.size * (word.phrase ? .75 : 1);
    final size = metrics.measure(word.text, points, phrase: word.phrase);
    final room = screen.width - 2 * 24 - 4;
    final scale = [
      1.0,
      room / 2 / math.max(size.anchor, 1),
      room / 2 / math.max(size.right, 1),
      metrics.size * 1.5 / math.max(size.height, 1),
    ].reduce(math.min);
    final font = points * scale;
    final anchor = metrics.measure(word.text, font, phrase: word.phrase).anchor;
    final span = metrics.span(word.text, font, word.phrase);
    _from = _one(span, metrics.scaler);
    _start = Offset(
      screen.width / 2 - anchor,
      screen.height * .47 - _from.height / 2,
    );
    _split(word.text, span, metrics.scaler);
  }

  final PauseScene scene;
  late final TextPainter _from;
  late final Offset _start;
  final _letters = <_Letter>[], _marks = <(TextPainter, Offset)>[];

  static const _waist = .84;
  static final _joined = RegExp(
    r'^[\p{Script=Latin}\p{Script=Greek}\p{Script=Cyrillic}\p{N}\p{P}]+$',
    unicode: true,
  );

  static TextPainter _one(InlineSpan span, TextScaler scaler) => TextPainter(
    text: span,
    textDirection: TextDirection.ltr,
    textScaler: scaler,
    maxLines: 1,
  )..layout();

  void _split(String said, TextSpan span, TextScaler scaler) {
    final gold = scene._gold;
    final kept = gold?.plainText ?? '';
    final skipped = kept.isEmpty ? -1 : said.indexOf(kept);
    if (gold == null || skipped < 0 || !_joined.hasMatch(said)) return;
    final landing = Offset(scene.area.left, scene._top) + scene._goldAt;
    TextStyle worn(int at) => span.style!.merge(
      span.getSpanForPosition(TextPosition(offset: at))?.style,
    );
    for (var i = 0; i < said.length; i++) {
      if (i >= skipped && i < skipped + kept.length) continue;
      final box = _from
          .getBoxesForSelection(
            TextSelection(baseOffset: i, extentOffset: i + 1),
          )
          .firstOrNull;
      if (box == null) continue;
      _marks.add((
        _one(TextSpan(text: said[i], style: worn(i)), scaler),
        _start + Offset(box.left, 0),
      ));
    }
    var at = 0;
    for (final sign in kept.characters) {
      Rect? box(TextPainter painter, int from) => painter
          .getBoxesForSelection(
            TextSelection(baseOffset: from, extentOffset: from + sign.length),
          )
          .firstOrNull
          ?.toRect();
      final here = box(_from, skipped + at), there = box(gold, at);
      if (here == null || there == null) return _letters.clear();
      final from = _one(
        TextSpan(text: sign, style: worn(skipped + at)),
        scaler,
      );
      final to = _one(TextSpan(text: sign, style: gold.text!.style), scaler);
      _letters.add((
        from: from,
        to: to,
        start:
            _start +
            Offset(
              here.center.dx,
              _from.computeDistanceToActualBaseline(TextBaseline.alphabetic),
            ),
        end: landing + Offset(there.center.dx, scene._line),
      ));
      at += sign.length;
    }
  }

  static double _part(double t, double from, double to) =>
      ((t - from) / (to - from)).clamp(0.0, 1.0);

  void paint(Canvas canvas, Size size, double t) {
    final screen = Offset.zero & size;
    if (_letters.isEmpty) {
      _faded(canvas, screen, 1 - _part(t, 0, .35), () {
        _from.paint(canvas, _start);
      });
      return _faded(canvas, screen, _part(t, .3, .7), () {
        scene.paintGold(canvas);
      });
    }
    final moved = Curves.easeInOutCubicEmphasized.transform(t);
    void every(bool landing, double strength) => _faded(
      canvas,
      screen,
      strength,
      () {
        for (final one in _letters) {
          final painter = landing ? one.to : one.from;
          final whole =
              one.to.text!.style!.fontSize! /
              one.from.text!.style!.fontSize! *
              _waist;
          final scale = landing
              ? 1 / whole + (1 - 1 / whole) * moved
              : 1 + (whole - 1) * moved;
          final spot = Offset.lerp(one.start, one.end, moved)!;
          canvas
            ..save()
            ..translate(spot.dx, spot.dy)
            ..scale(scale);
          painter.paint(
            canvas,
            Offset(
              -painter.width / 2,
              -painter.computeDistanceToActualBaseline(TextBaseline.alphabetic),
            ),
          );
          canvas.restore();
        }
      },
    );
    _faded(canvas, screen, 1 - _part(t, 0, .16), () {
      for (final (mark, spot) in _marks) {
        mark.paint(canvas, spot);
      }
    });
    every(false, 1 - _part(t, .2, .36));
    every(true, _part(t, .12, .28));
  }

  static void _faded(
    Canvas canvas,
    Rect box,
    double strength,
    VoidCallback paint,
  ) {
    if (strength <= 0) return;
    if (strength >= 1) return paint();
    canvas.saveLayer(box, Paint()..color = Color.fromRGBO(0, 0, 0, strength));
    paint();
    canvas.restore();
  }

  void dispose() {
    _from.dispose();
    for (final (mark, _) in _marks) {
      mark.dispose();
    }
    for (final one in _letters) {
      one.from.dispose();
      one.to.dispose();
    }
  }
}

class PausePainter extends CustomPainter {
  PausePainter(this.scene, this.flight, this.open) : super(repaint: open);
  final PauseScene scene;
  final PausedFlight? flight;
  final Animation<double> open;

  @override
  void paint(Canvas canvas, Size size) {
    final t = open.value;
    if (t >= 1) {
      scene
        ..paintWords(canvas)
        ..paintGold(canvas);
      return;
    }
    final spread = Curves.easeOutCubic.transform(
      ((t - .4) / .6).clamp(0.0, 1.0),
    );
    if (spread > 0) {
      final frame = scene.area.inflate(60);
      canvas.saveLayer(frame, Paint());
      scene.paintWords(canvas);
      final reach = 120 + 1500 * spread;
      canvas
        ..drawRect(
          frame,
          Paint()
            ..blendMode = BlendMode.dstIn
            ..shader = RadialGradient(
              colors: [
                Color.fromRGBO(0, 0, 0, spread.clamp(0.0, 1.0)),
                Color.fromRGBO(0, 0, 0, spread * spread),
                const Color(0x00000000),
              ],
              stops: const [0, .55, 1],
            ).createShader(Rect.fromCircle(center: scene.heart, radius: reach)),
        )
        ..restore();
    }
    flight?.paint(canvas, size, t);
  }

  @override
  bool shouldRepaint(PausePainter old) =>
      old.scene != scene || old.flight != flight || old.open != open;
}
