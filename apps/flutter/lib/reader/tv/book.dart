import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/reading_settings.dart' show ReadingWay;
import '../../ui/motion.dart';
import '../library_session.dart';
import '../reading_session.dart';
import '../tv_controls.dart';
import '../tv_page.dart';
import 'desk.dart';
import 'foot.dart';
import 'pause/desk.dart';
import 'pause/host.dart';
import 'turn.dart';
import 'word.dart';

class TvBook extends StatefulWidget {
  const TvBook(
    this.session,
    this.book,
    this.r,
    this.tv, {
    required this.shown,
    required this.reveal,
    required this.hide,
    required this.busy,
    required this.acts,
    required this.page,
    required this.listen,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final TvControls tv;
  final bool shown, busy;
  final VoidCallback reveal, hide;
  final TvActs acts;
  final Widget Function() page, listen;

  @override
  State<TvBook> createState() => _TvBookState();
}

class _TvBookState extends State<TvBook> {
  final _pause = PauseDesk();

  @override
  void dispose() {
    _pause.dispose();
    super.dispose();
  }

  TvControls get tv => widget.tv;
  ReadingSession get r => widget.r;
  bool get shown => widget.shown;

  @override
  Widget build(BuildContext context) => TvDesk(
    tv,
    _pause,
    shown: shown,
    reveal: widget.reveal,
    hide: widget.hide,
    acts: widget.acts,
    child: TvShown(
      shown,
      child: Stack(
        fit: StackFit.expand,
        children: [
          TweenAnimationBuilder<double>(
            key: ValueKey(tv.way),
            tween: Tween(begin: 0, end: 1),
            duration: motion(context, 260),
            curve: curve,
            builder: (_, value, child) => Opacity(opacity: value, child: child),
            child: RepaintBoundary(
              child: PauseHost(_pause, tv, widget.acts, child: _stage()),
            ),
          ),
          if (widget.busy) const _Wait(),
        ],
      ),
    ),
  );

  Widget _stage() => switch (tv.way) {
    ReadingWay.page => _turns(
      TvPage(widget.book, r, covered: shown, child: widget.page()),
    ),
    ReadingWay.focus => _turns(TvWord(widget.session, widget.book, r)),
    ReadingWay.listen => widget.listen(),
  };

  Widget _turns(Widget stage) => Stack(
    fit: StackFit.expand,
    children: [
      stage,
      ListenableBuilder(
        listenable: r.turns,
        builder: (context, _) => AnimatedSwitcher(
          duration: motion(context, 420),
          child: r.turns.active
              ? TvTurnPage(
                  widget.session,
                  widget.book,
                  r,
                  key: ObjectKey(r.turns.turn),
                )
              : const SizedBox.shrink(),
        ),
      ),
    ],
  );
}

class _Wait extends StatelessWidget {
  const _Wait();

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: const Duration(milliseconds: 1000),
    curve: const Interval(.7, 1),
    builder: (_, value, child) => Opacity(opacity: value, child: child),
    child: const Center(child: CircularProgressIndicator.adaptive()),
  );
}
