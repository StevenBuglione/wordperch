import 'package:flutter/material.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../data/reader_lookup.dart';
import '../kit.dart';
import 'ask.dart';
import 'book_search.dart';
import 'components.dart';
import 'library_session.dart';
import 'reading_session.dart';
import 'xray_person.dart';

Future<void> openXray(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  ReadingSession reader, {
  String? name,
}) async {
  if (!session.reader.canAsk) return;
  reader.pause();
  final result = await showPanel<XrayTarget>(
    context,
    _Guide(session, book, reader, name),
  );
  if (result == null || !context.mounted) return;
  switch (result) {
    case Mentions(:final name):
      await findInBook(context, reader, book.id, initial: name);
    case Moment(:final href, :final start):
      await jumpTo(
        context,
        reader,
        reader.edition.chapters.indexOf(href),
        start,
      );
    case Question(:final prompt):
      await askFromReading(context, session, book, prompt);
  }
}

Future<void> askFromReading(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  String prompt,
) async {
  if (!session.reader.canAsk) return;
  await showPage<void>(
    context,
    Scaffold(
      backgroundColor: base,
      body: SafeArea(
        child: Column(
          children: [
            Align(
              alignment: Alignment.centerLeft,
              child: circle(
                'Back to reading',
                Icons.arrow_back_ios_new,
                () => Navigator.pop(context),
                flat: true,
              ),
            ),
            Expanded(
              child: AskPage(session, book: book, question: prompt),
            ),
          ],
        ),
      ),
    ),
  );
}

class _Guide extends StatefulWidget {
  const _Guide(this.session, this.book, this.reader, this.start);
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession reader;
  final String? start;
  @override
  State<_Guide> createState() => _GuideState();
}

class _GuideState extends State<_Guide> {
  String scope = 'chapter';
  late String? name = widget.start;
  late final ReaderLookup lookup = widget.reader.lookup(widget.book.id);
  late Future<Json> index = load();
  bool counting = false;
  Future<Json> load() =>
      lookup.index(scope, widget.reader.href, widget.reader.visiblePage);
  void change(String next) {
    setState(() {
      scope = next;
      index = load();
    });
  }

  Future<void> catchUp() async {
    if (counting) return;
    setState(() => counting = true);
    try {
      await lookup.catchUp();
      if (mounted) change(scope);
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => counting = false);
    }
  }

  void select(String? next) => setState(() => name = next);
  @override
  Widget build(BuildContext context) {
    final name = this.name;
    return PopScope<XrayTarget>(
      canPop: name == null,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) select(null);
      },
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              if (name != null)
                circle(
                  'Back to X-Ray',
                  Icons.arrow_back_ios_new,
                  () => select(null),
                  flat: true,
                ),
              Expanded(child: text(name ?? 'X-Ray', 23, bold: true, lines: 2)),
              circle(
                'Close X-Ray',
                Icons.close,
                () => Navigator.pop(context),
                flat: true,
              ),
            ],
          ),
          gap(12),
          if (name != null)
            XrayPerson(
              lookup,
              widget.session.notes,
              name,
              select,
              key: ValueKey(name),
            )
          else ...[
            SegmentedButton<String>(
              segments: const [
                ButtonSegment(value: 'page', label: Text('Page')),
                ButtonSegment(value: 'chapter', label: Text('Chapter')),
                ButtonSegment(value: 'book', label: Text('Book')),
              ],
              showSelectedIcon: false,
              selected: {scope},
              onSelectionChanged: (v) => change(v.single),
            ),
            gap(12),
            Pending(index, content, retry: () => change(scope)),
          ],
        ],
      ),
    );
  }

  Widget content(Json data) {
    final entries = items(data, 'entries');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (data['behind'] == true) ...[
          text('Read further on another device?', 18, bold: true),
          gap(6),
          text(
            'Count the text up to your saved place as read to include it in X-Ray.',
            15,
            color: muted,
          ),
          gap(10),
          action(
            counting ? 'Counting…' : 'Count up to my place',
            Icons.done,
            catchUp,
          ),
          gap(16),
        ],
        if (data['upTo'] == null && data['behind'] != true)
          text(
            'Start reading to see people and places here.',
            17,
            color: muted,
          ),
        if (data['upTo'] != null) ...[
          if (entries.isEmpty)
            text(
              'No people or places found in this $scope so far.',
              16,
              color: muted,
            ),
          for (final kind in ['person', 'place'])
            if (entries.any((e) => e['kind'] == kind)) ...[
              gap(12),
              text(
                kind == 'person' ? 'People' : 'Places',
                15,
                bold: true,
                color: muted,
              ),
              for (final e in entries.where((e) => e['kind'] == kind))
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  title: text(e['name'] as String, 20, book: true),
                  subtitle: Text(
                    scope == 'book'
                        ? '${e['total']} mentions · First in chapter ${e['firstChapter']}'
                        : '${e['mentions']} here · ${e['total']} so far',
                  ),
                  trailing: const Icon(Icons.chevron_right),
                  onTap: () => select(e['name'] as String),
                ),
            ],
          if (scope == 'book') _SavedGuide(widget.session, widget.book.id),
        ],
      ],
    );
  }
}

class _SavedGuide extends StatefulWidget {
  const _SavedGuide(this.session, this.id);
  final LibrarySession session;
  final String id;
  @override
  State<_SavedGuide> createState() => _SavedGuideState();
}

class _SavedGuideState extends State<_SavedGuide> {
  late final details = widget.session.catalog.details(widget.id);
  @override
  Widget build(BuildContext context) => Pending(
    details,
    (json) => Column(
      children: [
        for (final fact in Details.fromJson(json).enrichments)
          ExpansionTile(
            title: Text(fact['title'] as String),
            children: [
              ListTile(
                title: Text(fact['valueText'] as String),
                subtitle: Text(fact['quote'] as String),
              ),
            ],
          ),
      ],
    ),
  );
}
