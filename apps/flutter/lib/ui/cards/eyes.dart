import 'package:material_ui/material_ui.dart';

import '../hand_speed.dart';
import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../typography.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';
import 'source.dart';

class OtherEyes extends StatelessWidget {
  const OtherEyes({
    required this.views,
    required this.at,
    required this.move,
    super.key,
  });
  final List<Fields> views;
  final int at;
  final ValueChanged<int> move;

  @override
  Widget build(BuildContext context) {
    final i = at.clamp(0, views.length - 1);
    final now = views[i];
    final safe = MediaQuery.paddingOf(context);
    void go(int n) {
      final next = n.clamp(0, views.length - 1);
      if (next == i) return;
      Haptics.selection();
      move(next);
    }

    return HandDetector(
      behavior: HitTestBehavior.opaque,
      onHorizontalDragEnd: (d) {
        final v = d.velocity.pixelsPerSecond.dx;
        if (v.abs() > 60) go(i + (v < 0 ? 1 : -1));
      },
      child: Stack(
        fit: StackFit.expand,
        children: [
          FractionallySizedBox(
            alignment: Alignment.topCenter,
            heightFactor: .68,
            child: AnimatedSwitcher(
              duration: motion(context, 1100),
              switchInCurve: Curves.easeInOut,
              switchOutCurve: Curves.easeInOut,
              layoutBuilder: (a, b) =>
                  Stack(fit: StackFit.expand, children: [...b, ?a]),
              child: SceneView(now['scene'], key: ValueKey(i)),
            ),
          ),
          const DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [
                  Color(0x80000000),
                  Color(0x00000000),
                  Color(0x00000000),
                  Color(0xf0000000),
                  Color(0xff000000),
                ],
                stops: [0, .14, .42, .59, .65],
              ),
            ),
          ),
          Positioned(
            left: 22,
            right: 22,
            bottom: safe.bottom + 10,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                SourceMark(
                  SourceKind.named(now.text('kind')),
                  detail: now.text('source'),
                ),
                const SizedBox(height: 8),
                SizedBox(
                  height: 172,
                  child: Column(
                    key: ValueKey(i),
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 7,
                    children: [
                      Text(
                        now.text('title'),
                        style: type(
                          29,
                          book: true,
                          weight: FontWeight.w500,
                          height: 1.1,
                          tracking: -.3,
                        ),
                      ),
                      Reveal(
                        now.text('text'),
                        style: type(
                          18.5,
                          book: true,
                          color: const Color(0xffe9e3e6),
                          height: 1.4,
                        ),
                      ),
                    ],
                  ),
                ),
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceEvenly,
                  children: [
                    for (final (n, v) in views.indexed)
                      Semantics(
                        button: true,
                        selected: n == i,
                        label: v.text('name'),
                        excludeSemantics: true,
                        child: GestureDetector(
                          behavior: HitTestBehavior.opaque,
                          onTap: () => go(n),
                          child: AnimatedOpacity(
                            duration: motion(context, 260),
                            opacity: n == i ? 1 : .55,
                            child: Column(
                              spacing: 5,
                              children: [
                                SizedBox.square(
                                  dimension: 58,
                                  child: Center(
                                    child: Medallion(
                                      letter: v.text('letter'),
                                      color: hueFor(v.text('id')),
                                      dark: v.flag('dark'),
                                      size: n == i ? 56 : 44,
                                      ring: n == i,
                                    ),
                                  ),
                                ),
                                Text(
                                  v.text('name'),
                                  style: type(13, weight: FontWeight.w600),
                                ),
                              ],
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
      ),
    );
  }
}
