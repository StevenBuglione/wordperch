import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../data/reader_lookup.dart';
import '../kit.dart';
import '../ui/expand_mark.dart';
import '../ui/wp_glyph.dart';
import 'book_search.dart';
import 'components.dart';
import 'composer/book_chat.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'listening_guide.dart';
import 'page_toned.dart';
import 'phone_book_panel.dart';
import 'phone_listening_guide.dart';
import 'phone_xray_list.dart';
import 'phone_xray_panel.dart';
import 'reading_session.dart';
import 'tv_listening_guide.dart';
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
  final d = displayOf(context);
  final phone = d.readerChrome;
  final guide = _Guide(
    session,
    book,
    reader,
    name,
    phone ? listening : null,
    phone,
  );
  final result = d.couch && listening != null
      ? await showGeneralDialog<XrayTarget>(
          context: context,
          transitionDuration: motion(context, 320),
          pageBuilder: (_, _, _) =>
              TvListeningGuide(session, book, listening, guide),
        )
      : listening == null
      ? phone
            ? await showBookPanel<XrayTarget>(
                context,
                PageToned(reader, child: guide),
              )
            : await showPanel<XrayTarget>(context, guide)
      : phone
      ? await Navigator.of(context).push(
          PageRouteBuilder<XrayTarget>(
            transitionDuration: motion(context, 430),
            reverseTransitionDuration: motion(context, 380),
            pageBuilder: (_, _, _) => guide,
            transitionsBuilder: (_, animation, _, child) => FadeTransition(
              opacity: animation.drive(
                CurveTween(
                  curve: const Interval(0, .43, curve: Curves.easeOut),
                ),
              ),
              child: child,
            ),
          ),
        )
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
    case Moment(:final href, :final start, :final citation):
      await jumpTo(
        context,
        reader,
        reader.edition.chapters.indexOf(href),
        start,
        citation: citation,
      );
    case Question(:final prompt):
      await askInBook(context, session, book, question: prompt);
  }
}

class _Guide extends StatefulWidget {
  const _Guide(
    this.session,
    this.book,
    this.reader,
    this.start,
    this.player,
    this.phone,
  );
  final bool phone;
  final ListenController? player;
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

  final trail = <String>[];
  void select(String? next) => setState(() {
    if (widget.phone && widget.player == null && name != null) {
      if (next == null && trail.isNotEmpty) {
        name = trail.removeLast();
        return;
      }
      if (next != null && next != name) {
        final index = trail.indexOf(next);
        if (index < 0) {
          trail.add(name!);
        } else {
          trail.removeRange(index, trail.length);
        }
      }
    }
    name = next;
  });
  bool get spread =>
      widget.reader.listening &&
      MediaQuery.sizeOf(context).width >= ListeningGuide.spreadWidth &&
      MediaQuery.textScalerOf(context).scale(1) <= 1.25;
  @override
  Widget build(BuildContext context) {
    final name = this.name;
    final wide = spread;
    final tv = displayOf(context).couch;
    if (widget.player case final player?) {
      final w = context.words;
      return PopScope<XrayTarget>(
        canPop: name == null,
        onPopInvokedWithResult: (popped, _) {
          if (!popped) select(null);
        },
        child: PhoneListeningGuide(
          widget.session,
          widget.book,
          player,
          scope: scope,
          detail: name != null,
          change: (value) {
            select(null);
            change(value);
          },
          child: Pending(
            index,
            (data) {
              final through = data['upTo'];
              return PhoneXrayPage(
                label:
                    name ??
                    (scope == 'page'
                        ? w.readerXrayScopePage
                        : through is int
                        ? w.studyThroughChapter(through)
                        : w.readerXraySoFar),
                back: name == null ? null : () => select(null),
                scope: scope,
                child: name == null
                    ? content(data)
                    : XrayPerson(
                        lookup,
                        widget.session.notes,
                        name,
                        select,
                        panel: !displayOf(context).short,
                        key: ValueKey(name),
                      ),
              );
            },
            key: ValueKey(scope),
            retry: () => change(scope),
          ),
        ),
      );
    }
    if (widget.phone) {
      return PopScope<XrayTarget>(
        canPop: name == null,
        onPopInvokedWithResult: (popped, _) {
          if (!popped) select(null);
        },
        child: PhoneXrayPanel(
          title: widget.book.title,
          scope: scope,
          name: name,
          back: () => select(null),
          previous: trail.lastOrNull,
          change: change,
          child: name == null
              ? Pending(
                  index,
                  content,
                  key: ValueKey(scope),
                  retry: () => change(scope),
                )
              : XrayPerson(
                  lookup,
                  widget.session.notes,
                  name,
                  select,
                  panel: true,
                  key: ValueKey(name),
                ),
        ),
      );
    }
    final scopeControl = SegmentedButton<String>(
      style: tv
          ? SegmentedButton.styleFrom(
              textStyle: type(25),
              minimumSize: const Size(138, 62),
            )
          : null,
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
                  first: tv,
                  size: tv ? 66 : 44,
                ),
              Expanded(
                child: text(
                  name ?? 'X-Ray',
                  tv ? 36 : 23,
                  bold: true,
                  lines: 2,
                  phone: PhoneText.heading,
                ),
              ),
              if (wide && name == null) scopeControl,
              circle(
                context.words.clientCloseXRay,
                Icons.close,
                () => Navigator.pop(context),
                flat: true,
                size: tv ? 66 : 44,
              ),
            ],
          ),
          gap(tv ? 24 : 12),
          if (name != null)
            MediaQuery.withClampedTextScaling(
              minScaleFactor: tv ? 1.45 : 0,
              child: XrayPerson(
                lookup,
                widget.session.notes,
                name,
                select,
                key: ValueKey(name),
              ),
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
    final tv = displayOf(context).couch;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (data['behind'] == true) ...[
          text(
            context.words.clientReadFurtherOnAnotherDevice,
            18,
            bold: true,
            phone: PhoneText.body,
          ),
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
              phone: PhoneText.second,
            ),
          if (widget.player != null)
            PhoneXrayList(entries, scope, select)
          else if (widget.phone)
            PhoneXrayIndex(entries, scope, select)
          else if (tv && spread)
            LayoutBuilder(
              builder: (context, box) {
                final count = box.maxWidth >= 1200
                    ? 3
                    : box.maxWidth >= 800
                    ? 2
                    : 1;
                return Wrap(
                  spacing: 22,
                  runSpacing: 20,
                  children: [
                    for (final (i, e) in entries.indexed)
                      SizedBox(
                        width: (box.maxWidth - (count - 1) * 22) / count,
                        child: _TvEntry(e, scope, select, first: i == 0),
                      ),
                  ],
                );
              },
            )
          else if (spread)
            LayoutBuilder(
              builder: (context, box) {
                final count = box.maxWidth >= 552 ? 3 : 2;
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
                              phone: PhoneText.second,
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
                  tv ? 25 : 15,
                  bold: true,
                  color: muted,
                ),
                for (final e in entries.where((e) => e['kind'] == kind)) ...[
                  gap(tv ? 14 : 7),
                  if (tv)
                    _TvEntry(e, scope, select, first: e == entries.first)
                  else
                    ListTile(
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(16),
                      ),
                      tileColor: Tones.of(context).ink.withValues(alpha: .065),
                      contentPadding: const EdgeInsets.symmetric(
                        horizontal: 14,
                      ),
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
            trailing: const ExpandMark(),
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

class _TvEntry extends StatefulWidget {
  const _TvEntry(this.item, this.scope, this.select, {required this.first});
  final Json item;
  final String scope;
  final bool first;
  final ValueChanged<String> select;
  @override
  State<_TvEntry> createState() => _TvEntryState();
}

class _TvEntryState extends State<_TvEntry> {
  bool focused = false;
  @override
  Widget build(BuildContext context) {
    final e = widget.item, name = e['name'] as String;
    final detail = widget.scope == 'book'
        ? '${e['total']} mentions · First in chapter ${e['firstChapter']}'
        : '${e['mentions']} here · ${e['total']} so far';
    final tones = Tones.of(context);
    final ink = focused ? tones.canvas : tones.ink;
    return Press(
      '$name, $detail',
      () => widget.select(name),
      AnimatedContainer(
        duration: motion(context, 155),
        padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 20),
        decoration: BoxDecoration(
          color: focused ? tones.ink : tones.control,
          borderRadius: BorderRadius.circular(22),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(
              name,
              30,
              bold: true,
              lines: 1,
              color: ink,
              phone: PhoneText.title,
            ),
            gap(6),
            text(
              detail,
              24,
              color: ink.withValues(alpha: .82),
              lines: 1,
              phone: PhoneText.heading,
            ),
          ],
        ),
      ),
      first: widget.first,
      grow: false,
      solidFocus: true,
      radius: 22,
      focusChanged: (on) {
        if (mounted) setState(() => focused = on);
      },
    );
  }
}
