import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'world_paint.dart';

class _Grab extends PanGestureRecognizer {
  _Grab() {
    dragStartBehavior = DragStartBehavior.down;
  }
  @override
  void addAllowedPointer(PointerDownEvent event) {
    super.addAllowedPointer(event);
    resolve(GestureDisposition.accepted);
  }
}

class _Grip extends StatelessWidget {
  const _Grip({
    required this.start,
    required this.move,
    required this.end,
    required this.child,
  });
  final VoidCallback start, end;
  final ValueChanged<Offset> move;
  final Widget child;
  @override
  Widget build(BuildContext context) => RawGestureDetector(
    behavior: HitTestBehavior.opaque,
    gestures: {
      _Grab: GestureRecognizerFactoryWithHandlers<_Grab>(
        _Grab.new,
        (grab) => grab
          ..onStart = ((_) => start())
          ..onUpdate = ((d) => move(d.delta))
          ..onEnd = ((_) => end())
          ..onCancel = end,
      ),
    },
    child: child,
  );
}

class CaseTable extends StatefulWidget {
  const CaseTable({
    required this.papers,
    required this.links,
    required this.sorted,
    required this.tied,
    required this.tie,
    super.key,
  });
  final List<Fields> papers, links;
  final bool sorted;
  final List<String> tied;
  final ValueChanged<String> tie;
  @override
  State<CaseTable> createState() => _CaseTableState();
}

class _CaseTableState extends State<CaseTable> {
  late final spots = {
    for (final p in widget.papers)
      p.text('id'): Offset(p.number('x'), p.number('y')),
  };
  late final order = [for (final p in widget.papers) p.text('id')];
  String? held, from;
  Offset loose = Offset.zero;
  Fields? found;

  static const high = 512.0;

  Size sizeOf(String id) => switch (paper(id).text('kind')) {
    'log' => const Size(150, 186),
    'news' => const Size(140, 180),
    'wire' => const Size(172, 132),
    _ => const Size(136, 166),
  };

  Fields paper(String id) =>
      widget.papers.firstWhere((p) => p.text('id') == id);

  double turn(String id) =>
      widget.sorted ? 0 : paper(id).number('turn') + (held == id ? .012 : 0);

  Offset place(String id) {
    if (!widget.sorted) return spots[id]!;
    final days = [...widget.papers]
      ..sort((a, b) => a.whole('day').compareTo(b.whole('day')));
    final i = days.indexWhere((p) => p.text('id') == id);
    return Offset(i.isEven ? 8 : 178, 14.0 + i * 62);
  }

  Offset pin(String id) =>
      place(id) + Offset(sizeOf(id).width / 2, widget.sorted ? 8 : 10);

  void drop(Offset at) {
    final start = from!;
    String? to;
    for (final id in order.reversed) {
      if (id != start && (place(id) & sizeOf(id)).contains(at)) {
        to = id;
        break;
      }
    }
    setState(() => from = null);
    if (to == null) return;
    final match = widget.links
        .where(
          (l) =>
              l.text('a') == start && l.text('b') == to ||
              l.text('b') == start && l.text('a') == to,
        )
        .firstOrNull;
    Haptics.commit();
    setState(
      () => found =
          match ?? {'note': 'I can’t find a tie between these two yet.'},
    );
    if (match != null) widget.tie('${match.text('a')} ${match.text('b')}');
  }

  @override
  void didUpdateWidget(CaseTable old) {
    super.didUpdateWidget(old);
    if (widget.tied.length > old.tied.length) {
      final last = widget.tied.last.split(' ');
      found = widget.links
          .where((l) => l.text('a') == last.first && l.text('b') == last.last)
          .firstOrNull;
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Entrance(
        child: ClipRRect(
          borderRadius: BorderRadius.circular(28),
          child: SizedBox(
            height: high,
            child: Stack(
              children: [
                const Positioned.fill(
                  child: RepaintBoundary(child: CustomPaint(painter: _Wood())),
                ),
                for (final id in order) _paper(id),
                Positioned.fill(
                  child: IgnorePointer(
                    child: CustomPaint(
                      painter: _Strings([
                        for (final t in widget.tied)
                          (pin(t.split(' ').first), pin(t.split(' ').last)),
                        if (from != null) (pin(from!), loose),
                      ]),
                    ),
                  ),
                ),
                for (final id in order) _pin(id),
              ],
            ),
          ),
        ),
      ),
      const SizedBox(height: 12),
      AnimatedSwitcher(
        duration: motion(context, 300),
        child: Padding(
          key: ValueKey(found?.text('note')),
          padding: const EdgeInsets.symmetric(horizontal: 6),
          child: Text(
            found?.text('note') ??
                'Drag a red pin from one paper to another to connect them.',
            style: type(
              18,
              book: true,
              color: const Color(0xffe9e2dc),
              height: 1.4,
            ),
          ),
        ),
      ),
    ],
  );

  Widget _paper(String id) {
    final p = paper(id);
    final size = sizeOf(id);
    final at = place(id);
    return AnimatedPositioned(
      key: ValueKey(id),
      duration: held == id ? Duration.zero : motion(context, 700),
      curve: Curves.easeInOutCubic,
      left: at.dx,
      top: at.dy,
      width: size.width,
      height: size.height,
      child: _Grip(
        start: () => setState(() {
          held = id;
          order
            ..remove(id)
            ..add(id);
        }),
        move: (by) {
          if (!widget.sorted) setState(() => spots[id] = spots[id]! + by);
        },
        end: () => setState(() => held = null),
        child: AnimatedRotation(
          turns: turn(id),
          duration: motion(context, 360),
          curve: Curves.easeOutBack,
          child: AnimatedScale(
            scale: held == id ? 1.06 : 1,
            duration: motion(context, 200),
            child: Paper(p, lifted: held == id),
          ),
        ),
      ),
    );
  }

  Widget _pin(String id) {
    final at = pin(id);
    return AnimatedPositioned(
      key: ValueKey('pin$id'),
      duration: held == id ? Duration.zero : motion(context, 700),
      curve: Curves.easeInOutCubic,
      left: at.dx - 22,
      top: at.dy - 22,
      width: 44,
      height: 44,
      child: _Grip(
        start: () => setState(() {
          from = id;
          loose = at;
        }),
        move: (by) => setState(() => loose += by),
        end: () => from == null ? null : drop(loose),
        child: Center(
          child: Container(
            width: 17,
            height: 17,
            decoration: const BoxDecoration(
              shape: BoxShape.circle,
              gradient: RadialGradient(
                center: Alignment(-.4, -.5),
                colors: [Color(0xffff9184), Color(0xffd22b25)],
              ),
              boxShadow: [
                BoxShadow(
                  color: Color(0x99000000),
                  blurRadius: 5,
                  offset: Offset(2, 4),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class Paper extends StatelessWidget {
  const Paper(this.p, {this.lifted = false, super.key});
  final Fields p;
  final bool lifted;

  @override
  Widget build(BuildContext context) {
    final kind = p.text('kind');
    final color = switch (kind) {
      'log' => const Color(0xffd9c39a),
      'news' => const Color(0xffe4ddcb),
      'wire' => const Color(0xffe9cf86),
      _ => const Color(0xfff4ecdd),
    };
    const ink = Color(0xff2b2119);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: color,
        borderRadius: BorderRadius.circular(kind == 'log' ? 5 : 2),
        boxShadow: [
          BoxShadow(
            color: const Color(0x8c000000),
            blurRadius: lifted ? 30 : 10,
            offset: Offset(0, lifted ? 18 : 5),
          ),
        ],
      ),
      child: CustomPaint(
        painter: _Print(kind),
        child: Padding(
          padding: EdgeInsets.fromLTRB(kind == 'log' ? 26 : 13, 25, 11, 6),
          child: Column(
            crossAxisAlignment: kind == 'news'
                ? CrossAxisAlignment.center
                : CrossAxisAlignment.start,
            children: [
              Text(
                p.text('date'),
                textScaler: TextScaler.noScaling,
                style: type(
                  12,
                  weight: FontWeight.w600,
                  color: const Color(0xff9c3328),
                ),
              ),
              const SizedBox(height: 2),
              Text(
                p.text('head'),
                maxLines: 2,
                textAlign: kind == 'news' ? TextAlign.center : null,
                textScaler: TextScaler.noScaling,
                style: type(
                  kind == 'news' ? 15 : 13,
                  book: kind != 'wire',
                  weight: FontWeight.w700,
                  color: ink,
                  height: 1.1,
                ),
              ),
              const SizedBox(height: 5),
              Expanded(
                child: Text(
                  p.text('text'),
                  overflow: TextOverflow.fade,
                  textAlign: kind == 'news' ? TextAlign.center : null,
                  textScaler: TextScaler.noScaling,
                  style:
                      type(
                        kind == 'wire' ? 13 : 13.5,
                        book: kind != 'wire',
                        color: ink,
                        height: 1.28,
                      ).copyWith(
                        fontStyle: kind == 'letter' ? FontStyle.italic : null,
                      ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Print extends CustomPainter {
  const _Print(this.kind);
  final String kind;
  @override
  void paint(Canvas canvas, Size size) {
    if (kind == 'log') {
      canvas.drawRect(
        Rect.fromLTWH(0, 0, 16, size.height),
        Paint()..color = const Color(0xff5b3322),
      );
      for (var y = 14.0; y < size.height; y += 18) {
        canvas.drawLine(
          Offset(5, y),
          Offset(11, y),
          linePaint(const Color(0xffd2b183), 1.6),
        );
      }
    } else if (kind == 'news') {
      for (final y in [18.0, size.height - 26]) {
        canvas.drawLine(
          Offset(10, y),
          Offset(size.width - 10, y),
          linePaint(const Color(0x88382c20), 1),
        );
      }
    } else if (kind == 'wire') {
      canvas.drawRect(
        const Offset(5, 5) & Size(size.width - 10, size.height - 10),
        linePaint(const Color(0x66704f1b), 1),
      );
    }
    canvas.drawRect(
      Offset.zero & size,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [Color(0x18ffffff), Color(0x2a5c3a14)],
        ).createShader(Offset.zero & size),
    );
  }

  @override
  bool shouldRepaint(_Print old) => false;
}

class _Strings extends CustomPainter {
  const _Strings(this.lines);
  final List<(Offset, Offset)> lines;
  @override
  void paint(Canvas canvas, Size size) {
    for (final (a, b) in lines) {
      final sag = math.max(10.0, 46 - (a - b).distance * .12);
      Path rope(double drop) => Path()
        ..moveTo(a.dx, a.dy + drop)
        ..quadraticBezierTo(
          (a.dx + b.dx) / 2,
          (a.dy + b.dy) / 2 + sag + drop * 2,
          b.dx,
          b.dy + drop,
        );
      canvas.drawPath(rope(5), linePaint(const Color(0x66000000), 4));
      canvas.drawPath(rope(0), linePaint(const Color(0xffd8322b), 2.6));
      canvas.drawPath(rope(-.8), linePaint(const Color(0x66ffb3a8), .9));
    }
  }

  @override
  bool shouldRepaint(_Strings old) => true;
}

class _Wood extends CustomPainter {
  const _Wood();
  @override
  void paint(Canvas canvas, Size size) {
    final all = Offset.zero & size;
    canvas.drawRect(all, Paint()..color = const Color(0xff33211a));
    for (var i = 0; i < 60; i++) {
      final y = i * size.height / 60 + scatter(i) * 8;
      final path = Path()..moveTo(0, y);
      for (var x = 0.0; x <= size.width; x += 40) {
        path.lineTo(x, y + math.sin(x * .014 + i * .7) * 5);
      }
      canvas.drawPath(
        path,
        linePaint(
          Color.fromRGBO(12, 5, 2, .12 + scatter(i + 7) * .2),
          1 + scatter(i + 2) * 2.4,
        ),
      );
    }
    canvas.drawRect(
      all,
      Paint()
        ..shader = const RadialGradient(
          center: Alignment(-.2, -.5),
          radius: 1.05,
          colors: [Color(0x66ffbf73), Color(0x00000000), Color(0xb3000000)],
          stops: [0, .55, 1],
        ).createShader(all),
    );
  }

  @override
  bool shouldRepaint(_Wood old) => false;
}
