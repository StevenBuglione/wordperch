import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../app/tool_page.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import '../../catalog/samples.dart';
import '../../presets.dart';
import '../library/covers.dart';
import '../study/person_link.dart';
import 'reading_controller.dart';

part 'selection_tools.dart';

const readingTools = {
  Destination.display,
  Destination.queue,
  Destination.searchBook,
  Destination.bookmarks,
  Destination.xray,
  Destination.mark,
  Destination.mentions,
  Destination.word,
  Destination.translate,
  Destination.figure,
  Destination.evidence,
  Destination.endPage,
};

class ReadingTools extends StatelessWidget {
  const ReadingTools(this.d, this.target, {super.key});
  final Display d;
  final Destination target;
  @override
  Widget build(BuildContext context) {
    final n = context.read<AppNavigation>();
    final s = n.data;
    return switch (target) {
      Destination.queue => _Contents(d),
      Destination.display => _DisplayTools(d),
      Destination.searchBook ||
      Destination.mentions => _FindInBook(d, target == Destination.mentions),
      Destination.bookmarks => _Bookmarks(d),
      Destination.mark => _Selection(d),
      Destination.xray => _XRay(d),
      Destination.word => _Word(d),
      Destination.translate => _Translation(d),
      Destination.figure => ToolPage(
        d,
        'Figure 1 · Chapter 2',
        'The harbour map',
        '',
        icon: Icons.map_outlined,
        controls: [
          text('Image description', d.sectionSize, bold: true),
          text(
            'A finger follows a series of fine curves across a map. A candle lights the channel near the river mouth.',
            d.meta,
          ),
          text('What the lines mean', d.sectionSize, bold: true),
          text(
            'The marks show when the tide reaches each part of the harbour. Mara counts them like hours on a clock.',
            d.meta * 1.15,
            book: true,
          ),
          ToolRow(
            d,
            'Chapter 2',
            () => n.go(Destination.scenePassage, id: 0),
            icon: Icons.format_quote,
          ),
          ToolRow(
            d,
            'Check the limits of this explanation',
            () => n.go(Destination.evidence),
            icon: Icons.info_outline,
          ),
        ],
      ),
      Destination.evidence => ToolPage(
        d,
        'Sources',
        'What’s missing?',
        'The map doesn’t identify the ferryman. There’s no verified name before your place.',
        icon: Icons.info_outline,
        controls: [
          if (s.book == 0 && s.chapter == 6)
            ToolRow(
              d,
              'What the book says',
              () => n.go(Destination.scenePassage, id: 2),
              subtitle: moments[2].passage,
            ),
          ToolRow(
            d,
            'Search only what you’ve read',
            () => n.go(Destination.mentions),
            icon: Icons.search,
          ),
        ],
      ),
      Destination.endPage => ToolPage(
        d,
        'Chapter ${s.chapter + 1} complete',
        s.book == 0 ? chapters[s.chapter] : s.current.title,
        'Take a moment or keep reading.',
        lead: Jacket(s.book, d.couch ? 226 : 140),
        controls: [
          ToolRow(
            d,
            'Back to the book',
            () => n.readerMode(Destination.page),
            subtitle: 'Your place is saved',
            icon: Icons.menu_book,
            first: true,
          ),
          text('Before you go', d.sectionSize, bold: true),
          if (s.book == 0) ...[
            ToolRow(
              d,
              'Catch me up',
              () => n.go(Destination.scope),
              icon: Icons.history,
            ),
            ToolRow(
              d,
              'Quick quiz',
              () => n.go(Destination.sceneQuiz),
              icon: Icons.lightbulb_outline,
            ),
            ToolRow(
              d,
              'Practice',
              () => n.go(Destination.train),
              icon: Icons.check_circle_outline,
            ),
          ],
          if (s.book == 0)
            ToolRow(
              d,
              'Who’s who',
              () => n.go(Destination.scenePeople),
              icon: Icons.people_outline,
            ),
          ToolRow(
            d,
            'Notebook',
            () => n.open(Scene.notes),
            icon: Icons.edit_note,
          ),
        ],
      ),
      _ => throw ArgumentError.value(target),
    };
  }
}

class _DisplayTools extends StatelessWidget {
  const _DisplayTools(this.d);
  final Display d;
  @override
  Widget build(BuildContext context) {
    final p = context.watch<ReaderPreferences>(),
        nav = context.read<AppNavigation>();
    return ToolPage(
      d,
      'Display',
      'Make it yours',
      '',
      lead: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text.rich(
            TextSpan(
              style: type(d.titleSize * 1.38 + p.font * 5, book: p.face == 0),
              children: [
                const TextSpan(text: 'ri'),
                TextSpan(
                  text: 'v',
                  style: TextStyle(color: p.pivotColor),
                ),
                const TextSpan(text: 'er'),
              ],
            ),
          ),
          Container(width: d.split ? 230 : 128, height: 4, color: p.lineColor),
        ],
      ),
      controls: [
        OptionDial(
          d,
          'Text size',
          const ['Regular', 'Large', 'Extra large'],
          p.font,
          (v) => p.change(() => p.font = v),
        ),
        OptionDial(
          d,
          'Typeface',
          const ['Newsreader', 'Inter'],
          p.face,
          (v) => p.change(() => p.face = v),
        ),
        OptionDial(
          d,
          'Focus pivot',
          colorNames,
          p.pivot,
          (v) => p.change(() => p.pivot = v),
        ),
        OptionDial(
          d,
          'Progress line',
          colorNames,
          p.line,
          (v) => p.change(() => p.line = v),
        ),
        ToolRow(
          d,
          'More line spacing',
          () => p.change(() => p.space = !p.space),
          checked: p.space,
        ),
        action('Done', Icons.check, nav.back, tv: d.couch, flat: true),
      ],
    );
  }
}

class _Contents extends StatelessWidget {
  const _Contents(this.d);
  final Display d;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>(), s = nav.data;
    final contents = s.book == 0 ? chapters : const ['Opening passage'];
    return ToolPage(
      d,
      'Contents',
      s.current.title,
      'Chapter ${s.chapter + 1} of ${contents.length}',
      book: s.book,
      icon: Icons.list,
      controls: [
        for (final (i, title) in contents.indexed)
          ToolRow(
            d,
            '${i + 1}   $title',
            () => nav.jump(i),
            checked: s.chapter == i,
            first: i == 0,
          ),
        ToolRow(
          d,
          'Bookmarks & notes',
          () => nav.go(Destination.bookmarks),
          icon: Icons.bookmark_outline,
        ),
        ToolRow(
          d,
          'Search in book',
          () => nav.go(Destination.searchBook),
          icon: Icons.search,
        ),
        ToolRow(
          d,
          'Chapter end',
          () => nav.go(Destination.endPage),
          subtitle: 'Look back at this chapter',
        ),
      ],
    );
  }
}

class _Bookmarks extends StatefulWidget {
  const _Bookmarks(this.d);
  final Display d;
  @override
  State<_Bookmarks> createState() => _BookmarksState();
}

class _BookmarksState extends State<_Bookmarks> {
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>(), s = nav.data, d = widget.d;
    return ToolPage(
      d,
      'In this book',
      'Your places',
      '',
      icon: Icons.bookmark_outline,
      book: s.book,
      controls: [
        ToolRow(
          d,
          'Bookmark',
          () => setState(() => s.marked = !s.marked),
          checked: s.marked,
          subtitle: 'Chapter ${s.chapter + 1} · Word ${s.word + 1}',
          first: true,
        ),
        for (final e in s.reading.bookmarks.where((m) => m.id == s.book))
          ToolRow(
            d,
            'Return to Chapter ${e.position.chapter + 1}',
            () => nav.jump(e.position.chapter, word: e.position.word),
            subtitle: 'Word ${e.position.word + 1}',
          ),
        if (!d.couch)
          for (final note in s.notes.where((e) => e.book == s.book))
            ToolRow(d, note.title.text, () {
              s.selected = note;
              nav.open(Scene.blank);
            }, icon: Icons.edit_note),
      ],
    );
  }
}

class _FindInBook extends StatefulWidget {
  const _FindInBook(this.d, this.related);
  final Display d;
  final bool related;
  @override
  State<_FindInBook> createState() => _FindInBookState();
}

class _FindInBookState extends State<_FindInBook> {
  String query = '';
  @override
  Widget build(BuildContext context) {
    final n = context.read<AppNavigation>(), s = n.data, d = widget.d;
    final matches = moments.indexed.where((p) {
      final m = p.$2;
      if (s.book != 0 || m.chapter > s.chapter + 1) return false;
      return (widget.related
              ? '${m.passage} ${m.detail} river gate key'
              : m.passage)
          .toLowerCase()
          .contains(query.toLowerCase());
    });
    return ToolPage(
      d,
      widget.related ? 'Search the book' : 'Find in book',
      widget.related && s.book == 0 ? 'The gate key' : s.current.title,
      'Only chapters you’ve read are searched.',
      book: s.book,
      icon: Icons.search,
      controls: [
        TextField(
          decoration: InputDecoration(
            hintText: widget.related
                ? 'Find a phrase or an idea'
                : 'Find a word or phrase',
          ),
          onChanged: (v) => setState(() => query = v),
        ),
        for (final (i, m) in matches)
          ToolRow(
            d,
            'Chapter ${m.chapter}',
            () => n.go(Destination.scenePassage, id: i),
            subtitle: widget.related ? m.detail : m.passage,
            icon: Icons.menu_book,
          ),
        if (s.book != 0 && s.text.toLowerCase().contains(query.toLowerCase()))
          ToolRow(d, 'Opening passage', () => n.jump(0), subtitle: s.text)
        else if (matches.isEmpty)
          text('No matching passage before your place.', d.meta, color: muted),
        if (!widget.related)
          ToolRow(
            d,
            'Find related ideas',
            () => n.go(Destination.mentions),
            icon: Icons.auto_awesome_outlined,
          ),
      ],
    );
  }
}
