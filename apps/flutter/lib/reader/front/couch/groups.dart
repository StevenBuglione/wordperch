import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/grid.dart';
import '../../collection_page.dart' show showGroup;
import '../../components.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../groups_page.dart' show GroupSort, fileGroups;
import '../library_shelf.dart';
import '../parts.dart';
import 'feed_grid.dart';
import 'group_cells.dart';
import 'look.dart';
import 'shelf_page.dart';

class CouchGroups extends StatefulWidget {
  const CouchGroups(this.session, this.open, this.type, {super.key});
  final LibrarySession session;
  final BookAction open;
  final GroupType type;

  @override
  State<CouchGroups> createState() => _CouchGroupsState();
}

class _CouchGroupsState extends State<CouchGroups> {
  List<CollectionRef>? _groups;
  List<CollectionRef> _rows = const [];
  GroupSort _sort = GroupSort.filed;
  Object? _problem;
  int _request = 0;

  bool get _authors => widget.type == GroupType.author;

  @override
  void initState() {
    super.initState();
    widget.session.addListener(_load);
    unawaited(_load());
  }

  @override
  void dispose() {
    widget.session.removeListener(_load);
    super.dispose();
  }

  Future<void> _load() async {
    final now = ++_request;
    try {
      final found = await widget.session.browse.index(widget.type, covers: 3);
      if (!mounted || now != _request) return;
      setState(() {
        _groups = found;
        _problem = null;
        _file();
      });
    } on Object catch (error) {
      if (mounted && now == _request) setState(() => _problem = error);
    }
  }

  void _file() =>
      _rows = [for (final row in fileGroups(_groups!, _sort)) row.item];

  void _open(CollectionRef one) => unawaited(
    showGroup(context, widget.session, widget.open, one.type, one.id),
  );

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final all = _groups;
    return CouchPage(
      widget.session,
      null,
      Builder(
        builder: (context) => CouchScroll([
          CouchTop.sliver(
            context,
            _authors ? words.libraryAuthors : words.librarySeries,
            note: all == null || all.isEmpty
                ? null
                : words.libraryOnYourShelf(grouped(context, all.length)),
            trailing: (all?.length ?? 0) < 2
                ? null
                : CouchSort<GroupSort>(
                    groupSorts(context, widget.type),
                    _sort,
                    (choice) => setState(() {
                      _sort = choice;
                      _file();
                    }),
                  ),
          ),
          if (all == null)
            SliverToBoxAdapter(
              child: _problem == null
                  ? const SizedBox(height: 420, child: CouchWaiting())
                  : Notice(humanError(_problem!), retry: _load),
            )
          else if (all.isEmpty)
            SliverToBoxAdapter(
              child: CouchNote(
                _authors
                    ? words.libraryAuthorsNoneNote
                    : words.librarySeriesNoneNote,
              ),
            )
          else
            GroupShelf(
              widget.session,
              _rows,
              _open,
              memory: (widget.type, _sort),
              first: true,
            ),
        ]),
      ),
    );
  }
}

Map<GroupSort, String> groupSorts(BuildContext context, GroupType type) {
  final words = context.words;
  final authors = type == GroupType.author;
  return {
    GroupSort.filed: authors
        ? words.librarySortLastName
        : words.librarySortName,
    GroupSort.second: authors
        ? words.librarySortFirstName
        : words.librarySortAuthor,
    GroupSort.most: words.librarySortMostBooks,
  };
}
