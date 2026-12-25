import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../collection_page.dart' show showGroup;
import '../../components.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../notebook_index.dart';
import '../../search/results_model.dart';
import '../../search/search_route.dart';
import '../../shelves.dart';
import 'keys.dart';
import 'look.dart';
import 'search_found.dart';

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

class _CouchSearchState extends State<CouchSearch> {
  late final _input = TextEditingController(text: widget.route.query);
  late final _model = ResultsModel(
    session.browse,
    NotebookIndex(session.notebook),
    session.reader.canAsk,
    null,
  );
  final _keyboard = GlobalKey<CouchKeyboardState>();
  final _found = FocusScopeNode(debugLabel: 'Search results');
  Timer? _wait;

  LibrarySession get session => widget.session;

  @override
  void initState() {
    super.initState();
    session.addListener(_refresh);
    widget.route.asked.addListener(_asked);
    unawaited(_model.find(_input.text.trim()));
  }

  @override
  void dispose() {
    session.removeListener(_refresh);
    widget.route.asked.removeListener(_asked);
    _wait?.cancel();
    _found.dispose();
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

    now ? find() : _wait = Timer(const Duration(milliseconds: 320), find);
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
    if (event is! KeyDownEvent) return KeyEventResult.ignored;
    if (_found.hasFocus) {
      if (event.logicalKey != LogicalKeyboardKey.arrowLeft) {
        return KeyEventResult.ignored;
      }
      _keyboard.currentState?.enter();
      return KeyEventResult.handled;
    }
    if (event.logicalKey != LogicalKeyboardKey.arrowRight) {
      return KeyEventResult.ignored;
    }
    enterFound(_found);
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final padding = MediaQuery.paddingOf(context);
    return Focus(
      canRequestFocus: false,
      skipTraversal: true,
      includeSemantics: false,
      onKeyEvent: _across,
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: EdgeInsets.only(left: CouchSize.edge, top: padding.top),
            child: Align(
              alignment: Alignment.topLeft,
              child: CouchKeyboard(_input, _changed, key: _keyboard),
            ),
          ),
          Expanded(
            child: FocusScope(
              node: _found,
              child: ListenableBuilder(
                listenable: _model,
                builder: (context, _) => switch (_model) {
                  ResultsModel(waiting: true) => const CouchWaiting(),
                  ResultsModel(:final error?) => Center(
                    child: Notice(humanError(error), retry: _refresh),
                  ),
                  ResultsModel(:final result?) when _model.query.isNotEmpty =>
                    CouchFound(
                      session,
                      widget.open,
                      result,
                      _model.query,
                      group: _group,
                      person: (item) => _visit(item, person: true),
                      note: _visit,
                      suggest: (term) => _changed(term, now: true),
                      ask: session.reader.canAsk
                          ? () => widget.ask(
                              context.words.librarySearchAskQuestion(
                                _model.query,
                              ),
                            )
                          : null,
                      key: ValueKey(_model.query),
                    ),
                  _ => CouchStart(session, widget.open, _group),
                },
              ),
            ),
          ),
        ],
      ),
    );
  }
}
