import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'landscape.dart';
import 'models.dart';

class TvRoom extends StatefulWidget {
  const TvRoom({
    required this.title,
    required this.chapters,
    required this.lights,
    required this.threads,
    required this.place,
    required this.chapter,
    required this.goTo,
    super.key,
  });
  final String title;
  final List<Fields> chapters, lights, threads;
  final int place, chapter;
  final ValueChanged<int> goTo;
  @override
  State<TvRoom> createState() => _TvRoomState();
}

class _TvRoomState extends State<TvRoom> {
  double pull = 0;
  Offset? touch;

  void move(int by) {
    final next = (widget.chapter + by).clamp(0, widget.place);
    if (next == widget.chapter) return;
    Haptics.selection();
    widget.goTo(next);
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    final now = widget.chapter == 0
        ? null
        : widget.chapters[widget.chapter - 1];
    return Stack(
      fit: StackFit.expand,
      children: [
        const CustomPaint(painter: _Room()),
        Positioned(
          left: 14,
          right: 14,
          top: safe.top + 70,
          child: AspectRatio(
            aspectRatio: 16 / 9,
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: Colors.black,
                borderRadius: BorderRadius.circular(9),
                border: Border.all(color: const Color(0xff35323a), width: 3),
                boxShadow: const [
                  BoxShadow(color: Color(0x8cd05a62), blurRadius: 70),
                ],
              ),
              child: ClipRRect(
                borderRadius: BorderRadius.circular(6),
                child: FittedBox(
                  child: SizedBox(
                    width: 960,
                    height: 540,
                    child: MediaQuery(
                      data: MediaQuery.of(context).copyWith(
                        size: const Size(960, 540),
                        padding: EdgeInsets.zero,
                      ),
                      child: Stack(
                        fit: StackFit.expand,
                        children: [
                          IgnorePointer(
                            child: Landscape(
                              title: widget.title,
                              chapters: widget.chapters,
                              lights: widget.lights,
                              threads: widget.threads,
                              place: widget.place,
                              chapter: widget.chapter,
                              thread: '',
                              goTo: (_) {},
                              follow: (_) {},
                              quiet: true,
                            ),
                          ),
                          Positioned(
                            left: 52,
                            top: 44,
                            right: 200,
                            child: AnimatedSwitcher(
                              duration: motion(context, 420),
                              layoutBuilder: (now, before) => Stack(
                                alignment: Alignment.topLeft,
                                children: [...before, ?now],
                              ),
                              child: Column(
                                key: ValueKey(widget.chapter),
                                crossAxisAlignment: CrossAxisAlignment.start,
                                spacing: 8,
                                children: [
                                  Text(
                                    now == null
                                        ? widget.title
                                        : 'Chapter ${widget.chapter}',
                                    style: type(
                                      62,
                                      weight: FontWeight.w700,
                                      tracking: -2,
                                    ),
                                  ),
                                  Text(
                                    now?.text('note') ??
                                        'Thirteen chapters so far',
                                    style: type(33, height: 1.3),
                                  ),
                                ],
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
        Positioned(
          left: 18,
          right: 18,
          bottom: safe.bottom + 14,
          child: Column(
            spacing: 16,
            children: [
              Text(
                'Swipe to fly the story on the TV',
                style: type(17, weight: FontWeight.w600),
              ),
              Semantics(
                label: 'Remote',
                value: widget.chapter == 0
                    ? 'Whole book'
                    : 'Chapter ${widget.chapter}',
                slider: true,
                onIncrease: () => move(1),
                onDecrease: () => move(-1),
                child: GestureDetector(
                  onPanDown: (d) => setState(() => touch = d.localPosition),
                  onPanCancel: () => setState(() => touch = null),
                  onPanUpdate: (d) {
                    pull += d.delta.dx;
                    if (pull.abs() > 44) {
                      move(pull > 0 ? 1 : -1);
                      pull = 0;
                    }
                    setState(() => touch = d.localPosition);
                  },
                  onPanEnd: (_) => setState(() {
                    pull = 0;
                    touch = null;
                  }),
                  child: ClipRRect(
                    borderRadius: BorderRadius.circular(36),
                    child: CustomPaint(
                      painter: _Pad(touch),
                      child: SizedBox(
                        height: 264,
                        width: double.infinity,
                        child: Center(
                          child: AnimatedSwitcher(
                            duration: motion(context, 220),
                            child: Text(
                              widget.chapter == 0
                                  ? 'Whole book'
                                  : '${widget.chapter}',
                              key: ValueKey(widget.chapter),
                              style: type(
                                widget.chapter == 0 ? 25 : 74,
                                book: true,
                                optical: true,
                                color: const Color(0xccffffff),
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
              Row(
                spacing: 12,
                children: [
                  for (final (label, by) in [
                    ('Back', -1),
                    ('Whole book', 0),
                    ('Next', 1),
                  ])
                    Expanded(
                      child: Semantics(
                        button: true,
                        child: GestureDetector(
                          onTap: () => by == 0 ? widget.goTo(0) : move(by),
                          child: Container(
                            height: 54,
                            alignment: Alignment.center,
                            decoration: BoxDecoration(
                              color: const Color(0x24ffffff),
                              borderRadius: BorderRadius.circular(28),
                            ),
                            child: Text(
                              label,
                              style: type(16, weight: FontWeight.w600),
                            ),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class _Room extends CustomPainter {
  const _Room();
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(
      Offset.zero & size,
      Paint()..color = const Color(0xff0a080b),
    );
    final glow = Offset(size.width / 2, size.height * .27);
    canvas.drawCircle(
      glow,
      size.width,
      Paint()
        ..shader = ui.Gradient.radial(glow, size.width, [
          const Color(0x808a3448),
          const Color(0x008a3448),
        ]),
    );
    final shelf = size.height * .455;
    canvas.drawRRect(
      RRect.fromLTRBR(
        24,
        shelf,
        size.width - 24,
        shelf + 11,
        const Radius.circular(4),
      ),
      Paint()..color = const Color(0xff2a1b1c),
    );
    final random = math.Random(4);
    var x = 42.0;
    for (var i = 0; i < 9; i++) {
      final wide = 7 + random.nextDouble() * 7;
      final tall = 22 + random.nextDouble() * 18;
      canvas.drawRRect(
        RRect.fromLTRBR(
          x,
          shelf - tall,
          x + wide,
          shelf,
          const Radius.circular(1.5),
        ),
        Paint()
          ..color = Color.lerp(
            const Color(0xff4b2730),
            const Color(0xff33303f),
            random.nextDouble(),
          )!,
      );
      x += wide + 1.5;
    }
  }

  @override
  bool shouldRepaint(_Room old) => false;
}

class _Pad extends CustomPainter {
  _Pad(this.touch);
  final Offset? touch;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(
      Offset.zero & size,
      Paint()
        ..shader = ui.Gradient.linear(Offset.zero, Offset(0, size.height), [
          const Color(0xff2a252d),
          const Color(0xff18151a),
        ]),
    );
    final at = touch;
    if (at == null) return;
    canvas.drawCircle(
      at,
      130,
      Paint()
        ..shader = ui.Gradient.radial(at, 130, [
          const Color(0x80ff9a7a),
          const Color(0x00ff9a7a),
        ]),
    );
  }

  @override
  bool shouldRepaint(_Pad old) => old.touch != touch;
}
