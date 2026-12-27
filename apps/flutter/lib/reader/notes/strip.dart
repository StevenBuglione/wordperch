import 'dart:ui' show SemanticsRole;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../components.dart';

class NoteStrip extends StatelessWidget {
  const NoteStrip(
    this.labels,
    this.selected,
    this.choose, {
    this.lastFocus,
    super.key,
  });
  final List<String> labels;
  final int selected;
  final ValueChanged<int> choose;
  final FocusNode? lastFocus;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), t = Tones.of(context);
    return Align(
      alignment: Alignment.centerLeft,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 400),
        child: Semantics(
          role: SemanticsRole.tabBar,
          container: true,
          explicitChildNodes: true,
          child: Row(
            children: [
              for (int i = 0; i < labels.length; i++)
                Flexible(
                  child: Semantics(
                    role: SemanticsRole.tab,
                    selected: i == selected,
                    inMutuallyExclusiveGroup: true,
                    child: Press(
                      labels[i],
                      () => choose(i),
                      AnimatedContainer(
                        duration: motion(context, 155),
                        curve: curve,
                        constraints: const BoxConstraints(minHeight: 44),
                        decoration: BoxDecoration(
                          border: Border(
                            bottom: BorderSide(
                              width: 2,
                              color: i == selected
                                  ? t.resolve(gold)
                                  : Colors.transparent,
                            ),
                          ),
                        ),
                        alignment: Alignment.center,
                        padding: const EdgeInsets.symmetric(
                          horizontal: 4,
                          vertical: 4,
                        ),
                        child: text(
                          labels[i],
                          d.short ? 13 : 15,
                          bold: i == selected,
                          lines: 1,
                          color: i == selected ? t.ink : t.secondary,
                        ),
                      ),
                      focusNode: i == labels.length - 1 ? lastFocus : null,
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
