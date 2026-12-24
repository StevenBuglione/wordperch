import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../../reader/perch/palette.dart';
import '../../reader/perch/shapes.dart';
import '../../reader/perch/stage.dart';
import 'bird.dart';
import 'facts.dart';
import 'sky.dart';

typedef PerchWords = ({String first, String second, int at, bool gold});

PerchWords perchWords(HomeState state) => switch (state) {
  HomeState.fine => (first: 'Everything’s', second: 'fine.', at: 1, gold: true),
  HomeState.update => (
    first: 'A new version',
    second: 'is here.',
    at: 6,
    gold: true,
  ),
  HomeState.trouble => (
    first: 'The last backup',
    second: 'didn’t finish.',
    at: 13,
    gold: false,
  ),
  HomeState.fresh => (
    first: 'Your server',
    second: 'is ready.',
    at: 8,
    gold: true,
  ),
};

class WordPerchLine extends StatefulWidget {
  const WordPerchLine(
    this.facts, {
    required this.palette,
    required this.style,
    super.key,
  });
  final HomeFacts facts;
  final PerchPalette palette;
  final TextStyle style;

  static const largest = 66.0;

  @override
  State<WordPerchLine> createState() => _WordPerchLineState();
}

class _WordPerchLineState extends State<WordPerchLine> {
  late Stage _stage = Stage(widget.palette);

  @override
  void didUpdateWidget(WordPerchLine old) {
    super.didUpdateWidget(old);
    if (old.palette == widget.palette) return;
    _stage.dispose();
    _stage = Stage(widget.palette);
  }

  @override
  void dispose() {
    _stage.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) {
      final words = perchWords(widget.facts.state);
      final probe = _line(words.first, widget.style, 100);
      final size = math.min(
        WordPerchLine.largest,
        100 * room.maxWidth / (probe.width + 4),
      );
      probe.dispose();
      final painter = _WordPainter(
        words,
        widget.facts,
        _stage,
        widget.style,
        size,
      );
      return Semantics(
        header: true,
        label: '${words.first} ${words.second}',
        child: CustomPaint(
          size: Size(room.maxWidth, painter.tall),
          painter: painter,
        ),
      );
    },
  );
}

TextPainter _line(String words, TextStyle style, double size) => TextPainter(
  text: TextSpan(
    text: words,
    style: style.copyWith(fontSize: size, height: 1),
  ),
  textDirection: TextDirection.ltr,
)..layout();

class _WordPainter extends CustomPainter {
  const _WordPainter(this.words, this.facts, this.stage, this.style, this.size);
  final PerchWords words;
  final HomeFacts facts;
  final Stage stage;
  final TextStyle style;
  final double size;

  static const birdTall = 128.0, sink = 7.0, reach = 40.0;
  double get _first => birdTall + size * .62;
  double get _second => _first + size * .98;
  double get tall => _second + size * .3;

  @override
  void paint(Canvas canvas, Size room) {
    final foot = _letters(canvas, words.first, _first, perch: words.at);
    _letters(canvas, words.second, _second);
    _light(canvas, room, foot);
    _bird(canvas, Offset(foot, _first - size * (words.gold ? .2 : .26)));
  }

  double _letters(Canvas canvas, String line, double base, {int? perch}) {
    final whole = _line(line, style, size);
    Rect box(int at) => whole
        .getBoxesForSelection(
          TextSelection(baseOffset: at, extentOffset: at + 1),
        )
        .first
        .toRect();
    final foot = perch == null ? -999.0 : box(perch).center.dx;
    for (var i = 0; i < line.length; i++) {
      if (line[i] == ' ') continue;
      final held = box(i);
      final gold = i == perch && words.gold;
      final letter = _line(
        line[i],
        gold ? _golden(style, held.size) : style,
        size,
      );
      final off = (held.center.dx - foot) / reach;
      final down = words.gold ? sink * math.exp(-off * off) : 0.0;
      canvas
        ..save()
        ..translate(held.center.dx, base + down)
        ..rotate(words.gold && i != perch ? -off * down * .006 : 0);
      letter.paint(
        canvas,
        Offset(
          -held.width / 2,
          -letter.computeDistanceToActualBaseline(TextBaseline.alphabetic),
        ),
      );
      canvas.restore();
      letter.dispose();
    }
    whole.dispose();
    return foot;
  }

  TextStyle _golden(TextStyle style, Size letter) => TextStyle(
    fontFamily: style.fontFamily,
    fontVariations: style.fontVariations,
    fontWeight: style.fontWeight,
    letterSpacing: style.letterSpacing,
    foreground: Paint()
      ..shader = LinearGradient(
        colors: stage.palette.dark
            ? const [
                Color(0xffdf9433),
                Color(0xfffff095),
                Color(0xfff0b44c),
                Color(0xffffe27c),
                Color(0xffe09a38),
              ]
            : const [
                Color(0xffb86d10),
                Color(0xffe9ae3c),
                Color(0xffc47a18),
                Color(0xffe6a834),
                Color(0xffb86d10),
              ],
      ).createShader(Offset.zero & Size(letter.width, letter.height)),
  );

  void _bird(Canvas canvas, Offset foot) {
    final at = onStage(const Offset(516, 749));
    const scale = birdTall / (749 - 270) / logoScale * .97;
    canvas
      ..save()
      ..translate(foot.dx, foot.dy + (words.gold ? sink : 0))
      ..scale(scale)
      ..translate(-at.dx, -at.dy);
    stage
      ..canvas = canvas
      ..paintBird(
        BirdLook(
          asleep: facts.late ? 1 : 0,
          facing: facts.state == HomeState.trouble ? 1 : 0,
          letter: facts.state == HomeState.update ? 1 : 0,
        ),
      );
    canvas.restore();
  }

  void _light(Canvas canvas, Size room, double foot) {
    final at = Offset(foot > room.width * .42 ? 34 : room.width - 38, 58);
    final ink = style.color!;
    final sky = HomeSky(facts.now, dark: stage.palette.dark);
    if (sky.night) {
      sky.paintMoon(
        canvas,
        at,
        1,
        size: 23,
        glow: false,
        lit: stage.palette.dark ? ink : const Color(0xfffffcf4),
        shade: ink.withValues(alpha: stage.palette.dark ? .16 : .84),
      );
      canvas.drawCircle(
        at,
        23,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.4
          ..color = ink.withValues(alpha: stage.palette.dark ? .3 : .84),
      );
      return;
    }
    final line = Paint()
      ..strokeWidth = 1.6
      ..strokeCap = StrokeCap.round
      ..color = ink.withValues(alpha: .62);
    final low = facts.now.hour < 8 || facts.now.hour >= 17;
    if (low) {
      canvas
        ..drawLine(at + const Offset(-36, 9), at + const Offset(36, 9), line)
        ..save()
        ..clipRect(
          Rect.fromLTRB(at.dx - 50, at.dy - 60, at.dx + 50, at.dy + 5),
        );
    }
    canvas.drawCircle(
      at,
      13,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.6
        ..color = line.color,
    );
    for (var i = 0; i < 24; i++) {
      final along = Offset.fromDirection(i * math.pi / 12);
      canvas.drawLine(at + along * 19, at + along * (i.isEven ? 33 : 26), line);
    }
    if (low) canvas.restore();
  }

  @override
  bool shouldRepaint(_WordPainter old) =>
      old.facts != facts ||
      old.stage != stage ||
      old.style != style ||
      old.size != size;
}
