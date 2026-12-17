import '../ui/wp_glyph.dart';
import 'i18n/language.dart';
import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../data/study.dart';
import '../domain/study_shortcuts.dart';
import '../kit.dart';
import 'components.dart';
import 'library_session.dart';

typedef OpenStudyNote = void Function({bool due, SavedTarget? saved});
typedef AskFromBook = void Function(CatalogBook, CatchUpAsk);

/// Kotlin Home's CatchUpRow. Status is read without starting an operation.
/// Existing work stays visible before actions which could start a new chat.
class CatchUp extends StatefulWidget {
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
  @override
  State<CatchUp> createState() => _CatchUpState();
}

class _CatchUpState extends State<CatchUp> {
  bool get canAsk => widget.session.reader.canAsk && !widget.session.offline;
  late Future<StudyPage>? progress = load();
  Future<StudyPage>? load() => canAsk
      ? Study(
          widget.session.api,
          widget.session.reader.id,
          widget.book.id,
        ).progress()
      : null;
  @override
  void didUpdateWidget(CatchUp old) {
    super.didUpdateWidget(old);
    if (old.home != widget.home || old.session != widget.session) {
      progress = load();
    }
  }

  @override
  Widget build(BuildContext context) => FutureBuilder<StudyPage>(
    future: progress,
    builder: (c, snap) {
      final d = displayOf(c);
      final tv = d.couch, book = widget.book;
      final kinds = {
        for (final item in widget.home.catchUp)
          item['kind']: item['title'] as String,
      };
      final available = canAsk && book.percent > 0;
      final record =
          snap.hasData && snap.connectionState == ConnectionState.done
          ? snap.data!.record
          : const <String, dynamic>{};
      final pending = record['pending'] as int? ?? 0,
          total = record['total'] as int? ?? 0;
      final resume = canAsk && total > pending;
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
                        WpGlyph(
                          icon,
                          size: 18,
                          color: Tones.of(context).accent,
                        ),
                        Expanded(child: text(title, 14, lines: 3)),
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
        if (resume)
          shortcut(
            'resume',
            'Resume quiz${tv ? '  · ' : ''} ${pending + 1}/$total',
            Icons.auto_awesome_outlined,
            () => widget.ask(book, CatchUpAsk.resume),
          ),
        if (kinds['cards'] case final String title)
          shortcut(
            'cards',
            title,
            Icons.check_circle_outline,
            () => widget.notebook(due: true),
          ),
        for (final target in recentStudy(book.id, widget.home.notes))
          shortcut(
            '${target.id}/${target.revision}',
            target.label,
            Icons.format_quote,
            () => widget.notebook(saved: target),
          ),
      ];
      Widget tile(
        String kind,
        String title,
        IconData icon,
        VoidCallback open,
      ) => KeyedSubtree(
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
            () => widget.ask(book, CatchUpAsk.recap),
          ),
        if (available || canAsk && kinds.containsKey('cast'))
          tile(
            'cast',
            'Who’s who',
            Icons.people_outline,
            () => widget.ask(book, CatchUpAsk.cast),
          ),
        if (!resume && (available || canAsk && kinds.containsKey('quiz')))
          tile(
            'quiz',
            (record['weak'] as List? ?? []).isEmpty
                ? 'Quick quiz'
                : 'Practice again',
            Icons.auto_awesome_outlined,
            () => widget.ask(book, CatchUpAsk.quiz),
          ),
        if (kinds['notes'] case final String title)
          tile('notes', title, Icons.edit_note, () => widget.notebook()),
      ];
      if (existing.isEmpty && cards.isEmpty) return const SizedBox.shrink();
      return Padding(
        padding: EdgeInsets.only(top: tv ? 46 : 22, bottom: tv ? 24 : 14),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Padding(
              padding: EdgeInsets.symmetric(horizontal: d.inset),
              child: Semantics(
                container: true,
                header: true,
                child: text(
                  context.words.libraryHomeSinceLastRead,
                  tv ? 30 : 18,
                  bold: true,
                ),
              ),
            ),
            if (!tv && existing.isNotEmpty)
              Padding(
                padding: EdgeInsets.fromLTRB(d.inset, 12, d.inset, 0),
                child: LayoutBuilder(
                  builder: (context, box) {
                    final scale =
                        MediaQuery.textScalerOf(context).scale(14) / 14;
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
              ),
            if (cards.isNotEmpty) ...[
              gap(tv ? 18 : 12),
              SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                key: PageStorageKey('catchup-${book.id}'),
                padding: EdgeInsets.symmetric(
                  horizontal: d.inset,
                  vertical: tv ? 7 : 2,
                ),
                child: Row(spacing: tv ? 18 : 10, children: cards),
              ),
            ],
          ],
        ),
      );
    },
  );
}
