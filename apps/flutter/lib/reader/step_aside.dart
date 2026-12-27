import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import 'library_session.dart';
import 'portrait_dock.dart';
import 'shelf_player.dart';

class PlayerAside {
  const PlayerAside(this.session, this.player, {required this.home});
  final LibrarySession session;
  final ShelfPlayer player;
  final bool home;

  bool get now {
    final resume = session.resumeShown.value;
    return home && resume != null && player.restingBook == resume;
  }

  Listenable get asks => Listenable.merge([session.resumeShown, player.sound]);
}

class StepAside extends StatefulWidget {
  const StepAside(this.aside, this.fold, {super.key});
  final PlayerAside aside;
  final double fold;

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
  late Listenable _asks;

  @override
  void initState() {
    super.initState();
    _asks = _listen();
  }

  bool get _wanted => !widget.aside.now;

  Listenable _listen() => widget.aside.asks..addListener(_move);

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
      child: widget.aside.player.atCollapse(widget.fold),
      builder: (context, player) {
        final shown = math.max(
          Curves.easeInOut.transform(_there.value),
          PortraitDock.opened(widget.fold),
        );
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

class HeldOut extends StatelessWidget {
  const HeldOut(this.shown, {required this.child, super.key});
  final double shown;
  final Widget child;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    excluding: shown < .5,
    child: IgnorePointer(
      ignoring: shown < .5,
      child: Visibility.maintain(
        visible: shown > 0,
        child: GlassFade(shown * GlassFade.of(context), child: child),
      ),
    ),
  );
}
