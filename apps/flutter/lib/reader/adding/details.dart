import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/arrival.dart';
import '../../domain/book_facts.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../admin/common.dart' show confirm;
import '../components.dart' show Notice;
import '../front/group_parts.dart';
import '../front/parts.dart';
import '../front/pushed_page.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import 'desk.dart';
import 'edit_fact.dart';
import 'question.dart';
import 'words.dart';

class AddedDetailsPage extends StatefulWidget {
  const AddedDetailsPage(this.desk, this.item, {super.key});
  final AddingDesk desk;
  final String item;

  @override
  State<AddedDetailsPage> createState() => _AddedDetailsPageState();
}

class _AddedDetailsPageState extends State<AddedDetailsPage> {
  static const _main = ['title', 'authors', 'series', 'description'];
  static const _more = ['date', 'publisher', 'language'];

  BookFacts? facts;
  Object? problem;
  ArrivalFit? fit;
  bool leaving = false;

  AddingDesk get desk => widget.desk;

  @override
  void initState() {
    super.initState();
    fit = desk.queue[widget.item]?.fit;
    desk.queue.addListener(_heard);
    unawaited(_load());
  }

  @override
  void dispose() {
    desk.queue.removeListener(_heard);
    super.dispose();
  }

  void _heard() {
    final now = desk.queue[widget.item];
    if (!mounted || now == null) return;
    final changed = !identical(now.fit, fit);
    setState(() => fit = now.fit);
    if (changed) unawaited(_load());
  }

  Future<void> _load() async {
    try {
      final found = await desk.queue.facts(widget.item);
      if (mounted) {
        setState(() {
          facts = found;
          problem = null;
        });
      }
    } on Object catch (error) {
      if (mounted) setState(() => problem = error);
    }
  }

  Future<void> _edit(BookFact fact) async {
    final after = await editFact(context, desk, widget.item, fact, facts!);
    if (after != null && mounted) setState(() => facts = after);
  }

  Future<void> _restore(List<BookFact> changed) async {
    final words = context.words;
    final sure = await confirm(
      context,
      words.addingBackToFile,
      words.addingBackToFileAsk,
      words.addingBackToFileYes,
    );
    if (!sure || !mounted) return;
    await attempt(context, () async {
      final after = await desk.queue.restore(widget.item, [
        for (final fact in changed) fact.field,
      ]);
      if (mounted) setState(() => facts = after);
    });
  }

  Future<void> _remove(Arrival item) async {
    if (leaving) return;
    leaving = true;
    final gone = await desk.remove(context, item);
    leaving = false;
    if (gone && mounted) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final item = desk.queue[widget.item];
    return PushedPage(
      ReachTop(
        heading: GroupTop(context.words.addingDetails),
        (context, status) => ListView(
          clipBehavior: Clip.none,
          padding: EdgeInsets.only(
            top: status - 30,
            bottom: PhoneChrome.clearanceOf(context) + 24,
          ),
          children: [
            if (item?.book case final book?) ..._body(context, item!, book),
          ],
        ),
      ),
    );
  }

  List<Widget> _body(BuildContext context, Arrival item, NewBook book) {
    final words = context.words, found = facts;
    return [
      Center(child: SeatedCover(desk.session, coverOf(book), 186)),
      gap(12),
      Center(
        child: text(
          book.cover ? words.addingFromFile : words.addingCoverDrawn,
          PhoneText.note.size,
          color: quiet(context),
        ),
      ),
      gap(26),
      if (item.asks) ...[
        Container(
          margin: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          padding: const EdgeInsets.all(18),
          decoration: BoxDecoration(
            color: tabFill(Tones.of(context)),
            borderRadius: BorderRadius.circular(UiCorner.lifted),
          ),
          child: QuestionBody(
            desk,
            item,
            item.question!,
            inBook: true,
            key: ValueKey(item.question!.id),
          ),
        ),
        gap(16),
      ],
      if (found != null) ...[
        DetailGroup(_rows(found, _main)),
        gap(16),
        DetailGroup([
          ..._rows(found, _more),
          for (final fact in found.fields)
            if (![..._main, ..._more, 'number'].contains(fact.field) &&
                !fact.blank)
              _FactRow(fact, null),
          for (final fact in found.identifiers) _FactRow(fact, null),
        ]),
        gap(16),
      ] else if (problem case final error?)
        Padding(
          padding: const EdgeInsets.only(bottom: 16),
          child: Notice(addingProblem(context, error), retry: _load),
        ),
      if (item.stage == ArrivalStage.added) ..._actions(context, item, found),
    ];
  }

  List<Widget> _rows(BookFacts found, List<String> fields) => [
    for (final field in fields)
      if (found.of(field) case final fact? when !fact.blank)
        _FactRow(
          fact,
          fact.editable ? () => unawaited(_edit(fact)) : null,
          number: field == 'series' ? found.of('number') : null,
        )
      else if (found.editable)
        _AddRow(
          field,
          () => unawaited(_edit(BookFact(field, null, editable: true))),
        ),
  ];

  List<Widget> _actions(BuildContext context, Arrival item, BookFacts? found) {
    final words = context.words, changed = found?.changed ?? const <BookFact>[];
    final rows = [
      if (item.mayShare)
        item.everyone
            ? _ActionRow(
                Icons.people_outline,
                words.addingEveryoneSees,
                words.addingMakePrivate,
                () => desk.share(context, item, everyone: false),
              )
            : _ActionRow(
                Icons.lock_outline,
                words.addingOnlyYouSee,
                words.addingShare,
                () => desk.share(context, item, everyone: true),
              ),
      if (changed.isNotEmpty && found!.editable)
        _ActionRow(
          Icons.undo,
          words.addingBackToFile,
          null,
          () => unawaited(_restore(changed)),
        ),
    ];
    return [
      if (rows.isNotEmpty) ...[DetailGroup(rows), gap(16)],
      DetailGroup([
        Press(
          words.addingRemove,
          () => unawaited(_remove(item)),
          SizedBox(
            width: double.infinity,
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 14),
              child: text(
                words.addingRemove,
                PhoneText.body.size,
                tracking: -.35,
                color: Tones.of(context).danger,
              ),
            ),
          ),
          radius: UiCorner.cell,
          grow: false,
        ),
      ]),
    ];
  }
}

class DetailGroup extends StatelessWidget {
  const DetailGroup(this.children, {super.key});
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => children.isEmpty
      ? const SizedBox.shrink()
      : Container(
          margin: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          decoration: BoxDecoration(
            color: tabFill(Tones.of(context)),
            borderRadius: BorderRadius.circular(UiCorner.lifted),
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
                    border: i == 0 ? null : Border(top: hairline(context)),
                  ),
                  child: child,
                ),
            ],
          ),
        );
}

class _FactRow extends StatelessWidget {
  const _FactRow(this.fact, this.edit, {this.number});
  final BookFact fact;
  final BookFact? number;
  final VoidCallback? edit;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final shown = switch (number) {
      final book? when !book.blank => words.addingFactSeriesBook(
        fact.words,
        book.words,
      ),
      _ => factShown(words, fact),
    };
    final label = factLabel(words, fact.field), from = originOf(words, fact);
    final long = fact.field == 'description';
    final face = Padding(
      padding: const EdgeInsets.symmetric(vertical: 11),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: double.infinity,
            child: Wrap(
              alignment: WrapAlignment.spaceBetween,
              spacing: 10,
              children: [
                text(label, PhoneText.note.size, color: quiet(context)),
                text(
                  from,
                  PhoneText.note.size,
                  color: fact.yours ? Tones.of(context).ink : quiet(context),
                  weight: fact.yours ? FontWeight.w600 : null,
                ),
              ],
            ),
          ),
          gap(2),
          SizedBox(
            width: double.infinity,
            child: text(
              shown,
              long ? 16 : PhoneText.body.size,
              tracking: -.32,
              height: long ? 1.34 : 1.24,
              lines: long ? 4 : 2,
            ),
          ),
        ],
      ),
    );
    return switch (edit) {
      final run? => Press(
        [label, shown, from].join(', '),
        run,
        face,
        radius: UiCorner.cell,
        grow: false,
      ),
      null => MergeSemantics(child: face),
    };
  }
}

class _AddRow extends StatelessWidget {
  const _AddRow(this.field, this.add);
  final String field;
  final VoidCallback add;

  @override
  Widget build(BuildContext context) {
    final words = context.words, label = factLabel(words, field);
    return Press(
      '$label, ${words.addingFactAdd}',
      add,
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 14),
        child: Row(
          spacing: 10,
          children: [
            Expanded(
              child: text(
                label,
                PhoneText.body.size,
                tracking: -.35,
                color: quiet(context),
              ),
            ),
            text(
              words.addingFactAdd,
              PhoneText.body.size,
              tracking: -.35,
              weight: FontWeight.w500,
            ),
          ],
        ),
      ),
      radius: UiCorner.cell,
      grow: false,
    );
  }
}

class _ActionRow extends StatelessWidget {
  const _ActionRow(this.icon, this.state, this.change, this.run);
  final IconData icon;
  final String state;
  final String? change;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => Press(
    [state, ?change].join(', '),
    run,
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
                text(state, PhoneText.body.size, tracking: -.35),
                if (change case final next?)
                  text(next, PhoneText.note.size, color: quiet(context)),
              ],
            ),
          ),
          WpGlyph(Icons.chevron_right, size: 15, color: quiet(context)),
        ],
      ),
    ),
    radius: UiCorner.cell,
    grow: false,
  );
}
