import '../../ui/reader_slider.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../library/covers.dart';
import 'reading_controller.dart';
import 'narration.dart';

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
                    Icon(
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
                    if (e.key == mode) const Icon(Icons.check, color: gold),
                  ],
                ),
              ),
              radius: 16,
              first: d.couch && e.key == mode,
            ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final side = d.couch ? 68.0 : 44.0;
    return FittedBox(
      fit: BoxFit.scaleDown,
      child: Container(
        padding: const EdgeInsets.all(5),
        decoration: pane(fill: const Color(0x9919191d), line: glass),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            action(
              modes[mode]!.$1,
              null,
              () => picker(context, nav),
              arrow: true,
              tv: d.couch,
              first: d.couch && mode == Destination.page,
            ),
            action(
              'X-Ray',
              Icons.auto_awesome_outlined,
              () => nav.go(Destination.xray),
              flat: true,
              tv: d.couch,
            ),
            Container(width: 1, height: d.couch ? 29 : 18, color: glass),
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
    );
  }

  @override
  Widget build(BuildContext context) {
    final r = context.watch<ReadingController>(),
        nav = context.read<AppNavigation>();
    final tv = d.couch,
        side = tv
            ? 68.0
            : d.w < 380
            ? 40.0
            : 46.0;
    final size = tv
        ? 24.0
        : d.w < 380
        ? 14.0
        : 16.0;
    return Column(
      children: [
        Row(
          children: [
            Expanded(
              child: Press(
                'Chapters',
                () => nav.go(Destination.queue),
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    if (!d.short)
                      text(r.title, size * .82, color: muted, lines: 1),
                    text(r.heading, size * 1.28, bold: true, lines: 1),
                  ],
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
                    text('${r.wpm}', size * 1.12, bold: true),
                    gap(5),
                    text('WPM', size * .74, color: gold),
                    const Icon(Icons.expand_more, size: 17),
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
            text('${(r.progress * 100).round()}%', size * .8),
            Expanded(child: WordScrubber(r)),
            text(
              r.remaining == 0 ? 'End' : '${r.remaining}s left',
              size * .8,
              color: muted,
            ),
          ],
        ),
      ],
    );
  }
}

class WordScrubber extends StatelessWidget {
  const WordScrubber(this.r, {super.key});
  final ReadingController r;
  @override
  Widget build(BuildContext context) => Semantics(
    label: 'Reading position',
    child: ReaderSlider(
      activeColor: context.watch<ReaderPreferences>().lineColor,
      inactiveColor: glass,
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 14),
      value: r.progress,
      divisions: r.last > 0 ? r.last : 1,
      semanticFormatterCallback: (v) =>
          'Word ${(v * r.last).round() + 1} of ${r.last + 1}',
      onChanged: (v) => r.seek((v * r.last).round()),
    ),
  );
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
