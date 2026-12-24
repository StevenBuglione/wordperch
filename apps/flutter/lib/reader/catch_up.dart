import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/discovery.dart';
import '../domain/study_shortcuts.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'cover_stage.dart';
import 'i18n/language.dart';
import 'library_session.dart';

typedef OpenStudyNote = void Function({bool due, SavedTarget? saved});
typedef AskFromBook = void Function(CatalogBook, CatchUpAsk);

class CatchUp extends StatelessWidget {
  const CatchUp(
    this.session,
    this.home,
    this.book,
    this.notebook,
    this.ask, {
    super.key,
  });
  final LibrarySession session;
  final Discovery home;
  final CatalogBook book;
  final OpenStudyNote notebook;
  final AskFromBook ask;

  bool get canAsk => session.reader.canAsk && !session.offline;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    final phone = d.mobile && !d.short;
    final edge = phone ? d.discoveryEdge : d.inset;
    final kinds = {
      for (final item in home.catchUp) item['kind']: item['title'] as String,
    };
    final available = canAsk && book.percent > 0;
    Widget shortcut(
      String kind,
      String title,
      IconData icon,
      VoidCallback open,
    ) => KeyedSubtree(
      key: ValueKey((book.id, kind)),
      child: !tv
          ? Semantics(
              container: true,
              child: Press(
                title,
                open,
                Container(
                  alignment: Alignment.centerLeft,
                  constraints: const BoxConstraints(minHeight: 52),
                  decoration: pane(
                    radius: 16,
                    fill: Tones.of(context).surface(context),
                  ),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 12,
                    vertical: 11,
                  ),
                  child: Row(
                    spacing: 8,
                    children: [
                      WpGlyph(icon, size: 18, color: Tones.of(context).accent),
                      Expanded(
                        child: text(
                          title,
                          14,
                          lines: 3,
                          phone: PhoneText.second,
                        ),
                      ),
                      const WpGlyph(Icons.chevron_right, size: 18),
                    ],
                  ),
                ),
                radius: 16,
              ),
            )
          : action(title, icon, open, tv: tv, size: tv ? 82 : 48),
    );
    final existing = [
      if (kinds['cards'] case final String title)
        shortcut(
          'cards',
          title,
          Icons.check_circle_outline,
          () => notebook(due: true),
        ),
      for (final target in recentStudy(book.id, home.notes))
        shortcut(
          '${target.id}/${target.revision}',
          target.label,
          Icons.format_quote,
          () => notebook(saved: target),
        ),
    ];
    Widget tile(String kind, String title, IconData icon, VoidCallback open) =>
        KeyedSubtree(
          key: ValueKey((book.id, kind)),
          child: action(title, icon, open, tv: tv, size: tv ? 82 : 48),
        );
    final cards = [
      if (tv) ...existing,
      if (available || canAsk && kinds.containsKey('recap'))
        tile(
          'recap',
          'Recap',
          Icons.history,
          () => ask(book, CatchUpAsk.recap),
        ),
      if (available || canAsk && kinds.containsKey('cast'))
        tile(
          'cast',
          'Who’s who',
          Icons.people_outline,
          () => ask(book, CatchUpAsk.cast),
        ),
      if (available || canAsk && kinds.containsKey('quiz'))
        tile(
          'quiz',
          'Quick quiz',
          Icons.auto_awesome_outlined,
          () => ask(book, CatchUpAsk.quiz),
        ),
      if (kinds['notes'] case final String title)
        tile('notes', title, Icons.edit_note, notebook),
    ];
    if (existing.isEmpty && cards.isEmpty) return const SizedBox.shrink();
    final links = Padding(
      padding: EdgeInsets.fromLTRB(edge, 12, edge, 0),
      child: LayoutBuilder(
        builder: (context, box) {
          final scale = MediaQuery.textScalerOf(context).scale(14) / 14;
          final cols = box.maxWidth >= existing.length * 192 * scale
              ? existing.length
              : box.maxWidth >= 336 * scale
              ? 2
              : 1;
          return Column(
            spacing: 8,
            children: [
              for (var i = 0; i < existing.length; i += cols)
                IntrinsicHeight(
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    spacing: 8,
                    children: [
                      for (final card in existing.skip(i).take(cols))
                        Expanded(child: card),
                    ],
                  ),
                ),
            ],
          );
        },
      ),
    );
    final choices = [
      if (cards.isNotEmpty) ...[
        gap(tv ? 18 : 12),
        SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          key: PageStorageKey('catchup-${book.id}'),
          padding: EdgeInsets.symmetric(horizontal: edge, vertical: tv ? 7 : 2),
          child: Row(spacing: tv ? 18 : 10, children: cards),
        ),
      ],
    ];
    return Padding(
      padding: EdgeInsets.only(
        top: tv
            ? 46
            : phone
            ? 4
            : 22,
        bottom: tv
            ? 24
            : phone
            ? 34
            : 14,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Padding(
            padding: EdgeInsets.symmetric(horizontal: edge),
            child: Semantics(
              container: true,
              header: true,
              child: text(
                context.words.libraryHomeSinceLastRead,
                tv
                    ? 30
                    : phone
                    ? 22
                    : 18,
                bold: true,
                tracking: phone ? -.6 : 0,
              ),
            ),
          ),
          if (phone) ...[
            ...choices,
            if (existing.isNotEmpty) links,
          ] else ...[
            if (!tv && existing.isNotEmpty) links,
            ...choices,
          ],
        ],
      ),
    );
  }
}
