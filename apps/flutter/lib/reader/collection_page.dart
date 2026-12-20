import 'package:flutter/cupertino.dart' show CupertinoPageRoute;
import 'package:flutter/material.dart';

import '../data/browse.dart';
import '../data/catalog.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'components.dart';
import 'cover_grid.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'phone_collection.dart';
import 'shelves.dart';

Future<void> showGroup(
  BuildContext context,
  LibrarySession session,
  BookAction open,
  GroupType type,
  String id,
) {
  final page = CollectionPage(session, open, type, id);
  final location = ReaderLocation([
    'shelf',
    type.name,
    id,
  ], type == GroupType.author ? 'Author' : 'Series');
  final d = displayOf(context);
  if (!d.mobile || d.short) {
    return showPage<void>(context, page, location: location);
  }
  final settings = RouteSettings(arguments: location);
  final route = MediaQuery.disableAnimationsOf(context)
      ? PageRouteBuilder<void>(
          settings: settings,
          transitionDuration: Duration.zero,
          reverseTransitionDuration: Duration.zero,
          pageBuilder: (_, _, _) => page,
        )
      : CupertinoPageRoute<void>(
          settings: settings,
          allowSnapshotting: false,
          builder: (_) => page,
        );
  return Navigator.of(context).push<void>(route);
}

class CollectionPage extends StatefulWidget {
  const CollectionPage(
    this.session,
    this.open,
    this.type,
    this.id, {
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final GroupType type;
  final String id;
  @override
  State<CollectionPage> createState() => _CollectionPage();
}

class _CollectionPage extends State<CollectionPage> {
  late Future<CollectionDetail> request;
  bool get series => widget.type == GroupType.series;
  final filter = TextEditingController();
  @override
  void initState() {
    super.initState();
    request = fetch();
    widget.session.addListener(refresh);
  }

  Future<CollectionDetail> fetch() =>
      widget.session.browse.group(widget.type, widget.id);
  void refresh() => setState(() {
    request = fetch();
  });
  @override
  void dispose() {
    widget.session.removeListener(refresh);
    filter.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final title = series
        ? context.words.appTabSeries
        : context.words.librarySortAuthor;
    final phone = d.mobile && !d.short;
    final page = Pending(request, (group) {
      final q = filter.text.toLowerCase().trim();
      final all = group.books;
      final visible = q.isEmpty
          ? all
          : all
                .where(
                  (b) =>
                      b.title.toLowerCase().contains(q) ||
                      b.series?.toLowerCase().contains(q) == true,
                )
                .toList();
      final next = group.next;
      final ongoing = {
        for (final book in all)
          if (book.status == 'reading') book.id: book,
      };
      final reading = phone
          ? widget.session.readingOrder
                    .map((id) => ongoing[id])
                    .nonNulls
                    .firstOrNull ??
                ongoing.values.firstOrNull
          : ongoing.values.firstOrNull;
      void visit(GroupType type, String id) =>
          showGroup(context, widget.session, widget.open, type, id);
      final focus = next ?? reading ?? all.firstOrNull;
      final seriesIds = <String, String>{
        for (final b in all)
          if (b.seriesId != null && b.series != null) b.seriesId!: b.series!,
      };
      final list = CustomScrollView(
        key: PageStorageKey((widget.type, widget.id)),
        keyboardDismissBehavior: phone
            ? ScrollViewKeyboardDismissBehavior.onDrag
            : ScrollViewKeyboardDismissBehavior.manual,
        slivers: [
          if (phone)
            SliverToBoxAdapter(
              child: PhoneCollectionHeading(
                widget.session,
                group,
                next ?? reading,
                widget.open,
                (id) => visit(GroupType.author, id),
              ),
            )
          else
            SliverToBoxAdapter(
              child: Center(
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 880),
                  child: Padding(
                    padding: EdgeInsets.fromLTRB(d.inset, 16, d.inset, 18),
                    child: Column(
                      children: [
                        if (focus != null) ...[
                          Press(
                            'Details for ${focus.title}',
                            () => widget.open(focus),
                            BookCover(
                              widget.session,
                              focus,
                              d.couch
                                  ? 310
                                  : d.short
                                  ? 140
                                  : 214,
                            ),
                            radius: 12,
                          ),
                          gap(24),
                        ],
                        text(
                          group.name,
                          d.couch
                              ? 52
                              : d.mobile
                              ? 28
                              : 44,
                          book: !d.mobile,
                          weight: d.mobile ? FontWeight.w700 : null,
                          tracking: d.mobile ? -.85 : 0,
                          align: TextAlign.center,
                        ),
                        if (group.author case final String writer)
                          TextButton(
                            onPressed: group.authorId == null
                                ? null
                                : () => showGroup(
                                    context,
                                    widget.session,
                                    widget.open,
                                    GroupType.author,
                                    group.authorId!,
                                  ),
                            child: d.mobile
                                ? text(writer, 17, tracking: -.4, lines: 1)
                                : Text(writer),
                          ),
                        gap(8),
                        text(
                          '${group.read} of ${all.length + group.missing.length} read',
                          d.couch ? 24 : 17,
                          color: Tones.of(context).coverCaption,
                        ),
                        if (next != null || reading != null) ...[
                          gap(16),
                          action(
                            (next ?? reading)!.status == 'reading'
                                ? context.words.libraryContinueReading
                                : context.words.clientReadNext,
                            Icons.menu_book,
                            () => widget.open((next ?? reading)!),
                            primary: true,
                            tv: d.couch,
                            first: d.couch,
                          ),
                          gap(12),
                          text(
                            (next ?? reading)!.title,
                            18,
                            lines: 2,
                            align: TextAlign.center,
                          ),
                        ],
                        if (group.missing.isNotEmpty) ...[
                          gap(12),
                          text(
                            'Missing from your library · ${group.missing.join(', ')}',
                            16,
                            align: TextAlign.center,
                            color: muted,
                          ),
                        ],
                        if (group.summary case final String about
                            when about.isNotEmpty) ...[
                          gap(18),
                          text(about, 19, book: true, height: 1.45),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
            ),
          if (!phone && !series && seriesIds.isNotEmpty)
            SliverToBoxAdapter(
              child: Padding(
                padding: const EdgeInsets.only(bottom: 14),
                child: SizedBox(
                  height: 56,
                  child: ListView.separated(
                    scrollDirection: Axis.horizontal,
                    padding: EdgeInsets.symmetric(horizontal: d.inset),
                    itemCount: seriesIds.length,
                    separatorBuilder: (_, _) => gap(10),
                    itemBuilder: (c, i) {
                      final entry = seriesIds.entries.elementAt(i);
                      return Center(
                        child: action(
                          entry.value,
                          Icons.collections_bookmark_outlined,
                          () => showGroup(
                            context,
                            widget.session,
                            widget.open,
                            GroupType.series,
                            entry.key,
                          ),
                        ),
                      );
                    },
                  ),
                ),
              ),
            ),
          if (all.length > 12)
            SliverToBoxAdapter(
              child: Padding(
                padding: EdgeInsets.fromLTRB(d.inset, 0, d.inset, 20),
                child: TextField(
                  controller: filter,
                  onChanged: (_) => setState(() {}),
                  decoration: InputDecoration(
                    prefixIcon: const WpGlyph(Icons.search),
                    hintText: context.words.clientFindATitle,
                    filled: phone ? true : null,
                    fillColor: phone ? Tones.of(context).raised : null,
                    border: phone
                        ? const OutlineInputBorder(
                            borderSide: BorderSide.none,
                            borderRadius: BorderRadius.all(Radius.circular(36)),
                          )
                        : null,
                    suffixIcon: phone && q.isNotEmpty
                        ? circle(
                            context.words.notesClearSearch,
                            Icons.cancel,
                            () => setState(filter.clear),
                            flat: true,
                          )
                        : null,
                  ),
                ),
              ),
            ),
          if (visible.isEmpty)
            SliverToBoxAdapter(child: Notice(context.words.clientNoTitlesFound))
          else if (series)
            SliverPadding(
              padding: EdgeInsets.symmetric(horizontal: d.inset),
              sliver: SliverList.builder(
                itemCount: visible.length,
                itemBuilder: (c, i) => _Volume(
                  widget.session,
                  visible[i],
                  widget.open,
                  visible[i] == next,
                ),
              ),
            )
          else if (phone && seriesIds.isNotEmpty)
            AuthorShelves(
              widget.session,
              visible,
              widget.open,
              (id) => visit(GroupType.series, id),
            )
          else
            CoverGrid(widget.session, visible, widget.open),
          const SliverToBoxAdapter(child: SizedBox(height: 40)),
        ],
      );
      return BookLight(
        widget.session,
        focus,
        d.mobile ? SafeArea(child: list) : list,
        dim: d.mobile ? .08 : .32,
      );
    }, retry: refresh);
    if (!d.mobile) return Subpage(title, page);
    return Scaffold(
      extendBodyBehindAppBar: true,
      appBar: AppBar(
        leadingWidth: 76,
        leading: Navigator.canPop(context)
            ? Center(
                child: circle(
                  context.words.commonBack,
                  Icons.arrow_back_ios_new,
                  () => Navigator.maybePop(context),
                ),
              )
            : null,
        centerTitle: true,
        scrolledUnderElevation: 0,
        backgroundColor: WidgetStateColor.resolveWith(
          (states) => phone && states.contains(WidgetState.scrolledUnder)
              ? Tones.of(context).canvas
              : Colors.transparent,
        ),
        title: text(title, 17, bold: true, tracking: -.25, lines: 1),
      ),
      body: page,
    );
  }
}

class _Volume extends StatelessWidget {
  const _Volume(this.session, this.book, this.open, this.next);
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final bool next;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final number = book.number?.toString().replaceFirst(RegExp(r'\.0$'), '');
    final label = [
      if (number != null) 'Vol. $number',
      if (book.status == 'finished')
        'Finished'
      else if (book.status == 'reading')
        '${book.percent}% read'
      else if (next)
        'Up next',
    ].join('  ·  ');
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Press(
        '${book.title} $label',
        () => open(book),
        Padding(
          padding: const EdgeInsets.all(10),
          child: Row(
            children: [
              BookCover(session, book, d.couch ? 126 : 94),
              gap(18),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(book.title, d.couch ? 27 : 19, bold: true, lines: 3),
                    if (label.isNotEmpty) ...[
                      gap(5),
                      text(
                        label,
                        d.couch ? 22 : 16,
                        color: next ? gold : muted,
                      ),
                    ],
                  ],
                ),
              ),
              const WpGlyph(Icons.chevron_right, color: muted),
            ],
          ),
        ),
        radius: 16,
      ),
    );
  }
}
