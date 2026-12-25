import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/test_rounds.dart';
import '../../../domain/test_me.dart';
import '../../../kit.dart';
import '../../../ui/couch/button.dart';
import '../../front/couch/look.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../buttons.dart';
import '../end.dart';
import '../line_scene.dart';
import '../order.dart';
import '../plan.dart';
import '../run.dart';
import 'telling.dart';

class CouchTestPage extends StatefulWidget {
  const CouchTestPage(
    this.session,
    this.book,
    this.source,
    this.round, {
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final TestRounds source;
  final TestRound round;

  @override
  State<CouchTestPage> createState() => _CouchTestPageState();
}

class _CouchTestPageState extends State<CouchTestPage> {
  late final run = TestRun(widget.source, widget.book.id, widget.round);
  final _onward = FocusNode(debugLabel: 'Next');
  final _telling = GlobalKey<CouchTellingState>();
  final _reading = <int, ScrollController>{};

  @override
  void initState() {
    super.initState();
    run.addListener(_moved);
  }

  @override
  void dispose() {
    run.dispose();
    _onward.dispose();
    for (final reading in _reading.values) {
      reading.dispose();
    }
    super.dispose();
  }

  void _moved() {
    if (!run.turn.settled && !run.ended) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _onward.context != null) _onward.requestFocus();
    });
  }

  ScrollController get _scroll =>
      _reading.putIfAbsent(run.at, ScrollController.new);

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (event is KeyUpEvent || !_onward.hasFocus || !_scroll.hasClients) {
      return KeyEventResult.ignored;
    }
    final by = switch (event.logicalKey) {
      LogicalKeyboardKey.arrowUp => -260.0,
      LogicalKeyboardKey.arrowDown => 260.0,
      _ => 0.0,
    };
    if (by == 0) return KeyEventResult.ignored;
    final page = _scroll.position;
    final to = (page.pixels + by).clamp(0.0, page.maxScrollExtent);
    if (to != page.pixels) {
      page.animateTo(
        to,
        duration: motion(context, 260) + const Duration(milliseconds: 1),
        curve: curve,
      );
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => CouchPage(
    widget.session,
    widget.book,
    ListenableBuilder(
      listenable: run,
      builder: (context, _) => PopScope(
        canPop: !(_telling.currentState?.writing ?? false),
        onPopInvokedWithResult: (popped, _) {
          if (!popped) _telling.currentState?.back();
        },
        child: Focus(
          canRequestFocus: false,
          skipTraversal: true,
          onKeyEvent: _key,
          child: Stack(
            fit: StackFit.expand,
            children: [
              AnimatedSwitcher(
                duration: motion(context, 420),
                switchInCurve: const Interval(.3, 1, curve: Curves.easeOut),
                switchOutCurve: const Interval(.4, 1, curve: Curves.easeIn),
                layoutBuilder: (now, before) => Stack(
                  fit: StackFit.expand,
                  children: [
                    for (final old in before) ExcludeFocus(child: old),
                    ?now,
                  ],
                ),
                child: KeyedSubtree(key: ValueKey(run.at), child: _scene()),
              ),
              _foot(context),
            ],
          ),
        ),
      ),
    ),
  );

  Widget _scene() {
    if (run.ended) return TestEnd(run, _scroll);
    return switch (run.turn.question.kind) {
      TestKind.voice || TestKind.place => LineScene(run, _scroll),
      TestKind.order => OrderScene(run, _scroll),
      TestKind.words => CouchTelling(
        run,
        _scroll,
        changed: () => setState(() {}),
        key: _telling,
      ),
    };
  }

  Widget _foot(BuildContext context) {
    final words = context.words, safe = MediaQuery.paddingOf(context);
    final count = widget.round.questions.length;
    return Positioned(
      left: math.max(LineSizes.couch.edge, safe.left),
      right: math.max(LineSizes.couch.edge, safe.right),
      bottom: safe.bottom,
      height: CouchButton.heightIn(context),
      child: Stack(
        children: [
          if (run.turn.settled || run.ended)
            Align(
              alignment: AlignmentDirectional.centerStart,
              child: CouchButton(
                run.ended || run.last ? words.composerDone : words.testMeNext,
                null,
                run.ended
                    ? () => Navigator.pop(context, (line: null))
                    : run.next,
                node: _onward,
                first: true,
                key: ValueKey(run.at),
              ),
            ),
          if (!run.ended)
            Align(
              alignment: AlignmentDirectional.centerEnd,
              child: TestSteps(
                run.at,
                count,
                name: words.testMeStep(run.at + 1, count),
              ),
            ),
        ],
      ),
    );
  }
}
