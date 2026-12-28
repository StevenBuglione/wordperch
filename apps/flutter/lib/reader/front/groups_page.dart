import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../domain/filing.dart';
import '../../domain/person_name.dart';
import '../../kit.dart';
import '../../ui/eased_text.dart';
import '../collection_page.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../rereads.dart';
import '../shelves.dart';
import '../wide/beside.dart';
import '../wide/groups.dart';
import '../wide/parts.dart';
import 'authors_list.dart';
import 'group_parts.dart';
import 'lettered_list.dart';
import 'parts.dart';
import 'pushed_page.dart';
import 'series_rows.dart';

enum GroupSort { filed, second, most }

List<LetteredRow<CollectionRef>> fileGroups(
  List<CollectionRef> groups,
  GroupSort sort,
) {
  if (sort == GroupSort.most) {
    final all = [...groups.indexed]
      ..sort((a, b) {
        final most = (b.$2.count ?? 0).compareTo(a.$2.count ?? 0);
        return most == 0 ? a.$1.compareTo(b.$1) : most;
      });
    return [for (final (_, group) in all) LetteredRow(null, group)];
  }
  if (sort == GroupSort.filed &&
      groups.every((group) => group.letter != null)) {
    return [for (final group in groups) LetteredRow(group.letter, group)];
  }
  String filed(CollectionRef group) => switch ((sort, group.type)) {
    (GroupSort.second, GroupType.author) => PersonName.of(
      group.name,
    ).shown.toLowerCase(),
    (GroupSort.second, GroupType.series) => PersonName.of(
      group.author ?? '',
    ).filed.toLowerCase(),
    (_, GroupType.author) => PersonName.of(
      group.name,
      sort: group.sortName,
    ).filed.toLowerCase(),
    (_, GroupType.series) => filedTitle(group.name),
  };
  final all =
      [
        for (final (i, group) in groups.indexed)
          if (filed(group) case final name) (letterOf(name), name, i, group),
      ]..sort((a, b) {
        final letter = lettersInOrder(a.$1, b.$1);
        if (letter != 0) return letter;
        final name = a.$2.compareTo(b.$2);
        return name == 0 ? a.$3.compareTo(b.$3) : name;
      });
  return [for (final (letter, _, _, group) in all) LetteredRow(letter, group)];
}

class FrontGroups extends StatefulWidget {
  const FrontGroups(
    this.session,
    this.open,
    this.type, {
    this.tab = false,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final GroupType type;
  final bool tab;

  @override
  State<FrontGroups> createState() => _FrontGroupsState();
}

class _FrontGroupsState extends State<FrontGroups> with Rereads<FrontGroups> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => unawaited(_load());

  static const _readingMost = 12, _openMost = 6, _manyMost = 6;
  List<CollectionRef>? groups;
  List<LetteredRow<CollectionRef>> rows = const [];
  GroupSort sort = GroupSort.filed;
  Object? problem;
  int request = 0;

  bool get authors => widget.type == GroupType.author;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<void> _load() async {
    final current = ++request;
    try {
      final found = await widget.session.browse.index(widget.type, covers: 3);
      if (!mounted || current != request) return;
      setState(() {
        groups = found;
        rows = fileGroups(found, sort);
        problem = null;
      });
    } on Object catch (error) {
      if (!mounted || current != request) return;
      setState(() => problem = error);
    }
  }

  void _arrange(GroupSort choice) {
    if (choice == sort) return;
    setState(() {
      sort = choice;
      rows = fileGroups(groups ?? const [], choice);
    });
  }

  void _open(CollectionRef one) => unawaited(
    showGroup(context, widget.session, widget.open, one.type, one.id),
  );

  List<Widget> _authorsFirst(List<CollectionRef> all) {
    final words = context.words;
    final reading = all
        .where((one) => one.status == 'reading' && one.covers.isNotEmpty)
        .take(_readingMost)
        .toList();
    final most = [
      for (final one in all)
        if ((one.count ?? 0) > 1 && !reading.contains(one)) one,
    ]..sort((a, b) => b.count!.compareTo(a.count!));
    final paired = most.take(_manyMost).toList();
    if (paired.length.isOdd) paired.removeLast();
    return [
      if (reading.isNotEmpty) ...[
        FrontHeading(words.libraryYouAreReading),
        ReadingAuthors(widget.session, reading, _open),
      ],
      if (paired.isNotEmpty) ...[
        if (reading.isNotEmpty) gap(38),
        FrontHeading(words.libraryMostOnYourShelf),
        MostAuthors(widget.session, paired, _open),
      ],
      gap(22),
    ];
  }

  List<Widget> _seriesFirst(List<CollectionRef> all) {
    final begun = _begun(all);
    return [
      if (begun.isNotEmpty) ...[
        FrontHeading(context.words.libraryInProgress),
        if (displayOf(context).abreast)
          WideTiles([
            for (final one in begun)
              OpenSeries(widget.session, one, () => _open(one), edge: 0),
          ])
        else
          for (final one in begun) ...[
            OpenSeries(widget.session, one, () => _open(one)),
            gap(12),
          ],
      ],
      if (_listed && begun.isNotEmpty && displayOf(context).abreast) ...[
        gap(38),
        FrontHeading(context.words.libraryAllSeries),
      ] else
        gap(14),
    ];
  }

  List<CollectionRef> _begun(List<CollectionRef> all) {
    bool open(CollectionRef one) =>
        one.status == 'reading' ||
        one.read > 0 && one.read < (one.count ?? one.read);
    return [
      ...all.where((one) => one.status == 'reading'),
      ...all.where((one) => one.status != 'reading' && open(one)),
    ].take(_openMost).toList();
  }

  bool get _listed {
    final all = groups;
    if (authors || all == null) return true;
    return _begun(all).length < all.length;
  }

  Widget? _sorts() {
    if ((groups?.length ?? 0) < 2) return null;
    final words = context.words;
    return SortMenu(
      {
        GroupSort.filed: authors
            ? words.librarySortLastName
            : words.librarySortName,
        GroupSort.second: authors
            ? words.librarySortFirstName
            : words.librarySortAuthor,
        GroupSort.most: words.librarySortMostBooks,
      },
      sort,
      _arrange,
    );
  }

  List<Widget> _lead(String? title) {
    final words = context.words;
    final all = groups;
    return [
      ListTitle(
        title,
        all == null || all.isEmpty
            ? null
            : words.libraryOnYourShelf(grouped(context, all.length)),
      ),
      if (all == null && problem != null)
        Notice(humanError(problem!), retry: _load)
      else if (all == null)
        const FrontWaiting([232, 62, 62, 62])
      else if (all.isEmpty)
        Notice(
          authors ? words.libraryAuthorsNoneNote : words.librarySeriesNoneNote,
        )
      else if (authors)
        ..._authorsFirst(all)
      else
        ..._seriesFirst(all),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final title = authors ? words.libraryAuthors : words.librarySeries;
    final onTop = widget.tab && displayOf(context).abreast;
    if (groups case final all?
        when all.length > 1 && ListBeside.fits(context)) {
      final beside = WideGroups(
        widget.session,
        widget.open,
        widget.type,
        rows: rows,
        sorts: _sorts(),
        back: !widget.tab,
      );
      return widget.tab ? EasedText(beside) : PushedPage(beside);
    }
    final list = Builder(
      builder: (context) => LetteredList<CollectionRef>(
        heading: onTop
            ? WideTitle(title, tools: [?_sorts()])
            : GroupTop(title, back: !widget.tab, trailing: _sorts()),
        lead: _lead(onTop ? null : title),
        rows: _listed ? rows : const [],
        id: (group) => (group.type, group.id),
        row: (group, {required last}) => authors
            ? WriterRow(widget.session, group, () => _open(group), last: last)
            : SeriesRow(widget.session, group, () => _open(group), last: last),
        extent: (ruler, group, width) => authors
            ? WriterRow.extent(
                ruler,
                group,
                width: width,
                standing: WriterRow.standing(context, group),
              )
            : SeriesRow.extent(
                ruler,
                group,
                width: width,
                count: bookCount(context, group.count ?? 0),
              ),
      ),
    );
    return widget.tab ? EasedText(list) : PushedPage(list);
  }
}
