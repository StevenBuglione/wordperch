import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../components.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../rereads.dart';
import '../shelves.dart';
import '../wide/parts.dart';
import 'author_page.dart';
import 'couch/author.dart';
import 'couch/look.dart';
import 'couch/series.dart';
import 'group_parts.dart';
import 'parts.dart';
import 'pushed_page.dart';
import 'series_page.dart';

class FrontGroup extends StatefulWidget {
  const FrontGroup(this.session, this.open, this.type, this.id, {super.key});
  final LibrarySession session;
  final BookAction open;
  final GroupType type;
  final String id;

  @override
  State<FrontGroup> createState() => _FrontGroupState();
}

class _FrontGroupState extends State<FrontGroup> with Rereads<FrontGroup> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => unawaited(_load());

  CollectionDetail? group;
  Object? problem;
  int request = 0;
  String? language;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final now = Localizations.localeOf(context).languageCode;
    if (now == language) return;
    language = now;
    unawaited(_load());
  }

  @override
  void didUpdateWidget(FrontGroup old) {
    super.didUpdateWidget(old);
    if (old.type != widget.type || old.id != widget.id) unawaited(_load());
  }

  Future<void> _load() async {
    final current = ++request;
    try {
      final found = await widget.session.browse.group(
        widget.type,
        widget.id,
        language: language,
      );
      if (!mounted || current != request) return;
      setState(() {
        group = found;
        problem = null;
      });
    } on Object catch (error) {
      if (!mounted || current != request) return;
      setState(() => problem = error);
    }
  }

  @override
  Widget build(BuildContext context) =>
      displayOf(context).couch ? _couch(context) : _phone(context);

  Widget _couch(BuildContext context) => switch (group) {
    final found? when widget.type == GroupType.series => CouchSeries(
      widget.session,
      found,
      widget.open,
    ),
    final found? => CouchAuthor(widget.session, found, widget.open),
    null => CouchPage(widget.session, null, switch (problem) {
      final error? => Notice(humanError(error), retry: _load),
      null => const CouchWaiting(),
    }),
  };

  Widget _phone(BuildContext context) => PushedPage(switch (group) {
    final found? when widget.type == GroupType.series => SeriesFace(
      widget.session,
      found,
      widget.open,
      key: ValueKey(found.id),
    ),
    final found? => AuthorFace(
      widget.session,
      found,
      widget.open,
      key: ValueKey(found.id),
    ),
    null => ReachTop(
      heading: const GroupTop(''),
      (context, status) => Padding(
        padding: EdgeInsets.only(top: status + 12),
        child: switch (problem) {
          final error? => Notice(humanError(error), retry: _load),
          null => const SingleChildScrollView(
            physics: NeverScrollableScrollPhysics(),
            child: WideRow(FrontWaiting([84, 204, 232])),
          ),
        },
      ),
    ),
  });
}
