import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/catalog.dart';
import '../../../data/discovery.dart';
import '../../../kit.dart';
import '../../../ui/couch/panel.dart';
import '../../components.dart';
import '../../couch/rows.dart';
import '../../guest/hand_panel.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';

Future<Null> showAddTo(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
) async {
  final phone = bookOnPhone(session.tv?.guest, HandKind.list, book);
  final over = await showCouchPanel<bool>(
    context,
    dismiss: context.words.commonClose,
    builder: (_) => AddTo(session, book.id, phone: phone != null),
  );
  if (over == true && context.mounted) await phone?.call(context);
}

typedef _Holder = ({String id, String name, bool holds});

class AddTo extends StatefulWidget {
  const AddTo(this.session, this.book, {this.phone = false, super.key});
  final LibrarySession session;
  final String book;
  final bool phone;

  @override
  State<AddTo> createState() => _AddToState();
}

class _AddToState extends State<AddTo> {
  late Future<bool> _asked = _load();
  List<_Holder> _own = const [];
  final _busy = <String>{};
  Retold? _troubleSaid;
  String? get _trouble => _troubleSaid?.call(shownWords);

  bool _older(Object error) =>
      error is ApiFailure &&
      const {404, 405}.contains(error.status) &&
      !const {'shelf_not_found', 'book_not_found'}.contains(error.code);

  void _overToPhone() => Navigator.pop(context, true);

  Future<bool> _load() async {
    final Json data;
    try {
      data = await widget.session.shelves.shelves(book: widget.book);
    } on ApiFailure catch (error) {
      if (!mounted || !widget.phone || !_older(error)) rethrow;
      _overToPhone();
      return false;
    }
    _own = [
      for (final one in items(data, 'mine'))
        if (one['kind'] == 'collection')
          (
            id: one['id'] as String,
            name: one['name'] as String,
            holds: one['holds'] == true,
          ),
    ];
    return true;
  }

  void _mark(String id, {required bool holds}) => _own = [
    for (final one in _own)
      one.id == id ? (id: id, name: one.name, holds: holds) : one,
  ];

  Future<void> _turn(_Holder one) async {
    if (!_busy.add(one.id)) return;
    final session = widget.session;
    setState(() {
      _troubleSaid = null;
      _mark(one.id, holds: !one.holds);
    });
    try {
      await session.shelves.change(one.id, widget.book, remove: one.holds);
      session.refresh();
    } on Object catch (error) {
      if (mounted) {
        final older = _older(error);
        setState(() {
          _mark(one.id, holds: one.holds);
          _troubleSaid = (w) => older ? w.tvHandTitle : humanError(error);
        });
        if (older && widget.phone) _overToPhone();
      }
    } finally {
      _busy.remove(one.id);
    }
  }

  @override
  Widget build(BuildContext context) => Pending(
    _asked,
    (_) => _page(context),
    retry: () => setState(() => _asked = _load()),
  );

  Widget _page(BuildContext context) {
    final words = context.words;
    if (_own.isEmpty) {
      return CouchPages(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 24,
          children: [
            _title(words.libraryMenuAddToCollection),
            text(
              words.couchNoCollections,
              CouchText.body,
              color: Tones.of(context).secondary,
              height: 1.4,
            ),
            ?_lists(first: true),
          ],
        ),
      );
    }
    return FocusTraversalGroup(
      policy: ReadingOrderTraversalPolicy(),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(56, 52, 56, 24),
            child: _title(words.libraryMenuAddToCollection),
          ),
          if (_trouble case final said?)
            Padding(
              padding: const EdgeInsets.fromLTRB(56, 0, 56, 24),
              child: Semantics(
                liveRegion: true,
                child: text(
                  said,
                  CouchText.body,
                  color: Tones.of(context).secondary,
                  lines: 3,
                ),
              ),
            ),
          Flexible(
            child: ListView(
              shrinkWrap: true,
              padding: const EdgeInsets.fromLTRB(30, 0, 30, 48),
              children: [
                for (final (i, one) in _own.indexed)
                  CouchRow(
                    one.name,
                    () => unawaited(_turn(one)),
                    chosen: one.holds,
                    first: i == 0,
                    key: ValueKey(one.id),
                  ),
                if (_lists() case final row?) ...[gap(28), row],
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget? _lists({bool first = false}) => widget.phone
      ? CouchRow(
          context.words.libraryMenuAddToList,
          _overToPhone,
          detail: context.words.tvHandTitle,
          icon: Icons.smartphone,
          first: first,
        )
      : null;

  Widget _title(String words) => Semantics(
    header: true,
    child: text(words, 46, weight: FontWeight.w700, tracking: -1.2, lines: 2),
  );
}
