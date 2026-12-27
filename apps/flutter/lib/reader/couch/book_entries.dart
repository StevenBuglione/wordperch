import 'package:material_ui/material_ui.dart';

import '../../domain/note_facts.dart';
import '../../domain/notebook/journal.dart';
import '../../domain/notebook/note_page.dart';
import '../chapter_name.dart' show chapterSpoken;
import '../i18n/language.dart';
import '../library_session.dart';
import '../notebook/search.dart' show pageIcon;
import '../notebook/titles.dart';
import '../notes/placed.dart';
import 'jacket.dart';
import 'notes.dart' show CouchEntry, previewOf;
import 'on_phone.dart';
import 'rows.dart';

typedef NodeFor = FocusNode Function(String id);

Widget pageRow(
  BuildContext context,
  PageCard card,
  void Function(String page) open, {
  String? place,
  FocusNode? node,
}) {
  final words = context.words;
  return CouchRow(
    pageTitle(words, card),
    () => open(card.id),
    detail: [
      if (card.kind == PageKind.book)
        words.pagesWhole
      else ...[
        ?place,
        ?chapterSpoken(words, card.chapter, card.chapterTitle),
      ],
      sayDay(context, card.changed),
    ].join('  ·  '),
    icon: pageIcon(card.kind),
    trailing: Icons.chevron_right,
    focusNode: node,
    key: ValueKey('page-${card.id}'),
  );
}

List<Widget> noteEntries(
  List<NoteFacts> notes, {
  required void Function(NoteFacts note) read,
  required NodeFor node,
  LibrarySession? covers,
}) => [
  for (final note in notes)
    _KeptNote(note, read, node, covers: covers, key: ValueKey(note.id)),
];

class _KeptNote extends StatelessWidget {
  const _KeptNote(
    this.note,
    this.read,
    this.node, {
    required this.covers,
    super.key,
  });
  final NoteFacts note;
  final void Function(NoteFacts note) read;
  final NodeFor node;
  final LibrarySession? covers;

  @override
  Widget build(BuildContext context) => CouchEntry(
    quote: note.quote.trim(),
    note: previewOf(note),
    cover: switch (covers) {
      final session? when note.book.isNotEmpty => CouchJacket(
        session,
        note.note['bookId'] as String?,
        note.book,
        96,
      ),
      _ => null,
    },
    where: [
      if (covers != null && note.book.isNotEmpty) note.book,
      if (note.location.isNotEmpty) note.placeIn(context.words),
      if (note.time > 1000000)
        MaterialLocalizations.of(context).formatMediumDate(
          DateTime.fromMillisecondsSinceEpoch(note.time * 1000),
        ),
      if (note.elsewhere) context.words.notesAnchoredElsewhere,
    ].join('  ·  '),
    run: () => read(note),
    focusNode: node(note.id),
  );
}

Widget writeAbout(
  BuildContext context,
  LibrarySession session,
  String book,
  String title,
) => OnPhone(
  session,
  HandKind.note,
  book: book,
  title: title,
  offer: (go) => CouchRow(
    context.words.couchWriteOnPhone,
    go,
    icon: Icons.phone_iphone,
    trailing: Icons.chevron_right,
  ),
  key: const ValueKey('write'),
);

List<Widget> bookEntries(
  BuildContext context, {
  required Journal? journal,
  required List<NoteFacts> notes,
  required void Function(String page) open,
  required void Function(NoteFacts note) read,
  required NodeFor node,
  Widget? write,
}) {
  final words = context.words;
  final thread = journal == null ? null : threadOf(journal);
  Widget row(PageCard card) =>
      pageRow(context, card, open, node: node(card.id));
  List<Widget> stretch(JournalStretch one) => [
    if (one.pages.isNotEmpty || one.questions.isNotEmpty)
      couchLabel(
        one.chapter == null
            ? words.pagesNoPlace
            : chapterSpoken(words, one.chapter, one.title)!,
      ),
    for (final page in one.pages) row(page),
    for (final question in one.questions)
      CouchRow(
        question.text,
        () => open(question.page),
        detail: words.pagesWondering,
        icon: Icons.help_outline,
        trailing: Icons.chevron_right,
        focusNode: node('question-${question.block}'),
        key: ValueKey('question-${question.block}'),
      ),
  ];
  return [
    if (journal?.onePage case final whole?)
      CouchRow(
        words.pagesWhole,
        () => open(whole.id),
        detail: words.pagesWholeAbout,
        detailLines: 2,
        icon: pageIcon(PageKind.book),
        trailing: Icons.chevron_right,
        focusNode: node(whole.id),
        key: ValueKey('page-${whole.id}'),
      ),
    if (thread != null) ...[
      if (thread.people.isNotEmpty) couchLabel(words.pagesPeople),
      for (final person in thread.people) row(person),
      for (final one in thread.read) ...stretch(one),
      if (thread.loose case final loose?) ...stretch(loose),
    ],
    ?write,
    if (notes.isNotEmpty) couchLabel(words.pagesFoundNotes),
    ...noteEntries(notes, read: read, node: node),
  ];
}
