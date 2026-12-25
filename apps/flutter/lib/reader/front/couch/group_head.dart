import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/reading_settings.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/glass_menu.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../fact_strip.dart';
import '../reading_button.dart';
import 'long_text.dart';
import 'look.dart';

class GroupHead extends StatelessWidget {
  const GroupHead(
    this.title, {
    this.picture,
    this.under,
    this.facts = const [],
    this.about,
    this.aboutTitle,
    this.line,
    this.actions = const [],
    super.key,
  });
  final Widget? picture;
  final String title;
  final String? under, about, aboutTitle, line;
  final List<FactCell> facts;
  final List<Widget> actions;

  static const tall = 500.0;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final long = title.length > 34;
    final soft = Tones.of(context).coverCaption;
    return Padding(
      padding: EdgeInsets.fromLTRB(
        CouchSize.edge,
        MediaQuery.paddingOf(context).top + 34,
        CouchSize.edge,
        CouchSize.between,
      ),
      child: Row(
        spacing: 76,
        children: [
          ?picture,
          Expanded(
            child: ConstrainedBox(
              constraints: BoxConstraints(
                minHeight: picture == null ? 0 : tall,
              ),
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Semantics(
                    header: true,
                    child: text(
                      title,
                      long ? 58 : CouchSize.hero,
                      weight: FontWeight.w700,
                      tracking: long ? -1.5 : -2,
                      height: 1.07,
                      lines: 3,
                    ),
                  ),
                  if (under case final said?) ...[
                    gap(12),
                    text(said, CouchSize.name, color: soft, lines: 2),
                  ],
                  if (about case final told? when told.isNotEmpty) ...[
                    gap(22),
                    ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 1180),
                      child: text(
                        told.replaceAll(RegExp(r'\s*\n\s*'), ' '),
                        CouchSize.title,
                        color: soft,
                        height: 1.42,
                        lines: 3,
                      ),
                    ),
                  ],
                  if (facts.length > 1) ...[gap(26), _Facts(facts)],
                  if (line case final said?) ...[
                    gap(26),
                    text(said, CouchSize.title, color: soft, lines: 2),
                  ],
                  if (actions.isNotEmpty || (about?.isNotEmpty ?? false)) ...[
                    gap(30),
                    CouchBand(
                      child: Wrap(
                        spacing: 24,
                        runSpacing: 20,
                        children: [
                          ...actions,
                          if (about case final told? when told.isNotEmpty)
                            CouchButton(
                              words.tvReadMore,
                              Icons.article_outlined,
                              () => unawaited(
                                showLongText(
                                  context,
                                  aboutTitle ?? title,
                                  told,
                                ),
                              ),
                              first: actions.isEmpty,
                            ),
                        ],
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Facts extends StatelessWidget {
  const _Facts(this.cells);
  final List<FactCell> cells;

  @override
  Widget build(BuildContext context) => Wrap(
    spacing: 56,
    runSpacing: 18,
    children: [
      for (final cell in cells)
        MergeSemantics(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(
                cell.label,
                CouchSize.note,
                color: Tones.of(context).coverCaption,
              ),
              text(
                [cell.value, ?cell.note].join(', '),
                CouchSize.body,
                weight: FontWeight.w600,
                tracking: -.4,
              ),
            ],
          ),
        ),
    ],
  );
}

class ReadBook extends StatelessWidget {
  const ReadBook(
    this.session,
    this.book,
    this.open, {
    this.label,
    this.first = true,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final String? label;
  final bool first;

  void _read() => (session.readBook ?? open)(book);

  Future<void> _choose(BuildContext button, ReadingWay now) async {
    final words = button.words;
    final names = {
      ReadingWay.focus: words.settingsFocus,
      ReadingWay.listen: words.settingsListen,
      ReadingWay.page: words.settingsPage,
    };
    final chosen = await showGlassMenu<ReadingWay>(
      button,
      dismiss: words.commonClose,
      origin: AlignmentDirectional.topStart,
      width: 360,
      items: [
        for (final MapEntry(:key, :value) in readingMarks.entries)
          GlassMenuItem(key, names[key]!, value, checked: key == now),
      ],
    );
    if (chosen != null) await readIn(session, book, chosen, _read);
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return FutureBuilder<ReadingWay>(
      key: ValueKey(book.id),
      future: session.openingWay(book.id),
      builder: (context, state) {
        final way =
            session.returningWay(book.id) ?? state.data ?? ReadingWay.page;
        return CouchButton(
          label ??
              switch (book.status) {
                'finished' => words.notesOpenBook,
                'reading' => words.libraryBookResume,
                _ => words.libraryStartReading,
              },
          readingMarks[way],
          _read,
          hold: () => unawaited(_choose(context, way)),
          first: first,
        );
      },
    );
  }
}
