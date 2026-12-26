import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import 'desk.dart';

class PauseStage extends StatefulWidget {
  const PauseStage(
    this.desk, {
    required this.paused,
    required this.playing,
    required this.view,
    super.key,
  });
  final PauseDesk desk;
  final bool paused;
  final Widget Function(BuildContext context, {required bool covered}) playing;
  final Widget Function(BuildContext context, Animation<double> open) view;

  static const opens = 760, closes = 520;

  @override
  State<PauseStage> createState() => _PauseStageState();
}

class _PauseStageState extends State<PauseStage>
    with SingleTickerProviderStateMixin {
  late final _open = AnimationController(
    vsync: this,
    value: widget.paused ? 1 : 0,
  )..addStatusListener((_) => setState(() {}));

  @override
  void initState() {
    super.initState();
    widget.desk.show(open: widget.paused);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _open
      ..duration = motion(context, PauseStage.opens)
      ..reverseDuration = motion(context, PauseStage.closes);
  }

  @override
  void didUpdateWidget(PauseStage old) {
    super.didUpdateWidget(old);
    if (widget.paused == old.paused) return;
    widget.desk.show(open: widget.paused);
    unawaited(widget.paused ? _open.forward() : _open.reverse());
  }

  @override
  void dispose() {
    _open.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final covered = !_open.isDismissed;
    final playing = widget.playing(context, covered: covered);
    return Stack(
      fit: StackFit.expand,
      children: [
        ExcludeSemantics(
          excluding: covered,
          child: FadeTransition(
            opacity: _open.drive(
              Tween(
                begin: 1.0,
                end: 0.0,
              ).chain(CurveTween(curve: const Interval(0, .25))),
            ),
            child: playing,
          ),
        ),
        if (covered) widget.view(context, _open),
      ],
    );
  }
}
