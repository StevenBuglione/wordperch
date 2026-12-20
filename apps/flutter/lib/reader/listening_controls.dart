import 'package:flutter/material.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/phone_transport.dart';
import '../ui/reader_slider.dart';

import 'i18n/language.dart';
import 'listen_controller.dart';
import 'listen_options.dart';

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
  final VoidCallback more, contents;
  final bool short;
  final double gapY;
  final Widget? bookmark;

  @override
  Widget build(BuildContext context) {
    final w = context.words, p = player, ink = Tones.of(context).ink;
    final at = p.track.word(p.r.offset), total = p.track.words.length;
    final dim = ink.withValues(alpha: .77);
    final fast = motion(context, 180);
    final d = displayOf(context);
    final compact = short || MediaQuery.sizeOf(context).height < 480;
    Widget key(
      String label,
      IconData icon,
      VoidCallback run, {
      bool play = false,
    }) => d.touchTools && (d.short || d.tabletTools || !compact)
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
                    19,
                    weight: FontWeight.w600,
                    tracking: -.45,
                    lines: 1,
                  ),
                  text(
                    w.libraryChapter(p.r.section + 1),
                    18,
                    tracking: -.35,
                    color: dim,
                    lines: 1,
                  ),
                ],
              ),
            ),
            ?bookmark,
            circle(
              w.libraryMore,
              Icons.more_horiz,
              more,
              flat: true,
              tint: ink,
            ),
          ],
        ),
        if (!compact) SizedBox(height: gapY * .46),
        SliderTheme(
          data: SliderTheme.of(context).copyWith(
            trackHeight: 7,
            thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 0),
            overlayShape: const RoundSliderOverlayShape(overlayRadius: 15),
            trackShape: const RoundedRectSliderTrackShape(),
          ),
          child: SizedBox(
            height: d.short || d.landscapeTablet && compact
                ? 44
                : compact
                ? 30
                : 40,
            child: ReaderSlider(
              label: 'Chapter position',
              value: p.position,
              onChanged: p.seek,
              activeColor: ink.withValues(alpha: .76),
              inactiveColor: ink.withValues(alpha: .22),
              padding: EdgeInsets.zero,
            ),
          ),
        ),
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            text(
              p.track.clock(at, p.rate),
              13,
              weight: FontWeight.w600,
              color: dim,
            ),
            text(
              '−${p.track.clock(total - at, p.rate)}',
              13,
              weight: FontWeight.w600,
              color: dim,
            ),
          ],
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
                child: SizedBox(width: d.short || d.tabletTools ? 56 : 36),
              ),
              key(
                p.playing ? w.readerPlaybackPause : w.settingsPlay,
                p.playing ? Icons.pause_rounded : Icons.play_arrow_rounded,
                p.toggle,
                play: true,
              ),
              Flexible(
                child: SizedBox(width: d.short || d.tabletTools ? 56 : 36),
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
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            Press(
              rate,
              () => listenSpeed(context, p),
              SizedBox(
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
            if (p.sleep != 0)
              circle(
                w.readerListenSleepTimer,
                Icons.bedtime_outlined,
                () => listenSleep(context, p),
                flat: true,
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
      ],
    );
  }
}
