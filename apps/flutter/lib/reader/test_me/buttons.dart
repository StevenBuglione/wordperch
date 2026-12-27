import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/circle_mark.dart';
import '../../ui/wp_glyph.dart';

class TestButton extends StatelessWidget {
  const TestButton(
    this.label,
    this.run, {
    this.strong = false,
    this.icon,
    super.key,
  });
  final String label;
  final VoidCallback run;
  final bool strong;
  final IconData? icon;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final ink = strong ? tones.canvas : tones.ink;
    final words = ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 50, minWidth: 136),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 26, vertical: 10),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: 8,
          children: [
            if (icon case final mark?) WpGlyph(mark, size: 19, color: ink),
            Flexible(
              child: MediaQuery.withClampedTextScaling(
                maxScaleFactor: 1.6,
                child: Text(
                  label,
                  maxLines: 2,
                  textAlign: TextAlign.center,
                  style: type(
                    17,
                    weight: FontWeight.w600,
                    color: ink,
                    tracking: -.3,
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
    return Press(
      label,
      run,
      feel: true,
      DecoratedBox(
        decoration: BoxDecoration(
          color: strong ? tones.ink : tones.ink.withValues(alpha: .12),
          borderRadius: BorderRadius.circular(40),
        ),
        child: words,
      ),
    );
  }
}

class TestClose extends StatelessWidget {
  const TestClose(this.name, this.run, {super.key});
  final String name;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => Press(
    name,
    run,
    feel: true,
    GlassSurface(
      child: SizedBox.square(
        dimension: 44,
        child: Center(
          child: CircleMark(
            Icons.close,
            44,
            plain: 20,
            color: Tones.of(context).ink,
          ),
        ),
      ),
    ),
  );
}

class TestSteps extends StatelessWidget {
  const TestSteps(this.at, this.count, {required this.name, super.key});
  final int at, count;
  final String name;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final big = televisionOf(context) ? 12.0 : 7.0;
    return Semantics(
      label: name,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: big,
        children: [
          for (var i = 0; i < count; i++)
            AnimatedContainer(
              duration: motion(context, 260),
              curve: curve,
              width: i == at ? big * 3 : big,
              height: big,
              decoration: BoxDecoration(
                color: ink.withValues(alpha: i <= at ? .9 : .3),
                borderRadius: BorderRadius.circular(big),
              ),
            ),
        ],
      ),
    );
  }
}
