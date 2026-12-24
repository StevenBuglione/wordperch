import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../typography.dart';
import 'ground.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'shell.dart';

class DayRoute extends StatefulWidget {
  const DayRoute({
    required this.stops,
    required this.terrain,
    required this.ground,
    required this.day,
    required this.wet,
    required this.move,
    super.key,
  });
  final List<Fields> stops, terrain;
  final String ground;
  final double day;
  final bool wet;
  final ValueChanged<double> move;
  @override
  State<DayRoute> createState() => _DayRouteState();
}

class _DayRouteState extends State<DayRoute> {
  Ground? map;
  int near = -1;

  static const _lights = {
    'dawn': Color(0xffffd9c4),
    'day': Color(0xffffffff),
    'dusk': Color(0xfff0a583),
    'night': Color(0xff5a679f),
  };

  @override
  void didUpdateWidget(DayRoute old) {
    super.didUpdateWidget(old);
    if ('${old.stops}${old.terrain}' != '${widget.stops}${widget.terrain}') {
      map = null;
    }
  }

  Color light(double v) {
    final u = v.clamp(0.0, 1.0) * (widget.stops.length - 1);
    Color of(int i) =>
        _lights[widget.stops[i.clamp(0, widget.stops.length - 1)].text(
          'hour',
          'day',
        )] ??
        Colors.white;
    return Color.lerp(of(u.floor()), of(u.ceil()), u - u.floor())!;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final n = widget.stops.length;
      if (n < 2) return const SizedBox.shrink();
      final at = (widget.day * (n - 1)).round().clamp(0, n - 1);
      final f = widget.stops[at];
      void go(double v) {
        final k = (v * (n - 1)).round();
        if (k != near) {
          near = k;
          Haptics.selection();
        }
        widget.move(v.clamp(0.0, 1.0));
      }

      void drag(double x) => go((x - 24) / (box.maxWidth - 48));
      final size = Size(box.maxWidth, box.maxHeight - 208);
      if (map?.size != size) {
        map = Ground(size, widget.stops, widget.terrain, widget.ground);
      }
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SizedBox(
            height: size.height,
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onHorizontalDragUpdate: (d) => drag(d.localPosition.dx),
              child: Follow(
                widget.day,
                ms: 700,
                (context, day) => Stack(
                  clipBehavior: Clip.none,
                  children: [
                    Positioned.fill(
                      child: SoftEdges(
                        child: Follow(
                          widget.wet ? 1 : 0,
                          ms: 1400,
                          (context, rain) => Ambient(
                            seconds: 10,
                            builder: (context, turn, _) => CustomPaint(
                              painter: GroundArt(
                                map!,
                                day,
                                light(day),
                                rain,
                                turn,
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                    for (final (i, s) in widget.stops.indexed)
                      _stop(i, s, i == at, () => go(i / (n - 1))),
                    _walker(day),
                  ],
                ),
              ),
            ),
          ),
          SizedBox(
            height: 150,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(24, 10, 24, 0),
              child: AnimatedSwitcher(
                duration: motion(context, 380),
                child: Column(
                  key: ValueKey('$at${widget.wet}'),
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  spacing: 6,
                  children: [
                    Text(
                      f.text('name'),
                      style: type(22, weight: FontWeight.w700, tracking: -.4),
                    ),
                    Text(
                      widget.wet
                          ? f.text('wet', f.text('text'))
                          : f.text('text'),
                      style: type(
                        18,
                        book: true,
                        color: const Color(0xffe2e0dc),
                        height: 1.34,
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onHorizontalDragDown: (d) => drag(d.localPosition.dx),
            onHorizontalDragUpdate: (d) => drag(d.localPosition.dx),
            child: Follow(
              widget.day,
              ms: 160,
              (context, v) => CustomPaint(
                size: const Size(double.infinity, 58),
                painter: _Line(v, n, f.text('when')),
              ),
            ),
          ),
        ],
      );
    },
  );

  Widget _stop(int i, Fields s, bool on, VoidCallback go) {
    final p = map!.badges[i];
    return Positioned(
      left: p.dx - 32,
      top: p.dy - 32,
      child: Semantics(
        button: true,
        label: s.text('name'),
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: go,
          child: SizedBox.square(
            dimension: 64,
            child: Center(
              child: AnimatedContainer(
                duration: motion(context, 380),
                curve: const Cubic(.2, 1.4, .4, 1),
                width: on ? 60 : 44,
                height: on ? 60 : 44,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: const Color(0xfffff8ea),
                  border: Border.all(
                    color: on
                        ? const Color(0xffff5d3a)
                        : const Color(0xff8a7a5e),
                    width: on ? 3 : 1.5,
                  ),
                  boxShadow: const [
                    BoxShadow(
                      color: Color(0x80000000),
                      blurRadius: 9,
                      offset: Offset(0, 4),
                    ),
                  ],
                ),
                child: ThingIcon(s.text('thing', 'flag')),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _walker(double day) {
    final metric = map!.metric;
    if (metric == null) return const SizedBox.shrink();
    final p = metric.getTangentForOffset(map!.along(day))!.position;
    final u = day * (widget.stops.length - 1);
    final leg = widget.stops[u.floor().clamp(0, widget.stops.length - 1)];
    final away = ((u - u.round()).abs() * 5).clamp(0.0, 1.0);
    final by = leg.text('by');
    return Positioned(
      left: p.dx - 24,
      top: p.dy - 24,
      child: IgnorePointer(
        child: Opacity(
          opacity: away,
          child: Container(
            width: 48,
            height: 48,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: by.isEmpty ? null : const Color(0xffffd98a),
              boxShadow: const [
                BoxShadow(color: Color(0xccffd36b), blurRadius: 18),
              ],
            ),
            child: by.isEmpty
                ? const Center(
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: Color(0xffff5d3a),
                        border: Border.fromBorderSide(
                          BorderSide(color: Colors.white, width: 4),
                        ),
                      ),
                      child: SizedBox.square(dimension: 21),
                    ),
                  )
                : ThingIcon(by),
          ),
        ),
      ),
    );
  }
}

class _Line extends CustomPainter {
  _Line(this.v, this.n, this.when);
  final double v;
  final int n;
  final String when;
  @override
  void paint(Canvas canvas, Size size) {
    const y = 18.0;
    final w = size.width - 48;
    final line = Paint()
      ..strokeWidth = 5
      ..strokeCap = StrokeCap.round;
    canvas
      ..drawLine(
        const Offset(24, y),
        Offset(24 + w, y),
        line..color = const Color(0x3dffffff),
      )
      ..drawLine(
        const Offset(24, y),
        Offset(24 + w * v, y),
        line..color = const Color(0xffffc65c),
      );
    for (var i = 0; i < n; i++) {
      canvas.drawCircle(
        Offset(24 + w * i / (n - 1), y),
        4,
        Paint()..color = Colors.white,
      );
    }
    final knob = Offset(24 + w * v, y);
    canvas.drawCircle(knob, 12, Paint()..color = const Color(0xffffe3a3));
    drawWords(
      canvas,
      when,
      Offset(knob.dx, y + 26),
      type(14, weight: FontWeight.w600),
      within: Rect.fromLTRB(16, 0, size.width - 16, size.height),
    );
  }

  @override
  bool shouldRepaint(_Line old) => old.v != v || old.when != when;
}
