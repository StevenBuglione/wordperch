import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../typography.dart';

typedef LineSpan = (int, int);

class _Word {
  _Word({
    required this.large,
    required this.small,
    required this.from,
    required this.to,
    required this.start,
  });
  final TextPainter large, small;
  final Offset from, to;
  final double start;
  bool strays = false;
}

class LineFlight {
  LineFlight({
    required this.passage,
    required this.lit,
    required this.ink,
    required this.width,
    required this.scaler,
    required this.direction,
    required this.smallSize,
    String? line,
    double lineSize = 0,
    double lineWidth = 0,
    Offset lineAt = Offset.zero,
    String? name,
    double nameSize = 0,
    Offset nameAt = Offset.zero,
  }) {
    _whole = _lay(passage, small(ink), room: width);
    height = _whole.height;
    final (from, to) = lit;
    final cuts = <LineSpan>[if (to > from) lit];
    if (name != null) {
      if (_find(name) case final found?) {
        cuts.add(found);
        _flyName(name, found, nameSize, nameAt);
      }
    }
    cuts.sort((a, b) => a.$1.compareTo(b.$1));
    _around = _cut(cuts);
    if (to <= from) return;
    final top = _spot(_whole, from, to);
    litTop = top.dy;
    litBottom = _whole
        .getBoxesForSelection(
          TextSelection(baseOffset: from, extentOffset: to),
          boxHeightStyle: ui.BoxHeightStyle.max,
        )
        .fold(top.dy, (most, box) => box.bottom > most ? box.bottom : most);
    middle = Offset(width / 2, (litTop + litBottom) / 2);
    final said = passage.substring(from, to);
    final shown = line ?? said;
    final before = shown.indexOf(said);
    final style = large(lineSize == 0 ? smallSize : lineSize, ink);
    final big = _lay(shown, style, room: lineWidth == 0 ? width : lineWidth);
    var n = 0;
    for (final word in RegExp(r'\S+').allMatches(said)) {
      final at = before < 0 ? word.start : before + word.start;
      _words.add(
        _Word(
          large: _lay(word[0]!, style),
          small: _lay(word[0]!, small(ink)),
          from: lineAt + _spot(big, at, at + word[0]!.length),
          to: _spot(_whole, from + word.start, from + word.end),
          start: n++ * .007,
        ),
      );
    }
    big.dispose();
    _stray();
  }

  final String passage;
  final LineSpan lit;
  final Color ink;
  final double width, smallSize;
  final TextScaler scaler;
  final TextDirection direction;
  final _words = <_Word>[];
  late final TextPainter _whole, _around;
  late final double height;
  Offset middle = Offset.zero;
  double litTop = 0, litBottom = 0;
  _Word? _name;

  static const rest = .66;

  static TextStyle large(double size, Color ink) => type(
    size,
    book: true,
    color: ink,
    height: 1.12,
    tracking: size * -.02,
    optical: true,
  );
  static TextStyle nameStyle(double size, Color ink) => type(
    size,
    weight: FontWeight.w700,
    color: ink,
    tracking: size * -.032,
    height: 1.1,
    optical: true,
  );
  TextStyle small(Color ink) =>
      type(smallSize, book: true, color: ink, height: 1.46, optical: true);

  TextPainter _lay(
    String words,
    TextStyle style, {
    double room = double.infinity,
    TextScaler? scaler,
  }) => _span(TextSpan(text: words, style: style), room, scaler);

  TextPainter _span(TextSpan span, double room, [TextScaler? scaler]) =>
      TextPainter(
        text: span,
        textDirection: direction,
        textScaler: scaler ?? this.scaler,
      )..layout(maxWidth: room);

  TextPainter _cut(List<LineSpan> cuts) {
    final seen = small(ink), hidden = small(ink.withValues(alpha: 0));
    final spans = <TextSpan>[];
    var at = 0;
    for (final (from, to) in cuts) {
      spans
        ..add(TextSpan(text: passage.substring(at, from), style: seen))
        ..add(TextSpan(text: passage.substring(from, to), style: hidden));
      at = to;
    }
    spans.add(TextSpan(text: passage.substring(at), style: seen));
    return _span(TextSpan(children: spans), width);
  }

  LineSpan? _find(String name) {
    for (final found in name.allMatches(passage)) {
      if (found.end <= lit.$1 || found.start >= lit.$2) {
        return (found.start, found.end);
      }
    }
    return null;
  }

  void _flyName(String name, LineSpan found, double size, Offset at) {
    _name = _Word(
      large: _lay(name, nameStyle(size, ink), scaler: TextScaler.noScaling),
      small: _lay(name, small(ink)),
      from: at,
      to: _spot(_whole, found.$1, found.$2),
      start: .12,
    );
  }

  void _stray() {
    var first = 0;
    while (first < _words.length) {
      var next = first + 1;
      while (next < _words.length &&
          _words[next].from.dy == _words[first].from.dy &&
          _words[next].to.dy == _words[first].to.dy) {
        next++;
      }
      if ((next - first) * 4 <= _words.length) {
        for (var i = first; i < next; i++) {
          _words[i].strays = true;
        }
      }
      first = next;
    }
    if (_words.where((word) => word.strays).length * 3 <= _words.length) return;
    for (final word in _words) {
      word.strays = false;
    }
  }

  static Offset _spot(TextPainter painter, int from, int to) {
    final boxes = painter.getBoxesForSelection(
      TextSelection(baseOffset: from, extentOffset: to),
      boxHeightStyle: ui.BoxHeightStyle.max,
    );
    return boxes.isEmpty
        ? Offset.zero
        : Offset(boxes.first.left, boxes.first.top);
  }

  void dispose() {
    _whole.dispose();
    _around.dispose();
    for (final word in [..._words, ?_name]) {
      word.large.dispose();
      word.small.dispose();
    }
  }
}

class FlightPainter extends CustomPainter {
  FlightPainter(
    this.flight, {
    this.fly = kAlwaysCompleteAnimation,
    this.around = kAlwaysCompleteAnimation,
    this.origin = Offset.zero,
    this.window,
  }) : super(repaint: Listenable.merge([fly, around]));
  final LineFlight flight;
  final Animation<double> fly, around;
  final Offset origin;
  final Rect? window;

  @override
  void paint(Canvas canvas, Size size) {
    canvas
      ..save()
      ..translate(origin.dx, origin.dy);
    _passage(canvas);
    _line(canvas);
    _named(canvas);
    canvas.restore();
  }

  void _passage(Canvas canvas) {
    final shown = around.value, f = flight;
    if (shown <= 0) return;
    final whole = Rect.fromLTWH(-4, -4, f.width + 8, f.height + 8);
    final reach =
        60 + 1.4 * whole.longestSide * Curves.easeOut.transform(shown);
    final light = Colors.black.withValues(alpha: LineFlight.rest * shown);
    canvas.save();
    if (window case final seen?) canvas.clipRect(seen.shift(-origin));
    canvas.saveLayer(whole, Paint());
    f._around.paint(canvas, Offset.zero);
    canvas
      ..drawRect(
        whole,
        Paint()
          ..blendMode = BlendMode.dstIn
          ..shader = ui.Gradient.radial(
            f.middle,
            reach,
            shown == 1
                ? [light, light, light]
                : [light, light, light.withValues(alpha: 0)],
            const [0, .55, 1],
          ),
      )
      ..restore()
      ..restore();
  }

  void _line(Canvas canvas) {
    final t = fly.value;
    final spread = 1 - .007 * flight._words.length.clamp(0, 60);
    for (final word in flight._words) {
      final here = ((t - word.start.clamp(0, .4)) / spread).clamp(0.0, 1.0);
      if (t >= 1 || here >= 1) {
        word.small.paint(canvas, word.to);
        continue;
      }
      if (word.strays) {
        _faded(canvas, word.large, word.from, 1, 1 - here / .22);
        _faded(canvas, word.small, word.to, 1, (here - .8) / .2);
        continue;
      }
      final gathered = Curves.easeInOutCubic.transform(
        (here * 1.7).clamp(0.0, 1.0),
      );
      final sunk = Curves.easeInOutCubic.transform(
        ((here - .28) / .72).clamp(0.0, 1.0),
      );
      final close = word.small.height / word.large.height;
      final scale = 1 + (_fit(word) - 1) * gathered;
      final drop = word.small.height * (1 - _fit(word) / close) / 2 * gathered;
      _scaled(
        canvas,
        word.large,
        Offset(
          word.from.dx + (word.to.dx - word.from.dx) * gathered,
          word.from.dy + (word.to.dy - word.from.dy) * sunk + drop,
        ),
        scale,
      );
    }
  }

  static double _fit(_Word word) => word.small.width / word.large.width;

  void _named(Canvas canvas) {
    final name = flight._name;
    if (name == null) return;
    final eased = Curves.easeInOutCubicEmphasized.transform(
      ((fly.value - name.start) / (1 - name.start)).clamp(0.0, 1.0),
    );
    if (eased <= 0) return;
    final at = Offset.lerp(name.from, name.to, eased)!;
    final scale = 1 + (_fit(name) - 1) * eased;
    _faded(canvas, name.large, at, scale, 1 - eased);
    _faded(canvas, name.small, at, scale / _fit(name), eased);
  }

  void _faded(
    Canvas canvas,
    TextPainter word,
    Offset at,
    double scale,
    double alpha,
  ) {
    if (alpha <= 0) return;
    if (alpha >= 1) return _scaled(canvas, word, at, scale);
    canvas.saveLayer(
      (at & word.size * scale).inflate(6),
      Paint()..color = Colors.black.withValues(alpha: alpha),
    );
    _scaled(canvas, word, at, scale);
    canvas.restore();
  }

  void _scaled(Canvas canvas, TextPainter word, Offset at, double scale) {
    canvas
      ..save()
      ..translate(at.dx, at.dy)
      ..scale(scale);
    word.paint(canvas, Offset.zero);
    canvas.restore();
  }

  @override
  bool shouldRepaint(FlightPainter old) =>
      old.flight != flight || old.origin != origin || old.window != window;
}
