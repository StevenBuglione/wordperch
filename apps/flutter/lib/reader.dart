import 'package:provider/provider.dart';
import 'app/navigation.dart';
import 'app/destination.dart';
import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'books.dart';
import 'kit.dart';
import 'presets.dart';
import 'bridge.dart' if (dart.library.js_interop) 'bridge_web.dart';

class Reader extends StatefulWidget {
  const Reader(
    this.d,
    this.data,
    this.open,
    this.back, {
    super.key,
    this.playing = false,
    this.startPage = false,
  });
  final Display d;
  final Session data;
  final Open open;
  final VoidCallback back;
  final bool playing, startPage;
  @override
  State<Reader> createState() => _ReaderState();
}

class _ReaderState extends State<Reader> {
  Session get data => widget.data;
  late final words = data.text.split(' ');
  Timer? timer;
  bool get active => timer != null;
  late bool page = widget.startPage;
  double zoom = 0;
  double drag = 0;
  int start = 0;
  final stage = FocusNode();
  @override
  void initState() {
    super.initState();
    if (widget.playing) {
      data.word = 20.clamp(0, words.length - 1);
      run();
    }
  }

  @override
  void dispose() {
    timer?.cancel();
    stage.dispose();
    super.dispose();
  }

  void run() {
    if (data.word >= words.length - 1) data.word = 0;
    timer = Timer.periodic(Duration(milliseconds: (60000 / data.wpm).round()), (
      _,
    ) {
      if (data.word >= words.length - 1) {
        toggle();
        return;
      }
      setState(() => data.word++);
    });
    stage.requestFocus();
  }

  void toggle() {
    setState(() {
      if (active) {
        timer!.cancel();
        timer = null;
      } else {
        run();
      }
    });
    report(active ? 'playing' : 'reader');
  }

  void seek(int n) {
    if (active) toggle();
    setState(() => data.word = n.clamp(0, words.length - 1));
  }

  void speed(int n) => setState(() => data.wpm = n.clamp(150, 900));
  Widget pivot(Display d) {
    final word = words[data.word];
    final index = switch (word.length) {
      <= 1 => 0,
      <= 5 => 1,
      <= 9 => 2,
      <= 13 => 3,
      _ => 4,
    };
    final style = type(
      (d.couch
              ? 108
              : d.short
              ? 46
              : d.split
              ? 76
              : 52) +
          zoom,
      book: true,
    );
    final p = TextPainter(textDirection: TextDirection.ltr);
    double measure(String str) {
      p.text = TextSpan(text: str, style: style);
      p.layout();
      return p.width;
    }

    final a = word.substring(0, index),
        b = word[index],
        c = word.substring(index + 1);
    final width = measure(word), point = measure(a) + measure(b) / 2;
    p.dispose();
    final center = d.mobile && !d.short ? d.w * .39 : d.w * .5;
    final left = (center - point).clamp(
      12.0,
      (d.w - width - 12).clamp(12.0, d.w),
    );
    return Padding(
      padding: EdgeInsets.only(left: left, right: 12),
      child: Align(
        alignment: Alignment.centerLeft,
        child: FittedBox(
          fit: BoxFit.scaleDown,
          child: Text.rich(
            TextSpan(
              style: style,
              children: [
                TextSpan(text: a),
                TextSpan(
                  text: b,
                  style: const TextStyle(color: gold),
                ),
                TextSpan(text: c),
              ],
            ),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d, tv = d.couch;
    final bottom = d.bottom + (d.short ? 5 : 12);
    final edge = d.short
        ? 70.0
        : d.split
        ? d.w * .05
        : d.w < 380
        ? 12.0
        : 18.0;
    final label = tv
        ? 24.0
        : d.w < 380
        ? 14.0
        : 16.0;
    final progress = data.word / (words.length - 1);
    final control = tv
        ? 68.0
        : d.w < 380
        ? 40.0
        : 46.0;
    void ask() => widget.open(Scene.ask);
    void mode() => sheet(
      context,
      'Reading mode',
      Column(
        children: [
          option(
            context,
            'Focus',
            Icons.center_focus_strong_outlined,
            () => setState(() => page = false),
            selected: !page,
          ),
          option(
            context,
            'Page',
            Icons.menu_book,
            () => setState(() => page = true),
            selected: page,
          ),
          option(
            context,
            'Listen',
            Icons.headphones,
            () => context.read<AppNavigation>().go(
              Destination.listen,
              id: data.book,
            ),
          ),
        ],
      ),
    );
    void xray() => sheet(
      context,
      'X-Ray  ·  ${data.current.title}',
      Column(
        children: [
          text(
            data.book == 0
                ? 'Mara is the mapmaker’s daughter. Jory keeps watch at the river gate.'
                : data.current.summary,
            22,
            book: true,
          ),
          gap(18),
          option(
            context,
            'Ask about this book',
            Icons.chat_bubble_outline,
            ask,
          ),
        ],
      ),
    );
    void fonts() => sheet(
      context,
      'Type size',
      Column(
        children: [
          for (final i in [0, 6, 12])
            option(
              context,
              ['Standard', 'Large', 'Extra large'][i ~/ 6],
              Icons.text_fields,
              () => setState(() => zoom = i.toDouble()),
              selected: zoom == i,
            ),
        ],
      ),
    );
    void rates() => sheet(
      context,
      'Words per minute',
      Column(
        children: [
          for (final i in [200, 250, 300, 350, 400, 500, 600])
            option(
              context,
              '$i WPM',
              Icons.speed,
              () => speed(i),
              selected: data.wpm == i,
            ),
        ],
      ),
    );
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.space): toggle,
        if (active) ...{
          const SingleActivator(LogicalKeyboardKey.enter): toggle,
          const SingleActivator(LogicalKeyboardKey.select): toggle,
          const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
              seek(data.word + 1),
          const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
              seek(data.word - 1),
        },
      },
      child: Focus(
        focusNode: stage,
        autofocus: !tv || active,
        child: Stack(
          fit: StackFit.expand,
          children: [
            if (!active) Light(data.book, dim: .57),
            if (page && !active)
              Positioned.fill(
                top: d.top + 72,
                bottom: bottom + 132,
                child: Center(
                  child: SingleChildScrollView(
                    padding: EdgeInsets.symmetric(horizontal: edge),
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 730),
                      child: text(
                        data.text,
                        24 + zoom,
                        book: true,
                        height: 1.52,
                      ),
                    ),
                  ),
                ),
              )
            else
              Semantics(
                button: true,
                label: active ? 'Pause' : 'Play from word',
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: toggle,
                  onHorizontalDragStart: (_) {
                    drag = 0;
                    start = data.word;
                  },
                  onHorizontalDragUpdate: (e) {
                    drag += e.delta.dx;
                    seek(start - (drag / 18).round());
                  },
                  onVerticalDragStart: (_) {
                    drag = 0;
                    start = data.wpm;
                  },
                  onVerticalDragUpdate: (e) {
                    drag += e.delta.dy;
                    speed(start - (drag / 28).round() * 25);
                    if (active) {
                      timer!.cancel();
                      run();
                    }
                  },
                  child: ColoredBox(
                    color: active ? Colors.black : Colors.transparent,
                    child: Align(
                      alignment: Alignment.topCenter,
                      child: FractionallySizedBox(
                        heightFactor: d.short
                            ? 0.52
                            : d.h <= 640
                            ? 0.62
                            : .69,
                        child: pivot(d),
                      ),
                    ),
                  ),
                ),
              ),
            if (active)
              Positioned(
                left: d.w * .27,
                right: d.w * .27,
                bottom: bottom + 12,
                child: LinearProgressIndicator(
                  value: progress,
                  minHeight: tv ? 4 : 2.5,
                  color: gold,
                  backgroundColor: glass,
                ),
              )
            else ...[
              Positioned(
                left: edge,
                right: edge,
                top: d.top + 11,
                child: between([
                  circle(
                    'Close reader',
                    Icons.close,
                    widget.back,
                    size: control,
                  ),
                  circle(
                    'Bookmark',
                    data.marked ? Icons.bookmark : Icons.bookmark_border,
                    () => setState(() => data.marked = !data.marked),
                    size: control,
                    tint: data.marked ? gold : white,
                  ),
                ]),
              ),
              if (!page)
                Align(
                  alignment: Alignment(0, d.short ? 0.02 : 0),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      circle(
                        'Previous sentence',
                        Icons.replay_rounded,
                        () => seek(
                          words.lastIndexWhere(
                                (s) => s.endsWith('.'),
                                (data.word - 2).clamp(0, words.length - 1),
                              ) +
                              1,
                        ),
                        size: control * 1.13,
                      ),
                      gap(tv ? 38 : 18),
                      circle(
                        'Play',
                        Icons.play_arrow_rounded,
                        toggle,
                        size: tv
                            ? 112
                            : d.short
                            ? 65
                            : d.split
                            ? 82
                            : 70,
                        first: tv,
                      ),
                      gap(tv ? 38 : 18),
                      circle('Next sentence', Icons.refresh_rounded, () {
                        final end = words.indexWhere(
                          (s) => s.endsWith('.'),
                          data.word,
                        );
                        seek(end < 0 ? words.length - 1 : end + 1);
                      }, size: control * 1.13),
                    ],
                  ),
                ),
              Positioned(
                left: edge,
                right: edge,
                bottom: bottom,
                child: Column(
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              if (!d.short)
                                text(
                                  data.current.title,
                                  label * .82,
                                  lines: 1,
                                  color: muted,
                                ),
                              text(
                                data.book == 0
                                    ? chapters[data.chapter]
                                    : 'Chapter 1',
                                label * 1.28,
                                bold: true,
                                lines: 1,
                              ),
                            ],
                          ),
                        ),
                        if (!page) ...[
                          circle(
                            'Slower',
                            Icons.remove,
                            () => speed(data.wpm - 25),
                            size: control,
                            flat: true,
                          ),
                          Press(
                            'Reading speed',
                            rates,
                            SizedBox(
                              height: control,
                              child: Row(
                                children: [
                                  text('${data.wpm}', label * 1.12, bold: true),
                                  gap(5),
                                  text('WPM', label * .74, color: gold),
                                  const Icon(Icons.expand_more, size: 17),
                                ],
                              ),
                            ),
                          ),
                          circle(
                            'Faster',
                            Icons.add,
                            () => speed(data.wpm + 25),
                            size: control,
                            flat: true,
                          ),
                        ],
                      ],
                    ),
                    Row(
                      children: [
                        text('${(progress * 100).round()}%', label * .8),
                        Expanded(
                          child: Slider(
                            activeColor: gold,
                            inactiveColor: glass,
                            padding: const EdgeInsets.symmetric(
                              horizontal: 14,
                              vertical: 14,
                            ),
                            value: progress,
                            onChanged: (v) =>
                                seek((v * (words.length - 1)).round()),
                          ),
                        ),
                        text(
                          '${((words.length - data.word) * 60 / data.wpm).ceil()}s left',
                          label * .8,
                          color: muted,
                        ),
                      ],
                    ),
                    if (!d.short) gap(10),
                    FittedBox(
                      fit: BoxFit.scaleDown,
                      child: Container(
                        padding: const EdgeInsets.all(5),
                        decoration: pane(
                          fill: const Color(0x9919191d),
                          line: glass,
                        ),
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            action(
                              page ? 'Page' : 'Focus',
                              null,
                              mode,
                              tv: tv,
                              arrow: true,
                            ),
                            action(
                              'X-Ray',
                              Icons.auto_awesome_outlined,
                              xray,
                              tv: tv,
                              flat: true,
                            ),
                            circle(
                              'Text size',
                              Icons.text_fields,
                              fonts,
                              flat: true,
                              size: control,
                            ),
                            circle(
                              'Ask',
                              Icons.chat_bubble_outline,
                              ask,
                              flat: true,
                              size: control,
                            ),
                          ],
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}
