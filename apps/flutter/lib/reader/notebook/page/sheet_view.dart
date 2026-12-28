import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/notebook/page_writer.dart';
import '../../../domain/notebook/note_page.dart';
import '../../../domain/notebook/page_sheet.dart';
import '../../../domain/notebook_visuals/note_sheet.dart';
import '../../../kit.dart';
import '../../../ui/notebook/visuals/note_sheet_view.dart';
import '../../chapter_name.dart' show SpokenPlaces;
import '../../i18n/language.dart';
import '../doors.dart';
import '../rows.dart';
import '../search.dart';
import '../visual_words.dart';
import 'frame.dart';
import 'line.dart';
import 'look.dart';
import 'pairs.dart';
import 'reach.dart';

class PageSheetView extends StatelessWidget {
  const PageSheetView(
    this.doors,
    this.writer, {
    required this.edit,
    required this.open,
    super.key,
  });
  final NotesDoors doors;
  final PageWriter writer;
  final VoidCallback edit;
  final void Function(String page, [String? line]) open;

  Future<void> _ask(NotePage page, String words) async {
    final about = page.card.book;
    final book = about == null ? null : await doors.book(about);
    doors.ask?.call(book, words);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: writer,
    builder: (context, _) {
      final page = writer.page!, w = context.words;
      return PageFrame(
        doors,
        title: page.title.trim().isEmpty ? w.pagesUntitled : page.title,
        book: page.card.book,
        note: writer.id,
        slivers: (context, look, _) => [
          SliverPadding(
            padding: const EdgeInsets.fromLTRB(
              UiEdge.page,
              20,
              UiEdge.page,
              28,
            ),
            sliver: SliverToBoxAdapter(
              child: NotesPills(
                write: edit,
                writeLabel: w.pagesWholeEdit,
                talkLabel: w.pagesTalk,
                talk: doors.ask == null
                    ? null
                    : () => unawaited(_ask(page, w.pagesTalkAbout(page.title))),
              ),
            ),
          ),
          SliverPadding(
            padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
            sliver: SliverList.list(children: _sheet(context, page, look)),
          ),
        ],
      );
    },
  );

  void _line(NotePage page, int at) => switch (page.blocks[at].linked) {
    final to? => open(to),
    null => edit(),
  };

  List<Widget> _sheet(BuildContext context, NotePage page, PageLook look) {
    final w = context.words;
    final sheet = pageSheet(page, place: w.placeOf, language: w.language);
    return [
      NoteSheetView(
        note: SheetNote(id: sheet.id, title: '', points: sheet.points),
        layout: drawnAs(page) ?? SheetLayout.questions,
        tint: look.tint,
        copy: ReaderNotebookCopy(w),
      ),
      for (final at in besideSheet(page))
        Padding(
          padding: const EdgeInsets.only(top: 20),
          child: LineReach(
            write: () => _line(page, at),
            child: PageLine(
              session: doors.session,
              page: page,
              index: at,
              look: look,
              link: look.accent,
              check: edit,
              answer: edit,
              tap: (_, _) => _line(page, at),
            ),
          ),
        ),
      if (linkedBeside(page) case final links when links.isNotEmpty) ...[
        gap(24),
        for (final link in links)
          NotesRow(
            name: link.title.trim().isEmpty ? w.pagesUntitled : link.title,
            icon: pageIcon(link.kind),
            run: () => open(link.page),
          ),
      ],
      if (page.pairs.isNotEmpty) ...[
        gap(30),
        PagePairs(writer, look: look, open: open),
      ],
    ];
  }
}
