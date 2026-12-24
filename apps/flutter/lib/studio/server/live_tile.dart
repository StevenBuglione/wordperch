import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/perch/pace.dart';
import '../../reader/settings/route.dart';
import '../../ui/wp_symbol.dart';
import 'bird.dart';
import 'director.dart';
import 'facts.dart';
import 'settings_list.dart';

enum ServerPlace {
  people(WpSymbol.people, Color(0xff3979ea)),
  libraries(WpSymbol.library, Color(0xffff8b12)),
  music(WpSymbol.music, Color(0xffef3261)),
  plugins(WpSymbol.puzzle, Color(0xff00a5b9)),
  backups(WpSymbol.cloud, Color(0xff28b856)),
  updates(WpSymbol.refresh, Color(0xff087fff)),
  problems(WpSymbol.alert, Color(0xffff3c32)),
  name(WpSymbol.server, Color(0xff34b781)),
  advanced(WpSymbol.customize, Color(0xff787880)),
  messages(WpSymbol.chats, Color(0xffef3261)),
  devices(WpSymbol.devices, Color(0xff3979ea)),
  storage(WpSymbol.cloudUp, Color(0xff28b856)),
  restore(WpSymbol.history, Color(0xff787880)),
  voice(WpSymbol.voice, Color(0xff9b50ed)),
  automatic(WpSymbol.dark, Color(0xff5856d6));

  const ServerPlace(this.symbol, this.color);
  final WpSymbol symbol;
  final Color color;
}

class LiveTile extends StatelessWidget {
  const LiveTile(this.place, {this.clock, this.facts, super.key});
  final ServerPlace place;
  final HomeDirector? clock;
  final HomeFacts? facts;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: RepaintBoundary(
      child: CustomPaint(
        size: const Size.square(ListMeasure.tile),
        painter: _TilePainter(
          place,
          clock,
          facts,
          preferenceSurface(context),
          contrast: Tones.of(context) == Tones.contrast,
        ),
      ),
    ),
  );
}

void paintTile(Canvas canvas, Size size, Color color) {
  final shape = RSuperellipse.fromRectAndRadius(
    Offset.zero & size,
    const Radius.circular(ListMeasure.tileCorner),
  );
  canvas
    ..drawRSuperellipse(
      shape,
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color.lerp(color, Colors.white, .16)!, color],
        ).createShader(Offset.zero & size),
    )
    ..drawRSuperellipse(
      shape.deflate(.25),
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = .5
        ..color = Colors.white.withValues(alpha: .28),
    );
}

class _TilePainter extends CustomPainter {
  _TilePainter(
    this.place,
    this.clock,
    this.facts,
    this.card, {
    required this.contrast,
  }) : super(repaint: clock);
  final ServerPlace place;
  final HomeDirector? clock;
  final HomeFacts? facts;
  final Color card;
  final bool contrast;

  static const _symbol = 20.0, _edge = (ListMeasure.tile - _symbol) / 2;
  double get _t => clock?.seconds ?? 60;

  @override
  void paint(Canvas canvas, Size size) {
    paintTile(canvas, size, contrast ? Colors.black : place.color);
    final hop = place == ServerPlace.music
        ? math.sin(math.pi * seg(_t, 4.2, 4.62))
        : 0.0;
    canvas
      ..save()
      ..translate(_edge, _edge - hop * 4.4)
      ..translate(_symbol / 2, _symbol / 2)
      ..rotate(-hop * .16)
      ..translate(-_symbol / 2, -_symbol / 2);
    _drawn.paint(
      canvas,
      const Size.square(_symbol),
      Colors.white,
      weight: SymbolWeight.medium,
    );
    if (place == ServerPlace.backups) _lastNight(canvas);
    canvas.restore();
    if (place == ServerPlace.people && (facts?.invited.isNotEmpty ?? false)) {
      _egg(canvas);
    }
    if (place == ServerPlace.updates && facts?.newer != null) _letter(canvas);
  }

  WpSymbol get _drawn =>
      place == ServerPlace.backups && !(facts?.backedUp ?? false)
      ? WpSymbol.cloudUp
      : place.symbol;

  void _lastNight(Canvas canvas) {
    if (!(facts?.backedUp ?? false)) return;
    const unit = _symbol / 24;
    final pen = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = SymbolWeight.medium.stroke(_symbol)
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round
      ..color = Colors.white;
    canvas
      ..save()
      ..scale(unit);
    if (facts!.nights.last == Night.missed) {
      canvas
        ..drawLine(const Offset(12, 9), const Offset(12, 12.6), pen)
        ..drawCircle(const Offset(12, 16), 1.4, Paint()..color = Colors.white);
    } else {
      final tick = Path()
        ..moveTo(8.6, 12.4)
        ..lineTo(11, 14.8)
        ..lineTo(15.2, 10);
      final along = Curves.easeOutCubic.transform(seg(_t, 3, 3.45));
      for (final part in tick.computeMetrics()) {
        if (along > 0) {
          canvas.drawPath(part.extractPath(0, part.length * along), pen);
        }
      }
    }
    canvas.restore();
  }

  void _egg(Canvas canvas) {
    final since = _t - 3.6;
    final sway = since < 0 || since > 1
        ? 0.0
        : math.sin(since * 19) * .3 * (1 - since);
    final shell = Path()
      ..moveTo(0, 0)
      ..cubicTo(-6.2, 0, -5.9, -7.1, -3.8, -10.3)
      ..cubicTo(-2, -13, 2, -13, 3.8, -10.3)
      ..cubicTo(5.9, -7.1, 6.2, 0, 0, 0);
    canvas
      ..save()
      ..translate(26.5, 30.5)
      ..rotate(.12 + sway)
      ..drawPath(
        shell,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 3.4
          ..color = card,
      )
      ..drawPath(
        shell,
        Paint()
          ..shader = const LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: [Color(0xffe2f3f0), Color(0xff83b9b7)],
          ).createShader(const Rect.fromLTWH(-5, -12, 10, 12)),
      );
    final speck = Paint()..color = const Color(0xff4f7a80);
    for (final at in const [
      Offset(-1.9, -7.4),
      Offset(1.6, -9),
      Offset(2, -4.6),
      Offset(-1, -3),
    ]) {
      canvas.drawCircle(at, .75, speck);
    }
    canvas.restore();
  }

  void _letter(Canvas canvas) {
    final since = clock == null || clock!.still
        ? 9.0
        : clock!.letterTime - HomeDirector.away - 2.2;
    if (since <= 0) return;
    final size = spring(since * 1.4, 6.2, 4.6);
    canvas
      ..save()
      ..translate(26, 2.5)
      ..rotate(.1)
      ..scale(size);
    final at = Rect.fromCenter(center: Offset.zero, width: 18, height: 12.4);
    canvas.drawRRect(
      RRect.fromRectAndRadius(at.inflate(1.7), const Radius.circular(3)),
      Paint()..color = card,
    );
    paintEnvelope(canvas, at, dark: false);
    canvas.restore();
  }

  @override
  bool shouldRepaint(_TilePainter old) =>
      old.place != place ||
      old.facts != facts ||
      old.card != card ||
      old.clock != clock ||
      old.contrast != contrast;
}
