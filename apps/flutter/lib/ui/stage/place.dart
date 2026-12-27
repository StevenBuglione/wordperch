import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import 'edge_words.dart';
import 'glide.dart';
import 'keys.dart';
import 'look.dart';
import 'place_chart.dart';
import 'place_painter.dart';

export 'place_chart.dart' show PlacePerson, PlaceSpot, PlaceWater, PlaceWay;

class PlacePicture extends StatefulWidget {
  const PlacePicture({
    required this.waters,
    required this.ways,
    required this.spots,
    required this.people,
    required this.rise,
    required this.focus,
    this.line,
    super.key,
  });
  final List<PlaceWater> waters;
  final List<PlaceWay> ways;
  final List<PlaceSpot> spots;
  final List<PlacePerson> people;
  final double rise;
  final String? focus, line;

  @override
  State<PlacePicture> createState() => _PlacePictureState();
}

class _PlacePictureState extends State<PlacePicture>
    with TickerProviderStateMixin {
  late final glide = Glide<Object>(this);
  late final drift = AnimationController(
    vsync: this,
    duration: const Duration(seconds: 15),
  );
  bool started = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (started) return _aim();
    started = true;
    _aim(fresh: true);
    if (!StageScope.of(context).still) drift.repeat().ignore();
  }

  @override
  void didUpdateWidget(PlacePicture old) {
    super.didUpdateWidget(old);
    _aim();
  }

  @override
  void dispose() {
    glide.dispose();
    drift.dispose();
    super.dispose();
  }

  double _tall(String words, double size) {
    final name = TextPainter(
      text: TextSpan(
        text: words,
        style: StageScope.of(context).look.title(null, size),
      ),
      textDirection: TextDirection.ltr,
      textScaler: _scaler,
      maxLines: 1,
    )..layout();
    final own = name.height;
    name.dispose();
    return own;
  }

  TextScaler get _scaler =>
      MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.4);

  void _aim({bool fresh = false}) {
    final next = <Object, double>{
      'water': 1,
      'rise': widget.rise,
      ...PlaceChart.camera(widget.spots, widget.focus),
    };
    final entering = <Object, double>{'water': 0};
    final waits = <Object, double>{};
    for (final (i, way) in widget.ways.indexed) {
      next[(way.id, 'there')] = way.state == 'there' ? 1 : 0;
      next[(way.id, 'bright')] =
          PlaceChart.touches(way, widget.spots, widget.focus) ? 1 : 0;
      next[(way.id, 'ghost')] = way.state == 'imagined' ? 1 : 0;
      entering[(way.id, 'there')] = 0;
      entering[(way.id, 'ghost')] = 0;
      if (fresh) waits[(way.id, 'there')] = math.min(.6, .3 + i * .1);
    }
    final focused = widget.spots.any((spot) => spot.id == widget.focus);
    for (final (i, spot) in widget.spots.indexed) {
      next[(spot.id, 'seen')] = 1;
      final half = _tall(spot.name, PlacePainter.calm) / 2;
      next[(spot.id, 'above')] = half + PlaceChart.top;
      next[(spot.id, 'below')] = [
        half + 1 + PlaceChart.foot,
        for (final person in widget.people)
          if (person.at == spot.id)
            _tall(person.name, PlacePainter.calm * PlacePainter.lesser),
      ].fold(0, (sum, one) => sum + one);
      next[(spot.id, 'on')] = !focused
          ? .5
          : spot.id == widget.focus
          ? 1
          : 0;
      entering[(spot.id, 'seen')] = 0;
      if (fresh) waits[(spot.id, 'seen')] = math.min(.7, .3 + i * .1);
    }
    for (final person in widget.people) {
      next[(person.id, 'seen')] = 1;
      entering[(person.id, 'seen')] = 0;
      waits[(person.id, 'seen')] = .4;
    }
    glide.move(
      next,
      entering: entering,
      waits: waits,
      still:
          StageScope.of(context).still ||
          fresh && StageScope.of(context).settled,
      time: Duration(milliseconds: fresh ? 1700 : 1600),
    );
  }

  void _ask(PlaceSpot spot, StageScope scope) {
    Haptics.press();
    scope.touch(spot.id, null, scope.copy.what(spot.name));
  }

  Rect _touched(PlaceChart chart, PlaceSpot spot) =>
      chart.on(spot.at).translate(spot.left ? -130 : -24, -24) &
      const Size(154, 48);

  bool _seen(PlaceChart chart, PlaceSpot spot) {
    final shown = _touched(chart, spot).intersect(Offset.zero & chart.size);
    return shown.width >= 48 && shown.height >= 24;
  }

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final scaler = _scaler;
    return LayoutBuilder(
      builder: (context, box) => _drawn(context, scope, scaler, box.maxHeight),
    );
  }

  Widget _drawn(
    BuildContext context,
    StageScope scope,
    TextScaler scaler,
    double stage,
  ) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (widget.line case final line?)
          AnimatedBuilder(
            animation: glide.clock,
            builder: (context, child) => Opacity(
              opacity: (1 - glide.of('near') * 1.8).clamp(0, 1),
              child: child,
            ),
            child: MediaQuery.withClampedTextScaling(
              maxScaleFactor: 1.4,
              child: KeptLine(line, stage: stage),
            ),
          ),
        Expanded(
          child: LayoutBuilder(
            builder: (context, box) {
              final chart = PlaceChart.at(
                box.biggest,
                widget.spots,
                glide,
                goal: true,
              );
              return Stack(
                clipBehavior: Clip.none,
                fit: StackFit.expand,
                children: [
                  RepaintBoundary(
                    child: CustomPaint(
                      painter: WaterPainter(
                        waters: widget.waters,
                        spots: widget.spots,
                        glide: glide,
                        drift: drift,
                        look: scope.look,
                      ),
                    ),
                  ),
                  RepaintBoundary(
                    child: CustomPaint(
                      painter: PlacePainter(
                        ways: widget.ways,
                        spots: widget.spots,
                        people: widget.people,
                        glide: glide,
                        look: scope.look,
                        scaler: scaler,
                      ),
                    ),
                  ),
                  for (final spot in widget.spots)
                    Positioned.fromRect(
                      rect: _touched(chart, spot),
                      child: Semantics(
                        button: scope.asks,
                        hint: scope.asks ? scope.copy.what(spot.name) : null,
                        label: [
                          spot.name,
                          for (final person in widget.people)
                            if (person.at == spot.id) person.name,
                        ].join(', '),
                        child: StageKeys(
                          press: scope.asks && _seen(chart, spot)
                              ? () => _ask(spot, scope)
                              : null,
                          child: GestureDetector(
                            behavior: HitTestBehavior.opaque,
                            onTap: scope.asks ? () => _ask(spot, scope) : null,
                          ),
                        ),
                      ),
                    ),
                ],
              );
            },
          ),
        ),
      ],
    );
  }
}
