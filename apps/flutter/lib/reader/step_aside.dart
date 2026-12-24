import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import 'library_session.dart';
import 'shelf_player.dart';

class StepAside extends StatefulWidget {
  const StepAside(
    this.session,
    this.player,
    this.fold, {
    required this.home,
    super.key,
  });
  final LibrarySession session;
  final ShelfPlayer player;
  final double fold;
  final bool home;

  static const time = Duration(milliseconds: 260);
  static const drop = 10.0;

  @override
  State<StepAside> createState() => _StepAsideState();
}

class _StepAsideState extends State<StepAside>
    with SingleTickerProviderStateMixin {
  late final _there = AnimationController(
    vsync: this,
    duration: StepAside.time,
    animationBehavior: AnimationBehavior.preserve,
    value: _wanted ? 1 : 0,
  );
  late Listenable _asks = _listen();

  bool get _wanted {
    final resume = widget.session.resumeShown.value;
    return !widget.home ||
        resume == null ||
        widget.player.restingBook != resume;
  }

  Listenable _listen() =>
      Listenable.merge([widget.session.resumeShown, widget.player.sound])
        ..addListener(_move);

  void _move() {
    if (_wanted == _there.isForwardOrCompleted) return;
    if (_wanted) {
      _there.forward();
    } else {
      _there.reverse();
    }
  }

  @override
  void didUpdateWidget(StepAside old) {
    super.didUpdateWidget(old);
    _asks.removeListener(_move);
    _asks = _listen();
    _move();
  }

  @override
  void dispose() {
    _asks.removeListener(_move);
    _there.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final still = MediaQuery.disableAnimationsOf(context);
    return AnimatedBuilder(
      animation: _there,
      child: widget.player.atCollapse(widget.fold),
      builder: (context, player) {
        final shown = Curves.easeInOut.transform(_there.value);
        return Visibility.maintain(
          visible: shown > 0,
          child: IgnorePointer(
            ignoring: shown < 1,
            child: Transform.translate(
              offset: Offset(0, still ? 0 : StepAside.drop * (1 - shown)),
              child: GlassFade(shown * GlassFade.of(context), child: player!),
            ),
          ),
        );
      },
    );
  }
}
