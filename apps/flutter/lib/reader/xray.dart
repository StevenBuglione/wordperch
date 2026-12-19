import 'package:flutter/material.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../data/reader_lookup.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'book_search.dart';
import 'chat/reader_pane.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'listening_guide.dart';
import 'reading_session.dart';
import 'xray_person.dart';

Future<void> openXray(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  ReadingSession reader, {
  String? name,
  ListenController? listening,
}) async {
  if (!session.reader.canAsk) return;
  reader.pause();
  final guide = _Guide(session, book, reader, name);
  final result = listening == null
      ? await showPanel<XrayTarget>(context, guide)
      : await showModalBottomSheet<XrayTarget>(
          context: context,
          isScrollControlled: true,
          backgroundColor: Tones.of(context).canvas,
          constraints: const BoxConstraints(),
          builder: (c) => ListeningGuide(session, book, listening, guide),
        );
  if (result == null || !context.mounted) return;
  listening?.pause();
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
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => counting = false);
    }
  }

  void select(String? next) => setState(() => name = next);
  @override
  Widget build(BuildContext context) {
    final name = this.name;
    final wide =
        MediaQuery.sizeOf(context).width >= 720 &&
        MediaQuery.textScalerOf(context).scale(1) <= 1.25 &&
        widget.reader.listening;
    final scopeControl = SegmentedButton<String>(
      segments: [
        ButtonSegment(value: 'page', label: Text(context.words.settingsPage)),
        ButtonSegment(
          value: 'chapter',
          label: Text(context.words.notesOrderChapter),
        ),
        ButtonSegment(
          value: 'book',
          label: Text(context.words.readerLayoutBook),
        ),
      ],
      showSelectedIcon: false,
      selected: {scope},
      onSelectionChanged: (v) => change(v.single),
    );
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
                  context.words.readerXrayBack,
                  Icons.arrow_back_ios_new,
                  () => select(null),
                  flat: true,
                ),
              Expanded(child: text(name ?? 'X-Ray', 23, bold: true, lines: 2)),
              if (wide && name == null) scopeControl,
              circle(
                context.words.clientCloseXRay,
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
            if (!wide) ...[scopeControl, gap(12)],
            Pending(index, content, retry: () => change(scope)),
          ],
        ],
      ),
    );
  }

  Widget content(Json data) {
    final entries = items(data, 'entries');
    final spread =
        widget.reader.listening &&
        MediaQuery.sizeOf(context).width >= 720 &&
        MediaQuery.textScalerOf(context).scale(1) <= 1.25;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (data['behind'] == true) ...[
          text(context.words.clientReadFurtherOnAnotherDevice, 18, bold: true),
          gap(6),
          text(context.words.clientCountTheTextUpToYourSaved, 15, color: muted),
          gap(10),
          action(
            counting
                ? context.words.readerXrayCounting
                : context.words.readerXrayCountUp,
            Icons.done,
            catchUp,
          ),
          gap(16),
        ],
        if (data['upTo'] == null && data['behind'] != true)
          text(
            context.words.clientStartReadingToSeePeopleAndPlaces,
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
          if (spread)
            LayoutBuilder(
              builder: (context, box) {
                final count = box.maxWidth >= 606 ? 3 : 2;
                return Wrap(
                  spacing: 10,
                  runSpacing: 10,
                  children: [
                    for (final e in entries)
                      SizedBox(
                        width: (box.maxWidth - (count - 1) * 10) / count,
                        child: Material(
                          color: Colors.transparent,
                          child: ListTile(
                            shape: RoundedRectangleBorder(
                              borderRadius: BorderRadius.circular(14),
                            ),
                            tileColor: Tones.of(
                              context,
                            ).ink.withValues(alpha: .09),
                            title: text(e['name'] as String, 17, bold: true),
                            subtitle: text(
                              scope == 'book'
                                  ? '${e['total']} mentions · First in chapter ${e['firstChapter']}'
                                  : '${e['mentions']} here · ${e['total']} so far',
                              14,
                              color: muted,
                            ),
                            onTap: () => select(e['name'] as String),
                          ),
                        ),
                      ),
                  ],
                );
              },
            )
          else
            for (final kind in ['person', 'place'])
              if (entries.any((e) => e['kind'] == kind)) ...[
                gap(12),
                text(
                  kind == 'person'
                      ? context.words.libraryPeople
                      : context.words.readerXrayPlaces,
                  15,
                  bold: true,
                  color: muted,
                ),
                for (final e in entries.where((e) => e['kind'] == kind)) ...[
                  gap(7),
                  ListTile(
                    shape: RoundedRectangleBorder(
                      borderRadius: BorderRadius.circular(16),
                    ),
                    tileColor: Tones.of(context).ink.withValues(alpha: .065),
                    contentPadding: const EdgeInsets.symmetric(horizontal: 14),
                    title: text(e['name'] as String, 17, bold: true),
                    subtitle: Text(
                      scope == 'book'
                          ? '${e['total']} mentions · First in chapter ${e['firstChapter']}'
                          : '${e['mentions']} here · ${e['total']} so far',
                    ),
                    trailing: const WpGlyph(Icons.chevron_right),
                    onTap: () => select(e['name'] as String),
                  ),
                ],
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
