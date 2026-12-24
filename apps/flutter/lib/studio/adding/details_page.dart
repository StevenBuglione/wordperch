import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';
import '../front/group_parts.dart';
import '../front/jackets.dart';
import '../front/pieces.dart';
import 'arrival_card.dart';
import 'cover_choice.dart';
import 'edit_sheet.dart';
import 'facts.dart';

class DetailsPage extends StatelessWidget {
  const DetailsPage(this.facts, {this.scroll, super.key});
  final BookFacts facts;
  final ScrollController? scroll;

  @override
  Widget build(BuildContext context) => ReachTop(
    heading: const GroupTop('Book details'),
    (context, status) => ListView(
      controller: scroll,
      clipBehavior: Clip.none,
      padding: EdgeInsets.only(
        top: status - 30,
        bottom: PhoneChrome.clearanceOf(context) + 24,
      ),
      children: [
        Center(child: SeatedCover(facts.book, 186)),
        gap(12),
        Center(child: text(facts.cover, 13, color: quiet(context))),
        gap(8),
        Center(child: Pill('Change cover', () => chooseCover(context, facts))),
        gap(26),
        if (!facts.found) ...[const _NotFound(), gap(16)],
        FactGroup(facts.main),
        gap(16),
        FactGroup(facts.more),
        gap(16),
        ActionGroup([
          (Icons.search, 'Look it up again', 'Leaves what you changed alone'),
          if (facts.onlyYou)
            (Icons.lock_outline, 'Only you can see it', 'Share with everyone')
          else
            (Icons.people_outline, 'Everyone here can see it', null),
          if (facts.found)
            (Icons.undo, 'Go back to the file’s own details', null),
        ]),
      ],
    ),
  );
}

class Group extends StatelessWidget {
  const Group(this.children, {super.key});
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Container(
    margin: const EdgeInsets.symmetric(horizontal: pageEdge),
    decoration: BoxDecoration(
      color: tabFill(Tones.of(context)),
      borderRadius: BorderRadius.circular(20),
    ),
    child: Column(
      children: [
        for (final (i, child) in children.indexed)
          Container(
            margin: const EdgeInsetsDirectional.only(start: 16),
            padding: const EdgeInsetsDirectional.only(end: 14),
            constraints: const BoxConstraints(minHeight: 52),
            alignment: AlignmentDirectional.centerStart,
            decoration: BoxDecoration(
              border: i == 0
                  ? null
                  : Border(
                      top: BorderSide(
                        width: .5,
                        color: Tones.of(context).ink.withValues(alpha: .16),
                      ),
                    ),
            ),
            child: child,
          ),
      ],
    ),
  );
}

class FactGroup extends StatelessWidget {
  const FactGroup(this.facts, {super.key});
  final List<BookFact> facts;

  @override
  Widget build(BuildContext context) =>
      Group([for (final fact in facts) FactRow(fact)]);
}

class FactRow extends StatelessWidget {
  const FactRow(this.fact, {super.key});
  final BookFact fact;

  @override
  Widget build(BuildContext context) => Press(
    '${fact.label}, ${fact.value}, ${fact.from}',
    () => editFact(context, fact),
    Padding(
      padding: const EdgeInsets.symmetric(vertical: 11),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            spacing: 10,
            children: [
              text(fact.label, 13, color: quiet(context)),
              Expanded(
                child: text(
                  fact.from,
                  13,
                  color: fact.yours ? white : quiet(context),
                  weight: fact.yours ? FontWeight.w600 : null,
                  align: TextAlign.end,
                ),
              ),
            ],
          ),
          gap(2),
          text(
            fact.value,
            fact.long ? 16 : 17,
            tracking: -.32,
            height: fact.long ? 1.34 : 1.24,
            lines: fact.long ? 4 : 2,
          ),
        ],
      ),
    ),
    radius: 10,
    grow: false,
  );
}

class ActionGroup extends StatelessWidget {
  const ActionGroup(this.rows, {super.key});
  final List<(IconData, String, String?)> rows;

  @override
  Widget build(BuildContext context) => Group([
    for (final (icon, label, note) in rows)
      Press(
        label,
        () {},
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 11),
          child: Row(
            spacing: 12,
            children: [
              WpGlyph(icon, size: 21),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(label, 17, tracking: -.35),
                    if (note != null) text(note, 13, color: quiet(context)),
                  ],
                ),
              ),
              WpGlyph(Icons.chevron_right, size: 15, color: quiet(context)),
            ],
          ),
        ),
        radius: 10,
        grow: false,
      ),
  ]);
}

class _NotFound extends StatelessWidget {
  const _NotFound();

  @override
  Widget build(BuildContext context) => Container(
    margin: const EdgeInsets.symmetric(horizontal: pageEdge),
    padding: const EdgeInsets.all(18),
    decoration: BoxDecoration(
      color: tabFill(Tones.of(context)),
      borderRadius: BorderRadius.circular(20),
    ),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          'Nothing more was found',
          17,
          weight: FontWeight.w600,
          tracking: -.35,
        ),
        gap(3),
        text(
          'It has what the file says. Type in what you know, or add another '
          'place to look.',
          15,
          color: quiet(context),
          tracking: -.2,
        ),
        gap(14),
        Pill('Add another place to look', () {}),
      ],
    ),
  );
}

Future<void> smallSheet(BuildContext context, Widget child) =>
    showReaderSheet<void>(
      context: context,
      rounded: true,
      backgroundColor: Tones.of(context).raised,
      constraints: BoxConstraints(
        maxWidth: UiSize.sheet,
        maxHeight: MediaQuery.sizeOf(context).height * .88,
      ),
      builder: (context) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          const SheetGrip(),
          Flexible(
            child: SingleChildScrollView(
              padding: EdgeInsets.fromLTRB(
                20,
                16,
                20,
                20 + MediaQuery.viewPaddingOf(context).bottom,
              ),
              child: SizedBox(width: double.infinity, child: child),
            ),
          ),
        ],
      ),
    );
