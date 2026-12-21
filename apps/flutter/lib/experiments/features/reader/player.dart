import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/reader_slider.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../app/tool_page.dart';
import '../../catalog/jacket.dart';
import '../../catalog/samples.dart';
import '../library/covers.dart';
import '../library/edition.dart';
import 'narration.dart';

class ListenPage extends StatefulWidget {
  const ListenPage(this.d, this.id, {super.key, this.part = 0});
  final Display d;
  final int id, part;
  @override
  State<ListenPage> createState() => _ListenPageState();
}

class _ListenPageState extends State<ListenPage> with WidgetsBindingObserver {
  late final audio = context.read<Narration>();
  late final nav = context.read<AppNavigation>();
  late int part = widget.part;
  List<int> get times => recordings[widget.id].minutes;
  List<String> get contents => tracks[widget.id];
  void load(int i) {
    part = i.clamp(0, times.length - 1);
    audio.load(widget.id, part, times[part] * 60);
  }

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) load(widget.part);
    });
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed) audio.pause();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  void choose() {
    audio.pause();
    unawaited(
      sheet(
        context,
        widget.id >= 3 ? 'Episodes' : 'Chapters',
        Column(
          children: [
            for (final (i, title) in contents.indexed)
              option(
                context,
                title,
                Icons.headphones,
                () => load(i),
                selected: i == part,
              ),
          ],
        ),
      ),
    );
  }

  void settings() {
    audio.pause();
    nav.go(Destination.sound, id: widget.id);
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final n = context.watch<Narration>();
    final id = widget.id;
    final title = recordings[id].title;
    final kind = id >= 3 ? 'Episode' : 'Chapter';
    return CallbackShortcuts(
      bindings: {const SingleActivator(LogicalKeyboardKey.space): audio.toggle},
      child: Stack(
        fit: StackFit.expand,
        children: [
          Light(id, audio: true, dim: .28),
          Padding(
            padding: EdgeInsets.fromLTRB(
              d.gutter,
              d.top + 6,
              d.gutter,
              d.bottom + 8,
            ),
            child: Column(
              children: [
                Row(
                  children: [
                    circle('Back', Icons.chevron_left, () {
                      audio.pause();
                      nav.back();
                    }, size: d.couch ? 68 : 44),
                    Expanded(
                      child: Press(
                        'Contents',
                        choose,
                        Center(
                          child: DisclosureLabel(
                            '$kind ${part + 1}  ·  ${contents[part]}',
                            d.meta,
                          ),
                        ),
                      ),
                    ),
                    circle(
                      'Bookmark',
                      n.marked ? Icons.bookmark : Icons.bookmark_border,
                      n.mark,
                      size: d.couch ? 68 : 44,
                      tint: n.marked ? gold : white,
                    ),
                  ],
                ),
                Expanded(
                  child: Center(
                    child: SingleChildScrollView(
                      child: _ListeningTitle(d, id, title),
                    ),
                  ),
                ),
                _Transport(d, n, settings),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _ListeningTitle extends StatelessWidget {
  const _ListeningTitle(this.d, this.id, this.title);
  final Display d;
  final int id;
  final String title;
  @override
  Widget build(BuildContext context) {
    final size = d.couch
        ? 292.0
        : d.short
        ? 90.0
        : d.h <= 640
        ? 124.0
        : d.wide
        ? 201.0
        : d.split
        ? 253.0
        : 170.0;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Album(id, size),
        if (!d.short) ...[
          gap(15),
          text(title, d.titleSize, book: true, align: TextAlign.center),
        ],
      ],
    );
  }
}

String clock(int s) => '${s ~/ 60}:${(s % 60).toString().padLeft(2, "0")}';

class _Transport extends StatelessWidget {
  const _Transport(this.d, this.n, this.settings);
  final Display d;
  final Narration n;
  final VoidCallback settings;
  @override
  Widget build(BuildContext context) {
    final size = d.couch ? 88.0 : 48.0;
    return ConstrainedBox(
      constraints: BoxConstraints(maxWidth: d.couch ? 1100 : 700),
      child: Column(
        children: [
          Row(
            children: [
              text(clock(n.seconds), d.meta, color: muted),
              Expanded(
                child: ReaderSlider(
                  value: n.progress,
                  onChanged: (v) => n.seek((v * n.length).round()),
                  semanticFormatterCallback: (v) =>
                      clock((v * n.length).round()),
                ),
              ),
              text(clock(n.length), d.meta, color: muted),
            ],
          ),
          FittedBox(
            fit: BoxFit.scaleDown,
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Press(
                  'Narration speed',
                  () => n.change(() => n.rate = (n.rate + 1) % rates.length),
                  SizedBox.square(
                    dimension: size,
                    child: Center(child: text(rates[n.rate], d.meta)),
                  ),
                ),
                circle(
                  'Back a phrase',
                  Icons.replay_10,
                  () => n.seek(n.seconds - 10),
                  size: size,
                  flat: true,
                ),
                gap(8),
                circle(
                  n.playing ? 'Pause' : 'Play',
                  n.playing ? Icons.pause : Icons.play_arrow,
                  n.toggle,
                  first: true,
                  primary: true,
                  size: size * 1.25,
                ),
                gap(8),
                circle(
                  'Next phrase',
                  Icons.forward_10,
                  () => n.seek(n.seconds + 10),
                  size: size,
                  flat: true,
                ),
                circle(
                  'Playback settings',
                  Icons.more_horiz,
                  settings,
                  size: size,
                  flat: true,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class SoundOptions extends StatelessWidget {
  const SoundOptions(this.d, {super.key, this.timer = false});
  final Display d;
  final bool timer;
  @override
  Widget build(BuildContext context) {
    final n = context.watch<Narration>(), nav = context.read<AppNavigation>();
    if (timer) {
      return ToolPage(
        d,
        'Playback',
        'Sleep timer',
        'Playback fades out before it stops.',
        icon: Icons.hourglass_empty,
        controls: [
          for (final (i, label) in sleeps.indexed)
            ToolRow(
              d,
              label,
              () => n.setTimer(i),
              checked: n.sleep == i,
              first: i == 0,
            ),
          action('Done', Icons.check, nav.back, primary: true, tv: d.couch),
        ],
      );
    }
    return ToolPage(
      d,
      'Playback',
      'Make it sound right',
      'Sample narration · Audio off',
      icon: Icons.headphones,
      controls: [
        OptionDial(
          d,
          'Narrator',
          voices,
          n.voice,
          (i) => n.change(() => n.voice = i),
        ),
        OptionDial(
          d,
          'Speed',
          rates,
          n.rate,
          (i) => n.change(() => n.rate = i),
        ),
        OptionDial(
          d,
          'Soundtrack',
          music,
          n.track,
          (i) => n.change(() => n.track = i),
        ),
        ToolRow(
          d,
          'Sleep timer',
          () => nav.go(Destination.timer),
          value: sleeps[n.sleep],
          icon: Icons.hourglass_bottom,
        ),
        ToolRow(
          d,
          'Watch',
          () => nav.go(Destination.wrist),
          subtitle: 'Preview a smaller controller',
          icon: Icons.watch_outlined,
        ),
        ToolRow(
          d,
          'Car',
          () => nav.go(Destination.drive),
          subtitle: 'Large playback controls',
          icon: Icons.directions_car_outlined,
        ),
      ],
    );
  }
}
