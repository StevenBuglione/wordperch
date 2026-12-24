import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/focus_pace.dart';
import '../../kit.dart';
import '../corners/room.dart';
import '../i18n/language.dart';
import '../reading_session.dart';
import 'chapter_turn.dart';
import 'first_time.dart';
import 'stage.dart';

class PhoneFocusFrame extends StatefulWidget {
  const PhoneFocusFrame(this.r, {required this.busy, super.key});
  final ReadingSession r;
  final bool busy;

  @override
  State<PhoneFocusFrame> createState() => _PhoneFocusFrameState();
}

class _PhoneFocusFrameState extends State<PhoneFocusFrame> {
  final _preview = ValueNotifier<double?>(null);

  @override
  void dispose() {
    _preview.dispose();
    super.dispose();
  }

  Widget _named(BuildContext context, Widget child) {
    final r = widget.r, words = context.words;
    final voiced = r.playback.voiced;
    final range = FocusPace(r.look.phoneTop);
    final slower = range.shift(r.wpm, -1), faster = range.shift(r.wpm, 1);
    return Semantics(
      container: true,
      button: true,
      label: r.playing ? words.readerPlaybackPause : words.readerChromePlay,
      value: words.readerWpm(r.wpm),
      increasedValue: voiced ? null : words.readerWpm(faster),
      decreasedValue: voiced ? null : words.readerWpm(slower),
      onTap: r.toggle,
      onIncrease: voiced ? null : () => r.pace(faster),
      onDecrease: voiced ? null : () => r.pace(slower),
      customSemanticsActions: {
        CustomSemanticsAction(label: words.readerChromeBackSentence): () =>
            r.sentence(-1),
        CustomSemanticsAction(label: words.readerChromeAheadSentence): () =>
            r.sentence(1),
      },
      child: child,
    );
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.r, room = CornerRoom.of(context);
    final safe = MediaQuery.viewPaddingOf(context);
    final ink = Tones.of(context).ink;
    final stage = FocusStage(
      r,
      preview: _preview,
      toggle: r.toggle,
      controls: AlwaysStoppedAnimation(room.bottom - safe.bottom),
      heading: AlwaysStoppedAnimation(room.top - safe.top),
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        ChapterTurn(
          r,
          ink: ink,
          child: r.turns.active ? stage : _named(context, stage),
        ),
        Positioned(
          left: 24,
          right: 24,
          bottom: room.bottom - safe.bottom + 24,
          child: FirstTime(r),
        ),
        if (widget.busy && !r.turns.active)
          const Align(
            alignment: Alignment.topCenter,
            child: LinearProgressIndicator(),
          ),
      ],
    );
  }
}
