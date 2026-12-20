import 'package:flutter/material.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/phone_transport.dart';

import 'i18n/language.dart';
import 'listen_controller.dart';
import 'listen_options.dart';
import 'listening_timeline.dart';

class ListeningControls extends StatelessWidget {
  const ListeningControls(
    this.player, {
    required this.title,
    required this.more,
    required this.contents,
    required this.short,
    required this.gapY,
    this.bookmark,
    super.key,
  });
  final ListenController player;
  final String title;
  final ValueChanged<BuildContext> more;
  final VoidCallback contents;
  final bool short;
  final double gapY;
  final Widget? bookmark;

  @override
  Widget build(BuildContext context) {
    final w = context.words, p = player, ink = Tones.of(context).ink;
    final dim = ink.withValues(alpha: .77);
    final fast = motion(context, 180);
    final d = displayOf(context);
    final compact = short || MediaQuery.sizeOf(context).height < 480;
    final portrait = d.mobile && !d.short && !compact;
    Widget key(
      String label,
      IconData icon,
      VoidCallback run, {
      bool play = false,
    }) => d.readerChrome && (d.short || d.panelLayout || !compact)
        ? PhoneTransport(
            label,
            play
                ? p.playing
                      ? TransportMark.pause
                      : TransportMark.play
                : icon == Icons.fast_rewind_rounded
                ? TransportMark.previous
                : TransportMark.next,
            run,
            size: portrait ? (play ? 46 : 38) : null,
          )
        : Press(
            label,
            run,
            SizedBox.square(
              dimension: compact ? 50 : 60,
              child: Center(
                child: AnimatedSwitcher(
                  duration: fast,
                  child: Icon(
                    icon,
                    key: ValueKey(icon),
                    size: play ? 54 : 42,
                    color: ink,
                  ),
                ),
              ),
            ),
          );
    final rate = '${p.rate.toStringAsFixed(1)}×';
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Row(
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(
                    title,
                    portrait ? 20 : 19,
                    weight: FontWeight.w600,
                    tracking: -.45,
                    lines: 1,
                  ),
                  text(
                    w.libraryChapter(p.r.section + 1),
                    portrait ? 19 : 18,
                    tracking: -.35,
                    color: dim,
                    lines: 1,
                  ),
                ],
              ),
            ),
            ?bookmark,
            Builder(
              builder: (anchor) => circle(
                w.libraryMore,
                Icons.more_horiz,
                () => more(anchor),
                flat: true,
                tint: ink,
              ),
            ),
          ],
        ),
        if (!compact) SizedBox(height: gapY * .46),
        ListeningTimeline(
          p,
          key: ObjectKey(p.track),
          portrait: portrait,
          height: portrait || d.short || d.sidePanels && compact
              ? 44
              : compact
              ? 30
              : 40,
        ),
        SizedBox(height: gapY),
        SizedBox(
          width: 320,
          child: Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              key(
                w.clientPreviousSentence,
                Icons.fast_rewind_rounded,
                () => p.skip(-1),
              ),
              Flexible(
                child: SizedBox(
                  width: d.short || d.panelLayout
                      ? 56
                      : portrait
                      ? 30
                      : 36,
                ),
              ),
              key(
                p.playing ? w.readerPlaybackPause : w.settingsPlay,
                p.playing ? Icons.pause_rounded : Icons.play_arrow_rounded,
                p.toggle,
                play: true,
              ),
              Flexible(
                child: SizedBox(
                  width: d.short || d.panelLayout
                      ? 56
                      : portrait
                      ? 30
                      : 36,
                ),
              ),
              key(
                w.clientNextSentence,
                Icons.fast_forward_rounded,
                () => p.skip(1),
              ),
            ],
          ),
        ),
        SizedBox(
          height: d.short
              ? 14
              : compact
              ? 6
              : gapY * 1.2,
        ),
        Stack(
          alignment: Alignment.center,
          children: [
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Builder(
                  builder: (anchor) => Press(
                    rate,
                    () => listenSpeed(anchor, p, anchored: portrait),
                    Container(
                      constraints: const BoxConstraints(minWidth: 48),
                      height: 48,
                      child: Center(
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: 10),
                          child: text(
                            p.rate == 1 ? '1×' : rate,
                            18,
                            weight: FontWeight.w600,
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
                circle(
                  w.readerContents,
                  Icons.format_list_bulleted_rounded,
                  contents,
                  flat: true,
                  tint: ink,
                ),
              ],
            ),
            if (p.sleep != 0)
              Builder(
                builder: (anchor) => circle(
                  w.readerListenSleepTimer,
                  Icons.bedtime_outlined,
                  () => listenSleep(
                    anchor,
                    p,
                    origin: portrait ? AlignmentDirectional.bottomCenter : null,
                  ),
                  flat: true,
                ),
              ),
          ],
        ),
      ],
    );
  }
}
