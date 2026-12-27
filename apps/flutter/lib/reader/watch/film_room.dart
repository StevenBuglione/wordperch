import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'film_face.dart';
import 'film_run.dart';
import 'film_seat.dart';

class FilmRoom extends StatefulWidget {
  const FilmRoom({required this.child, super.key});
  final Widget child;

  static void hold(BuildContext context, FilmRun run) {
    if (!run.hands.single) return;
    context.findAncestorStateOfType<_FilmRoomState>()?._hold(run);
  }

  @override
  State<FilmRoom> createState() => _FilmRoomState();
}

class _FilmRoomState extends State<FilmRoom> {
  FilmRun? _run;

  void _hold(FilmRun run) {
    run.hands.whenLeft(() => _leave(run));
    setState(() => _run = run);
  }

  void _leave(FilmRun run) {
    void go() {
      if (mounted && _run == run) setState(() => _run = null);
    }

    SchedulerBinding.instance.schedulerPhase ==
            SchedulerPhase.persistentCallbacks
        ? SchedulerBinding.instance.addPostFrameCallback((_) => go())
        : go();
  }

  @override
  Widget build(BuildContext context) => Stack(
    alignment: Alignment.topLeft,
    fit: StackFit.passthrough,
    children: [
      widget.child,
      if (_run case final run?) _Pocket(run, key: ObjectKey(run)),
    ],
  );
}

class _Pocket extends StatelessWidget {
  const _Pocket(this.run, {super.key});
  final FilmRun run;

  static const _speck = Rect.fromLTWH(0, 0, 1, 1);
  static const _faint = .01;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: run.hands,
    builder: (context, film) {
      final at = run.hands.rests;
      return Positioned.fromRect(
        rect: at ?? _speck,
        child: Opacity(
          opacity: at == null ? _faint : 1,
          child: ClipRRect(
            borderRadius: BorderRadius.circular(
              (at?.height ?? 0) * FilmFrame.corner,
            ),
            child: film,
          ),
        ),
      );
    },
    child: IgnorePointer(
      child: ExcludeSemantics(
        child: FilmFace.pocket(run.watching.player, run.hands),
      ),
    ),
  );
}
