import 'package:flutter/material.dart';
import '../../books.dart';
import '../../kit.dart';
import '../../presets.dart';

/// A cover selects evidence in the current answer. It does not change
/// the active book or the history of the conversation.
class PassagePair extends StatelessWidget {
  const PassagePair(this.d, this.selected, this.choose, {super.key});
  final Display d;
  final int selected;
  final ValueChanged<int> choose;
  @override
  Widget build(BuildContext context) {
    final tv = d.couch;
    final width = tv
        ? 191.0
        : d.short
        ? 68.0
        : d.h <= 650
        ? 98.0
        : d.wide
        ? 142.0
        : d.split
        ? 154.0
        : 74.0;
    final space = tv
        ? 31.0
        : d.short || d.h <= 650
        ? 10.0
        : 18.0;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if ((d.wide || d.split) && !d.short) ...[
          text('Side by side', tv ? 45 : 30, book: true),
          gap(space),
        ],
        Row(
          spacing: tv ? 42 : 14,
          children: [
            for (final (i, id) in const [0, 3].indexed)
              Expanded(
                child: Semantics(
                  selected: selected == i,
                  child: Press(
                    'Source ${books[id].title}',
                    () => choose(i),
                    Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Jacket(id, width),
                        gap(12),
                        text(
                          i == 0 ? 'The deadline' : 'The cause',
                          tv ? 35 : 19,
                          book: true,
                          align: TextAlign.center,
                        ),
                        gap(5),
                        text(
                          i == 0 ? 'Chapter 2' : 'Chapter 1',
                          tv ? 23 : 14,
                          color: selected == i ? gold : muted,
                        ),
                      ],
                    ),
                    radius: 18,
                  ),
                ),
              ),
          ],
        ),
        gap(space),
        Semantics(
          liveRegion: true,
          child: Text(
            selected == 0
                ? '“One hour for each line.”'
                : '“As the Moon pulls on the ocean, the level of the water changes.”',
            textAlign: TextAlign.center,
            style: type(
              tv ? 38 : 21,
              book: true,
            ).copyWith(fontStyle: FontStyle.italic),
          ),
        ),
      ],
    );
  }
}
