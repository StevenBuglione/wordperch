import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../focus/pace_ruler.dart';
import '../i18n/language.dart';
import '../listen_controller.dart';
import '../listen_options.dart';
import '../reading_session.dart';
import 'capsule.dart';

class FocusLeft extends StatelessWidget {
  const FocusLeft(this.r, {super.key});
  final ReadingSession r;

  @override
  Widget build(BuildContext context) => QuietCapsule(
    context.words.readerMinutesLeftInChapter(
      math.max(1, (r.playback.timeLeft().inSeconds / 60).round()),
    ),
  );
}

class FocusPaceCapsule extends StatelessWidget {
  const FocusPaceCapsule(this.r, {super.key});
  final ReadingSession r;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return QuietCapsule(
      words.readerWpm(r.wpm),
      name: '${words.readerGesturesPlaybackSpeed}, ${words.readerWpm(r.wpm)}',
      tap: () => unawaited(
        showPaceRuler(context, PaceRuler(r.wpm, r.look.phoneTop, r.pace)),
      ),
    );
  }
}

class ListenLeft extends StatelessWidget {
  const ListenLeft(this.player, {super.key});
  final ListenController player;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: player,
    builder: (context, _) => QuietCapsule(
      context.words.readerMinutesLeftInChapter(
        math.max(1, player.chapterMinutes.round()),
      ),
    ),
  );
}

class ListenRate extends StatelessWidget {
  const ListenRate(this.player, {super.key});
  final ListenController player;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: player,
    builder: (context, _) {
      final rate = player.rate;
      final label = rate == rate.roundToDouble()
          ? '${rate.round()}×'
          : '${rate.toStringAsFixed(1)}×';
      return QuietCapsule(
        label,
        name: '${context.words.readerGesturesPlaybackSpeed}, $label',
        tap: () => unawaited(listenSpeed(context, player)),
      );
    },
  );
}
