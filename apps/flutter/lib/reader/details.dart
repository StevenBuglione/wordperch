import 'i18n/language.dart';
import 'plugins/views.dart';
import 'original_file.dart';
import 'loan_actions.dart';
import 'finished_book.dart';
import 'device_style.dart';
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
  const BookDetails(this.session, this.book, this.open, this.read, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final void Function(CatalogBook, String?) read;
  @override
  State<BookDetails> createState() => _BookDetails();
}

class _BookDetails extends State<BookDetails> {
  int menuRevision = 0;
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

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    return Scaffold(
      body: SafeArea(
        child: BookLight(
          widget.session,
          widget.book,
          Column(
            children: [
              Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 16,
                  vertical: 7,
                ),
                child: between([
                  circle(
                    context.words.commonBack,
                    Icons.arrow_back_ios_new,
                    () => Navigator.pop(context),
                  ),
                  circle(
                    context.words.clientBookActions,
                    Icons.more_horiz,
                    () async {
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
                        Navigator.pop(this.context);
                        widget.session.refresh();
                      } else if (tv == BookMenuResult.finish) {
                        await finishBook(
                          this.context,
                          widget.session,
                          widget.book,
                        );
                      } else if (tv is RemoteNow) {
                        showRemote(
                          this.context,
                          widget.session,
                          tv.id,
                          tv.name,
                        );
                      }
                    },
                  ),
                ]),
              ),
              Expanded(
                child: Pending(view, (v) {
                  final facts = [
                    v.about['year'],
                    v.about['language'],
                    if (v.about['pages'] != null) '${v.about['pages']} pages',
                    if (v.book.chapters != null)
                      v.book.chapters == 1
                          ? '1 chapter'
                          : '${v.book.chapters} chapters',
                    v.book.library,
                  ].whereType<Object>().join('   ·   ');
                  final series = booksIn(v.series, 'books');
                  final writers = (v.about['writers'] as List? ?? [])
                      .cast<String>();
                  final people = writers.isNotEmpty
                      ? writers
                      : [if (v.book.author case final String writer) writer];
                  return ListView(
                    children: [
                      BookHero(
                        widget.session,
                        v.book,
                        null,
                        v.canRead ? () => widget.read(v.book, null) : null,
                      ),
                      Center(
                        child: ConstrainedBox(
                          constraints: BoxConstraints(
                            maxWidth: d.couch ? 1170 : 810,
                          ),
                          child: Padding(
                            padding: EdgeInsets.symmetric(
                              horizontal: d.mobile ? 20 : 38,
                            ),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: [
                                text(
                                  facts,
                                  d.couch ? 24 : 16,
                                  color: muted,
                                  align: TextAlign.center,
                                ),
                                if (people.isNotEmpty ||
                                    v.series['id'] != null) ...[
                                  gap(16),
                                  Wrap(
                                    alignment: WrapAlignment.center,
                                    spacing: 8,
                                    runSpacing: 8,
                                    children: [
                                      for (final writer in people.where(
                                        (v) => v.trim().isNotEmpty,
                                      ))
                                        action(
                                          writer,
                                          Icons.person_outline,
                                          () => author(writer),
                                          tv: d.couch,
                                        ),
                                      if (v.series['id'] != null)
                                        action(
                                          v.series['name'] as String,
                                          Icons.collections_bookmark_outlined,
                                          () => showGroup(
                                            context,
                                            widget.session,
                                            widget.open,
                                            GroupType.series,
                                            providerId(v.series['id']),
                                          ),
                                          tv: d.couch,
                                        ),
                                    ],
                                  ),
                                ],
                                if (v.about['summary']
                                    case final String summary) ...[
                                  gap(22),
                                  text(
                                    summary,
                                    d.couch ? 27 : 20,
                                    book: true,
                                    height: 1.45,
                                  ),
                                ],
                                if (v.book.loan case final loan?)
                                  LoanLine(loan),
                                if (v.canRead &&
                                    v.book.loan == null &&
                                    widget.session.downloads != null)
                                  KeepBook(
                                    widget.session.downloads!,
                                    v.book,
                                    key: ValueKey((v.book.id, menuRevision)),
                                  ),
                                if (!d.couch &&
                                    !widget.session.api.isDisplay &&
                                    !widget.session.offline &&
                                    v.book.loan == null &&
                                    widget
                                            .session
                                            .reader
                                            .permissions['download'] !=
                                        false)
                                  OriginalFile(widget.session.api, v.book),
                                if (v.sections.isNotEmpty) ...[
                                  gap(18),
                                  ExpansionTile(
                                    title: text(
                                      context.words.libraryBookChapters,
                                      d.couch ? 26 : 20,
                                      bold: true,
                                    ),
                                    tilePadding: EdgeInsets.zero,
                                    children: [
                                      for (final section in v.sections)
                                        ListTile(
                                          title: Text(
                                            section['chapter'] == null
                                                ? 'Section ${(section['index'] as int) + 1}'
                                                : 'Chapter ${section['chapter']}',
                                          ),
                                          subtitle: switch (StyleScope.pace(
                                            context,
                                          ).section(section)) {
                                            final int n => Text('$n min'),
                                            null => null,
                                          },
                                          trailing: Icon(
                                            section['completed'] == true
                                                ? Icons.check
                                                : Icons.chevron_right,
                                          ),
                                          onTap: v.canRead
                                              ? () => widget.read(
                                                  v.book,
                                                  section['href'] as String,
                                                )
                                              : null,
                                        ),
                                    ],
                                  ),
                                ],
                                for (final info in v.enrichments)
                                  ExpansionTile(
                                    tilePadding: EdgeInsets.zero,
                                    title: Text(info['title'] as String),
                                    children: [
                                      ListTile(
                                        title: Text(
                                          info['valueText'] as String,
                                        ),
                                        subtitle: Text(info['quote'] as String),
                                      ),
                                    ],
                                  ),
                                if (v.notes.isNotEmpty)
                                  ExpansionTile(
                                    tilePadding: EdgeInsets.zero,
                                    title: Text(
                                      context.words.libraryFinishedYourNotes,
                                    ),
                                    children: [
                                      for (final note in v.notes)
                                        ListTile(
                                          title: Text(note['body'] as String),
                                          subtitle: Text(
                                            note['chapter'] as String,
                                          ),
                                        ),
                                    ],
                                  ),
                                if (!widget.session.offline)
                                  PluginSurface(
                                    PluginViews(
                                      widget.session.api,
                                      PluginSlot.details,
                                      book: v.book.id,
                                    ),
                                  ),
                                gap(25),
                              ],
                            ),
                          ),
                        ),
                      ),
                      if (series.isNotEmpty)
                        BookShelf(widget.session, (
                          builtIn: null,
                          title: v.series['name'] as String,
                          books: series,
                          reason: null,
                        ), widget.open),
                    ],
                  );
                }, retry: refresh),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
