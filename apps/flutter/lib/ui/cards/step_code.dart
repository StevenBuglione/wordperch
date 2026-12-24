import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../adaptive.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';

class StepCode extends StatefulWidget {
  const StepCode({
    required this.lines,
    required this.values,
    required this.frames,
    super.key,
  });
  final List<Fields> lines, values, frames;
  @override
  State<StepCode> createState() => _StepCodeState();
}

typedef _Shot = ({
  List<Object?> order,
  int line,
  int held,
  int against,
  int done,
  String said,
});

class _StepCodeState extends State<StepCode> {
  Timer? player;
  int at = 0;

  late List<_Shot> film = shots();

  List<_Shot> shots() => [
    for (final f in widget.frames)
      (
        order: f['order'] as List<Object?>? ?? const [],
        line: f.whole('line'),
        held: f.whole('held', -1),
        against: f.whole('against', -1),
        done: f.whole('done'),
        said: f.text('said'),
      ),
  ];

  String mark(List<Fields> frames) =>
      [for (final f in frames) '${f['order']}${f.text('said')}'].join();

  @override
  void didUpdateWidget(StepCode old) {
    super.didUpdateWidget(old);
    if (mark(old.frames) == mark(widget.frames)) return;
    player?.cancel();
    player = null;
    film = shots();
    at = 0;
  }

  @override
  void dispose() {
    player?.cancel();
    super.dispose();
  }

  void step(int by) {
    final next = (at + by).clamp(0, film.length - 1);
    if (next == at) return;
    Haptics.selection();
    setState(() => at = next);
  }

  void play() {
    Haptics.press();
    if (player != null) {
      player!.cancel();
      setState(() => player = null);
      return;
    }
    setState(() {
      if (at == film.length - 1) at = 0;
      player = Timer.periodic(const Duration(milliseconds: 780), (timer) {
        if (at >= film.length - 1) {
          timer.cancel();
          setState(() => player = null);
          return;
        }
        setState(() => at++);
      });
    });
  }

  @override
  Widget build(BuildContext context) {
    if (film.isEmpty) return const SizedBox.shrink();
    final shot = film[at];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Expanded(
          child: LayoutBuilder(
            builder: (context, box) => _cards(shot, box.biggest),
          ),
        ),
        SizedBox(
          height: 48,
          child: Center(
            child: AnimatedSwitcher(
              duration: motion(context, 180),
              child: Text(
                shot.said,
                key: ValueKey(shot.said),
                textAlign: TextAlign.center,
                style: type(20, book: true, weight: FontWeight.w500),
              ),
            ),
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 4, 16, 0),
          child: _code(shot.line),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 6, 16, 6),
          child: Row(
            children: [
              RoundTap(
                Icons.arrow_back_rounded,
                'Back one step',
                () => step(-1),
              ),
              Expanded(
                child: LayoutBuilder(
                  builder: (context, box) {
                    void scrub(double x) {
                      player?.cancel();
                      player = null;
                      final next = (x / box.maxWidth * (film.length - 1))
                          .round()
                          .clamp(0, film.length - 1);
                      if (next != at) Haptics.selection();
                      setState(() => at = next);
                    }

                    return GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onPanDown: (d) => scrub(d.localPosition.dx),
                      onPanUpdate: (d) => scrub(d.localPosition.dx),
                      child: CustomPaint(
                        size: const Size(double.infinity, 48),
                        painter: _Film(at / (film.length - 1)),
                      ),
                    );
                  },
                ),
              ),
              RoundTap(Icons.arrow_forward_rounded, 'One step', () => step(1)),
              RoundTap(
                player == null ? Icons.play_arrow_rounded : Icons.pause_rounded,
                player == null ? 'Play' : 'Pause',
                play,
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _cards(_Shot shot, Size size) {
    final n = widget.values.length;
    final gap = (size.width - 40) / n;
    final top = widget.values
        .map((v) => v.number('height', 1))
        .reduce(math.max);
    return Stack(
      clipBehavior: Clip.none,
      children: [
        for (var id = 0; id < n; id++)
          () {
            final slot = shot.order.indexOf(id);
            final value = widget.values[id];
            final held = shot.held == id;
            final against = shot.against == id;
            final done = slot < shot.done;
            final h =
                54 + (size.height - 130) * value.number('height', 1) / top;
            return AnimatedPositioned(
              key: ValueKey(id),
              duration: motion(context, 420),
              curve: const Cubic(.2, 1.1, .3, 1),
              left: 20 + gap * slot + 4,
              width: gap - 8,
              height: h,
              bottom: held ? 48 : 12,
              child: AnimatedContainer(
                duration: motion(context, 300),
                alignment: Alignment.topCenter,
                padding: const EdgeInsets.only(top: 11),
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(13),
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: held
                        ? const [Color(0xffffe1a0), Color(0xffff9f4a)]
                        : against
                        ? const [Color(0xffffb3a0), Color(0xffd3523f)]
                        : done
                        ? const [Color(0xff9ff0d0), Color(0xff1f8f7c)]
                        : const [Color(0xff7d95b5), Color(0xff33445e)],
                  ),
                  boxShadow: [
                    BoxShadow(
                      color: held
                          ? const Color(0x99ffa84f)
                          : const Color(0x55000000),
                      blurRadius: held ? 28 : 12,
                      offset: Offset(0, held ? 10 : 5),
                    ),
                  ],
                ),
                child: Text(
                  value.text('text'),
                  style: type(
                    21,
                    weight: FontWeight.w700,
                    color: const Color(0xff0d1520),
                    height: 1,
                  ),
                ),
              ),
            );
          }(),
      ],
    );
  }

  Widget _code(int line) => ClipRRect(
    borderRadius: BorderRadius.circular(20),
    child: ColoredBox(
      color: const Color(0xff0b131c),
      child: Stack(
        children: [
          AnimatedPositioned(
            duration: motion(context, 260),
            curve: curve,
            top: 10 + line * 31.0,
            left: 0,
            right: 0,
            height: 31,
            child: const DecoratedBox(
              decoration: BoxDecoration(
                color: Color(0x33ffb65c),
                border: Border(
                  left: BorderSide(color: Color(0xffffb65c), width: 4),
                ),
              ),
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(18, 10, 12, 10),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final (i, l) in widget.lines.indexed)
                  SizedBox(
                    height: 31,
                    child: Padding(
                      padding: EdgeInsets.only(left: l.number('in') * 18),
                      child: Align(
                        alignment: Alignment.centerLeft,
                        child: Text(
                          l.text('text'),
                          maxLines: 1,
                          style: TextStyle(
                            fontFamily: codeFamily,
                            fontFeatures: const [FontFeature.disable('calt')],
                            fontSize: onPhone(context, 14, 14.5),
                            height: 1.2,
                            color: i == line
                                ? Colors.white
                                : const Color(0xffa7bacd),
                          ),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ],
      ),
    ),
  );
}

class _Film extends CustomPainter {
  _Film(this.v);
  final double v;
  @override
  void paint(Canvas canvas, Size size) {
    final y = size.height / 2, a = 14.0, b = size.width - 14;
    final p = Paint()
      ..strokeWidth = 5
      ..strokeCap = StrokeCap.round;
    canvas.drawLine(
      Offset(a, y),
      Offset(b, y),
      p..color = const Color(0x3dffffff),
    );
    final x = a + (b - a) * v;
    canvas.drawLine(
      Offset(a, y),
      Offset(x, y),
      p..color = const Color(0xffffb65c),
    );
    canvas.drawCircle(Offset(x, y), 10, Paint()..color = Colors.white);
  }

  @override
  bool shouldRepaint(_Film old) => old.v != v;
}
