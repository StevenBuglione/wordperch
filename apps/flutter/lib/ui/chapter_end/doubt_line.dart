import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../domain/chapter_end_words.dart';
import '../../domain/chapter_thoughts.dart';
import '../motion.dart';
import '../press.dart';
import '../tokens.dart';
import '../typography.dart';
import 'quiet_choice.dart';

class DoubtLine extends StatelessWidget {
  const DoubtLine(
    this.doubt, {
    required this.ink,
    required this.side,
    required this.asking,
    required this.choose,
    required this.stop,
    this.words = const ChapterEndWords(),
    super.key,
  });
  final BookDoubt doubt;
  final Color ink;
  final int? side;
  final DoubtAsking asking;
  final ValueChanged<int> choose;
  final ValueChanged<bool> stop;
  final ChapterEndWords words;

  Widget _shown(BuildContext context, bool shown, Widget child) =>
      IgnorePointer(
        ignoring: !shown,
        child: ExcludeSemantics(
          excluding: !shown,
          child: AnimatedOpacity(
            opacity: shown ? 1 : 0,
            duration: motion(context, 200),
            child: child,
          ),
        ),
      );

  @override
  Widget build(BuildContext context) {
    if (asking.stopped) {
      return Row(
        crossAxisAlignment: CrossAxisAlignment.baseline,
        textBaseline: TextBaseline.alphabetic,
        children: [
          Expanded(
            child: Text(words.stopped, style: quietLine(ink, strength: .66)),
          ),
          QuietChoice(words.undo, () => stop(false), ink: ink, bare: true),
        ],
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 6,
      children: [
        Text(doubt.asks, style: quietLine(ink)),
        const SizedBox(height: 0),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            for (final (i, choice) in doubt.sides.indexed)
              QuietChoice(
                choice.says,
                () => choose(i),
                ink: ink,
                chosen: side == i,
              ),
          ],
        ),
        Stack(
          alignment: AlignmentDirectional.centerStart,
          children: [
            _shown(
              context,
              side != null,
              Text(words.kept, style: quietLine(ink, strength: .62)),
            ),
            _shown(
              context,
              side == null,
              QuietChoice(
                words.stopAsking,
                () => stop(true),
                ink: ink,
                bare: true,
              ),
            ),
          ],
        ),
      ],
    );
  }
}

class DoubtReturn extends StatelessWidget {
  const DoubtReturn(
    this.doubt,
    this.side, {
    required this.ink,
    required this.go,
    this.words = const ChapterEndWords(),
    super.key,
  });
  final BookDoubt doubt;
  final int side;
  final Color ink;
  final ValueChanged<BookLine> go;
  final ChapterEndWords words;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: 8,
    children: [
      Text(doubt.sides[side].comesBack, style: quietLine(ink)),
      Press(
        '${doubt.settled.words} ${words.chapter(doubt.settled.chapter)}',
        () => go(doubt.settled),
        radius: UiCorner.cell,
        grow: false,
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 4),
          child: Text(
            '“${doubt.settled.words}”',
            style: type(
              20,
              book: true,
              optical: true,
              color: ink.withValues(alpha: .92),
              height: 1.36,
            ),
          ),
        ),
      ),
    ],
  );
}
