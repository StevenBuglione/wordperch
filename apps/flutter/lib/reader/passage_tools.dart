import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import 'composer/chips.dart';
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

  static final _goesBack = {
    Icons.edit_note,
    Icons.chat_bubble_outline,
    Icons.lightbulb_outline,
    Icons.menu_book_outlined,
  };

  @override
  Widget build(BuildContext context) => Builder(
    builder: (c) {
      final close = (c.words.readerCloseSelection, Icons.close, () {});
      final phone = displayOf(c).mobile;
      final keeps = displayOf(c).roomy;
      final tone = ink.computeLuminance() < .5 ? Tones.paper : Tones.of(c);
      Widget control(String title, IconData icon, VoidCallback run) {
        void choose() {
          if (!keeps || !_goesBack.contains(icon)) dismiss();
          run();
        }

        if (!phone || icon == Icons.close) {
          return circle(title, icon, choose, flat: true, tint: ink);
        }
        return Press(
          title,
          choose,
          Container(
            alignment: Alignment.center,
            constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
            padding: const EdgeInsets.symmetric(horizontal: 6),
            child: text(
              switch (icon) {
                Icons.chat_bubble_outline => c.words.aiFeatureAsk,
                Icons.edit_note => c.words.readerNote,
                _ => title,
              },
              15,
              weight: FontWeight.w500,
              color: ink,
              lines: 1,
            ),
          ),
          grow: false,
        );
      }

      Widget named(PassageAction action) => Tooltip(
        message: action.$1,
        excludeFromSemantics: true,
        child: control(action.$1, action.$2, action.$3),
      );
      Widget strip(List<PassageAction> shown) => SizedBox(
        height: 44,
        child: SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            mainAxisAlignment: MainAxisAlignment.spaceEvenly,
            children: [for (final action in shown) named(action)],
          ),
        ),
      );
      if (!phone) return strip([...actions, close]);
      return ToneScope(
        tone,
        child: Semantics(
          container: true,
          explicitChildNodes: true,
          child: GlassSurface(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 3),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Flexible(child: SideFade(strip(actions))),
                  named(close),
                ],
              ),
            ),
          ),
        ),
      );
    },
  );
}
