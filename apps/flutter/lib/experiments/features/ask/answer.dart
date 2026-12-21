import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../accounts/profile.dart';
import 'conversations.dart';
import 'turn_widgets.dart';

class AskAnswer extends StatelessWidget {
  const AskAnswer(this.d, this.source, this.links, this.save, {super.key});
  final Display d;
  final VoidCallback source, links, save;
  @override
  Widget build(BuildContext context) {
    final tv = d.couch;
    final nav = context.read<AppNavigation>();
    final data = nav.data;
    final turn = context.watch<Conversations>().latest;
    final id = turn == null ? data.contextBook : turn.scope.book;
    final previous = context.watch<Conversations>().active?.turns ?? [];
    final personal = !context.select<Profile, bool>(
      (p) => p.on('Keep notes out of answers'),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        if (!tv && previous.length > 1)
          for (final turn in previous.take(previous.length - 1)) ...[
            ReaderQuestion(d, turn.prompt),
            gap(14),
            text(turn.answer, d.split ? 20 : 17, height: 1.45),
            gap(28),
          ],
        ReaderQuestion(d, data.prompt),
        gap(
          tv
              ? 28
              : d.short
              ? 6
              : 15,
        ),
        text(
          data.answer,
          tv
              ? 45
              : d.split
              ? 20
              : 17,
          height: tv ? 1.28 : 1.45,
          book: tv,
        ),
        gap(5),
        if (!tv && id != null) ...[
          TurnLink(
            id == 0 ? 'Chapter 6  ·  The river gate' : 'Read passage',
            Icons.menu_book_outlined,
            source,
          ),
          if (id == 0 && personal && !d.short)
            Container(
              margin: const EdgeInsets.only(top: 10),
              padding: const EdgeInsets.only(left: 14),
              decoration: const BoxDecoration(
                border: Border(left: BorderSide(color: gold, width: 2)),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text('Your note from Chapter 3', 14, color: muted),
                  gap(5),
                  Text(
                    insight,
                    style: type(
                      d.wide ? 23 : 19,
                      book: true,
                    ).copyWith(fontStyle: FontStyle.italic),
                  ),
                ],
              ),
            ),
          gap(15),
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            primary: false,
            child: Row(
              spacing: 10,
              children: [
                if (id == 0)
                  TurnAction(
                    d,
                    'Show connections',
                    Icons.people_outline,
                    links,
                  ),
                TurnAction(
                  d,
                  'Save to Notebook',
                  Icons.bookmark_border,
                  save,
                  primary: id != 0,
                ),
              ],
            ),
          ),
          action(
            '${turn?.model ?? data.model}   ·   Sources & steps',
            Icons.chevron_right,
            () => nav.go(Destination.trace),
            flat: true,
          ),
        ],
      ],
    );
  }
}
