import 'package:flutter/material.dart';
import '../../kit.dart';
import '../components.dart';

/// The notebook switcher and per-note tabs use the same quiet selection.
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
    final d = displayOf(context), tv = d.couch, t = Tones.of(context);
    return Container(
      padding: const EdgeInsets.all(4),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(80),
        color: t.ink.withValues(alpha: .065),
      ),
      child: Row(
        children: [
          for (int i = 0; i < labels.length; i++)
            Expanded(
              child: Semantics(
                selected: i == selected,
                child: Press(
                  labels[i],
                  () => choose(i),
                  AnimatedContainer(
                    duration: motion(context, 155),
                    curve: curve,
                    constraints: BoxConstraints(minHeight: tv ? 52 : 34),
                    decoration: BoxDecoration(
                      borderRadius: BorderRadius.circular(80),
                      color: i == selected
                          ? t.ink.withValues(alpha: .18)
                          : Colors.transparent,
                    ),
                    alignment: Alignment.center,
                    padding: const EdgeInsets.symmetric(
                      horizontal: 4,
                      vertical: 4,
                    ),
                    child: text(
                      labels[i],
                      tv
                          ? 23
                          : d.short
                          ? 13
                          : 15,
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
    );
  }
}
