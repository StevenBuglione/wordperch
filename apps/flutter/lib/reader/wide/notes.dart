import 'package:material_ui/material_ui.dart';

import '../../domain/note_facts.dart';
import '../../domain/study_entry.dart' show withoutGaps;
import '../../kit.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import '../notebook/titles.dart';
import '../notes/placed.dart';
import 'parts.dart';

class LatestNotes extends StatelessWidget {
  const LatestNotes(this.notes, {required this.open, this.book, super.key});
  final List<NoteFacts> notes;
  final String? book;
  final ValueChanged<NoteFacts> open;

  static const most = 6;

  static List<NoteFacts> chosen(List<NoteFacts> notes, String? book) {
    final own = notes.where((note) => note.source == book).toList();
    final from = own.isEmpty ? [...notes] : own;
    from.sort((a, b) => b.time.compareTo(a.time));
    return from.take(most).toList();
  }

  @override
  Widget build(BuildContext context) {
    final shown = chosen(notes, book);
    if (shown.isEmpty) return const SizedBox.shrink();
    final mixed = {for (final note in shown) note.source}.length > 1;
    final cards = [
      for (final note in shown)
        _NoteCard(note, () => open(note), named: mixed || note.source != book),
    ];
    return Padding(
      padding: const EdgeInsets.only(bottom: 34),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          FrontHeading(context.words.pagesLatest),
          WideTiles(cards, columns: 2, least: 320, most: double.infinity),
        ],
      ),
    );
  }
}

class _NoteCard extends StatelessWidget {
  const _NoteCard(this.note, this.open, {required this.named});
  final NoteFacts note;
  final VoidCallback open;
  final bool named;

  @override
  Widget build(BuildContext context) {
    final quote = withoutGaps(note.quote).trim();
    final marked = quote.isEmpty ? '' : context.words.quoted(quote);
    final light = note.category == NoteCategory.highlight;
    final own = light ? '' : note.brief.trim();
    final place = [
      if (named && note.book.isNotEmpty) note.book,
      if (note.location.isNotEmpty) note.placeIn(context.words),
      if (note.time > 0) sayDay(context, note.time * 1000),
    ].join('  ·  ');
    return FrontPanel(
      [marked, own, place].where((line) => line.isNotEmpty).join(', '),
      open,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 10,
        children: [
          if (marked.isNotEmpty)
            text(
              marked,
              PhoneText.lead.size,
              book: true,
              height: 1.28,
              lines: own.isEmpty ? 5 : 3,
            ),
          if (own.isNotEmpty && own != quote)
            text(own, PhoneText.body.size, height: 1.35, lines: 4),
          if (place.isNotEmpty)
            text(
              place,
              PhoneText.second.size,
              color: quietOnTint(context),
              tracking: -.2,
              lines: 2,
            ),
        ],
      ),
    );
  }
}
