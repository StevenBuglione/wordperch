import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'vignette.dart';

class TileGrid extends StatelessWidget {
  const TileGrid({required this.tiles, required this.open, super.key});
  final List<Fields> tiles;
  final ValueChanged<String> open;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => Wrap(
      spacing: 12,
      runSpacing: 12,
      children: [
        for (final (i, tile) in tiles.indexed)
          SizedBox(
            width: tile.flag('wide')
                ? box.maxWidth
                : ((box.maxWidth - 12) / 2).floorToDouble(),
            height: tile.flag('wide') ? 420 : 206,
            child: Entrance(
              delay: i * 70,
              child: _Tile(tile, () => open(tile.text('id'))),
            ),
          ),
      ],
    ),
  );
}

class _Tile extends StatefulWidget {
  const _Tile(this.tile, this.open);
  final Fields tile;
  final VoidCallback open;
  @override
  State<_Tile> createState() => _TileState();
}

class _TileState extends State<_Tile> {
  bool down = false;
  @override
  Widget build(BuildContext context) {
    final tile = widget.tile;
    final wide = tile.flag('wide');
    return Semantics(
      button: true,
      label: '${tile.text('title')}. ${tile.text('detail')}',
      excludeSemantics: true,
      child: GestureDetector(
        onTapDown: (_) => setState(() => down = true),
        onTapCancel: () => setState(() => down = false),
        onTapUp: (_) => setState(() => down = false),
        onTap: () {
          Haptics.press();
          widget.open();
        },
        child: AnimatedScale(
          scale: down ? .965 : 1,
          duration: motion(context, 170),
          curve: curve,
          child: ClipRRect(
            borderRadius: BorderRadius.circular(wide ? 30 : 26),
            child: Stack(
              fit: StackFit.expand,
              children: [
                wide ? Vignette(tile.text('art')) : _Art(tile.text('art')),
                if (wide)
                  const DecoratedBox(
                    decoration: BoxDecoration(
                      gradient: LinearGradient(
                        begin: Alignment.topCenter,
                        end: Alignment.bottomCenter,
                        colors: [Color(0x00000000), Color(0xe0000000)],
                        stops: [.42, 1],
                      ),
                    ),
                  ),
                Padding(
                  padding: EdgeInsets.all(wide ? 22 : 16),
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.end,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 2,
                    children: [
                      Text(
                        tile.text('title'),
                        style: type(
                          wide ? 33 : 17.5,
                          book: wide,
                          weight: wide ? FontWeight.w500 : FontWeight.w700,
                          tracking: wide ? -.7 : -.3,
                          height: 1.12,
                          optical: true,
                        ),
                      ),
                      Text(
                        tile.text('detail'),
                        maxLines: 2,
                        style: type(
                          wide ? 16.5 : 14,
                          color: const Color(0xffd9d3d8),
                          height: 1.28,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _Art extends StatelessWidget {
  const _Art(this.kind);
  final String kind;

  static const _washes = {
    'web': [Color(0xff43306e), Color(0xff17112b)],
    'quiz': [Color(0xffa83c30), Color(0xff330e12)],
    'fork': [Color(0xff1f5a6b), Color(0xff0a1c25)],
    'deck': [Color(0xff7d5a20), Color(0xff271a09)],
    'person': [Color(0xff8a3b62), Color(0xff280f1e)],
    'nights': [Color(0xff28446f), Color(0xff0c1527)],
    'covers': [Color(0xff34584a), Color(0xff0d1c17)],
    'ask': [Color(0xff4b4650), Color(0xff1b191e)],
  };

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      gradient: LinearGradient(
        begin: Alignment.topLeft,
        end: Alignment.bottomRight,
        colors: _washes[kind] ?? _washes['ask']!,
      ),
    ),
    child: Align(
      alignment: Alignment.topCenter,
      child: SizedBox(
        height: 132,
        width: double.infinity,
        child: kind == 'covers'
            ? const _Fan()
            : Ambient(
                seconds: 10,
                builder: (context, turn, _) =>
                    CustomPaint(painter: _ArtPainter(kind, turn)),
              ),
      ),
    ),
  );
}

class _Fan extends StatelessWidget {
  const _Fan();
  @override
  Widget build(BuildContext context) => Stack(
    alignment: Alignment.center,
    children: [
      for (final (cover, turn, x, y) in const [
        ('moby-dick', -.22, -38.0, 12.0),
        ('the-time-machine', .22, 38.0, 12.0),
        ('the-picture-of-dorian-gray', 0.0, 0.0, 2.0),
      ])
        Transform.translate(
          offset: Offset(x, y),
          child: Transform.rotate(
            angle: turn,
            child: Container(
              width: 66,
              height: 99,
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(6),
                image: DecorationImage(
                  image: AssetImage('assets/welcome/$cover.jpg'),
                  fit: BoxFit.cover,
                ),
                boxShadow: const [
                  BoxShadow(
                    color: Color(0x80000000),
                    blurRadius: 14,
                    offset: Offset(0, 6),
                  ),
                ],
              ),
            ),
          ),
        ),
    ],
  );
}

class _ArtPainter extends CustomPainter {
  _ArtPainter(this.kind, this.turn);
  final String kind;
  final double turn;

  @override
  void paint(Canvas canvas, Size size) {
    final c = size.center(const Offset(0, 4));
    final line = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.8
      ..strokeCap = StrokeCap.round
      ..color = const Color(0x80ffffff);
    final glow = Paint()
      ..color = const Color(0x55ffffff)
      ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 12);
    switch (kind) {
      case 'web':
        final stars = [
          for (final (i, (x, y, r)) in const [
            (0.0, 0.0, 14.0),
            (-52.0, -24.0, 9.0),
            (50.0, -32.0, 10.0),
            (56.0, 24.0, 8.0),
            (-40.0, 34.0, 10.0),
          ].indexed)
            (
              c +
                  Offset(
                    x + wave(turn, i * .2) * 3,
                    y + wave(turn, i * .33) * 3,
                  ),
              r,
            ),
        ];
        for (final (at, _) in stars.skip(1)) {
          canvas.drawLine(stars.first.$1, at, line);
        }
        canvas.drawLine(stars[1].$1, stars[4].$1, line);
        for (final (i, (at, r)) in stars.indexed) {
          canvas.drawCircle(at, r + 3, glow);
          canvas.drawCircle(
            at,
            r,
            Paint()
              ..color = const [
                Color(0xffffffff),
                Color(0xffff8fb1),
                Color(0xff9fc4ff),
                Color(0xffffd08a),
                Color(0xff8fe0b5),
              ][i],
          );
        }
      case 'quiz':
        _glyph(canvas, '?', c, 118, const Color(0xffffd9c9));
      case 'fork':
        for (var i = -1; i <= 1; i++) {
          final path = Path()
            ..moveTo(c.dx, c.dy + 46)
            ..cubicTo(
              c.dx,
              c.dy - 4,
              c.dx + i * 52,
              c.dy + 16,
              c.dx + i * 52,
              c.dy - 38,
            );
          canvas.drawPath(path, line..strokeWidth = 2.6);
          for (final m in path.computeMetrics()) {
            final t = (turn * 3 + i * .3 + 1) % 1;
            final at = m.getTangentForOffset(m.length * t)!.position;
            canvas.drawCircle(at, 9, glow);
            canvas.drawCircle(at, 4, Paint()..color = Colors.white);
          }
        }
      case 'deck':
        for (var i = 2; i >= 0; i--) {
          canvas.save();
          canvas.translate(c.dx, c.dy + 6);
          canvas.rotate((i - 1) * .2 + wave(turn) * .025 * (i - 1));
          final card = RRect.fromRectAndRadius(
            Rect.fromCenter(
              center: Offset((i - 1) * 24, 0),
              width: 62,
              height: 86,
            ),
            const Radius.circular(11),
          );
          canvas.drawRRect(
            card.shift(const Offset(0, 5)),
            Paint()
              ..color = const Color(0x66000000)
              ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 7),
          );
          canvas.drawRRect(
            card,
            Paint()
              ..color = const [
                Color(0xfffff3df),
                Color(0xfff2c987),
                Color(0xffc98b45),
              ][i],
          );
          canvas.restore();
        }
      case 'person':
        for (var ring = 0; ring < 3; ring++) {
          canvas.drawCircle(
            c,
            38 + ring * 11 + wave(turn, ring * .2) * 2,
            line..color = Colors.white.withValues(alpha: .4 - ring * .11),
          );
        }
        canvas.drawCircle(c, 32, glow);
        canvas.drawCircle(
          c,
          30,
          Paint()
            ..shader = const RadialGradient(
              center: Alignment(-.4, -.5),
              colors: [Color(0xffffc4dc), Color(0xffb04a7e)],
            ).createShader(Rect.fromCircle(center: c, radius: 30)),
        );
        _glyph(canvas, 'M', c, 32, Colors.white);
      case 'nights':
        for (var i = 0; i < 21; i++) {
          final at = c + Offset((i % 7 - 3) * 18.0, (i ~/ 7 - 1) * 21.0);
          final on = i < 16;
          if (i == 15) canvas.drawCircle(at, 10, glow);
          canvas.drawCircle(
            at,
            i == 15
                ? 7.5
                : on
                ? 5.6
                : 2.4,
            Paint()
              ..color = i == 15
                  ? Colors.white
                  : Color.lerp(
                      const Color(0xff6aa6ff),
                      const Color(0xffc3dcff),
                      math.max(0, wave(turn, -i * .04)),
                    )!.withValues(alpha: on ? 1 : .4),
          );
        }
    }
  }

  void _glyph(
    Canvas canvas,
    String glyph,
    Offset at,
    double size,
    Color color,
  ) {
    final painter = TextPainter(
      text: TextSpan(
        text: glyph,
        style: type(
          size,
          book: true,
          weight: FontWeight.w500,
          color: color,
          height: 1,
          optical: true,
        ),
      ),
      textDirection: TextDirection.ltr,
    )..layout();
    painter.paint(canvas, at - Offset(painter.width / 2, painter.height / 2));
  }

  @override
  bool shouldRepaint(_ArtPainter old) => old.turn != turn;
}

class Suggestions extends StatelessWidget {
  const Suggestions({required this.items, required this.ask, super.key});
  final List<String> items;
  final ValueChanged<String> ask;
  @override
  Widget build(BuildContext context) => Wrap(
    spacing: 8,
    runSpacing: 8,
    children: [
      for (final (i, item) in items.indexed)
        Entrance(
          delay: 120 + i * 90,
          child: GestureDetector(
            onTap: () {
              Haptics.press();
              ask(item);
            },
            child: Container(
              constraints: const BoxConstraints(minHeight: 44),
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 11),
              decoration: BoxDecoration(
                color: const Color(0x21ffffff),
                borderRadius: BorderRadius.circular(24),
              ),
              child: Text(
                item,
                style: type(16, weight: FontWeight.w500, height: 1.3),
              ),
            ),
          ),
        ),
    ],
  );
}
