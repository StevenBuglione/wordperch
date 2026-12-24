import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'models.dart';

class MoodPages extends StatefulWidget {
  const MoodPages({
    required this.passages,
    required this.on,
    required this.toggle,
    super.key,
  });
  final List<Fields> passages;
  final bool on;
  final ValueChanged<bool> toggle;
  @override
  State<MoodPages> createState() => _MoodPagesState();
}

class _MoodPagesState extends State<MoodPages> {
  final pages = PageController();

  @override
  void dispose() {
    pages.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    return ColoredBox(
      color: const Color(0xff11100f),
      child: Stack(
        fit: StackFit.expand,
        children: [
          AnimatedOpacity(
            opacity: widget.on ? 1 : 0,
            duration: motion(context, 900),
            child: AnimatedBuilder(
              animation: pages,
              builder: (context, _) {
                final at = pages.hasClients && pages.position.haveDimensions
                    ? pages.page ?? 0.0
                    : 0.0;
                return Stack(
                  fit: StackFit.expand,
                  children: [
                    for (final (i, p) in widget.passages.indexed)
                      if ((at - i).abs() < 1)
                        Opacity(
                          opacity: 1 - (at - i).abs(),
                          child: SceneView(p['scene']),
                        ),
                    const DecoratedBox(
                      decoration: BoxDecoration(
                        gradient: LinearGradient(
                          begin: Alignment.topCenter,
                          end: Alignment.bottomCenter,
                          colors: [Color(0x99000000), Color(0x4d000000)],
                        ),
                      ),
                    ),
                  ],
                );
              },
            ),
          ),
          PageView.builder(
            controller: pages,
            scrollDirection: Axis.vertical,
            itemCount: widget.passages.length,
            itemBuilder: (context, i) {
              final passage = widget.passages[i];
              return Padding(
                padding: EdgeInsets.fromLTRB(
                  30,
                  safe.top + 70,
                  30,
                  safe.bottom + 110,
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisAlignment: MainAxisAlignment.center,
                  spacing: 18,
                  children: [
                    Text(
                      passage.text('text'),
                      style: type(
                        25,
                        book: true,
                        color: const Color(0xfff4ebe0),
                        height: 1.5,
                        optical: true,
                      ),
                    ),
                    Text(
                      passage.text('source'),
                      style: type(14.5, color: const Color(0xb3f4ebe0)),
                    ),
                  ],
                ),
              );
            },
          ),
          Positioned(
            left: 0,
            right: 0,
            bottom: safe.bottom + 16,
            child: Center(
              child: GestureDetector(
                onTap: () {
                  Haptics.press();
                  widget.toggle(!widget.on);
                },
                child: Container(
                  height: 50,
                  padding: const EdgeInsets.symmetric(horizontal: 22),
                  decoration: BoxDecoration(
                    color: const Color(0x33ffffff),
                    borderRadius: BorderRadius.circular(28),
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: 10,
                    children: [
                      WpGlyph(
                        widget.on
                            ? Icons.light_mode_rounded
                            : Icons.light_mode_outlined,
                        size: 20,
                        color: Colors.white,
                      ),
                      Text(
                        widget.on ? 'Atmosphere is on' : 'Atmosphere is off',
                        style: type(16, weight: FontWeight.w600),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
