import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../../domain/search_leads.dart';
import '../../kit.dart';
import '../directory_row.dart';
import '../i18n/language.dart';
import '../library_session.dart';

class PhoneSearchStart extends StatelessWidget {
  const PhoneSearchStart(
    this.session, {
    required this.recent,
    required this.book,
    required this.search,
    required this.clear,
    required this.ask,
    super.key,
  });
  final LibrarySession session;
  final List<String> recent;
  final CatalogBook? book;
  final ValueChanged<String> search;
  final VoidCallback clear;
  final ValueChanged<CatalogBook> ask;

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: session.home,
    builder: (context, state) =>
        SliverToBoxAdapter(child: _sections(context, state.data)),
  );

  Widget _sections(BuildContext context, Discovery? home) {
    final w = context.words;
    final past = recent.take(5).toList();
    final open = book;
    final leads = searchLeads([
      open?.author,
      for (final shelf in [home?.reading, home?.upNext, home?.titles])
        for (final book in shelf ?? const <CatalogBook>[]) book.author,
    ], recent: recent);
    final ways = <(String, IconData, VoidCallback)>[
      if (open != null && session.reader.canAsk && !session.offline)
        (
          w.librarySearchAskAbout(open.title),
          Icons.auto_awesome_outlined,
          () => ask(open),
        ),
      for (final name in leads)
        (name, Icons.person_outline, () => search(name)),
    ];
    if (past.isEmpty && ways.isEmpty) {
      return Padding(
        padding: const EdgeInsets.only(top: 12),
        child: text(
          w.librarySearchHint,
          17,
          height: 1.36,
          color: Tones.of(context).secondary,
        ),
      );
    }
    final stacked = MediaQuery.textScalerOf(context).scale(10) > 17;
    Widget heading(String title, {Widget? trailing}) {
      final label = Semantics(
        header: true,
        container: true,
        child: text(
          title,
          25,
          bold: true,
          tracking: -.6,
          phone: PhoneText.heading,
        ),
      );
      return ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 44),
        child: stacked
            ? Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [label, ?trailing],
              )
            : Row(
                children: [
                  Expanded(child: label),
                  ?trailing,
                ],
              ),
      );
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (past.isNotEmpty) ...[
          heading(
            w.librarySearchRecent,
            trailing: Press(
              w.librarySearchClear,
              clear,
              ConstrainedBox(
                constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
                child: Center(
                  widthFactor: 1,
                  child: text(
                    w.librarySearchClear,
                    17,
                    color: Tones.of(context).accent,
                  ),
                ),
              ),
              grow: false,
              radius: 10,
            ),
          ),
          for (final (i, term) in past.indexed)
            DirectoryRow(
              term,
              Icons.history,
              () => search(term),
              i < past.length - 1,
              compact: true,
            ),
          if (ways.isNotEmpty) gap(28),
        ],
        if (ways.isNotEmpty) ...[
          heading(w.librarySearchSuggestions),
          for (final (i, (title, icon, open)) in ways.indexed)
            DirectoryRow(title, icon, open, i < ways.length - 1, compact: true),
        ],
      ],
    );
  }
}
