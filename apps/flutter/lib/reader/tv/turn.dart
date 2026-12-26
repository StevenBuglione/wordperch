import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/focus_turn.dart';
import '../../kit.dart';
import '../focus/turn_stage.dart';
import '../front/couch/lit.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_session.dart';
import '../reading_time.dart';
import 'go.dart';
import 'side.dart';

class TvTurnPage extends StatelessWidget {
  const TvTurnPage(this.session, this.book, this.r, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;

  @override
  Widget build(BuildContext context) => ToneScope(
    Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
    child: Stack(
      fit: StackFit.expand,
      children: [
        const ColoredBox(color: Colors.black),
        BookSky(session, book),
        Positioned(
          left: TvSide.edge,
          top: 0,
          bottom: 0,
          width: TvSide.words,
          child: TvTurn(r, key: ObjectKey(r.turns.turn)),
        ),
        TvSide(session, book, r),
      ],
    ),
  );
}

class TvTurn extends StatefulWidget {
  const TvTurn(this.r, {super.key});
  final ReadingSession r;

  @override
  State<TvTurn> createState() => _TvTurnState();
}

class _TvTurnState extends State<TvTurn> with WidgetsBindingObserver {
  late final stage = widget.r.turns;
  late final FocusTurn turn = stage.turn!;
  late final TurnActs acts = stage.acts!;
  Timer? _ticks;
  int _left = FocusTurn.patience.inSeconds;
  bool _leaving = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    stage
      ..addListener(_changed)
      ..go = _go
      ..hold = _hold;
    if (stage.waiting) return;
    _ticks = Timer.periodic(const Duration(seconds: 1), (_) {
      setState(() => _left--);
      if (_left == 0) _go();
    });
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _ticks?.cancel();
    stage.removeListener(_changed);
    if (stage.go == _go) stage.go = null;
    if (stage.hold == _hold) stage.hold = null;
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed) _hold();
  }

  bool get _here => stage.turn == turn;

  void _changed() {
    if (stage.waiting || !_here) _ticks?.cancel();
    if (mounted) setState(() {});
  }

  void _hold() {
    if (_here && !_leaving) stage.wait();
  }

  void _go() => unawaited(_proceed());

  Future<void> _proceed() async {
    if (!_here || _leaving) return;
    _ticks?.cancel();
    if (turn.ending) return acts.leave(TurnChoice.proceed);
    final fades = motion(context, 320);
    setState(() => _leaving = true);
    final gone = Future<void>.delayed(fades);
    final ready = await acts.advance();
    await gone;
    if (!_here) return;
    if (ready) return acts.begin();
    if (mounted) setState(() => _leaving = false);
    stage.wait();
  }

  String _name(ReaderStrings words, TurnChoice choice) => switch (choice) {
    TurnChoice.proceed =>
      turn.ending ? words.readerFinishBook : words.readerChapterContinue,
    TurnChoice.review => words.readerChapterLookBack,
    TurnChoice.test => words.testMe,
    TurnChoice.close || TurnChoice.stay => words.commonDone,
  };

  @override
  Widget build(BuildContext context) {
    final words = context.words, label = turn.label;
    final minutes = turn.minutes, counts = _here && !stage.waiting;
    final time = minutes == null ? null : spelledTime(words, minutes);
    return AnimatedOpacity(
      opacity: _leaving ? 0 : 1,
      duration: motion(context, 320),
      child: MediaQuery.withClampedTextScaling(
        maxScaleFactor: 1.5,
        child: FittedBox(
          fit: BoxFit.scaleDown,
          alignment: AlignmentDirectional.centerStart,
          child: SizedBox(
            width: TvSide.words,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Semantics(
                  header: true,
                  liveRegion: true,
                  label: [?label, turn.title, ?time].join(', '),
                  excludeSemantics: true,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      if (label != null) ...[
                        text(
                          label,
                          31,
                          color: white.withValues(alpha: .84),
                          lines: 1,
                        ),
                        gap(12),
                      ],
                      text(
                        turn.title,
                        turn.title.length > 46 ? 68 : 88,
                        book: true,
                        weight: FontWeight.w500,
                        tracking: -1.2,
                        height: 1.12,
                        lines: 3,
                      ),
                    ],
                  ),
                ),
                if (time != null || counts) ...[
                  gap(20),
                  text(
                    [?time, if (counts) words.tvTurnNext(_left)].join('  ·  '),
                    29,
                    color: white.withValues(alpha: .84),
                    lines: 1,
                  ),
                ],
                gap(46),
                FittedBox(
                  fit: BoxFit.scaleDown,
                  child: Row(
                    spacing: 22,
                    children: [
                      for (final choice in stage.choices)
                        TvGo(
                          _name(words, choice),
                          lit: stage.pointed == choice,
                          run: () => choice == TurnChoice.proceed
                              ? _go()
                              : acts.leave(choice),
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
