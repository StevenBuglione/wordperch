import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../domain/chapter_thoughts.dart';
import '../../domain/kept_lines.dart';
import '../../reader/corners/middle_proposal.dart';
import '../../reader/display_options.dart';
import '../../reader/reading_session.dart';
import '../../ui/chapter_end/doubt_line.dart';
import '../../ui/chapter_end/kept_line.dart';

const wickham = BookDoubt(
  asks:
      'Jane doesn’t know what to think of Wickham’s story. Elizabeth does. What about you?',
  from: BookLine('One does not know what to think.', 17),
  sides: [
    DoubtSide(
      'I believe him',
      'After Chapter 17 you believed Wickham. So did Elizabeth.',
    ),
    DoubtSide(
      'I don’t',
      'After Chapter 17 you didn’t believe Wickham. Elizabeth still did.',
    ),
  ],
  settled: BookLine('Till this moment, I never knew myself.', 36),
);

const originLines = [
  KeptLine(
    BookLine(
      'I have called this principle, by which each slight variation, if useful, is preserved, by the term of Natural Selection',
      3,
    ),
    since: Duration(days: 9),
  ),
  KeptLine(
    BookLine(
      'the earth would soon be covered by the progeny of a single pair.',
      3,
    ),
    since: Duration(days: 8),
  ),
];

class ChapterEnds extends StatefulWidget {
  const ChapterEnds({
    required this.child,
    this.doubt,
    this.lines = const [],
    this.side,
    super.key,
  });
  final Widget child;
  final BookDoubt? doubt;
  final List<KeptLine> lines;
  final int? side;

  @override
  State<ChapterEnds> createState() => _ChapterEndsState();
}

class _ChapterEndsState extends State<ChapterEnds> {
  late int? side = widget.side;
  DoubtAsking asking = const DoubtAsking();

  Widget? _end(ReadingSession r, int section) {
    final chapter = section + 1, ink = pageInk(r), doubt = widget.doubt;
    void go(BookLine line) => r.load(line.chapter - 1, 0);
    final Widget? shown = switch (doubt) {
      final doubt? when chapter == doubt.from.chapter => DoubtLine(
        doubt,
        ink: ink,
        side: side,
        asking: asking,
        choose: (i) => setState(() => side = side == i ? null : i),
        stop: (now) =>
            setState(() => asking = now ? asking.stop : const DoubtAsking()),
      ),
      final doubt?
          when chapter == doubt.settled.chapter &&
              comesBack(doubt, side: side, finished: chapter) =>
        DoubtReturn(doubt, side!, ink: ink, go: go),
      _ when widget.lines.isNotEmpty => KeptLines(
        dueLines(widget.lines),
        ink: ink,
        go: go,
        answered: (_, {required known}) {},
      ),
      _ => null,
    };
    return shown == null
        ? null
        : Padding(padding: const EdgeInsets.only(top: 34), child: shown);
  }

  @override
  Widget build(BuildContext context) => MiddleProposal(
    (_) => (top: null, bottom: null),
    end: _end,
    child: widget.child,
  );
}
