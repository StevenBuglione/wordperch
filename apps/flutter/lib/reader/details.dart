import '../domain/reader_citation.dart';
import 'book_header.dart';
import 'book_sections.dart';
import 'book_material.dart';
import 'i18n/language.dart';
import 'plugins/views.dart';
import 'original_file.dart';
import 'finished_book.dart';
import 'remote_screen.dart';
import '../data/remote.dart';
import 'download_controls.dart';
import '../data/browse.dart';
import 'book_actions.dart';
import 'collection_page.dart';
import 'search_groups.dart';
import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../kit.dart';
import 'artwork.dart';
import 'components.dart';
import 'library_session.dart';
import 'shelves.dart';

class BookDetails extends StatefulWidget {
  const BookDetails(
    this.session,
    this.book,
    this.open,
    this.read, {
    required this.listen,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final void Function(CatalogBook, String?, [ReaderCitation?]) read;
  final BookAction listen;
  @override
  State<BookDetails> createState() => _BookDetails();
}

class _BookDetails extends State<BookDetails> {
  int menuRevision = 0, tab = 0;
  final scroll = ScrollController();
  late var view = load();
  Future<Details> load() async =>
      Details.fromJson(await widget.session.catalog.details(widget.book.id));
  @override
  void initState() {
    super.initState();
    widget.session.addListener(refresh);
  }

  void refresh() => setState(() {
    view = load();
  });
  @override
  void dispose() {
    widget.session.removeListener(refresh);
    scroll.dispose();
    super.dispose();
  }

  Future<void> author(String name) async {
    try {
      final writers = (await widget.session.browse.search(
        name,
      )).groups.where((v) => v.type == GroupType.author).toList();
      if (!mounted || ModalRoute.of(context)?.isCurrent != true) return;
      final exact = writers
          .where((v) => v.name.toLowerCase() == name.toLowerCase())
          .toList();
      if (exact.length == 1) {
        await showGroup(
          context,
          widget.session,
          widget.open,
          GroupType.author,
          exact.single.id,
        );
      } else if (writers.isEmpty) {
        await showPage<void>(
          context,
          GroupIndex(widget.session, widget.open, GroupType.author),
        );
      } else {
        await showPanel<void>(
          context,
          Column(
            children: [
              for (final w in writers) GroupRow(widget.session, widget.open, w),
            ],
          ),
        );
      }
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    }
  }

  Future<void> menu() async {
    final tv = await showPanel<Object>(
      context,
      BookActions(widget.session, widget.book),
    );
    if (!mounted) return;
    setState(() => menuRevision++);
    if (tv == BookMenuResult.returned) {
      // The loan just ended. Drop this listener before refreshing
      // Home so a closing route can't request the lost book.
      widget.session.removeListener(refresh);
      Navigator.pop(context);
      widget.session.refresh();
    } else if (tv == BookMenuResult.finish) {
      await finishBook(context, widget.session, widget.book);
    } else if (tv is RemoteNow) {
      showRemote(context, widget.session, tv.id, tv.name);
    }
  }

  void select(int value) {
    if (value == tab) return;
    setState(() => tab = value);
    if (displayOf(context).mobile && scroll.hasClients) scroll.jumpTo(0);
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    return Scaffold(
      body: SafeArea(
        child: BookLight(
          widget.session,
          widget.book,
          Stack(
            fit: StackFit.expand,
            children: [
              Pending(view, content, retry: refresh),
              if (!d.couch)
                Positioned(
                  left: 16,
                  top: d.mobile ? 6 : 16,
                  child: circle(
                    context.words.commonBack,
                    Icons.arrow_back_ios_new,
                    () => Navigator.pop(context),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  Widget content(Details v) {
    final d = displayOf(context);
    final double inset = d.mobile
        ? 20
        : d.couch
        ? 90
        : 40;
    final session = widget.session;
    final series = booksIn(v.series, 'books');
    final id = v.series['id'];
    final showSeries = id == null
        ? null
        : () => showGroup(
            context,
            session,
            widget.open,
            GroupType.series,
            providerId(id),
          );
    final selected = d.couch && tab == 2 && v.enrichments.isEmpty ? 0 : tab;
    Widget column(Widget child) => Padding(
      padding: EdgeInsets.symmetric(horizontal: inset),
      child: Align(
        alignment: Alignment.centerLeft,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 760),
          child: child,
        ),
      ),
    );
    return SingleChildScrollView(
      controller: scroll,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          BookHeading(
            session,
            v,
            tab: selected,
            read: () => widget.read(v.book, null),
            listen: () => widget.listen(v.book),
            more: menu,
            showChapters: () => select(0),
          ),
          if ((selected == 0 || d.couch) && series.isNotEmpty) ...[
            gap(d.mobile ? 24 : 28),
            BookShelf(
              session,
              (
                title: context.words.libraryBookSeriesBooks(
                  series.length,
                  v.series['name'],
                  series.length,
                ),
                builtIn: null,
                books: series,
                reason: null,
              ),
              widget.open,
              seeAll: showSeries,
              seriesBook: v.book.id,
            ),
          ],
          gap(
            d.mobile
                ? 14
                : d.couch
                ? 22
                : 26,
          ),
          BookTabs(v, selected, select, inset),
          gap(
            d.mobile
                ? 12
                : d.couch
                ? 20
                : 16,
          ),
          if (selected == 0)
            BookChapters(
              v,
              d.mobile
                  ? inset
                  : d.couch
                  ? 96
                  : 64,
              (href) => widget.read(v.book, href),
            )
          else if (selected == 1)
            column(
              BookNotes(v, (note) {
                final anchor = note['href'] as String;
                final quote = note['quote'] as String?;
                widget.read(
                  v.book,
                  anchor,
                  session.api.isDisplay && quote != null
                      ? ReaderCitation(v.book.id, anchor, quote)
                      : null,
                );
              }),
            )
          else if (d.couch)
            BookGuide(v)
          else
            column(
              Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 28,
                children: [
                  if (v.canRead &&
                      v.book.loan == null &&
                      session.downloads != null)
                    KeepBook(
                      session.downloads!,
                      v.book,
                      key: ValueKey((v.book.id, menuRevision)),
                    ),
                  BookInformation(v, writer: author, series: showSeries),
                  if (!session.api.isDisplay &&
                      !session.offline &&
                      v.book.loan == null &&
                      session.reader.permissions['download'] != false)
                    OriginalFile(session.api, v.book),
                  if (v.enrichments.isNotEmpty) BookGuide(v),
                ],
              ),
            ),
          if (!session.offline)
            Padding(
              padding: EdgeInsets.all(inset),
              child: PluginSurface(
                PluginViews(session.api, PluginSlot.details, book: v.book.id),
              ),
            ),
          gap(d.couch ? 60 : 24),
        ],
      ),
    );
  }
}
