import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'bits.dart';
import 'look.dart';
import 'question_page.dart';

class OrderBody extends QuestionBody {
  const OrderBody(super.at, {super.key});

  void _move(int from, int to) {
    final next = [...given];
    final taken = next.removeAt(from);
    next.insert(to, taken);
    Haptics.selection();
    at.put(next);
  }

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    final shown = settled ? q.answer : given;
    return ReorderableListView(
      shrinkWrap: true,
      padding: EdgeInsets.zero,
      physics: const NeverScrollableScrollPhysics(),
      buildDefaultDragHandles: false,
      onReorderStart: (_) => Haptics.press(),
      onReorderItem: _move,
      proxyDecorator: (child, _, lift) => ScaleTransition(
        scale: Tween(begin: 1.0, end: 1.03).animate(lift),
        child: look.carry(_Lifted(child)),
      ),
      children: [
        for (final (i, id) in shown.indexed)
          ReorderableDragStartListener(
            key: ValueKey(id),
            index: i,
            enabled: !settled,
            child: _Row(this, id, i, shown.length),
          ),
      ],
    );
  }
}

class _Row extends StatelessWidget {
  const _Row(this.body, this.id, this.at, this.total);
  final OrderBody body;
  final String id;
  final int at, total;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    final c = body.q.choice(id)!, settled = body.settled;
    final right = settled && body.given[at] == id;
    final mine = body.given.indexOf(id);
    return IntrinsicHeight(
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 14,
        children: [
          SizedBox(
            width: 24,
            child: CustomPaint(
              painter: _Rail(
                look.quiet.withValues(alpha: .5),
                first: at == 0,
                last: at == total - 1,
              ),
              child: Center(
                child: settled
                    ? right
                          ? const StoryTick(right: true)
                          : const StoryMoved()
                    : Container(
                        width: 11,
                        height: 11,
                        decoration: BoxDecoration(
                          color: look.ink,
                          shape: BoxShape.circle,
                        ),
                      ),
              ),
            ),
          ),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 3.5),
              child: AnimatedContainer(
                duration: motion(context, 260),
                constraints: BoxConstraints(minHeight: settled ? 50 : 62),
                padding: EdgeInsets.fromLTRB(
                  16,
                  settled ? 7 : 11,
                  14,
                  settled ? 7 : 11,
                ),
                decoration: BoxDecoration(
                  color: look.raised,
                  borderRadius: BorderRadius.circular(18),
                ),
                child: Row(
                  spacing: 10,
                  children: [
                    Expanded(
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            c.text,
                            style: type(
                              17,
                              weight: FontWeight.w500,
                              color: look.ink,
                              height: 1.22,
                              tracking: -.35,
                            ),
                          ),
                          if (settled && !right)
                            Text(
                              look.words.putAt(mine),
                              style: type(
                                14,
                                color: look.no,
                                height: 1.25,
                                tracking: -.1,
                              ),
                            ),
                        ],
                      ),
                    ),
                    if (settled && c.anchor.isNotEmpty)
                      const SizedBox.shrink()
                    else if (settled)
                      Text(
                        '${c.chapter}',
                        semanticsLabel: look.words.chapter(c.chapter),
                        style: type(
                          15,
                          weight: FontWeight.w600,
                          color: look.quiet,
                        ),
                      )
                    else
                      WpGlyph(
                        Icons.drag_indicator,
                        size: 20,
                        color: look.quiet,
                      ),
                  ],
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Lifted extends StatelessWidget {
  const _Lifted(this.child);
  final Widget child;

  @override
  Widget build(BuildContext context) => Stack(
    children: [
      Positioned.fill(
        left: 38,
        top: 3.5,
        bottom: 3.5,
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: StoryLook.of(context).card,
            borderRadius: BorderRadius.circular(18),
            boxShadow: const [
              BoxShadow(
                color: Color(0x59000000),
                blurRadius: 22,
                offset: Offset(0, 8),
              ),
            ],
          ),
        ),
      ),
      child,
    ],
  );
}

class StoryMoved extends StatelessWidget {
  const StoryMoved({super.key});

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return Container(
      width: 24,
      height: 24,
      decoration: BoxDecoration(
        color: look.ground,
        shape: BoxShape.circle,
        border: Border.all(color: look.no, width: 2),
      ),
      child: Center(child: WpGlyph(Icons.swap_vert, size: 15, color: look.no)),
    );
  }
}

class _Rail extends CustomPainter {
  _Rail(this.color, {required this.first, required this.last});
  final Color color;
  final bool first, last;

  @override
  void paint(Canvas canvas, Size size) => canvas.drawLine(
    Offset(size.width / 2, first ? size.height / 2 : 0),
    Offset(size.width / 2, last ? size.height / 2 : size.height),
    Paint()
      ..color = color
      ..strokeWidth = 3,
  );

  @override
  bool shouldRepaint(_Rail old) =>
      old.color != color || old.first != first || old.last != last;
}
