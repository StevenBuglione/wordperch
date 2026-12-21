import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../app/tool_page.dart';
import '../../catalog/jacket.dart';
import '../../catalog/samples.dart';
import '../library/covers.dart';
import '../reader/reading_controller.dart';
import 'clippings.dart';
import 'review.dart';

const noteTools = {
  Destination.highlights,
  Destination.exportPage,
  Destination.revisions,
  Destination.suggestions,
  Destination.outbox,
  Destination.conflict,
  Destination.propose,
  Destination.anchor,
  Destination.words,
  Destination.due,
  Destination.quoteCard,
  Destination.savedView,
};

class NoteTools extends StatelessWidget {
  const NoteTools(this.d, this.page, {super.key});
  final Display d;
  final Destination page;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    return switch (page) {
      Destination.highlights || Destination.exportPage => Clippings(
        d,
        exporting: page == Destination.exportPage,
      ),
      Destination.revisions ||
      Destination.suggestions ||
      Destination.outbox => NoteActivity(d, page),
      Destination.conflict || Destination.propose => NoteReview(
        d,
        conflict: page == Destination.conflict,
      ),
      Destination.anchor => ToolPage(
        d,
        'Moved passage',
        'Is this the same line?',
        'A different edition has new page numbers.',
        icon: Icons.location_on_outlined,
        controls: [
          c.quote('Saved · Chapter 6', moments[1].passage),
          c.quote(
            'Closest match · Page 84',
            'Jory was still at the gate. He had stayed long past his watch…',
          ),
          c.toggle('Use the new location', 'The old reference is preserved'),
          c.button('Done', c.nav.back),
        ],
      ),
      Destination.words => ToolPage(
        d,
        'Notebook',
        'Vocabulary',
        'Words you’ve saved in context',
        icon: Icons.translate,
        controls: [
          if (context.watch<ReaderPreferences>().wordSaved)
            c.link(
              Destination.word,
              'The regular rise and fall of the sea',
              Icons.bookmark_outline,
              'Tide',
            ),
          ToolRow(
            d,
            'Watch',
            () => c.nav.go(Destination.scenePassage, id: 1),
            subtitle: 'A period of duty · Chapter 6',
            icon: Icons.menu_book,
          ),
          c.link(
            Destination.bank,
            'Practice in context',
            Icons.lightbulb_outline,
          ),
          c.link(Destination.word, 'Look up another word', Icons.search),
        ],
      ),
      Destination.quoteCard => ToolPage(
        d,
        'Highlights',
        'Share a passage',
        'Only this quote and its attribution are included.',
        icon: Icons.share_outlined,
        controls: [
          if (!c.profile.on('Text only'))
            Align(
              alignment: Alignment.centerLeft,
              child: Jacket(0, d.mobile ? 70 : 105),
            ),
          c.quote('Mae Linden   ·   The River Gate', moments[1].passage),
          c.toggle('Text only'),
          c.confirm(
            'Prepare to share',
            'Review the attribution. No private notes are included.',
            'Preview ready',
          ),
        ],
      ),
      Destination.savedView => ToolPage(
        d,
        'Notebook',
        'Saved study',
        'The River Gate   ·   Through Chapter 7',
        icon: Icons.bookmark_border,
        controls: [
          c.link(
            Destination.sceneRecap,
            'Three moments',
            Icons.history,
            'The story so far',
          ),
          c.link(
            Destination.sceneBond,
            'View the relationship',
            Icons.people_outline,
            'Mara and Jory',
          ),
          c.link(
            Destination.sceneQuiz,
            'Check your recall',
            Icons.check,
            'Quiz',
          ),
          c.link(
            Destination.due,
            'Review a missed question',
            Icons.lightbulb_outline,
          ),
        ],
      ),
      Destination.due => _Cards(d),
      _ => throw StateError('Unknown notebook action'),
    };
  }
}

class _Cards extends StatefulWidget {
  const _Cards(this.d);
  final Display d;
  @override
  State<_Cards> createState() => _CardsState();
}

class _CardsState extends State<_Cards> {
  int card = 0;
  bool shown = false;
  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    return Center(
      child: SingleChildScrollView(
        padding: EdgeInsets.fromLTRB(
          d.gutter,
          d.top + 8,
          d.gutter,
          d.bottom + 12,
        ),
        child: Column(
          children: [
            if (!d.short)
              Jacket(
                0,
                d.couch
                    ? 188
                    : d.h <= 650
                    ? 74
                    : 111,
              ),
            gap(18),
            text(
              'The River Gate   ·   Chapter ${card == 0 ? 6 : 7}',
              d.meta,
              color: gold,
            ),
            gap(16),
            text(
              [
                'Why did Jory stay?',
                'What sets the deadline?',
                'All caught up',
              ][card],
              d.couch
                  ? 56
                  : d.mobile
                  ? 32
                  : 41,
              book: true,
              align: TextAlign.center,
            ),
            if (shown && card < 2) ...[
              gap(12),
              text(
                card == 0
                    ? 'He kept his promise to Mara.'
                    : 'The rising tide will close the gate.',
                d.meta * 1.3,
                color: muted,
                align: TextAlign.center,
              ),
            ],
            gap(30),
            if (card == 2)
              action(
                'Done',
                null,
                context.read<AppNavigation>().back,
                tv: d.couch,
                first: true,
                primary: true,
              )
            else if (!shown)
              action(
                'Show answer',
                null,
                () => setState(() => shown = true),
                tv: d.couch,
                primary: true,
                first: true,
              )
            else
              Wrap(
                spacing: 14,
                runSpacing: 8,
                children: [
                  action(
                    'Try again',
                    null,
                    () => setState(() => shown = false),
                    tv: d.couch,
                  ),
                  action(
                    card == 0 ? 'Next card' : 'Finish',
                    null,
                    () => setState(() {
                      card++;
                      shown = false;
                    }),
                    tv: d.couch,
                    primary: true,
                    first: true,
                  ),
                ],
              ),
          ],
        ),
      ),
    );
  }
}
