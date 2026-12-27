import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../typography.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';
import 'source.dart';

class TheoryBoard extends StatefulWidget {
  const TheoryBoard({
    required this.theory,
    required this.clues,
    required this.pinned,
    required this.sure,
    required this.settled,
    required this.verdict,
    required this.pin,
    required this.feel,
    required this.read,
    this.from = 'Your theory',
    this.next = 'Read on',
    super.key,
  });
  final String theory, verdict, from, next;
  final List<Fields> clues;
  final List<String> pinned;
  final double sure;
  final bool settled;
  final ValueChanged<List<String>> pin;
  final ValueChanged<double> feel;
  final VoidCallback read;
  @override
  State<TheoryBoard> createState() => _TheoryBoardState();
}

class _TheoryBoardState extends State<TheoryBoard>
    with SingleTickerProviderStateMixin {
  late final turn = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1500),
    value: widget.settled ? 1 : 0,
  );
  bool over = false;

  @override
  void didUpdateWidget(TheoryBoard old) {
    super.didUpdateWidget(old);
    if (!old.settled && widget.settled) {
      Haptics.success();
      turn.forward();
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        final page = Scrollable.maybeOf(context)?.position;
        unawaited(
          page?.glide(
            0,
            unlessStill(context, const Duration(milliseconds: 620)),
            along: Curves.easeInOutCubic,
          ),
        );
      });
    }
  }

  @override
  void dispose() {
    turn.dispose();
    super.dispose();
  }

  void toggle(String id) {
    if (widget.settled) return;
    Haptics.set();
    widget.pin(
      widget.pinned.contains(id)
          ? widget.pinned.where((p) => p != id).toList()
          : [...widget.pinned, id],
    );
  }

  @override
  Widget build(BuildContext context) {
    final loose = [
      for (final c in widget.clues)
        if (!widget.pinned.contains(c.text('id'))) c,
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        DragTarget<String>(
          onWillAcceptWithDetails: (d) {
            setState(() => over = true);
            return !widget.pinned.contains(d.data);
          },
          onLeave: (_) => setState(() => over = false),
          onAcceptWithDetails: (d) {
            setState(() => over = false);
            toggle(d.data);
          },
          builder: (context, _, _) => AnimatedScale(
            scale: over ? 1.03 : 1,
            duration: motion(context, 200),
            child: AnimatedBuilder(
              animation: turn,
              builder: (context, _) {
                final t = Curves.easeInOutCubic.transform(turn.value);
                final angle = t * math.pi;
                final back = angle > math.pi / 2;
                return SizedBox(
                  height: 402,
                  child: Stack(
                    clipBehavior: Clip.none,
                    children: [
                      if (t > 0 && t < 1)
                        Positioned.fill(
                          left: -40,
                          right: -40,
                          child: CustomPaint(painter: _Flare(t)),
                        ),
                      Positioned.fill(
                        child: Transform(
                          alignment: Alignment.center,
                          transform: Matrix4.identity()
                            ..setEntry(3, 2, .001)
                            ..rotateY(back ? angle - math.pi : angle),
                          child: back ? _verdict() : _claim(context),
                        ),
                      ),
                    ],
                  ),
                );
              },
            ),
          ),
        ),
        const SizedBox(height: 20),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 6),
          child: Text(
            widget.settled
                ? loose.isEmpty
                      ? 'You caught every clue.'
                      : 'Clues you walked past'
                : 'Clues so far. Drag one onto your theory.',
            style: type(16, weight: FontWeight.w600),
          ),
        ),
        const SizedBox(height: 12),
        for (final (i, clue) in loose.indexed)
          Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: _clue(clue, i),
          ),
        if (!widget.settled) ...[
          const SizedBox(height: 8),
          BigButton(widget.next, widget.read),
        ],
      ],
    );
  }

  Widget _claim(BuildContext context) {
    final glow = widget.sure;
    return Container(
      padding: const EdgeInsets.fromLTRB(24, 22, 24, 20),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(32),
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [
            Color.lerp(const Color(0xff33303c), const Color(0xffb8452f), glow)!,
            Color.lerp(const Color(0xff18161d), const Color(0xff421020), glow)!,
          ],
        ),
        boxShadow: [
          BoxShadow(
            color: const Color(0xffff6a48).withValues(alpha: glow * .34),
            blurRadius: 46,
          ),
        ],
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(widget.from, style: type(14.5, color: const Color(0xd9ffffff))),
          const SizedBox(height: 8),
          Text(
            widget.theory,
            style: type(29, book: true, height: 1.18, optical: true),
          ),
          const Spacer(),
          SizedBox(
            height: 84,
            child: Stack(
              clipBehavior: Clip.none,
              children: [
                if (widget.pinned.isEmpty)
                  Center(
                    child: Text(
                      'No clues pinned yet',
                      style: type(15, color: const Color(0xb3ffffff)),
                    ),
                  ),
                for (final (i, id) in widget.pinned.indexed)
                  AnimatedPositioned(
                    key: ValueKey(id),
                    duration: motion(context, 420),
                    curve: Curves.easeOutBack,
                    left: i * 60.0,
                    top: i.isEven ? 0 : 9,
                    child: GestureDetector(
                      onTap: () => toggle(id),
                      child: Transform.rotate(
                        angle: (i.isEven ? -1 : 1) * .07,
                        child: _token(
                          widget.clues.firstWhere((c) => c.text('id') == id),
                          70,
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
          const SizedBox(height: 14),
          Row(
            children: [
              Expanded(child: Text('How sure are you?', style: type(15))),
              Text(switch (widget.sure) {
                < .25 => 'Just a hunch',
                < .55 => 'Maybe',
                < .8 => 'Fairly sure',
                _ => 'I’d bet on it',
              }, style: type(15, weight: FontWeight.w700)),
            ],
          ),
          _Feeling(widget.sure, widget.feel),
        ],
      ),
    );
  }

  Widget _verdict() => Container(
    padding: const EdgeInsets.fromLTRB(26, 28, 26, 24),
    decoration: BoxDecoration(
      borderRadius: BorderRadius.circular(32),
      gradient: const LinearGradient(
        begin: Alignment.topLeft,
        end: Alignment.bottomRight,
        colors: [Color(0xfffff0d6), Color(0xffe9b98a)],
      ),
      boxShadow: const [BoxShadow(color: Color(0x66ffbe7a), blurRadius: 60)],
    ),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          'You were right.',
          style: type(
            40,
            book: true,
            weight: FontWeight.w500,
            color: const Color(0xff33120c),
            height: 1.05,
            optical: true,
          ),
        ),
        const SizedBox(height: 14),
        Text(
          widget.verdict,
          style: type(17.5, color: const Color(0xff4a241a), height: 1.42),
        ),
        const Spacer(),
        Row(
          spacing: 8,
          children: [
            for (final id in widget.pinned.take(4))
              _token(widget.clues.firstWhere((c) => c.text('id') == id), 60),
          ],
        ),
        const SizedBox(height: 14),
        Text(
          widget.pinned.isEmpty
              ? 'And you did it on instinct, without a single clue.'
              : 'You saw it coming ${widget.sure > .55 ? 'and trusted it' : 'but doubted yourself'}, with ${widget.pinned.length} of ${widget.clues.length} clues.',
          style: type(
            15.5,
            weight: FontWeight.w600,
            color: const Color(0xff4a241a),
            height: 1.35,
          ),
        ),
      ],
    ),
  );

  Widget _token(Fields clue, double size) => Container(
    width: size,
    height: size,
    decoration: BoxDecoration(
      color: const Color(0xfff6e8d3),
      borderRadius: BorderRadius.circular(size * .2),
      boxShadow: const [
        BoxShadow(
          color: Color(0x66000000),
          blurRadius: 10,
          offset: Offset(0, 5),
        ),
      ],
    ),
    child: ThingIcon(clue.text('thing'), parts: clue.rows('parts')),
  );

  Widget _clue(Fields clue, int i) {
    final row = Row(
      spacing: 14,
      children: [
        _token(clue, 58),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 5,
            children: [
              Text(clue.text('text'), style: type(16, height: 1.34)),
              SourceMark(
                SourceKind.named(clue.text('from', 'book')),
                detail: 'Chapter ${clue.whole('chapter')}',
              ),
            ],
          ),
        ),
      ],
    );
    return Entrance(
      key: ValueKey(clue.text('id')),
      delay: i * 80,
      child: LongPressDraggable<String>(
        data: clue.text('id'),
        delay: const Duration(milliseconds: 90),
        onDragStarted: Haptics.press,
        feedback: Transform.rotate(angle: -.08, child: _token(clue, 82)),
        childWhenDragging: Opacity(opacity: .25, child: _tile(row)),
        child: GestureDetector(
          onTap: () => toggle(clue.text('id')),
          child: _tile(row),
        ),
      ),
    );
  }

  Widget _tile(Widget child) => Container(
    padding: const EdgeInsets.all(12),
    decoration: BoxDecoration(
      color: const Color(0xff1d1b20),
      borderRadius: BorderRadius.circular(22),
    ),
    child: child,
  );
}

class _Feeling extends StatelessWidget {
  const _Feeling(this.value, this.change);
  final double value;
  final ValueChanged<double> change;
  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      void pick(double dx) => change((dx / box.maxWidth).clamp(.04, 1));
      return Semantics(
        slider: true,
        label: 'How sure are you',
        value: '${(value * 100).round()} percent',
        onIncrease: () => change((value + .1).clamp(0, 1)),
        onDecrease: () => change((value - .1).clamp(0, 1)),
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: (d) => pick(d.localPosition.dx),
          onHorizontalDragUpdate: (d) => pick(d.localPosition.dx),
          child: SizedBox(
            height: 46,
            child: Center(
              child: Container(
                height: 13,
                alignment: Alignment.centerLeft,
                decoration: BoxDecoration(
                  color: const Color(0x33000000),
                  borderRadius: BorderRadius.circular(12),
                ),
                child: FractionallySizedBox(
                  widthFactor: value.clamp(.04, 1),
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: Colors.white,
                      borderRadius: BorderRadius.circular(12),
                    ),
                    child: const SizedBox.expand(),
                  ),
                ),
              ),
            ),
          ),
        ),
      );
    },
  );
}

class _Flare extends CustomPainter {
  _Flare(this.t);
  final double t;
  @override
  void paint(Canvas canvas, Size size) {
    final c = size.center(Offset.zero);
    final power = math.sin(t * math.pi);
    for (var i = 0; i < 28; i++) {
      final angle = i / 28 * math.pi * 2 + t;
      final reach = size.width * (.3 + .55 * t) * (.7 + (i * 7 % 5) * .1);
      canvas.drawLine(
        c + Offset.fromDirection(angle, 70),
        c + Offset.fromDirection(angle, reach),
        Paint()
          ..strokeWidth = 5
          ..strokeCap = StrokeCap.round
          ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 7)
          ..color = const Color(0xffffc98a).withValues(alpha: .6 * power),
      );
    }
  }

  @override
  bool shouldRepaint(_Flare old) => old.t != t;
}
