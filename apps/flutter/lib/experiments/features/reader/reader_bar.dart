import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../ui/reader_slider.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../presets.dart';
import '../library/covers.dart';
import 'narration.dart';
import 'reading_controller.dart';

class ReaderBar extends StatelessWidget {
  const ReaderBar(this.d, this.mode, {super.key});
  final Display d;
  final Destination mode;
  static const modes = {
    Destination.page: (
      'Page',
      Icons.menu_book_outlined,
      'Read at your own pace',
    ),
    Destination.focus: (
      'Focus',
      Icons.center_focus_strong_outlined,
      'One word at a time',
    ),
    Destination.listen: ('Listen', Icons.headphones, 'Hear the narration'),
  };
  void picker(BuildContext context, AppNavigation nav) {
    unawaited(
      sheet(
        context,
        'Reading mode',
        Column(
          children: [
            for (final e in modes.entries)
              Press(
                e.value.$1,
                () {
                  Navigator.pop(context);
                  if (e.key != mode) nav.readerMode(e.key);
                },
                Container(
                  decoration: pane(
                    radius: 16,
                    fill: e.key == mode ? glass : Colors.transparent,
                  ),
                  padding: EdgeInsets.symmetric(
                    horizontal: 15,
                    vertical: d.couch ? 20 : 12,
                  ),
                  child: Row(
                    children: [
                      WpGlyph(
                        e.value.$2,
                        color: e.key == mode ? gold : white,
                        size: d.couch ? 36 : 22,
                      ),
                      gap(14),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            text(e.value.$1, d.meta, bold: true),
                            text(e.value.$3, d.meta * .85, color: muted),
                          ],
                        ),
                      ),
                      if (e.key == mode)
                        const WpGlyph(Icons.check, color: gold),
                    ],
                  ),
                ),
                radius: 16,
                first: d.couch && e.key == mode,
              ),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final tv = d.couch;
    final tight = d.w <= 402;
    final side = tv ? 66.0 : 44.0;
    final label = tv ? 25.0 : 16.0;
    return FittedBox(
      fit: BoxFit.scaleDown,
      child: Container(
        padding: EdgeInsets.symmetric(
          horizontal: tv
              ? 20
              : tight
              ? 6
              : 12,
          vertical: 5,
        ),
        decoration: controlSurface(d.split),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: tv
              ? 24
              : tight
              ? 5
              : 14,
          children: [
            Press(
              modes[mode]!.$1,
              () => picker(context, nav),
              Container(
                constraints: BoxConstraints(minWidth: tv ? 167 : 95),
                padding: const EdgeInsets.symmetric(horizontal: 8),
                height: side,
                decoration: pane(fill: const Color(0x17f5f5f7)),
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  spacing: 7,
                  children: [
                    text(modes[mode]!.$1, label, bold: true),
                    WpGlyph(
                      Icons.expand_more,
                      size: tv ? 21 : 15,
                      color: muted,
                    ),
                  ],
                ),
              ),
              first: tv && mode == Destination.page,
            ),
            Press(
              'X-Ray',
              () => nav.go(Destination.xray),
              Container(
                height: side,
                padding: EdgeInsets.symmetric(horizontal: tight ? 6 : 10),
                child: Row(
                  spacing: 7,
                  children: [
                    WpGlyph(
                      Icons.auto_awesome_outlined,
                      size: tv ? 26 : 18,
                      color: gold,
                    ),
                    text('X-Ray', label, weight: FontWeight.w500),
                  ],
                ),
              ),
            ),
            Container(width: 1, height: tv ? 29 : 18, color: glass),
            circle(
              'Display',
              Icons.text_fields,
              () => nav.go(Destination.display),
              flat: true,
              size: side,
            ),
            circle(
              'Ask',
              Icons.chat_bubble_outline,
              () {
                nav.data.contextBook = nav.data.book;
                nav.open(Scene.ask);
              },
              flat: true,
              size: side,
            ),
          ],
        ),
      ),
    );
  }
}

class PaceControl extends StatelessWidget {
  const PaceControl(this.d, {super.key});
  final Display d;
  void rates(BuildContext context, ReadingController r) {
    unawaited(
      sheet(
        context,
        'Words per minute',
        ListenableBuilder(
          listenable: r,
          builder: (_, _) => Column(
            children: [
              text('${r.wpm} WPM', d.sectionSize, bold: true),
              ReaderSlider(
                min: 150,
                max: 900,
                divisions: 30,
                value: r.wpm.toDouble(),
                onChanged: (value) => r.pace(value.round()),
                label: '${r.wpm}',
              ),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                alignment: WrapAlignment.center,
                children: [
                  for (final speed in [200, 250, 300, 350, 400, 500, 600])
                    action(
                      '$speed WPM',
                      null,
                      () {
                        r.pace(speed);
                        Navigator.pop(context);
                      },
                      tv: d.couch,
                      primary: r.wpm == speed,
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final r = context.watch<ReadingController>(),
        nav = context.read<AppNavigation>();
    final tv = d.couch;
    final side = tv ? 64.0 : 44.0;
    final size = tv ? 23.0 : 13.0;
    return Column(
      children: [
        Row(
          children: [
            Expanded(
              child: Press(
                'Chapters',
                () => nav.go(Destination.queue),
                Container(
                  constraints: BoxConstraints(minHeight: tv ? 70 : 44),
                  padding: const EdgeInsets.symmetric(horizontal: 4),
                  child: Row(
                    spacing: 6,
                    children: [
                      Flexible(
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            if (!d.short)
                              text(r.title, size, color: muted, lines: 1),
                            text(
                              r.heading,
                              tv
                                  ? 39
                                  : d.split
                                  ? 25
                                  : 17,
                              bold: true,
                              lines: 1,
                            ),
                          ],
                        ),
                      ),
                      WpGlyph(Icons.expand_more, size: size, color: muted),
                    ],
                  ),
                ),
                radius: 10,
              ),
            ),
            circle(
              'Slower',
              Icons.remove,
              () => r.pace(r.wpm - 25),
              flat: true,
              size: side,
            ),
            Press(
              'Reading speed',
              () => rates(context, r),
              SizedBox(
                height: side,
                child: Row(
                  children: [
                    text('${r.wpm}', tv ? 29 : 18, bold: true),
                    gap(5),
                    text('WPM', tv ? 20 : 12, color: gold),
                    const WpGlyph(Icons.expand_more, size: 17),
                  ],
                ),
              ),
            ),
            circle(
              'Faster',
              Icons.add,
              () => r.pace(r.wpm + 25),
              flat: true,
              size: side,
            ),
          ],
        ),
        Row(
          children: [
            text('${(r.progress * 100).round()}%', size, color: muted),
            Expanded(child: WordScrubber(r, tv: tv)),
            text(
              r.remaining == 0 ? 'End' : '${r.remaining}s left',
              size,
              color: muted,
            ),
          ],
        ),
      ],
    );
  }
}

class WordScrubber extends StatelessWidget {
  const WordScrubber(this.r, {this.tv = false, super.key});
  final ReadingController r;
  final bool tv;

  @override
  Widget build(BuildContext context) {
    final radius = tv ? 10.0 : 6.0;
    final tint = context.watch<ReaderPreferences>().lineColor;
    return Semantics(
      label: 'Reading position',
      child: SizedBox(
        height: tv ? 58 : 44,
        child: SliderTheme(
          data: SliderTheme.of(context).copyWith(
            trackHeight: tv ? 6 : 4,
            trackShape: const RoundedRectSliderTrackShape(),
            thumbShape: RoundSliderThumbShape(enabledThumbRadius: radius),
            tickMarkShape: SliderTickMarkShape.noTickMark,
            inactiveTrackColor: const Color(0x2ef5f5f7),
            activeTrackColor: tint,
            thumbColor: tint,
          ),
          child: ReaderSlider(
            activeColor: tint,
            inactiveColor: const Color(0x2ef5f5f7),
            padding: EdgeInsets.symmetric(horizontal: radius + (tv ? 20 : 9)),
            value: r.progress,
            divisions: r.last > 0 ? r.last : 1,
            semanticFormatterCallback: (v) =>
                'Word ${(v * r.last).round() + 1} of ${r.last + 1}',
            onChanged: (v) => r.seek((v * r.last).round()),
          ),
        ),
      ),
    );
  }
}

class FollowTransport extends StatelessWidget {
  const FollowTransport(this.d, {super.key});
  final Display d;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>(),
        r = context.watch<ReadingController>(),
        n = context.watch<Narration>();
    final side = d.couch ? 76.0 : 46.0;
    return ConstrainedBox(
      constraints: BoxConstraints(maxWidth: d.couch ? 1000 : 660),
      child: Column(
        children: [
          WordScrubber(r),
          if (!d.short)
            between([
              text('Word ${r.word + 1} of ${r.last + 1}', d.meta * .8),
              text('Chapter ${r.chapter + 1}', d.meta * .8),
            ]),
          Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Press(
                'Narration speed',
                () {
                  n.change(() => n.rate = (n.rate + 1) % rates.length);
                  r.changeRate(n.rate);
                },
                SizedBox.square(
                  dimension: side,
                  child: Center(child: text(rates[n.rate], d.meta)),
                ),
              ),
              circle(
                'Back a phrase',
                Icons.replay_rounded,
                () => r.seek(r.word - 4),
                size: side,
                flat: true,
              ),
              circle(
                r.active ? 'Pause' : 'Play',
                r.active ? Icons.pause : Icons.play_arrow,
                r.toggle,
                primary: true,
                first: d.couch,
                size: side * 1.2,
              ),
              circle(
                'Next phrase',
                Icons.refresh_rounded,
                () => r.seek(r.word + 4),
                size: side,
                flat: true,
              ),
              circle(
                'Playback settings',
                Icons.more_horiz,
                () => nav.go(Destination.sound),
                size: side,
                flat: true,
              ),
            ],
          ),
        ],
      ),
    );
  }
}
