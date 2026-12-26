import 'package:material_ui/material_ui.dart';

import 'glow.dart';

class FilmWindow extends StatelessWidget {
  const FilmWindow({required this.child, super.key});
  final Widget child;

  static const _below = LinearGradient(
    begin: Alignment.topCenter,
    end: Alignment.bottomCenter,
    colors: [
      Color(0x66000000),
      Color(0x00000000),
      Color(0x00000000),
      Color(0xd1000000),
      Color(0xeb000000),
    ],
    stops: [0, .16, .46, .8, 1],
  );
  static const _beside = [
    Color(0xdb000000),
    Color(0xc7000000),
    Color(0x99000000),
    Color(0x40000000),
    Color(0x00000000),
  ];
  static const _stops = [0.0, .42, .58, .72, .88];

  @override
  Widget build(BuildContext context) {
    final share = CouchStage.filmOf(context);
    if (share == null) return child;
    return ValueListenableBuilder(
      valueListenable: share,
      child: child,
      builder: (context, seen, child) => Stack(
        fit: StackFit.expand,
        children: [
          child!,
          if (seen > 0) ...[
            CustomPaint(painter: FilmOpening(seen)),
            Opacity(
              opacity: seen,
              child: const DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: AlignmentDirectional.centerStart,
                    end: AlignmentDirectional.centerEnd,
                    colors: _beside,
                    stops: _stops,
                  ),
                ),
                child: DecoratedBox(
                  decoration: BoxDecoration(gradient: _below),
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }
}

class GivesWayToFilm extends StatelessWidget {
  const GivesWayToFilm({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final share = CouchStage.filmOf(context);
    if (share == null) return child;
    return ValueListenableBuilder(
      valueListenable: share,
      builder: (_, seen, child) => Opacity(opacity: 1 - seen, child: child),
      child: child,
    );
  }
}

class FilmOpening extends CustomPainter {
  const FilmOpening(this.share);
  final double share;

  @override
  void paint(Canvas canvas, Size size) => canvas.drawRect(
    Offset.zero & size,
    Paint()
      ..blendMode = BlendMode.dstOut
      ..color = Color.fromRGBO(0, 0, 0, share),
  );

  @override
  bool shouldRepaint(FilmOpening old) => old.share != share;
}
