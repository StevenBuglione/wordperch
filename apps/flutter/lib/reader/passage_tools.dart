import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import 'i18n/language.dart';

typedef PassageAction = (String, IconData, VoidCallback);

Alignment passageAlignment(double start, double end, double height) {
  const toolbar = 50.0, clearance = 48.0;
  if (height < toolbar + clearance) return Alignment.bottomCenter;
  final first = start < end ? start : end;
  final last = start < end ? end : start;
  final above = first - clearance - toolbar;
  final below = last + clearance;
  final top = above >= 0 || first > height - last ? above : below;
  return FractionalOffset(.5, (top / (height - toolbar)).clamp(0.0, 1.0));
}

class PassageTools extends StatelessWidget {
  const PassageTools(this.actions, this.ink, this.dismiss, {super.key});
  final List<PassageAction> actions;
  final Color ink;
  final VoidCallback dismiss;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (c, box) {
      final controls = [...actions, ('Close selection', Icons.close, () {})];
      final d = displayOf(c);
      final phone = d.mobile && !d.short;
      final tone = ink.computeLuminance() < .5 ? Tones.paper : Tones.of(c);
      final named =
          phone &&
          box.maxWidth >= controls.length * 44 + 50 &&
          MediaQuery.textScalerOf(c).scale(16) <= 18;
      Widget control(String title, IconData icon, VoidCallback run) {
        void choose() {
          dismiss();
          run();
        }

        final label = !named
            ? null
            : switch (icon) {
                Icons.chat_bubble_outline => c.words.aiFeatureAsk,
                Icons.lightbulb_outline => c.words.aiFeatureExplain,
                _ => null,
              };
        if (label == null) {
          return circle(title, icon, choose, flat: true, tint: ink);
        }
        return Press(
          title,
          choose,
          Container(
            alignment: Alignment.center,
            constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
            padding: const EdgeInsets.symmetric(horizontal: 9),
            child: text(
              label,
              16,
              weight: FontWeight.w500,
              color: ink,
              lines: 1,
            ),
          ),
          grow: false,
        );
      }

      final row = Row(
        mainAxisSize: MainAxisSize.min,
        mainAxisAlignment: MainAxisAlignment.spaceEvenly,
        children: [
          for (final (title, icon, run) in controls)
            Tooltip(
              message: title,
              excludeFromSemantics: true,
              child: control(title, icon, run),
            ),
        ],
      );
      final strip = SizedBox(
        height: 44,
        child: SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: row,
        ),
      );
      if (!phone) return strip;
      return ToneScope(
        tone,
        child: GlassSurface(
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 3),
            child: strip,
          ),
        ),
      );
    },
  );
}
