import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/wp_glyph.dart';
import '../front/group_parts.dart';
import '../front/jackets.dart';
import '../front/pieces.dart';
import 'arrival_card.dart';
import 'tidy.dart';

class TidyPage extends StatefulWidget {
  const TidyPage({this.scroll, this.joined = const {}, super.key});
  final ScrollController? scroll;
  final Set<int> joined;

  @override
  State<TidyPage> createState() => _TidyPageState();
}

class _TidyPageState extends State<TidyPage> {
  late final joined = {...widget.joined};
  final left = <int>{};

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
        for (final (i, fix) in fixes.indexed)
          if (!left.contains(i))
            Padding(
              padding: const EdgeInsets.only(bottom: 14),
              child: AnimatedSize(
                duration: motion(context, 320),
                curve: Curves.easeOutCubic,
                alignment: Alignment.topCenter,
                child: joined.contains(i)
                    ? _Joined(fix, () => setState(() => joined.remove(i)))
                    : _FixCard(
                        fix,
                        join: () => setState(() => joined.add(i)),
                        leave: () => setState(() => left.add(i)),
                      ),
              ),
            ),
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
  const _FixCard(this.fix, {required this.join, required this.leave});
  final Fix fix;
  final VoidCallback join, leave;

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
            Pill('Leave', leave),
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

class _Joined extends StatelessWidget {
  const _Joined(this.fix, this.undo);
  final Fix fix;
  final VoidCallback undo;

  @override
  Widget build(BuildContext context) => _Card(
    Row(
      spacing: 12,
      children: [
        const WpGlyph(Icons.check_circle_outline, size: 22),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(fix.keeps, 17, book: fix.person, tracking: -.2),
              text(
                'Joined, ${plural(fix.sides.fold(0, (sum, one) => sum + one.count), 'book')}',
                13,
                color: quiet(context),
              ),
            ],
          ),
        ),
        Pill('Undo', undo),
      ],
    ),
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
