import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/painting.dart';
import 'package:flutter/services.dart';
import 'package:wordperch_playground/domain/cover_check.dart';

typedef Painted = void Function(Canvas canvas, math.Random dice);

const _size = Size(600, 900);
const _words = [
  'harbour',
  'the',
  'lantern',
  'of',
  'a',
  'winter',
  'stone',
  'and',
  'river',
  'under',
  'she',
  'letters',
  'north',
  'in',
  'evening',
  'garden',
  'was',
  'to',
  'quiet',
  'glass',
  'mountain',
  'he',
  'had',
  'field',
  'salt',
  'orchard',
];

abstract final class SampleCovers {
  static const covers = <String, Painted>{
    'white, title only': _whiteTitle,
    'white, rules and border': _ruled,
    'white, line drawing': _lineArt,
    'cream series': _series,
    'large type': _bigType,
    'title and a short text': _blurb,
  };
  static const pages = <String, Painted>{
    'page of prose': _prose,
    'chapter opening': _opener,
    'page of verse': _verse,
    'contents page': _contents,
    'empty page': _empty,
  };
  static const titlePages = <String, Painted>{'title page': _titlePage};

  static Future<Map<String, ui.Image>> art() async {
    final found = <String, ui.Image>{};
    Future<ui.Image> open(String path) async {
      final bytes = (await rootBundle.load(path)).buffer.asUint8List();
      return (await (await ui.instantiateImageCodec(
        bytes,
      )).getNextFrame()).image;
    }

    final manifest = await AssetManifest.loadFromAssetBundle(rootBundle);
    for (final path in manifest.listAssets()) {
      if (path.startsWith('assets/welcome/') && path.endsWith('.jpg')) {
        found[path] = await open(path);
      }
    }
    found['river-gate'] = await open('assets/river-gate.jpg');
    for (final sheet in ['library-review', 'more-jackets']) {
      final image = await open('assets/$sheet.jpg');
      final cell = Size(image.width / 3, image.height / 2);
      for (var i = 0; i < 6; i++) {
        final from = Offset(i % 3 * cell.width, i ~/ 3 * cell.height) & cell;
        found['$sheet $i'] = await _render(
          (canvas) => canvas.drawImageRect(
            image,
            from.deflate(3),
            Offset.zero & _size,
            Paint(),
          ),
        );
      }
    }
    return found;
  }

  static const treatments = ['as it is', 'grey', 'pale', 'on white'];

  static Future<ui.Image> treated(ui.Image image, String how) => _render((c) {
    _ground(c, const Color(0xffffffff));
    final whole = Rect.fromLTWH(0, 0, image.width + 0, image.height + 0);
    final paint = Paint()..filterQuality = FilterQuality.medium;
    if (how == 'grey' || how == 'pale') {
      final (scale, lift) = how == 'pale' ? (.22, 198.0) : (1.0, 0.0);
      final row = [.3 * scale, .59 * scale, .11 * scale, 0.0, lift];
      paint.colorFilter = ColorFilter.matrix([
        ...row,
        ...row,
        ...row,
        0,
        0,
        0,
        1,
        0,
      ]);
    }
    final to = Offset.zero & _size;
    c.drawImageRect(
      image,
      whole,
      how == 'on white' ? to.deflate(90) : to,
      paint,
    );
  });

  static Future<CoverCheck> check(ui.Image image) async {
    final small = await _render(
      (canvas) => canvas.drawImageRect(
        image,
        Rect.fromLTWH(0, 0, image.width + 0, image.height + 0),
        const Rect.fromLTWH(0, 0, 192, 288),
        Paint()..filterQuality = FilterQuality.medium,
      ),
      const Size(192, 288),
    );
    final pixels = await small.toByteData(
      format: ui.ImageByteFormat.rawStraightRgba,
    );
    small.dispose();
    return CoverCheck.read(pixels!, 192);
  }

  static Future<ui.Image> draw(Painted paint, int seed) =>
      _render((canvas) => paint(canvas, math.Random(seed)));

  static Future<ui.Image> _render(
    void Function(Canvas canvas) paint, [
    Size size = _size,
  ]) async {
    final record = ui.PictureRecorder();
    paint(Canvas(record));
    final picture = record.endRecording();
    final image = await picture.toImage(
      size.width.round(),
      size.height.round(),
    );
    picture.dispose();
    return image;
  }
}

void _ground(Canvas c, Color colour) =>
    c.drawRect(Offset.zero & _size, Paint()..color = colour);

Color _sheet(math.Random dice) => [
  const Color(0xffffffff),
  const Color(0xfffbfaf6),
  const Color(0xfff6f1e4),
  const Color(0xfff2f2f0),
][dice.nextInt(4)];

String _say(math.Random dice, int count) => [
  for (var i = 0; i < count; i++) _words[dice.nextInt(_words.length)],
].join(' ');

double _text(
  Canvas c,
  String words,
  double size,
  double top, {
  double left = 60,
  double? width,
  TextAlign align = TextAlign.center,
  double height = 1.2,
  Color colour = const Color(0xff1c1b1a),
  bool serif = true,
  int? lines,
}) {
  final painter = TextPainter(
    text: TextSpan(
      text: words,
      style: TextStyle(
        fontFamily: serif ? 'Newsreader' : 'Inter',
        fontSize: size,
        height: height,
        color: colour,
      ),
    ),
    textAlign: align,
    maxLines: lines,
    textDirection: TextDirection.ltr,
  )..layout(minWidth: width ?? 480, maxWidth: width ?? 480);
  painter.paint(c, Offset(left, top));
  final bottom = top + painter.height;
  painter.dispose();
  return bottom;
}

void _whiteTitle(Canvas c, math.Random dice) {
  _ground(c, _sheet(dice));
  final serif = dice.nextBool();
  final top = 80 + dice.nextInt(380) + 0.0;
  final size = 22.0 + dice.nextInt(70);
  _text(c, _say(dice, 1 + dice.nextInt(4)), size, top, serif: serif);
  _text(c, _say(dice, 2), 18.0 + dice.nextInt(16), 790, serif: serif);
}

void _ruled(Canvas c, math.Random dice) {
  _whiteTitle(c, dice);
  final line = Paint()
    ..style = PaintingStyle.stroke
    ..strokeWidth = 1.0 + dice.nextInt(4);
  final edge = 22.0 + dice.nextInt(20);
  for (var i = 0; i < 1 + dice.nextInt(3); i++) {
    c.drawRect((Offset.zero & _size).deflate(edge + i * 9), line);
  }
}

void _lineArt(Canvas c, math.Random dice) {
  _whiteTitle(c, dice);
  final line = Paint()
    ..style = PaintingStyle.stroke
    ..strokeWidth = 1.0 + dice.nextInt(3);
  final level = dice.nextBool();
  for (var i = 0; i < 14 + dice.nextInt(30); i++) {
    if (level) {
      final y = 340 + i * (6.0 + dice.nextInt(8));
      final path = Path()..moveTo(80, y);
      for (var x = 100.0; x <= 520; x += 20) {
        path.lineTo(x, y + dice.nextInt(16) - 8);
      }
      c.drawPath(path, line);
    } else {
      c.drawCircle(
        Offset(120.0 + dice.nextInt(360), 340.0 + dice.nextInt(360)),
        10.0 + dice.nextInt(90),
        line,
      );
    }
  }
}

void _series(Canvas c, math.Random dice) {
  _ground(c, const Color(0xfff6f1e4));
  var y = _text(c, _say(dice, 2).toUpperCase(), 20, 70);
  y = _text(c, _say(dice, 3), 40.0 + dice.nextInt(20), y + 90);
  y = _text(c, _say(dice, 6), 18, y + 20);
  _text(c, _say(dice, 3), 16, 780);
  _text(c, _say(dice, 2).toUpperCase(), 14, 820);
}

void _bigType(Canvas c, math.Random dice) {
  _ground(c, _sheet(dice));
  _text(
    c,
    _say(dice, 24),
    62.0 + dice.nextInt(50),
    50,
    left: 40,
    width: 520,
    align: TextAlign.left,
    height: 1.0 + dice.nextInt(3) / 10,
    serif: dice.nextBool(),
    lines: 11,
  );
}

void _blurb(Canvas c, math.Random dice) {
  _whiteTitle(c, dice);
  _text(c, _say(dice, 20 + dice.nextInt(22)), 20, 600, lines: 7);
}

void _prose(Canvas c, math.Random dice) => _page(c, dice, 50);

double _page(Canvas c, math.Random dice, double top, [int count = 900]) {
  if (top == 50) _ground(c, _sheet(dice));
  final edge = 44.0 + dice.nextInt(50);
  final size = 15.0 + dice.nextInt(12);
  final leading = 1.2 + dice.nextInt(5) / 10;
  final room = ((840 - top) / size / leading).floor();
  return _text(
    c,
    [for (var i = 0; i < 9; i++) _say(dice, 30 + dice.nextInt(90))].join('\n'),
    size,
    top,
    left: edge,
    width: 600 - edge * 2,
    height: leading,
    align: dice.nextBool() ? TextAlign.justify : TextAlign.left,
    colour: Color.lerp(
      const Color(0xff000000),
      const Color(0xff777777),
      dice.nextDouble(),
    )!,
    lines: math.min(room, count),
  );
}

void _opener(Canvas c, math.Random dice) {
  _ground(c, _sheet(dice));
  _text(c, _say(dice, 2), 26.0 + dice.nextInt(14), 140);
  _page(c, dice, 250.0 + dice.nextInt(160));
}

void _verse(Canvas c, math.Random dice) {
  _ground(c, _sheet(dice));
  var y = _text(c, _say(dice, 2), 26, 60) + 20;
  final size = 17.0 + dice.nextInt(6);
  while (y < 760) {
    for (var i = 0; i < 4; i++) {
      y = _text(c, _say(dice, 5), size, y, left: 130, align: TextAlign.left);
    }
    y += size * 1.2;
  }
}

void _contents(Canvas c, math.Random dice) {
  _ground(c, _sheet(dice));
  var y = _text(c, 'Contents', 30, 80) + 30;
  for (var i = 0; i < 12 + dice.nextInt(10); i++) {
    _text(c, _say(dice, 3), 17, y, align: TextAlign.left);
    y = _text(c, '${i * 13 + 5}', 17, y, align: TextAlign.right) + 9;
  }
}

void _empty(Canvas c, math.Random dice) => _ground(c, _sheet(dice));

void _titlePage(Canvas c, math.Random dice) {
  _ground(c, _sheet(dice));
  var y = _text(c, _say(dice, 3).toUpperCase(), 40, 110);
  y = _text(c, _say(dice, 6), 18, y + 26);
  y = _text(c, 'by', 16, y + 60);
  _text(c, _say(dice, 2).toUpperCase(), 24, y + 8);
  _text(c, '${_say(dice, 4)}\n18${10 + dice.nextInt(89)}', 15, 770);
}
