import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'shell.dart';

class ChapterScrubber extends StatefulWidget {
  const ChapterScrubber({
    required this.chapter,
    required this.place,
    required this.total,
    required this.move,
    this.names = const [],
    super.key,
  });
  final int chapter, place, total;
  final ValueChanged<int> move;
  final List<String> names;
  @override
  State<ChapterScrubber> createState() => _ChapterScrubberState();
}

class _ChapterScrubberState extends State<ChapterScrubber> {
  bool held = false, stopped = false;

  void pick(double dx, double width) {
    final raw = (dx / width * widget.total).ceil();
    final next = raw.clamp(1, widget.place);
    final past = raw > widget.place;
    if (past != stopped) {
      if (past) Haptics.limit();
      setState(() => stopped = past);
    }
    if (next == widget.chapter) return;
    Haptics.selection();
    widget.move(next);
  }

  @override
  Widget build(BuildContext context) {
    final tint = BookTint.of(context);
    final name = widget.names.elementAtOrNull(widget.chapter - 1);
    return Semantics(
      slider: true,
      label: 'Chapter',
      value: '${widget.chapter} of ${widget.total}',
      onIncrease: () =>
          widget.move((widget.chapter + 1).clamp(1, widget.place)),
      onDecrease: () =>
          widget.move((widget.chapter - 1).clamp(1, widget.place)),
      child: GlassSurface(
        radius: 26,
        overArtwork: true,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(18, 11, 18, 13),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Row(
                children: [
                  Text(
                    'Chapter ${widget.chapter}',
                    style: type(
                      15,
                      weight: FontWeight.w700,
                      color: cardInk,
                      tracking: -.2,
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: AnimatedSwitcher(
                      duration: motion(context, 200),
                      child: Align(
                        key: ValueKey(stopped ? 'stop' : name),
                        alignment: Alignment.centerRight,
                        child: Text(
                          stopped ? 'You haven’t read past here' : name ?? '',
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: type(
                            13.5,
                            color: stopped ? tint.glow : cardQuiet,
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
              LayoutBuilder(
                builder: (context, box) => GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTapDown: (d) => pick(d.localPosition.dx, box.maxWidth),
                  onTapUp: (_) => setState(() => stopped = false),
                  onHorizontalDragStart: (_) => setState(() => held = true),
                  onHorizontalDragUpdate: (d) =>
                      pick(d.localPosition.dx, box.maxWidth),
                  onHorizontalDragEnd: (_) =>
                      setState(() => held = stopped = false),
                  child: SizedBox(
                    height: 38,
                    child: Row(
                      children: [
                        for (var i = 1; i <= widget.total; i++)
                          Expanded(
                            child: Center(
                              child: AnimatedContainer(
                                duration: motion(context, 190),
                                curve: curve,
                                width: i == widget.chapter ? 5 : 3.4,
                                height: i > widget.place
                                    ? 6
                                    : i == widget.chapter
                                    ? 32
                                    : held
                                    ? (24 - (i - widget.chapter).abs() * 3)
                                          .clamp(10, 24)
                                          .toDouble()
                                    : 14,
                                decoration: BoxDecoration(
                                  borderRadius: BorderRadius.circular(4),
                                  color: i > widget.place
                                      ? const Color(0x33ffffff)
                                      : i == widget.chapter
                                      ? Colors.white
                                      : i < widget.chapter
                                      ? tint.accent
                                      : tint.accent.withValues(alpha: .38),
                                ),
                              ),
                            ),
                          ),
                      ],
                    ),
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
