import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../scene/spec.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'shell.dart';

class TwoTongues extends StatefulWidget {
  const TwoTongues({
    required this.lines,
    required this.scene,
    required this.level,
    required this.from,
    required this.to,
    required this.done,
    required this.move,
    super.key,
  });
  final List<Fields> lines;
  final Object? scene;
  final double level;
  final String from, to, done;
  final ValueChanged<double> move;
  @override
  State<TwoTongues> createState() => _TwoTonguesState();
}

class _TwoTonguesState extends State<TwoTongues> {
  final flipped = <String>{};
  int count = -1;

  @override
  Widget build(BuildContext context) {
    final lines = [for (final l in widget.lines) l.rows('words')];
    final hardest = lines.expand((w) => w).length;
    final shown = (widget.level * hardest).round();
    final beats = SceneSpec.of(widget.scene).beats.length;
    final step = beats < 2 ? 0 : (widget.level * (beats - 1)).round();
    return Column(
      children: [
        Expanded(
          child: LayoutBuilder(
            builder: (context, box) => Stack(
              children: [
                if (widget.scene != null)
                  Positioned(
                    left: 0,
                    right: 0,
                    bottom: 0,
                    height: box.maxHeight * .54,
                    child: SoftEdges(
                      top: box.maxHeight * .2,
                      bottom: 30,
                      child: SceneView(widget.scene, step: step),
                    ),
                  ),
                words(lines, shown),
              ],
            ),
          ),
        ),
        _slider(hardest, shown),
        const SizedBox(height: 16),
      ],
    );
  }

  Widget words(List<List<Fields>> lines, int shown) => ListView(
    padding: const EdgeInsets.fromLTRB(24, 22, 24, 10),
    children: [
      for (final (i, line) in lines.indexed)
        Padding(
          padding: const EdgeInsets.only(bottom: 20),
          child: Wrap(
            spacing: 7,
            runSpacing: 5,
            children: [
              for (final (k, w) in line.indexed)
                _word(w, '$i:$k', w.whole('rank') < shown),
            ],
          ),
        ),
    ],
  );

  Widget _word(Fields w, String id, bool foreign) {
    final other = flipped.contains(id) ? !foreign : foreign;
    final seen = w.flag('seen');
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: () {
        Haptics.press();
        setState(
          () => flipped.contains(id) ? flipped.remove(id) : flipped.add(id),
        );
      },
      child: Follow(other ? 1 : 0, ease: Curves.easeInOutCubic, (context, t) {
        final front = t < .5;
        final turn = front ? t * 2 : (1 - t) * 2;
        return Transform(
          alignment: Alignment.center,
          transform: Matrix4.identity()
            ..setEntry(3, 2, .002)
            ..rotateX(turn * 1.5),
          child: Text(
            w.text(front ? 'from' : 'to'),
            style:
                type(
                  33,
                  book: true,
                  weight: FontWeight.w500,
                  height: 1.24,
                  optical: true,
                  color: front
                      ? const Color(0xfff4eee6)
                      : seen
                      ? const Color(0xffffd27a)
                      : const Color(0xff9be8ff),
                ).copyWith(
                  shadows: const [
                    Shadow(color: Color(0xcc000000), blurRadius: 10),
                  ],
                ),
          ),
        );
      }),
    );
  }

  Widget _slider(int total, int shown) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 24),
    child: LayoutBuilder(
      builder: (context, box) {
        void pick(double x) {
          final next = (x / box.maxWidth).clamp(0.0, 1.0);
          final n = (next * total).round();
          if (n != count) {
            count = n;
            Haptics.selection();
          }
          flipped.clear();
          widget.move(next);
        }

        return GestureDetector(
          behavior: HitTestBehavior.opaque,
          onPanDown: (d) => pick(d.localPosition.dx),
          onPanUpdate: (d) => pick(d.localPosition.dx),
          child: Column(
            children: [
              SizedBox(
                height: 48,
                child: Follow(
                  widget.level,
                  ms: 200,
                  (context, v) => CustomPaint(
                    size: Size(box.maxWidth, 48),
                    painter: _Ribbon(v, total),
                  ),
                ),
              ),
              Row(
                children: [
                  Text(widget.from, style: type(15, color: cardQuiet)),
                  Expanded(
                    child: AnimatedSwitcher(
                      duration: motion(context, 180),
                      child: Text(
                        shown == total ? widget.done : '$shown of $total',
                        key: ValueKey(shown),
                        textAlign: TextAlign.center,
                        style: type(15, weight: FontWeight.w600),
                      ),
                    ),
                  ),
                  Text(widget.to, style: type(15, color: cardQuiet)),
                ],
              ),
            ],
          ),
        );
      },
    ),
  );
}

class _Ribbon extends CustomPainter {
  _Ribbon(this.v, this.total);
  final double v;
  final int total;
  @override
  void paint(Canvas canvas, Size size) {
    for (var i = 0; i < total; i++) {
      final u = (i + .5) / total;
      final on = u <= v;
      canvas.drawCircle(
        Offset(u * size.width, 24),
        on ? 6.5 : 4,
        Paint()
          ..color = on
              ? Color.lerp(const Color(0xffffd27a), const Color(0xff9be8ff), u)!
              : const Color(0x40ffffff),
      );
    }
    final knob = Offset(v * (size.width - 26) + 13, 24);
    canvas.drawCircle(knob, 17, glowPaint(const Color(0xffffe3a8), 9, .7));
    canvas.drawCircle(knob, 13, Paint()..color = Colors.white);
  }

  @override
  bool shouldRepaint(_Ribbon old) => old.v != v || old.total != total;
}
