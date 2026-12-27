import 'package:material_ui/material_ui.dart';

import '../hand_speed.dart';
import '../motion.dart';
import '../typography.dart';
import 'floor_plan.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

class FloorStage extends StatefulWidget {
  const FloorStage({
    required this.rooms,
    required this.doors,
    required this.people,
    required this.beats,
    required this.beat,
    required this.move,
    super.key,
  });
  final List<Fields> rooms, doors, people, beats;
  final int beat;
  final ValueChanged<int> move;
  @override
  State<FloorStage> createState() => _FloorStageState();
}

class _FloorStageState extends State<FloorStage>
    with SingleTickerProviderStateMixin {
  late final walk = AnimationController(vsync: this, value: 1);
  late int before = now;

  int get now =>
      widget.beats.isEmpty ? 0 : widget.beat.clamp(0, widget.beats.length - 1);

  @override
  void didUpdateWidget(FloorStage old) {
    super.didUpdateWidget(old);
    if (old.beat == widget.beat) return;
    before = old.beat.clamp(0, widget.beats.length - 1);
    walk
      ..duration = motion(context, 1700)
      ..forward(from: 0);
  }

  @override
  void dispose() {
    walk.dispose();
    super.dispose();
  }

  void go(int by) => widget.move((now + by).clamp(0, widget.beats.length - 1));

  @override
  Widget build(BuildContext context) {
    if (widget.beats.isEmpty) return const SizedBox.shrink();
    final beat = widget.beats[now];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        HandDetector(
          behavior: HitTestBehavior.opaque,
          onHorizontalDragEnd: (d) {
            final v = d.velocity.pixelsPerSecond.dx;
            if (v.abs() > 60) go(v < 0 ? 1 : -1);
          },
          onTap: () => go(1),
          child: SizedBox(
            height: 432,
            child: RepaintBoundary(
              child: Ambient(
                seconds: 24,
                builder: (context, turn, _) => AnimatedBuilder(
                  animation: walk,
                  builder: (context, _) => CustomPaint(
                    size: Size.infinite,
                    painter: FloorPlan(
                      rooms: widget.rooms,
                      doors: widget.doors,
                      people: widget.people,
                      beats: widget.beats,
                      from: before,
                      to: now,
                      t: Curves.easeInOut.transform(walk.value),
                      turn: turn,
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
        const SizedBox(height: 16),
        SizedBox(
          height: 118,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 6),
            child: Column(
              key: ValueKey(now),
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 5,
              children: [
                Text(
                  beat.text('title'),
                  style: type(
                    24,
                    weight: FontWeight.w700,
                    tracking: -.5,
                    height: 1.15,
                  ),
                ),
                Reveal(
                  beat.text('text'),
                  style: type(
                    18,
                    book: true,
                    color: const Color(0xffe4dddc),
                    height: 1.4,
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}
