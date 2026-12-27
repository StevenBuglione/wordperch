import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show ApiFailure, Json;
import '../../domain/notebook/block.dart';
import '../../domain/notebook/note_page.dart';
import '../../domain/notebook/page_sheet.dart' show linkedBeside;
import '../../domain/notebook/whole_book.dart';
import '../../kit.dart';
import '../../ui/couch/button.dart';
import '../chapter_name.dart' show chapterSpoken;
import '../components.dart';
import '../i18n/language.dart';
import '../notebook/doors.dart';
import '../notebook/search.dart' show pageIcon;
import '../notebook/titles.dart';
import 'jacket.dart';
import 'notes.dart' show CouchRetry;
import 'on_phone.dart';
import 'page_changes.dart';
import 'page_lines.dart';
import 'page_pair.dart';
import 'panes.dart';
import 'reading.dart';
import 'rows.dart';
import 'whole_parts.dart';

Future<void> openCouchPage(
  BuildContext context,
  NotesDoors doors,
  String id, {
  String? line,
}) => showPage<void>(context, CouchNotebookPage(doors, id, line: line));

class CouchNotebookPage extends StatefulWidget {
  const CouchNotebookPage(this.doors, this.id, {this.line, super.key});
  final NotesDoors doors;
  final String id;
  final String? line;

  @override
  State<CouchNotebookPage> createState() => _CouchNotebookPageState();
}

class _CouchNotebookPageState extends State<CouchNotebookPage> {
  final _reading = GlobalKey<CouchReadingState>();
  NotePage? _page;
  String? _book;
  bool _gone = false, _unread = false, _busy = false, _again = false;

  NotesDoors get doors => widget.doors;

  @override
  void initState() {
    super.initState();
    doors.session.pages.addListener(_read);
    unawaited(_read());
  }

  @override
  void dispose() {
    doors.session.pages.removeListener(_read);
    super.dispose();
  }

  Future<void> _read() async {
    if (_busy) {
      _again = true;
      return;
    }
    _busy = true;
    try {
      final page = await doors.session.pages.remote.read(widget.id);
      if (!mounted) return;
      final before = _page;
      setState(() {
        _page = page;
        _gone = _unread = false;
      });
      if (before != null) {
        _follow(before, page);
      } else if (widget.line case final line?) {
        WidgetsBinding.instance.addPostFrameCallback(
          (_) => _reading.currentState?.show(ValueKey(line)),
        );
      }
      unawaited(_name(page.card.book));
    } on ApiFailure catch (error) {
      if (!mounted) return;
      setState(() {
        _gone = error.status == 404;
        _unread = !_gone && _page == null;
      });
    } finally {
      _busy = false;
    }
    if (_again && mounted) {
      _again = false;
      unawaited(_read());
    }
  }

  void _follow(NotePage before, NotePage after) {
    final last = after.blocks.lastOrNull;
    if (last == null || last.byAgent || before.block(last.id) != null) return;
    WidgetsBinding.instance.addPostFrameCallback(
      (_) => _reading.currentState?.showEnd(),
    );
  }

  Future<void> _name(String? id) async {
    if (id == null || _book != null) return;
    final known = doors.session.pages.lastHome?.books
        .where((book) => book.book == id)
        .firstOrNull
        ?.title;
    final title = known ?? (await doors.book(id))?.title;
    if (mounted && title != null) setState(() => _book = title);
  }

  Future<void> _visit(String? book, String href, String quote, int? at) async {
    final opened =
        book != null && await doors.passage(book, href, quote, at: at);
    if (!opened && mounted) toast(context, context.words.pagesPassageAway);
  }

  void _passage(PageBlock block) {
    final spot = block.spot;
    if (spot == null) return;
    unawaited(
      _visit(spot.book ?? _page?.card.book, spot.href, block.text, spot.start),
    );
  }

  VoidCallback? _source(Json origin, String words) => switch (origin) {
    {'kind': 'page', 'id': final String id} => () => _open(id),
    {'href': final String href} when href.isNotEmpty => () => unawaited(
      _visit(
        origin['book'] as String? ?? _page?.card.book,
        href,
        origin['quote'] as String? ?? words,
        (origin['start'] as num?)?.toInt(),
      ),
    ),
    _ => null,
  };

  void _open(String id) => unawaited(openCouchPage(context, doors, id));

  @override
  Widget build(BuildContext context) {
    final card = _page?.card;
    return CouchSheet(
      doors.session,
      book: card?.book,
      title: _book ?? (card == null ? '' : pageTitle(context.words, card)),
      child: _body(context),
    );
  }

  Widget _body(BuildContext context) {
    final words = context.words;
    if (_gone) return CouchNote(words.pagesGone, null);
    if (_unread) return CouchRetry(words.pagesUnread, () => unawaited(_read()));
    final page = _page;
    if (page == null) return const Center(child: CircularProgressIndicator());
    final whole = WholeBook.fits(page);
    final reading = CouchReading([
      (
        key: const ValueKey('head'),
        child: whole
            ? Padding(
                padding: const EdgeInsets.fromLTRB(
                  ReadStep.inset,
                  0,
                  ReadStep.inset,
                  30,
                ),
                child: _choices(context, page),
              )
            : _head(context, page),
      ),
      if (whole)
        ...wholeParts(words, page, _source)
      else ...[
        for (final (i, block) in page.blocks.indexed)
          if (CouchLine.shows(block))
            (
              key: ValueKey(block.id),
              child: _sought(
                block,
                CouchLine(page, i, passage: _passage, open: _open),
              ),
            ),
        ..._links(null, linkedBeside(page)),
      ],
      ..._links(words.pagesLinkedFrom, page.linkedFrom),
      if (page.pairs.isNotEmpty) ...[
        (key: const ValueKey('pairs'), child: couchLabel(words.pagesPairs)),
        for (final pair in page.pairs)
          (
            key: ValueKey('pair-${pair.id}'),
            child: CouchPair(
              pair,
              open: () => unawaited(
                openCouchPage(
                  context,
                  doors,
                  pair.there.page,
                  line: pair.there.block,
                ),
              ),
            ),
          ),
      ],
    ], key: _reading);
    return whole
        ? CouchBeside(
            doors.session,
            page.card.book,
            pageTitle(words, page.card),
            [
              words.pagesWhole,
              sayDay(context, page.card.changed),
            ].join('  ·  '),
            child: reading,
          )
        : reading;
  }

  Widget _sought(PageBlock block, Widget line) => block.id == widget.line
      ? DecoratedBox(
          key: const ValueKey('sought'),
          decoration: BoxDecoration(
            color: Tones.of(context).ink.withValues(alpha: .08),
            borderRadius: BorderRadius.circular(UiCorner.group),
          ),
          child: line,
        )
      : line;

  List<CouchPart> _links(String? title, List<PageLink> links) {
    final told = <String>{};
    final rows = [
      for (final link in links)
        if (told.add(link.page))
          (
            key: ValueKey('${title ?? 'beside'}-${link.page}'),
            child: CouchRow(
              link.title.trim().isEmpty
                  ? context.words.pagesUntitled
                  : link.title,
              () => _open(link.page),
              icon: pageIcon(link.kind),
              trailing: Icons.chevron_right,
            ),
          ),
    ];
    return [
      if (rows.isNotEmpty)
        (
          key: ValueKey('links-$title'),
          child: title == null ? gap(28) : couchLabel(title),
        ),
      ...rows,
    ];
  }

  Widget _head(BuildContext context, NotePage page) {
    final words = context.words;
    return Padding(
      padding: const EdgeInsets.fromLTRB(ReadStep.inset, 0, ReadStep.inset, 30),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            header: true,
            child: text(
              pageTitle(words, page.card),
              CouchText.page,
              bold: true,
              tracking: -1.2,
              height: 1.12,
            ),
          ),
          gap(14),
          text(
            [
              ?_book,
              ?chapterSpoken(words, page.card.chapter, page.card.chapterTitle),
              if (page.card.byAgent) words.pagesByWordPerch,
              sayDay(context, page.card.changed),
            ].join('  ·  '),
            CouchText.body,
            color: muted,
          ),
          gap(30),
          _choices(context, page),
        ],
      ),
    );
  }

  Widget _choices(BuildContext context, NotePage page) {
    final words = context.words;
    return Wrap(
      runSpacing: 20,
      children: [
        OnPhone(
          doors.session,
          HandKind.note,
          book: page.card.book,
          target: page.id,
          title: pageTitle(words, page.card),
          offer: (go) => Padding(
            padding: const EdgeInsetsDirectional.only(end: 24),
            child: CouchButton(
              words.couchWriteOnPhone,
              Icons.phone_iphone,
              go,
              first: true,
            ),
          ),
        ),
        CouchButton(
          words.couchWhatChanged,
          Icons.history,
          () => unawaited(
            showPage<void>(context, CouchPageChanges(doors.session, page.card)),
          ),
          first: true,
        ),
      ],
    );
  }
}
