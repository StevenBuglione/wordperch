import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../kit.dart';
import '../front/authors_list.dart';
import '../front/group_page.dart';
import '../front/lettered_list.dart';
import '../front/parts.dart';
import '../front/portrait.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../shelves.dart';
import 'arrows.dart';
import 'beside.dart';
import 'find_field.dart';

class WideGroups extends StatefulWidget {
  const WideGroups(
    this.session,
    this.open,
    this.type, {
    required this.rows,
    required this.sorts,
    required this.back,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final GroupType type;
  final List<LetteredRow<CollectionRef>> rows;
  final Widget? sorts;
  final bool back;

  @override
  State<WideGroups> createState() => _WideGroupsState();
}

class _WideGroupsState extends State<WideGroups> {
  static final _last = Expando<Map<GroupType, String>>('Chosen beside');
  static const _first = 6;

  final scroll = ScrollController();
  String query = '';

  bool get authors => widget.type == GroupType.author;

  Map<GroupType, String> get _kept => _last[widget.session] ??= {};

  List<CollectionRef> get _begun => [
    for (final row in widget.rows)
      if (row.item.status == 'reading') row.item,
  ].take(_first).toList();

  CollectionRef get chosen {
    final id = _kept[widget.type];
    return widget.rows.where((row) => row.item.id == id).firstOrNull?.item ??
        _begun.firstOrNull ??
        widget.rows.first.item;
  }

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  void _choose(CollectionRef one) {
    if (one.id == chosen.id) return;
    setState(() => _kept[widget.type] = one.id);
  }

  void _enter(BuildContext context) {
    if (query.isEmpty) return;
    final first = _entries(context).whereType<CollectionRef>().firstOrNull;
    if (first != null) _choose(first);
  }

  bool _matches(CollectionRef one) {
    final sought = query.toLowerCase();
    return one.name.toLowerCase().contains(sought) ||
        (one.author?.toLowerCase().contains(sought) ?? false);
  }

  List<Object> _entries(BuildContext context) {
    if (query.isNotEmpty) {
      return [
        for (final row in widget.rows)
          if (_matches(row.item)) row.item,
      ];
    }
    final begun = _begun;
    final entries = <Object>[];
    if (_lettered && begun.isNotEmpty) {
      entries
        ..add(
          authors
              ? context.words.libraryYouAreReading
              : context.words.libraryInProgress,
        )
        ..addAll(begun);
      if (widget.rows.first.letter == null) {
        entries.add(
          authors
              ? context.words.libraryAuthors
              : context.words.libraryAllSeries,
        );
      }
    }
    String? at;
    for (final row in widget.rows) {
      if (_lettered && row.letter != null && row.letter != at) {
        entries.add(at = row.letter!);
      }
      entries.add(row.item);
    }
    return entries;
  }

  static List<Key> _keysOf(List<Object> entries) {
    final seen = <String>{};
    return [
      for (final entry in entries.reversed)
        switch (entry) {
          CollectionRef(:final id) => ValueKey((id, seen.add(id))),
          final label => ValueKey(label),
        },
    ].reversed.toList();
  }

  bool get _lettered => widget.rows.length >= LetteredList.enough;

  String _detail(BuildContext context, CollectionRef one) {
    if (authors) return WriterRow.standing(context, one);
    final count = one.count ?? one.covers.length;
    return one.read > 0
        ? context.words.libraryFinishedOf(one.read, count)
        : [?one.author, bookCount(context, count)].join(', ');
  }

  Widget _line(BuildContext context, CollectionRef one, String chosen) =>
      ListLine(
        one.name,
        detail: _detail(context, one),
        leading: RowPicture(widget.session, one),
        chosen: one.id == chosen,
        run: () => _choose(one),
      );

  Widget _list(BuildContext context, String chosen) {
    final words = context.words;
    final entries = _entries(context), keys = _keysOf(entries);
    return ReachTop(
      heading: ListName(
        authors ? words.libraryAuthors : words.librarySeries,
        back: widget.back,
      ),
      held: Padding(
        padding: const EdgeInsets.fromLTRB(UiEdge.page, 4, UiEdge.page, 6),
        child: Row(
          spacing: 8,
          children: [
            Expanded(
              child: FindField(
                authors ? words.wideFindAuthors : words.wideFindSeries,
                changed: (now) => setState(() => query = now),
                entered: () => _enter(context),
              ),
            ),
            ?widget.sorts,
          ],
        ),
      ),
      (context, status) => ArrowReach(
        CustomScrollView(
          controller: scroll,
          key: PageStorageKey(('wide list', widget.type)),
          clipBehavior: Clip.none,
          slivers: [
            SliverToBoxAdapter(child: SizedBox(height: status + 4)),
            SliverList.builder(
              itemCount: entries.length,
              findChildIndexCallback: (key) {
                final place = keys.indexOf(key);
                return place < 0 ? null : place;
              },
              itemBuilder: (context, i) => KeyedSubtree(
                key: keys[i],
                child: switch (entries[i]) {
                  final CollectionRef one => _line(context, one, chosen),
                  final Object label => ListTop('$label'),
                },
              ),
            ),
            if (entries.isEmpty)
              SliverToBoxAdapter(
                child: Padding(
                  padding: const EdgeInsets.all(UiEdge.page),
                  child: Semantics(
                    liveRegion: true,
                    child: text(
                      words.wideNothingMatches(query),
                      PhoneText.body.size,
                      color: quiet(context),
                    ),
                  ),
                ),
              ),
            SliverToBoxAdapter(
              child: SizedBox(height: PhoneChrome.clearanceOf(context) + 24),
            ),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final chosen = this.chosen.id;
    return ListBeside(
      list: Builder(builder: (context) => _list(context, chosen)),
      page: FrontGroup(widget.session, widget.open, widget.type, chosen),
    );
  }
}

class RowPicture extends StatelessWidget {
  const RowPicture(this.session, this.one, {super.key});
  final LibrarySession session;
  final CollectionRef one;

  static const _seat = Size(34, 48);

  @override
  Widget build(BuildContext context) {
    final cover = switch (one.covers.firstOrNull) {
      final book? => Center(
        child: SeatedCover(
          session,
          book,
          _seat.height,
          widest: _seat.width,
          marked: false,
        ),
      ),
      null => null,
    };
    return SizedBox.fromSize(
      size: _seat,
      child: switch (one.portrait) {
        final version? => ValueListenableBuilder(
          valueListenable: Portraits.of(
            session,
          ).watch(one.id, version, small: true),
          builder: (context, picture, _) => switch (picture.image) {
            final face? => ClipRRect(
              borderRadius: BorderRadius.circular(4),
              child: PortraitImage(face, const Alignment(0, -.5)),
            ),
            null =>
              picture.settled && cover != null
                  ? cover
                  : const SizedBox.shrink(),
          },
        ),
        null => cover,
      },
    );
  }
}
