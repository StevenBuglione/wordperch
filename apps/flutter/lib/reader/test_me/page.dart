import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/test_rounds.dart';
import '../../domain/test_me.dart';
import '../../kit.dart';
import '../../ui/book_cloth.dart';
import '../../ui/test_me/ground.dart';
import '../../ui/test_me/light.dart';
import '../front/cover_faces.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'buttons.dart';
import 'end.dart';
import 'line_scene.dart';
import 'order.dart';
import 'plan.dart';
import 'run.dart';
import 'telling.dart';

class TestPage extends StatefulWidget {
  const TestPage(
    this.session,
    this.book,
    this.source,
    this.round, {
    this.reads = false,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final TestRounds source;
  final TestRound round;
  final bool reads;

  @override
  State<TestPage> createState() => _TestPageState();
}

class _TestPageState extends State<TestPage> {
  late final run = TestRun(
    widget.source,
    widget.book.id,
    widget.round,
    unsent: widget.session.unsentWords,
  );
  final _reading = <int, ScrollController>{};
  CoverAura? _aura;

  @override
  void initState() {
    super.initState();
    unawaited(_light());
  }

  @override
  void dispose() {
    run.dispose();
    _aura?.dispose();
    for (final reading in _reading.values) {
      reading.dispose();
    }
    super.dispose();
  }

  Future<void> _light() async {
    final cover = CoverRef.of(widget.book).drawn
        ? null
        : await widget.session.cover(widget.book.id, 240);
    final found = cover == null ? null : await CoverAura.of(cover);
    final cloth = BookCloth.of(widget.book.title);
    final aura = found ?? await CoverAura.cloth(cloth.ground, cloth.foil);
    if (!mounted) return aura.dispose();
    setState(() => _aura = aura);
  }

  ScrollController get _scroll =>
      _reading.putIfAbsent(run.at, ScrollController.new);

  @override
  Widget build(BuildContext context) => Scaffold(
    resizeToAvoidBottomInset: false,
    body: ListenableBuilder(
      listenable: run,
      builder: (context, _) => Stack(
        fit: StackFit.expand,
        children: [
          LivingGround(
            _aura,
            hue: CoverFaces.of(
              widget.session,
            ).watch(CoverRef.of(widget.book)).value?.hue,
          ),
          AnimatedSwitcher(
            duration: motion(context, 380),
            switchInCurve: const Interval(.3, 1, curve: Curves.easeOut),
            switchOutCurve: const Interval(.4, 1, curve: Curves.easeIn),
            layoutBuilder: (now, before) =>
                Stack(fit: StackFit.expand, children: [...before, ?now]),
            child: KeyedSubtree(key: ValueKey(run.at), child: _scene()),
          ),
          _bar(context),
          if (run.turn.settled || run.ended) _onward(context),
        ],
      ),
    ),
  );

  Widget _scene() {
    if (run.ended) {
      return TestEnd(
        run,
        _scroll,
        go: widget.reads
            ? (line) => Navigator.pop(context, (line: line))
            : null,
      );
    }
    return switch (run.turn.question.kind) {
      TestKind.voice || TestKind.place => LineScene(run, _scroll),
      TestKind.order => OrderScene(run, _scroll),
      TestKind.words => TellingScene(run, _scroll),
    };
  }

  Widget _bar(BuildContext context) {
    final words = context.words, safe = MediaQuery.paddingOf(context);
    final count = widget.round.questions.length;
    return Positioned(
      left: math.max(20, safe.left),
      right: math.max(20, safe.right),
      top: safe.top + 6,
      height: 44,
      child: Stack(
        children: [
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: TestClose(words.commonClose, () => Navigator.pop(context)),
          ),
          if (!run.ended)
            Center(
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

  Widget _onward(BuildContext context) {
    final words = context.words, safe = MediaQuery.paddingOf(context);
    return Positioned(
      left: LineSizes.phone.edge,
      right: LineSizes.phone.edge,
      bottom: safe.bottom + 16,
      child: Center(
        child: TweenAnimationBuilder<double>(
          key: ValueKey(run.at),
          tween: Tween(begin: 0, end: 1),
          duration: motion(context, 260),
          builder: (_, shown, child) => Opacity(opacity: shown, child: child),
          child: TestButton(
            run.ended
                ? words.composerKeepReading
                : run.last
                ? words.composerDone
                : words.testMeNext,
            run.ended ? () => Navigator.pop(context, (line: null)) : run.next,
            strong: true,
          ),
        ),
      ),
    );
  }
}
