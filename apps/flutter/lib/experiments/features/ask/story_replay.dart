import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../catalog/jacket.dart';
import '../../catalog/samples.dart';
import 'conversations.dart';

class StoryReplay extends StatelessWidget {
  const StoryReplay(this.d, this.turn, this.next, this.resume, {super.key});
  final Display d;
  final Turn turn;
  final ValueChanged<Example> next;
  final VoidCallback resume;
  @override
  Widget build(BuildContext context) {
    final tv = d.couch;
    final i = turn.example!.index;
    final narrow = d.mobile && !d.short;
    final art = Jacket(
      0,
      tv
          ? 270
          : narrow
          ? 140
          : d.short
          ? 87
          : 172,
    );
    final description = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            for (int step = 0; step < 3; step++)
              Expanded(
                child: Press(
                  'Chapter ${moments[step].chapter}',
                  () => next(Example.values[step]),
                  Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 3,
                      vertical: 10,
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Container(color: step <= i ? gold : glass, height: 3),
                        gap(6),
                        text(
                          'Chapter ${moments[step].chapter}',
                          tv ? 23 : 14,
                          color: i == step ? gold : muted,
                        ),
                      ],
                    ),
                  ),
                ),
              ),
          ],
        ),
        gap(10),
        text(
          turn.title,
          tv
              ? 76
              : d.mobile
              ? 31
              : 44,
          book: true,
        ),
        gap(10),
        text(
          turn.answer,
          tv
              ? 38
              : d.mobile
              ? 20
              : 24,
          book: true,
          height: 1.36,
        ),
        gap(d.short ? 12 : 32),
        Wrap(
          spacing: 10,
          runSpacing: 7,
          children: [
            if (i < 2)
              action(
                'Next',
                Icons.chevron_right,
                () => next(Example.values[i + 1]),
                primary: true,
                first: tv,
                tv: tv,
              ),
            action(
              'Resume reading',
              Icons.menu_book_outlined,
              resume,
              primary: i == 2,
              first: tv && i == 2,
              tv: tv,
              flat: i != 2,
            ),
          ],
        ),
      ],
    );
    return Center(
      child: SingleChildScrollView(
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: tv ? 1220 : 720),
          child: narrow
              ? Column(children: [art, gap(20), description])
              : Row(
                  children: [
                    art,
                    gap(tv ? 60 : 38),
                    Expanded(child: description),
                  ],
                ),
        ),
      ),
    );
  }
}
