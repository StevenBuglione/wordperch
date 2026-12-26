import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../domain/text_anchor.dart';
import '../../../kit.dart';
import '../../focus/word.dart';
import '../said.dart';
import 'letters.dart';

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

  static const _near = 44.0, _between = 34.0, _leading = 1.3, _roomy = 58.0;
  static final _edge = RegExp(r'[\p{L}\p{N}]', unicode: true);

  late final TextPainter _now;
  TextPainter? _before, _after, _gold;
  bool _broken = false;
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
            style: TextStyle(color: _broken ? golden : const Color(0x00000000)),
          ),
          TextSpan(text: said.substring(mark.end)),
        ],
      ],
    );
    var now = _lay(sentence());
    final beside = 2 * (_between + scaler.scale(_near) * _leading);
    bool crowded() => points > _roomy && now.height > area.height - beside;
    while (crowded() || now.height > area.height && points > 30) {
      points -= 4;
      now.dispose();
      now = _lay(sentence());
    }
    if (mark != null) {
      final boxes = _boxes(now, mark);
      _broken = boxes.any((box) => (box.top - boxes.first.top).abs() > 1);
      if (_broken) {
        now.dispose();
        now = _lay(sentence());
      }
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
    final box = _boxes(now, mark).first;
    _box = box.shift(Offset(area.left, _top));
    if (_broken) return;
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
  }

  static List<Rect> _boxes(TextPainter painter, ReadRange mark) => [
    for (final box in painter.getBoxesForSelection(
      TextSelection(baseOffset: mark.start, extentOffset: mark.end),
    ))
      box.toRect(),
  ];

  TextPainter? _beside(String said, double room, {required bool fromEnd}) {
    final style = type(
      _near,
      book: true,
      height: _leading,
    ).copyWith(color: ink.withValues(alpha: TvSaid.waiting));
    var words = said.split(' ');
    var cut = false;
    while (!cut || words.length > 2) {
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

  Offset get heart => _box.isEmpty ? area.center : _box.center;

  double get top => _top;
  double get height => _now.height;
  int get neighbours => [_before, _after].nonNulls.length;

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

typedef _Mark = ({TextPainter sign, Offset start, Offset end, double scale});

typedef _Letter = ({
  TextPainter from,
  TextPainter to,
  Offset start,
  Offset end,
});

class PausedFlight {
  PausedFlight(PausedWord word, Size screen, this.scene, {double density = 1}) {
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
    if (_letters.isEmpty) return;
    _sheet = LetterSheet([
      for (final one in _letters) ...[
        (sign: one.from, grain: 1),
        (sign: one.to, grain: _finer),
      ],
      for (final mark in _marks) (sign: mark.sign, grain: 1),
    ], density);
  }

  final PauseScene scene;
  late final TextPainter _from;
  late final Offset _start;
  final _letters = <_Letter>[], _marks = <_Mark>[];

  LetterSheet? _sheet;

  static const _waist = .84, _finer = 1.5;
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
    _follow(said, skipped, kept.length, worn, scaler);
  }

  static double _shrinks(_Letter one) =>
      one.to.text!.style!.fontSize! / one.from.text!.style!.fontSize! * _waist;

  void _follow(
    String said,
    int from,
    int length,
    TextStyle Function(int at) worn,
    TextScaler scaler,
  ) {
    final line = _from.computeDistanceToActualBaseline(TextBaseline.alphabetic);
    for (var i = 0; i < said.length; i++) {
      if (i >= from && i < from + length) continue;
      final box = _from
          .getBoxesForSelection(
            TextSelection(baseOffset: i, extentOffset: i + 1),
          )
          .firstOrNull
          ?.toRect();
      if (box == null) continue;
      final beside = i < from ? _letters.first : _letters.last;
      final scale = _shrinks(beside);
      final start = _start + Offset(box.center.dx, line);
      _marks.add((
        sign: _one(TextSpan(text: said[i], style: worn(i)), scaler),
        start: start,
        end: beside.end + (start - beside.start) * scale,
        scale: scale,
      ));
    }
  }

  static double _part(double t, double from, double to) =>
      ((t - from) / (to - from)).clamp(0.0, 1.0);

  void paint(Canvas canvas, Size size, double t) {
    final screen = Offset.zero & size;
    final sheet = _sheet;
    if (sheet == null) {
      _faded(canvas, screen, 1 - _part(t, 0, .35), () {
        _from.paint(canvas, _start);
      });
      return _faded(canvas, screen, _part(t, .3, .7), () {
        scene.paintGold(canvas);
      });
    }
    final moved = Curves.easeInOutCubicEmphasized.transform(t);
    Offset spot(Offset from, Offset to) => Offset.lerp(from, to, moved)!;
    double worn(double from, double to) => from + (to - from) * moved;
    sheet.draw(canvas, [
      for (final (i, mark) in _marks.indexed)
        (
          letter: 2 * _letters.length + i,
          at: spot(mark.start, mark.end),
          scale: worn(1, mark.scale),
          strength: 1 - _part(t, 0, .2),
        ),
      for (final (i, one) in _letters.indexed)
        (
          letter: 2 * i,
          at: spot(one.start, one.end),
          scale: worn(1, _shrinks(one)),
          strength: 1 - _part(t, .2, .36),
        ),
      for (final (i, one) in _letters.indexed)
        (
          letter: 2 * i + 1,
          at: spot(one.start, one.end),
          scale: worn(1 / _shrinks(one), 1),
          strength: _part(t, .12, .28),
        ),
    ]);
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
    _sheet?.dispose();
    _from.dispose();
    for (final mark in _marks) {
      mark.sign.dispose();
    }
    for (final one in _letters) {
      one.from.dispose();
      one.to.dispose();
    }
  }
}

class PausePainter extends CustomPainter {
  PausePainter(this.scene, this.flight, this.open, {this.slides})
    : super(repaint: open);
  final double? slides;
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
    if (slides case final from?) return _slid(canvas, size, t, from);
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

  void _slid(Canvas canvas, Size size, double t, double from) {
    final box = Offset.zero & size;
    PausedFlight._faded(canvas, box, PausedFlight._part(t, 0, .25), () {
      canvas
        ..save()
        ..translate(
          0,
          from * (1 - Curves.easeInOutCubicEmphasized.transform(t)),
        );
      scene
        ..paintWords(canvas)
        ..paintGold(canvas);
      canvas.restore();
    });
  }

  @override
  bool shouldRepaint(PausePainter old) =>
      old.slides != slides ||
      old.scene != scene ||
      old.flight != flight ||
      old.open != open;
}
