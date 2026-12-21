import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/tool_page.dart';
import '../../catalog/jacket.dart';
import '../../catalog/samples.dart';
import '../../presets.dart';
import 'covers.dart';
import 'home.dart';
import 'reading_list.dart';

const libraryTools = {
  Destination.personalize,
  Destination.copies,
  Destination.match,
  Destination.move,
  Destination.loan,
  Destination.year,
  Destination.request,
  Destination.bookMenu,
  Destination.pages,
  Destination.comic,
  Destination.finished,
  Destination.debrief,
  Destination.loading,
  Destination.empty,
};

class LibraryTools extends StatelessWidget {
  const LibraryTools(this.d, this.page, {super.key});
  final Display d;
  final Destination page;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final s = c.nav.data;
    final p = c.profile;
    final name = s.current.title;
    final id = s.book;
    final link = c.link;
    final moving = page == Destination.move;
    final loading = page == Destination.loading;
    return switch (page) {
      Destination.copies => ToolPage(
        d,
        'Editions',
        name,
        'Choose which copy opens when you read.',
        lead: Jacket(id, d.mobile ? 92 : 176),
        controls: [
          ...c.choose('copy$id', ['Home library · EPUB', 'Travel copy · PDF']),
          link(Destination.move, 'Check your place and notes', Icons.highlight),
          link(
            Destination.match,
            'Review a possible duplicate',
            Icons.library_books_outlined,
          ),
          link(Destination.syncPage, 'Download or reconnect', Icons.download),
        ],
      ),
      Destination.move || Destination.match => ToolPage(
        d,
        name,
        moving ? 'Keep your place' : 'The same book?',
        'Your original copy stays available until you decide.',
        controls: [
          for (final location in ['Home · Chapter 7', 'Travel copy · Page 84'])
            c.quote(location, 'Mara traced the tide lines on the map…'),
          c.toggle(
            moving ? 'Carry over 3 notes' : 'Group these copies',
            'One highlight needs review',
          ),
          if (p.on('Group these copies'))
            link(Destination.unlink, null, Icons.link),
          link(Destination.anchor, null, Icons.location_on_outlined),
          c.button('Done', c.nav.back),
        ],
      ),
      Destination.loan => ToolPage(
        d,
        'Household',
        name,
        'Shared by Robin · Available for 14 days',
        lead: Jacket(id, 124),
        controls: [
          c.note(
            'Your place and notes stay private. Return the book whenever you’re finished.',
          ),
          link(Destination.hidden, null, Icons.lock_outline),
          ToolRow(
            d,
            'Borrowed',
            () => p.toggle('loan$id'),
            checked: p.on('loan$id'),
            subtitle: p.on('loan$id')
                ? 'Select to return early'
                : 'Select to borrow',
          ),
        ],
      ),
      Destination.year => ToolPage(
        d,
        'Year in books',
        'A year by the water',
        '12 books   ·   48 hours   ·   36 notes',
        lead: c.covers([0, 3, 1]),
        controls: [
          c.heading('Your reading rhythm'),
          SizedBox(
            height: 108,
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              children: [
                for (final h in [4, 2, 6, 8, 3, 5, 9, 5, 7, 4, 6, 9])
                  Expanded(
                    child: FractionallySizedBox(
                      widthFactor: .68,
                      child: Container(
                        height: h * 10.8,
                        decoration: BoxDecoration(
                          color: gold.withValues(alpha: .42 + h * .06),
                          borderRadius: BorderRadius.circular(7),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
          c.quote('A favorite line', moments[1].passage),
          link(Destination.highlights, null, Icons.highlight),
        ],
      ),
      Destination.request => ToolPage(
        d,
        'Library',
        'Suggest a title',
        'Your librarian would see the title and author. No purchase or download.',
        controls: [
          c.field('Book title'),
          if (p.value('Book title').trim().isNotEmpty)
            c.confirm(
              'Send suggestion',
              p.value('Book title'),
              'Suggestion saved',
            ),
          c.cancel(),
        ],
      ),
      Destination.loading || Destination.empty => ToolPage(
        d,
        'Library',
        loading ? 'Preparing your shelves' : 'Your first book',
        loading
            ? '6 of 8 books ready'
            : 'Connect a collection or explore the sample library.',
        controls: [
          if (loading) c.meter(.75),
          link(
            loading ? Destination.home : Destination.linkLibrary,
            null,
            Icons.library_books_outlined,
            loading ? 'Show available books' : 'Connect a library',
          ),
          link(
            loading ? Destination.fix : Destination.home,
            null,
            null,
            loading ? 'Connection interrupted' : 'Explore sample books',
          ),
        ],
      ),
      Destination.pages ||
      Destination.comic => _Illustrated(d, page == Destination.comic),
      Destination.bookMenu => _options(c),
      Destination.finished => _finish(c),
      Destination.debrief => ToolPage(
        d,
        'Reflection',
        'What stayed with you?',
        name,
        icon: Icons.edit_note,
        controls: [
          c.field('A thought to keep', lines: 5),
          if (p.value('A thought to keep').trim().isNotEmpty)
            c.button('Keep in Notebook', () {
              s.create('Reflection · $name', p.value('A thought to keep'));
              p.enter('A thought to keep', '');
              c.nav.open(Scene.notes);
            }),
          link(
            Destination.sceneAsk,
            null,
            Icons.chat_bubble_outline,
            'Discuss the ending',
          ),
          link(Destination.home, null, null, 'Skip for now'),
        ],
      ),
      Destination.personalize => _customize(c),
      _ => throw StateError('Unknown library tool'),
    };
  }

  Widget _options(Controls c) {
    final prefs = c.context.watch<ShelfPreferences>();
    final s = c.nav.data;
    return ToolPage(
      d,
      'Library',
      s.current.title,
      '',
      controls: [
        ToolRow(
          d,
          'Saved',
          () => prefs.toggle(s.book),
          checked: prefs.saved.contains(s.book),
          icon: Icons.bookmark_outline,
          subtitle: 'Keep in your library',
        ),
        for (final (dest, icon) in const [
          (Destination.bookmarks, Icons.bookmark_outline),
          (Destination.copies, Icons.menu_book),
          (Destination.loan, Icons.share_outlined),
          (Destination.send, Icons.smartphone),
          (Destination.searchBook, Icons.search),
          (Destination.pages, Icons.menu_book),
          (Destination.comic, Icons.visibility_outlined),
          (Destination.offline, Icons.download),
          (Destination.spoilers, Icons.shield_outlined),
          (Destination.finished, Icons.check),
        ])
          c.link(dest, null, icon),
      ],
    );
  }

  Widget _customize(Controls c) {
    final prefs = c.context.watch<ShelfPreferences>();
    return ToolPage(
      d,
      'Home',
      'Your shelves',
      'Keep reading progress in place as your recommendations change.',
      lead: d.wide
          ? const WpGlyph(Icons.local_library_outlined, color: gold, size: 42)
          : const SizedBox.shrink(),
      controls: [
        ToolRow(
          d,
          'Next selection',
          () => prefs.update(() => prefs.themed = !prefs.themed),
          subtitle: prefs.themed ? 'Worlds after dark' : 'Recently added',
          icon: Icons.auto_awesome_outlined,
        ),
        ToolRow(
          d,
          'Show audio',
          () => prefs.update(() => prefs.audio = !prefs.audio),
          checked: prefs.audio,
          subtitle: 'Include sample audiobooks and podcasts',
        ),
        if (prefs.audio)
          OptionDial(
            d,
            'Audio rows',
            ['Both', 'Audiobooks', 'Podcasts'],
            prefs.group,
            (i) => prefs.update(() => prefs.group = i),
          ),
        ToolRow(
          d,
          'Curated collections',
          () => prefs.update(() => prefs.collections = !prefs.collections),
          checked: prefs.collections,
        ),
        Align(
          alignment: Alignment.centerLeft,
          child: action(
            'See Home',
            Icons.home_outlined,
            () => c.nav.open(Scene.home),
            tv: d.couch,
          ),
        ),
      ],
    );
  }

  Widget _finish(Controls c) {
    final r = c.context.watch<ReadingList>();
    final s = c.nav.data;
    return ToolPage(
      d,
      'Reading history',
      'The last page',
      '7 chapters   ·   3 hours 12 minutes',
      lead: Jacket(s.book, d.mobile ? 114 : 154),
      controls: [
        ToolRow(
          d,
          'Mark as finished',
          () {
            if (r.finished(s.book)) {
              r.begin(s.book);
            } else {
              r.finish(s.book);
            }
          },
          subtitle: s.current.title,
          checked: r.finished(s.book),
        ),
        c.link(Destination.debrief, 'Remember what mattered', Icons.edit_note),
        c.link(Destination.scope, 'Look back at the story', Icons.history),
        c.link(Destination.year, 'My year in books', Icons.star_outline),
        c.link(Destination.home, 'Choose another book', Icons.menu_book),
      ],
    );
  }
}

class _Illustrated extends StatelessWidget {
  const _Illustrated(this.d, this.comic);
  final Display d;
  final bool comic;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final p = c.profile;
    final i = p.pick('panel');
    final m = moments[i];
    final zoom = p.on('zoom');
    return Padding(
      padding: EdgeInsets.fromLTRB(d.gutter, d.top, d.gutter, d.bottom + 10),
      child: Column(
        children: [
          Row(
            children: [
              circle('Back', Icons.chevron_left, c.nav.back),
              gap(10),
              Expanded(
                child: text(
                  '${comic ? "Panel" : "Page"} ${i + 1} of 3',
                  d.meta,
                ),
              ),
              circle(
                'Zoom',
                zoom ? Icons.remove : Icons.add,
                () => p.toggle('zoom'),
              ),
            ],
          ),
          Expanded(
            child: SingleChildScrollView(
              child: Center(
                child: ConstrainedBox(
                  constraints: BoxConstraints(maxWidth: d.couch ? 1100 : 700),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      gap(d.meta),
                      text(m.title, d.titleSize, book: true),
                      gap(d.meta),
                      text(
                        comic ? m.detail : m.passage,
                        d.meta * 1.32 * (zoom ? 1.38 : 1),
                        book: !comic,
                        height: 1.45,
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
          Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              if (i > 0) ...[
                Flexible(
                  child: action(
                    'Previous',
                    Icons.chevron_left,
                    () => p.choose('panel', i - 1),
                    tv: d.couch,
                  ),
                ),
                gap(12),
              ],
              Flexible(
                child: c.button(i == 2 ? 'Finish' : 'Next', () {
                  if (i == 2) {
                    c.nav.go(Destination.finished);
                  } else {
                    p.choose('panel', i + 1);
                  }
                }, Icons.chevron_right),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
