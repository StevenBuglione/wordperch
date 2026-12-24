import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/notes.dart';
import '../../../domain/note_facts.dart' show readingCopy;
import '../../../domain/notebook/block.dart';
import '../../../kit.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import 'sheet.dart';

Future<PageBlock?> pickQuote(
  BuildContext context,
  LibrarySession session,
  String book,
) => showNotesSheet<PageBlock>(context, (_) => _QuotePicker(session, book));

class _QuotePicker extends StatefulWidget {
  const _QuotePicker(this.session, this.book);
  final LibrarySession session;
  final String book;

  @override
  State<_QuotePicker> createState() => _QuotePickerState();
}

class _QuotePickerState extends State<_QuotePicker> {
  List<Annotation>? notes;
  bool failed = false;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<void> _load() async {
    setState(() => failed = false);
    try {
      final all = await widget.session.notes.all(widget.book);
      if (!mounted) return;
      final seen = <String>{};
      setState(() {
        notes =
            [
              for (final note in all)
                if (note.quote.trim().isNotEmpty && seen.add(note.quote)) note,
            ]..sort((a, b) {
              final chapter = (a.chapter ?? 0).compareTo(b.chapter ?? 0);
              return chapter != 0 ? chapter : a.start.compareTo(b.start);
            });
      });
    } on ApiFailure catch (_) {
      if (mounted) setState(() => failed = true);
    }
  }

  void _choose(Annotation note) => Navigator.of(context).pop(
    PageBlock(
      id: '',
      wire: LineKind.passage.name,
      text: note.quote.trim(),
      fields: {'chapter': ?note.chapter},
      sources: [
        {
          'kind': 'note',
          'id': note.id,
          'book': note.bookId,
          'href': note.href,
          'start': note.start,
          'end': note.end,
          'chapter': ?note.chapter,
        },
      ],
    ),
  );

  void _own() =>
      Navigator.of(context).pop(PageBlock(id: '', wire: LineKind.passage.name));

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final found = notes;
    return NotesSheet(
      title: w.pagesToolQuote,
      slivers: [
        SliverPadding(
          padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          sliver: SliverList.separated(
            itemCount: 1 + (found?.length ?? 0),
            separatorBuilder: (_, _) =>
                Divider(height: 1, color: tone.ink.withValues(alpha: .12)),
            itemBuilder: (context, i) {
              if (i > 0) {
                final note = found![i - 1];
                final said = readingCopy(
                  note.body,
                ).replaceAll(RegExp(r'\s*\n\s*'), ' ').trim();
                return Press(
                  note.quote,
                  () => _choose(note),
                  Padding(
                    padding: const EdgeInsets.symmetric(vertical: 14),
                    child: SizedBox(
                      width: double.infinity,
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        spacing: 5,
                        children: [
                          Text(
                            note.quote.trim(),
                            maxLines: 6,
                            overflow: TextOverflow.ellipsis,
                            style: type(
                              20,
                              book: true,
                              color: tone.ink,
                              optical: true,
                            ).copyWith(fontStyle: FontStyle.italic),
                          ),
                          if (said.isNotEmpty) text(said, 15, lines: 2),
                          if (note.chapter case final chapter?)
                            text(
                              w.liveChapter(chapter),
                              15,
                              color: tone.coverCaption,
                            ),
                        ],
                      ),
                    ),
                  ),
                  grow: false,
                  radius: UiCorner.cell,
                );
              }
              return Padding(
                padding: const EdgeInsets.only(bottom: 10),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    if (failed || found != null && found.isEmpty)
                      Padding(
                        padding: const EdgeInsets.only(top: 4, bottom: 8),
                        child: text(
                          failed ? w.pagesUnread : w.pagesNoHighlights,
                          16,
                          height: 1.4,
                          color: tone.coverCaption,
                        ),
                      ),
                    if (found == null && !failed)
                      const Padding(
                        padding: EdgeInsets.symmetric(vertical: 24),
                        child: Center(
                          child: CircularProgressIndicator.adaptive(),
                        ),
                      )
                    else
                      Press(
                        w.pagesTypeQuote,
                        _own,
                        ConstrainedBox(
                          constraints: const BoxConstraints(minHeight: 44),
                          child: Align(
                            alignment: AlignmentDirectional.centerStart,
                            widthFactor: 1,
                            child: text(
                              w.pagesTypeQuote,
                              17,
                              weight: FontWeight.w600,
                              color: tone.accent,
                            ),
                          ),
                        ),
                        grow: false,
                        radius: 8,
                      ),
                  ],
                ),
              );
            },
          ),
        ),
      ],
    );
  }
}
