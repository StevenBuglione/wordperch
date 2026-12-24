import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/admin/common.dart' show confirm;
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';
import '../front/group_parts.dart';
import '../front/jackets.dart';
import '../front/pieces.dart';
import 'arrival.dart';
import 'arrival_card.dart';
import 'cover_choice.dart';
import 'edit_sheet.dart';
import 'facts.dart';
import 'question_card.dart';

class DetailsPage extends StatelessWidget {
  const DetailsPage(
    this.facts, {
    this.asks,
    this.admin = true,
    this.mayEdit = true,
    this.scroll,
    super.key,
  });
  final BookFacts facts;
  final Arrival? asks;
  final bool admin, mayEdit;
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
        if (mayEdit) ...[
          gap(8),
          Center(
            child: Pill('Change cover', () => chooseCover(context, facts)),
          ),
        ],
        gap(26),
        if (facts.library case final library? when mayEdit) ...[
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: pageEdge + 16),
            child: text(
              'Your changes stay in WordPerch, not in $library.',
              13,
              color: quiet(context),
            ),
          ),
          gap(10),
        ],
        if (asks case final asks?) ...[
          _Card(QuestionBody(asks, asks.question!, inBook: true)),
          gap(16),
        ] else if (!facts.found) ...[
          _NotFound(admin: admin),
          gap(16),
        ],
        FactGroup(facts.main, edit: mayEdit),
        gap(16),
        FactGroup(facts.more, edit: mayEdit),
        if (mayEdit) ..._actions,
      ],
    ),
  );

  List<Widget> get _actions => [
    gap(16),
    ActionGroup([
      (Icons.search, 'Look it up again', 'Leaves what you changed alone'),
      if (facts.library != null)
        (Icons.undo, 'Go back to the library’s own details', null)
      else ...[
        if (facts.onlyYou)
          (Icons.lock_outline, 'Only you can see it', 'Share with everyone')
        else
          (Icons.people_outline, 'Everyone can see it', 'Make it private'),
        if (facts.found)
          (Icons.undo, 'Go back to the file’s own details', null),
      ],
    ]),
    if (facts.library == null) ...[
      gap(16),
      Group([_Remove(facts)]),
    ],
  ];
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
  const FactGroup(this.facts, {this.edit = true, super.key});
  final List<BookFact> facts;
  final bool edit;

  @override
  Widget build(BuildContext context) =>
      Group([for (final fact in facts) FactRow(fact, edit: edit)]);
}

class FactRow extends StatelessWidget {
  const FactRow(this.fact, {this.edit = true, super.key});
  final BookFact fact;
  final bool edit;

  @override
  Widget build(BuildContext context) {
    final face = _face(context);
    if (!edit) return MergeSemantics(child: face);
    return Press(
      '${fact.label}, ${fact.value}, ${fact.from}',
      () => editFact(context, fact),
      face,
      radius: 10,
      grow: false,
    );
  }

  Widget _face(BuildContext context) => Padding(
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

Future<bool> askToRemove(
  BuildContext context,
  String title, {
  required bool onlyYou,
}) => confirm(
  context,
  'Remove “$title”?',
  '${onlyYou ? 'It leaves your library.' : 'It goes away for everyone.'} '
      'Add the same file again and your place and notes come back.',
  'Remove',
  destructive: true,
);

class _Remove extends StatelessWidget {
  const _Remove(this.facts);
  final BookFacts facts;

  @override
  Widget build(BuildContext context) => Press(
    'Remove from library',
    () => askToRemove(context, facts.book.title, onlyYou: facts.onlyYou),
    SizedBox(
      width: double.infinity,
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 14),
        child: text(
          'Remove from library',
          17,
          tracking: -.35,
          color: Tones.of(context).danger,
        ),
      ),
    ),
    radius: 10,
    grow: false,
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
      borderRadius: BorderRadius.circular(20),
    ),
    child: child,
  );
}

class _NotFound extends StatelessWidget {
  const _NotFound({required this.admin});
  final bool admin;

  @override
  Widget build(BuildContext context) => _Card(
    Column(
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
          admin
              ? 'It has what the file says. Type in what you know, or add '
                    'another place to look.'
              : 'It has what the file says. You can type in what you know.',
          15,
          color: quiet(context),
          tracking: -.2,
        ),
        if (admin) ...[gap(14), Pill('Add another place to look', () {})],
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
