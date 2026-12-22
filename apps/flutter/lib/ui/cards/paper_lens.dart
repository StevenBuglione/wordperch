import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'source.dart';

class PaperLens extends StatefulWidget {
  const PaperLens({
    required this.text,
    required this.book,
    required this.place,
    required this.marks,
    required this.found,
    required this.picked,
    required this.scan,
    required this.pick,
    super.key,
  });
  final String text, book, place;
  final List<Fields> marks;
  final bool found;
  final int picked;
  final VoidCallback scan;
  final ValueChanged<int> pick;
  @override
  State<PaperLens> createState() => _PaperLensState();
}

class _PaperLensState extends State<PaperLens>
    with SingleTickerProviderStateMixin {
  static const width = 318.0, tall = 470.0, edge = 30.0;
  late final sweep = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1500),
    value: widget.found ? 1 : 0,
  );
  late final words = TextPainter(
    text: TextSpan(
      text: widget.text,
      style: type(
        17.5,
        book: true,
        color: const Color(0xff2a1d17),
        height: 1.55,
      ),
    ),
    textDirection: TextDirection.ltr,
  )..layout(maxWidth: width - edge * 2);

  @override
  void didUpdateWidget(PaperLens old) {
    super.didUpdateWidget(old);
    if (old.found && !widget.found) sweep.value = 0;
  }

  @override
  void dispose() {
    sweep.dispose();
    words.dispose();
    super.dispose();
  }

  Future<void> shoot() async {
    if (sweep.isAnimating) return;
    Haptics.press();
    await sweep.forward(from: 0);
    if (!mounted) return;
    Haptics.commit();
    widget.scan();
  }

  List<Rect> boxes(Fields mark) {
    final start = widget.text.indexOf(mark.text('text'));
    if (start < 0) return const [];
    return [
      for (final box in words.getBoxesForSelection(
        TextSelection(
          baseOffset: start,
          extentOffset: start + mark.text('text').length,
        ),
      ))
        box.toRect().shift(const Offset(edge, 40)),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    final open = widget.picked < 0 || !widget.found
        ? null
        : widget.marks[widget.picked];
    return Stack(
      fit: StackFit.expand,
      children: [
        const CustomPaint(painter: _Table()),
        Positioned(
          top: safe.top + 86,
          left: 0,
          right: 0,
          child: Ambient(
            seconds: 7,
            builder: (context, turn, child) => Transform(
              alignment: Alignment.center,
              transform: Matrix4.identity()
                ..setEntry(3, 2, .0007)
                ..translateByDouble(2.4 * wave(turn), 3 * wave(turn, .3), 0, 1)
                ..rotateX(-.09)
                ..rotateZ(-.035 + .004 * wave(turn, .6)),
              child: child,
            ),
            child: Center(
              child: SizedBox(
                width: width,
                height: tall,
                child: AnimatedBuilder(
                  animation: sweep,
                  builder: (context, _) => GestureDetector(
                    onTapUp: (d) {
                      if (!widget.found) return;
                      for (final (i, mark) in widget.marks.indexed) {
                        if (boxes(
                          mark,
                        ).any((b) => b.inflate(9).contains(d.localPosition))) {
                          Haptics.select();
                          widget.pick(i);
                          return;
                        }
                      }
                    },
                    child: CustomPaint(
                      painter: _Paper(
                        words,
                        sweep.isAnimating ? sweep.value : -1,
                        [
                          if (widget.found)
                            for (final mark in widget.marks) boxes(mark),
                        ],
                        widget.picked,
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
        Positioned(
          left: 0,
          right: 0,
          top: safe.top + 14,
          child: Center(
            child: AnimatedSwitcher(
              duration: motion(context, 340),
              child: GlassSurface(
                key: ValueKey(widget.found),
                overArtwork: true,
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 18,
                    vertical: 11,
                  ),
                  child: Text(
                    widget.found
                        ? '${widget.book}, ${widget.place}'
                        : 'Point at any page',
                    style: type(15.5, weight: FontWeight.w600),
                  ),
                ),
              ),
            ),
          ),
        ),
        Positioned(
          left: 14,
          right: 14,
          bottom: safe.bottom + 14,
          child: AnimatedSwitcher(
            duration: motion(context, 380),
            switchInCurve: curve,
            child: !widget.found
                ? Semantics(
                    key: const ValueKey('shutter'),
                    button: true,
                    label: 'Read this page',
                    child: GestureDetector(
                      onTap: shoot,
                      child: Container(
                        width: 78,
                        height: 78,
                        padding: const EdgeInsets.all(5),
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          border: Border.all(color: Colors.white, width: 4),
                        ),
                        child: const DecoratedBox(
                          decoration: BoxDecoration(
                            shape: BoxShape.circle,
                            color: Colors.white,
                          ),
                        ),
                      ),
                    ),
                  )
                : Container(
                    key: ValueKey(widget.picked),
                    width: double.infinity,
                    padding: const EdgeInsets.all(22),
                    decoration: BoxDecoration(
                      color: const Color(0xf2191513),
                      borderRadius: BorderRadius.circular(30),
                    ),
                    child: open == null
                        ? Text(
                            'Got it. Tap anything that’s lit up.',
                            textAlign: TextAlign.center,
                            style: type(17, weight: FontWeight.w500),
                          )
                        : Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            spacing: 9,
                            children: [
                              Text(
                                open.text('title'),
                                style: type(20, weight: FontWeight.w700),
                              ),
                              Text(
                                open.text('note'),
                                style: type(16.5, height: 1.42),
                              ),
                              SourceMark(
                                SourceKind.named(open.text('from', 'book')),
                                detail: open.text('where'),
                              ),
                            ],
                          ),
                  ),
          ),
        ),
      ],
    );
  }
}

class _Table extends CustomPainter {
  const _Table();
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(
      Offset.zero & size,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [Color(0xff8a5c3b), Color(0xff3a2114)],
        ).createShader(Offset.zero & size),
    );
    final random = math.Random(3);
    for (var i = 0; i < 60; i++) {
      final y = random.nextDouble() * size.height;
      canvas.drawPath(
        Path()
          ..moveTo(0, y)
          ..cubicTo(
            size.width * .3,
            y + random.nextDouble() * 22 - 11,
            size.width * .7,
            y + random.nextDouble() * 22 - 11,
            size.width,
            y + random.nextDouble() * 9,
          ),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = .7 + random.nextDouble() * 2
          ..color = const Color(0xff23110a).withValues(alpha: .16),
      );
    }
    for (final y in [size.height * .3, size.height * .72]) {
      canvas.drawRect(
        Rect.fromLTWH(0, y, size.width, 2.4),
        Paint()..color = const Color(0x66160a05),
      );
    }
    canvas
      ..drawCircle(
        Offset(size.width * .98, size.height * .8),
        64,
        Paint()..color = const Color(0xffe9e2d8),
      )
      ..drawCircle(
        Offset(size.width * .98, size.height * .8),
        52,
        Paint()..color = const Color(0xff4a2413),
      );
  }

  @override
  bool shouldRepaint(_Table old) => false;
}

class _Paper extends CustomPainter {
  _Paper(this.words, this.sweep, this.marks, this.picked);
  final TextPainter words;
  final double sweep;
  final List<List<Rect>> marks;
  final int picked;
  @override
  void paint(Canvas canvas, Size size) {
    final page = Offset.zero & size;
    canvas
      ..drawRect(
        page.shift(const Offset(9, 16)),
        Paint()
          ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 20)
          ..color = const Color(0x99000000),
      )
      ..drawRect(
        page.shift(const Offset(4, 5)),
        Paint()..color = const Color(0xffcdb891),
      )
      ..drawRect(
        page,
        Paint()
          ..shader = const LinearGradient(
            colors: [Color(0xffb79f78), Color(0xfff3e6cb), Color(0xfff7ecd6)],
            stops: [0, .16, 1],
          ).createShader(page),
      );
    for (final (i, rects) in marks.indexed) {
      for (final r in rects) {
        canvas.drawRRect(
          RRect.fromRectAndRadius(r.inflate(3), const Radius.circular(6)),
          Paint()
            ..color = i == picked
                ? const Color(0xe6ffb03a)
                : const Color(0x80ffc45c),
        );
      }
    }
    canvas
      ..save()
      ..clipRect(page.deflate(10));
    words.paint(canvas, const Offset(_PaperLensState.edge, 40));
    canvas.restore();
    if (sweep < 0) return;
    final y = size.height * Curves.easeInOut.transform(sweep);
    canvas
      ..drawRect(
        Rect.fromLTWH(0, y - 90, size.width, 90),
        Paint()
          ..shader = const LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [Color(0x00ffb03a), Color(0x80ffb03a)],
          ).createShader(Rect.fromLTWH(0, y - 90, size.width, 90)),
      )
      ..drawRect(
        Rect.fromLTWH(0, y - 1.5, size.width, 3),
        Paint()..color = const Color(0xffffdf9f),
      );
  }

  @override
  bool shouldRepaint(_Paper old) => true;
}
