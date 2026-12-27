import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../data/offline/platform_store.dart';
import '../../../data/offline/storage.dart';
import '../../../data/recent_searches.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/keypad.dart';
import '../../../ui/couch/resume_key.dart';
import '../../collection_page.dart' show showGroup;
import '../../components.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../notebook_index.dart';
import '../../rereads.dart';
import '../../search/results_model.dart';
import '../../search/search_route.dart';
import '../../shelves.dart';
import '../../tv_typing.dart';
import '../../watch/open.dart';
import 'search_field.dart';
import 'search_found.dart';
import 'search_start.dart';
import 'unreached.dart';

typedef VisitPassage =
    void Function(CatalogBook book, String href, String? quote);

class CouchSearch extends StatefulWidget {
  const CouchSearch(
    this.session,
    this.route, {
    required this.open,
    required this.visit,
    required this.person,
    required this.ask,
    required this.change,
    super.key,
  });
  final LibrarySession session;
  final SearchRoute route;
  final BookAction open;
  final VisitPassage visit;
  final void Function(CatalogBook book, String name) person;
  final ValueChanged<String> ask, change;

  @override
  State<CouchSearch> createState() => _CouchSearchState();
}

class _CouchSearchState extends State<CouchSearch> with Rereads<CouchSearch> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => _refresh();

  static const _rests = Duration(milliseconds: 150);
  static const _left = 518.0, _right = 20.0;

  late final _input = TextEditingController(text: widget.route.query);
  late final _model = ResultsModel(
    session.browse,
    NotebookIndex(session.notebook),
    session.reader.canAsk,
    RecentSearches(
      platformStore(),
      ownerKey(session.api.server, session.reader.id, display: true),
    ),
    keeps: true,
    films: session.films.find,
  );
  final _keypad = GlobalKey<CouchKeypadState>();
  final _editor = GlobalKey<EditableTextState>();
  final _results = GlobalKey<CouchFoundState>();
  final _found = FocusScopeNode(debugLabel: 'Search results');
  final _scroll = ScrollController();
  Timer? _wait;

  LibrarySession get session => widget.session;

  @override
  void initState() {
    super.initState();
    widget.route.asked.addListener(_asked);
    unawaited(_model.find(_input.text.trim()));
  }

  @override
  void dispose() {
    widget.route.asked.removeListener(_asked);
    _wait?.cancel();
    _found.dispose();
    _scroll.dispose();
    _input.dispose();
    _model.dispose();
    super.dispose();
  }

  void _refresh() => unawaited(_model.find(_input.text.trim(), refresh: true));

  void _asked() {
    final words = widget.route.asked.value;
    if (words.isNotEmpty) _changed(words, now: true);
  }

  void _changed(String raw, {bool now = false}) {
    _wait?.cancel();
    final value = raw.characters.take(100).toString();
    if (value != _input.text) {
      _input.value = TextEditingValue(
        text: value,
        selection: TextSelection.collapsed(offset: value.length),
      );
    }
    final term = value.trim();
    if (term == _model.query) return;
    void find() {
      widget.change(term);
      unawaited(_model.find(term));
    }

    now || term.isEmpty ? find() : _wait = Timer(_rests, find);
  }

  void _write(String letters) {
    final before = _input.text;
    if (letters == ' ' && (before.isEmpty || before.endsWith(' '))) return;
    _changed('$before$letters');
  }

  void _erase() {
    if (_input.text.isEmpty) return;
    _changed(_input.text.characters.skipLast(1).toString());
  }

  void _outside(String value) {
    if (_found.hasFocus) _keypad.currentState?.enter();
    _changed(value);
  }

  void _complete(String whole) {
    _keypad.currentState?.enter();
    _changed(whole, now: true);
  }

  void _group(CollectionRef one) =>
      unawaited(showGroup(context, session, widget.open, one.type, one.id));

  Future<void> _visit(Json match, {bool person = false}) async {
    final id = match['bookId'] as String?;
    if (id == null) return;
    try {
      final book = await session.catalog.book(id);
      if (!mounted || ModalRoute.isCurrentOf(context) == false) return;
      if (person) return widget.person(book, match['name'] as String);
      switch (match['href']) {
        case final String href:
          widget.visit(book, href, match['quote'] as String?);
        case _:
          widget.open(book);
      }
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    }
  }

  KeyEventResult _across(FocusNode _, KeyEvent event) {
    if (ResumeKey.plays(event.logicalKey)) return KeyEventResult.handled;
    if (!CouchKeys.moves(event) || !CouchKeys.sideways(event.logicalKey)) {
      return KeyEventResult.ignored;
    }
    final again = event is KeyRepeatEvent;
    final right = event.logicalKey == LogicalKeyboardKey.arrowRight;
    if (_found.hasFocus) {
      if (!right && !again) _keypad.currentState?.enter();
      return KeyEventResult.handled;
    }
    if (!right) return KeyEventResult.ignored;
    if (!again && !(_results.currentState?.enter() ?? false)) {
      enterFound(_found);
    }
    return KeyEventResult.handled;
  }

  Widget _side(BuildContext context) {
    final words = context.words;
    return switch (_model) {
      ResultsModel(:final error?) => Center(
        child: CouchFailure(session.api, error, _refresh),
      ),
      ResultsModel(:final result?) => CouchFound(
        session,
        widget.open,
        result,
        _model.shown,
        scroll: _scroll,
        group: _group,
        person: (item) => _visit(item, person: true),
        note: _visit,
        films: result.films,
        film: (one) => unawaited(openFilm(context, session, one, widget.open)),
        complete: _complete,
        ask: session.reader.canAsk
            ? () => widget.ask(words.librarySearchAskQuestion(_model.shown))
            : null,
        key: _results,
      ),
      _ => CouchStart(
        session,
        widget.open,
        recent: _model.recent?.items ?? const [],
        search: _complete,
      ),
    };
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final top = MediaQuery.paddingOf(context).top;
    final hint = words.tvSearchHint;
    return TypesInto(
      _editor,
      label: hint,
      child: Focus(
        canRequestFocus: false,
        skipTraversal: true,
        includeSemantics: false,
        onKeyEvent: _across,
        child: Stack(
          children: [
            Positioned(
              left: _left,
              right: _right,
              top: 0,
              bottom: 0,
              child: FocusScope(
                node: _found,
                child: CouchEdge(
                  LogicalKeyboardKey.arrowLeft,
                  also: LogicalKeyboardKey.arrowRight,
                  child: ListenableBuilder(
                    listenable: _model,
                    builder: (context, _) => _side(context),
                  ),
                ),
              ),
            ),
            Positioned(
              left: 84,
              right: 84,
              top: top + 14,
              child: SearchField(
                _input,
                _editor,
                _outside,
                scroll: _scroll,
                hint: hint,
              ),
            ),
            Positioned(
              left: 78,
              top: top + 130,
              child: CouchBands(
                child: CouchKeypad(
                  key: _keypad,
                  write: _write,
                  erase: _erase,
                  clear: () => _changed(''),
                  words: (
                    space: words.tvSearchSpace,
                    erase: words.tvSearchDelete,
                    clear: words.tvSearchClear,
                  ),
                  extra: Localizations.localeOf(context).languageCode == 'es'
                      ? 'ñ'
                      : '',
                ),
              ),
            ),
            if (session.tv?.phone case final phone?)
              Positioned(
                left: 80,
                top: top + 690,
                width: 430,
                child: PhoneOffer(phone),
              ),
          ],
        ),
      ),
    );
  }
}
