import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/components.dart' show showPage;
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/wp_glyph.dart';
import '../front/group_parts.dart';
import '../front/jackets.dart';
import '../front/pieces.dart';
import 'arrival_card.dart';
import 'tidy.dart';

Widget? tidyRow({required bool people, required bool admin}) =>
    admin && doubled(people: people).isNotEmpty
    ? TidyRow(people: people)
    : null;

class TidyRow extends StatelessWidget {
  const TidyRow({required this.people, super.key});
  final bool people;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(pageEdge, 0, pageEdge, 30),
    child: Press(
      'Tidy up, ${tidyNote(people: people)}',
      () => showPage<void>(context, TidyPage(people: people)),
      Container(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 11),
        decoration: BoxDecoration(
          color: tabFill(Tones.of(context)),
          borderRadius: BorderRadius.circular(20),
        ),
        child: Row(
          spacing: 12,
          children: [
            CoverPile([
              for (final side in doubled(people: people).first.sides)
                side.books.first,
            ], 48),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text('Tidy up', 17, tracking: -.35),
                  text(tidyNote(people: people), 13, color: quiet(context)),
                ],
              ),
            ),
            WpGlyph(Icons.chevron_right, size: 15, color: quiet(context)),
          ],
        ),
      ),
      radius: 20,
      grow: false,
    ),
  );
}

class TidyPage extends StatefulWidget {
  const TidyPage({
    required this.people,
    this.scroll,
    this.joined = const {},
    this.apart = const {},
    super.key,
  });
  final bool people;
  final ScrollController? scroll;
  final Set<int> joined, apart;

  @override
  State<TidyPage> createState() => _TidyPageState();
}

class _TidyPageState extends State<TidyPage> {
  late final joined = {...widget.joined};
  late final apart = {...widget.apart};

  @override
  Widget build(BuildContext context) => ReachTop(
    heading: const GroupTop('Tidy up'),
    (context, status) => ListView(
      controller: widget.scroll,
      clipBehavior: Clip.none,
      padding: EdgeInsets.only(
        top: status,
        bottom: PhoneChrome.clearanceOf(context) + 24,
      ),
      children: [
        const ListTitle('Tidy up', 'Nothing changes until you say so.'),
        for (final (i, fix) in doubled(people: widget.people).indexed)
          Padding(
            padding: const EdgeInsets.only(bottom: 14),
            child: AnimatedSize(
              duration: motion(context, 320),
              curve: Curves.easeOutCubic,
              alignment: Alignment.topCenter,
              child: _fix(i, fix),
            ),
          ),
        if (widget.people) ...[
          gap(20),
          const Heading('Only the spelling differs'),
          for (final (i, (from, to)) in spelling.indexed)
            _Spelling(from, to, last: i == spelling.length - 1),
          gap(16),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: pageEdge),
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: Pill('Fix all ${spelling.length}', () {}, strong: true),
            ),
          ),
        ],
      ],
    ),
  );

  Widget _fix(int i, Fix fix) {
    if (joined.contains(i)) {
      final count = fix.sides.fold(0, (sum, side) => sum + side.count);
      return _Settled(
        Icons.check_circle_outline,
        fix.keeps,
        'Joined, ${plural(count, 'book')}',
        () => setState(() => joined.remove(i)),
        fix.person,
      );
    }
    if (apart.contains(i)) {
      return _Settled(
        fix.person ? Icons.people_outline : Icons.library_books_outlined,
        fix.sides.map((side) => side.name).join(', '),
        'Kept apart',
        () => setState(() => apart.remove(i)),
        fix.person,
      );
    }
    return _FixCard(
      fix,
      join: () => setState(() => joined.add(i)),
      part: () => setState(() => apart.add(i)),
    );
  }
}

class _Settled extends StatelessWidget {
  const _Settled(this.icon, this.name, this.note, this.undo, this.person);
  final IconData icon;
  final String name, note;
  final VoidCallback undo;
  final bool person;

  @override
  Widget build(BuildContext context) => _Card(
    Row(
      spacing: 12,
      children: [
        WpGlyph(icon, size: 22),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(name, 17, book: person, tracking: -.2),
              text(note, 13, color: quiet(context)),
            ],
          ),
        ),
        Pill('Undo', undo),
      ],
    ),
  );
}

class _Card extends StatelessWidget {
  const _Card(this.child);
  final Widget child;

  @override
  Widget build(BuildContext context) => Container(
    width: double.infinity,
    margin: const EdgeInsets.symmetric(horizontal: pageEdge),
    padding: const EdgeInsets.all(18),
    decoration: BoxDecoration(
      color: tabFill(Tones.of(context)),
      borderRadius: BorderRadius.circular(24),
    ),
    child: child,
  );
}

class _FixCard extends StatelessWidget {
  const _FixCard(this.fix, {required this.join, required this.part});
  final Fix fix;
  final VoidCallback join, part;

  @override
  Widget build(BuildContext context) => _Card(
    Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(fix.ask, 20, weight: FontWeight.w700, tracking: -.5),
        gap(16),
        if (largeText(context))
          for (final side in fix.sides)
            Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: Row(
                spacing: 16,
                children: [
                  SeatedCover(side.books.first, 96),
                  Expanded(child: _name(context, side)),
                ],
              ),
            )
        else
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 14,
            children: [
              for (final side in fix.sides)
                Expanded(child: _side(context, side)),
            ],
          ),
        gap(14),
        text(fix.why, 15, color: quiet(context), tracking: -.2),
        gap(16),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            Pill('Join as ${fix.keeps}', join, strong: !fix.guess),
            Pill('Keep apart', part),
          ],
        ),
      ],
    ),
  );

  Widget _side(BuildContext context, Side side) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      SizedBox(
        height: 96,
        child: Align(
          alignment: AlignmentDirectional.bottomStart,
          child: side.books.length > 1
              ? CoverPile(side.books, 96)
              : SeatedCover(side.books.single, 96),
        ),
      ),
      gap(9),
      _name(context, side),
    ],
  );

  Widget _name(BuildContext context, Side side) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(
        side.name,
        17,
        book: fix.person,
        weight: fix.person ? null : FontWeight.w600,
        tracking: -.2,
        height: 1.18,
        lines: 2,
      ),
      gap(1),
      text(plural(side.count, 'book'), 13, color: quiet(context)),
    ],
  );
}

class _Spelling extends StatelessWidget {
  const _Spelling(this.from, this.to, {required this.last});
  final String from, to;
  final bool last;

  @override
  Widget build(BuildContext context) => Container(
    margin: const EdgeInsets.symmetric(horizontal: pageEdge),
    padding: const EdgeInsets.symmetric(vertical: 11),
    decoration: BoxDecoration(
      border: last
          ? null
          : Border(
              bottom: BorderSide(
                width: .5,
                color: Tones.of(context).ink.withValues(alpha: .16),
              ),
            ),
    ),
    child: Row(
      spacing: 10,
      children: [
        Expanded(
          child: text(from, 17, book: true, color: quiet(context), lines: 1),
        ),
        WpGlyph(Icons.arrow_forward, size: 15, color: quiet(context)),
        Expanded(child: text(to, 17, book: true, lines: 1)),
      ],
    ),
  );
}
