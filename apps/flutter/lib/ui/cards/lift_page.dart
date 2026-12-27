import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../hand_speed.dart';
import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../typography.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';
import 'vignette.dart';

const _ink = Color(0xffece4da);

class LiftPage extends StatefulWidget {
  const LiftPage({
    required this.heading,
    required this.parts,
    required this.hints,
    required this.lifted,
    required this.line,
    required this.voice,
    required this.lift,
    required this.step,
    required this.speak,
    this.quiet = false,
    super.key,
  });
  final String heading, voice;
  final List<Fields> parts, hints;
  final bool lifted, quiet;
  final int line;
  final ValueChanged<bool> lift;
  final ValueChanged<int> step;
  final ValueChanged<String> speak;
  @override
  State<LiftPage> createState() => _LiftPageState();
}

class _LiftPageState extends State<LiftPage>
    with SingleTickerProviderStateMixin {
  late final rise = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 780),
    value: widget.lifted ? 1 : 0,
  );
  final taps = <TapGestureRecognizer>[];
  Fields? hint;
  double pull = 0;

  Fields get source =>
      widget.parts.where((p) => p.flag('lift')).firstOrNull ?? const {};
  List<String> get sentences => source.words('sentences');

  @override
  void didUpdateWidget(LiftPage old) {
    super.didUpdateWidget(old);
    if (old.lifted == widget.lifted) return;
    hint = null;
    if (widget.lifted) {
      rise.forward();
    } else {
      rise.reverse();
    }
  }

  @override
  void dispose() {
    rise.dispose();
    for (final t in taps) {
      t.dispose();
    }
    super.dispose();
  }

  List<InlineSpan> spans(String text) {
    final result = <InlineSpan>[];
    var rest = text;
    while (rest.isNotEmpty) {
      Fields? next;
      var at = rest.length;
      for (final h in widget.hints) {
        final i = rest.indexOf(h.text('words'));
        if (i >= 0 && i < at) {
          at = i;
          next = h;
        }
      }
      if (at > 0) result.add(TextSpan(text: rest.substring(0, at)));
      if (next == null) break;
      final found = next;
      final words = found.text('words');
      final tap = TapGestureRecognizer()
        ..onTap = () {
          Haptics.selection();
          setState(() => hint = hint == found ? null : found);
        };
      taps.add(tap);
      result.add(
        TextSpan(
          text: words,
          recognizer: tap,
          style: const TextStyle(
            decoration: TextDecoration.underline,
            decorationStyle: TextDecorationStyle.dotted,
            decorationColor: Color(0xffff9a7a),
            decorationThickness: 2,
          ),
        ),
      );
      rest = rest.substring(at + words.length);
    }
    return result;
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    for (final t in taps) {
      t.dispose();
    }
    taps.clear();
    final body = type(20, book: true, color: _ink, height: 1.55, optical: true);
    return ColoredBox(
      color: const Color(0xff120f0e),
      child: AnimatedBuilder(
        animation: rise,
        builder: (context, _) {
          final t = Curves.easeInOutCubic.transform(rise.value);
          return Stack(
            fit: StackFit.expand,
            children: [
              ImageFiltered(
                enabled: t > .02,
                imageFilter: ui.ImageFilter.blur(sigmaX: 9 * t, sigmaY: 9 * t),
                child: Opacity(
                  opacity: 1 - .62 * t,
                  child: Transform.scale(
                    scale: 1 - .05 * t,
                    child: ListView(
                      physics: t > 0
                          ? const NeverScrollableScrollPhysics()
                          : null,
                      padding: EdgeInsets.fromLTRB(
                        26,
                        safe.top + 66,
                        26,
                        safe.bottom + 130,
                      ),
                      children: [
                        Text(
                          widget.heading,
                          style: type(
                            30,
                            book: true,
                            color: _ink,
                            weight: FontWeight.w500,
                            optical: true,
                          ),
                        ),
                        const SizedBox(height: 22),
                        for (final part in widget.parts)
                          part.flag('lift')
                              ? Opacity(
                                  opacity: t > .02 ? 0 : 1,
                                  child: _grip(
                                    Text.rich(
                                      TextSpan(
                                        style: body,
                                        children: spans(sentences.join(' ')),
                                      ),
                                    ),
                                  ),
                                )
                              : Padding(
                                  padding: const EdgeInsets.symmetric(
                                    vertical: 10,
                                  ),
                                  child: Text(part.text('text'), style: body),
                                ),
                      ],
                    ),
                  ),
                ),
              ),
              if (t > .02) _lifted(t, safe),
              if (hint != null && t < .02) _hint(hint!, safe),
              if (hint == null && t < .02 && !widget.quiet)
                Positioned(
                  left: 0,
                  right: 0,
                  bottom: 0,
                  child: Entrance(
                    delay: 700,
                    child: Container(
                      padding: EdgeInsets.fromLTRB(
                        40,
                        60,
                        40,
                        safe.bottom + 20,
                      ),
                      decoration: const BoxDecoration(
                        gradient: LinearGradient(
                          begin: Alignment.topCenter,
                          end: Alignment.bottomCenter,
                          colors: [Color(0x00120f0e), Color(0xff120f0e)],
                          stops: [0, .55],
                        ),
                      ),
                      child: BigButton(
                        'Lift this passage',
                        () => widget.lift(true),
                      ),
                    ),
                  ),
                ),
            ],
          );
        },
      ),
    );
  }

  Widget _grip(Widget child) => Ambient(
    seconds: 4,
    child: child,
    builder: (context, turn, child) => HandDetector(
      onLongPress: () {
        Haptics.open();
        widget.lift(true);
      },
      onVerticalDragUpdate: widget.lifted ? null : _pull,
      onVerticalDragEnd: _drop,
      child: Transform.translate(
        offset: Offset(0, pull),
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Positioned.fill(
              left: -14,
              right: -14,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(18),
                  color: Color.lerp(
                    const Color(0x12ff9a7a),
                    const Color(0x26ff9a7a),
                    (wave(turn) + 1) / 2,
                  ),
                ),
              ),
            ),
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 10),
              child: child,
            ),
          ],
        ),
      ),
    ),
  );

  void _pull(DragUpdateDetails d) {
    setState(() => pull = (pull + d.delta.dy * .55).clamp(-70, 30));
    if (pull < -44) {
      Haptics.open();
      setState(() => pull = 0);
      widget.lift(true);
    }
  }

  void _drop(DragEndDetails _) => setState(() => pull = 0);

  Widget _lifted(double t, EdgeInsets safe) {
    final line = widget.line.clamp(0, sentences.length - 1);
    final below = switch (widget.voice) {
      'Plain' => source.words('plain'),
      'Closer' => source.words('closer'),
      _ => source.words('notes'),
    }.elementAtOrNull(line);
    return Positioned(
      left: 12,
      right: 12,
      top: safe.top + 56,
      bottom: safe.bottom + (widget.quiet ? 176 : 10),
      child: Opacity(
        opacity: (t * 3).clamp(0, 1),
        child: Transform.translate(
          offset: Offset(0, 90 * (1 - t)),
          child: Transform.scale(
            scale: .9 + .1 * t,
            child: HandDetector(
              onVerticalDragEnd: (d) {
                if ((d.primaryVelocity ?? 0) > 300) widget.lift(false);
              },
              child: Container(
                clipBehavior: Clip.antiAlias,
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(34),
                  color: const Color(0xff1f1917),
                  border: Border.all(color: const Color(0x2effe3cc)),
                  boxShadow: const [
                    BoxShadow(
                      color: Color(0xcc000000),
                      blurRadius: 60,
                      offset: Offset(0, 30),
                    ),
                  ],
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Expanded(
                      child: Semantics(
                        button: true,
                        label: 'Next sentence',
                        child: GestureDetector(
                          behavior: HitTestBehavior.opaque,
                          onTapUp: (d) {
                            final back = d.localPosition.dx < 110;
                            Haptics.selection();
                            widget.step(
                              (line + (back ? -1 : 1)) % sentences.length,
                            );
                          },
                          child: Vignette(source['scene'], step: line),
                        ),
                      ),
                    ),
                    Padding(
                      padding: const EdgeInsets.fromLTRB(22, 18, 22, 0),
                      child: AnimatedSwitcher(
                        duration: motion(context, 360),
                        child: Column(
                          key: ValueKey('$line ${widget.voice}'),
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            SizedBox(
                              width: double.infinity,
                              child: Text(
                                sentences.elementAtOrNull(line) ?? '',
                                style: type(
                                  19,
                                  book: true,
                                  color: _ink,
                                  height: 1.4,
                                  optical: true,
                                ),
                              ),
                            ),
                            const SizedBox(height: 9),
                            Text(
                              below ?? '',
                              style: type(
                                15.5,
                                color: const Color(0xffffb79b),
                                height: 1.4,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                    if (!widget.quiet) ...[
                      _steps(line),
                      Padding(
                        padding: const EdgeInsets.fromLTRB(16, 4, 16, 16),
                        child: _voices(),
                      ),
                    ] else
                      const SizedBox(height: 22),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _steps(int line) => LayoutBuilder(
    builder: (context, box) {
      void pick(double dx) {
        final next = (dx / box.maxWidth * sentences.length).floor().clamp(
          0,
          sentences.length - 1,
        );
        if (next == line) return;
        Haptics.selection();
        widget.step(next);
      }

      return Semantics(
        slider: true,
        label: 'Sentence',
        value: '${line + 1} of ${sentences.length}',
        onIncrease: () => widget.step((line + 1) % sentences.length),
        onDecrease: () => widget.step((line - 1) % sentences.length),
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: (d) => pick(d.localPosition.dx),
          onHorizontalDragUpdate: (d) => pick(d.localPosition.dx),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 22),
            child: Row(
              spacing: 6,
              children: [
                for (var i = 0; i < sentences.length; i++)
                  Expanded(
                    child: AnimatedContainer(
                      duration: motion(context, 240),
                      height: i == line ? 7 : 4,
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(6),
                        color: i <= line
                            ? const Color(0xffffb79b)
                            : const Color(0x30ffffff),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
      );
    },
  );

  Widget _voices() => Container(
    height: 48,
    padding: const EdgeInsets.all(4),
    decoration: BoxDecoration(
      color: const Color(0x1fffffff),
      borderRadius: BorderRadius.circular(26),
    ),
    child: Row(
      children: [
        for (final name in ['What’s happening', 'Plain', 'Closer'])
          Expanded(
            flex: name.length > 8 ? 7 : 4,
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: () {
                Haptics.selection();
                widget.speak(name);
              },
              child: AnimatedContainer(
                duration: motion(context, 220),
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  color: widget.voice == name
                      ? const Color(0x33ffffff)
                      : const Color(0x00ffffff),
                  borderRadius: BorderRadius.circular(22),
                ),
                child: Text(name, style: type(14.5, weight: FontWeight.w600)),
              ),
            ),
          ),
      ],
    ),
  );

  Widget _hint(Fields h, EdgeInsets safe) => Positioned(
    left: 14,
    right: 14,
    bottom: safe.bottom + 12,
    child: Entrance(
      key: ValueKey(h.text('title')),
      child: GestureDetector(
        onTap: () => setState(() => hint = null),
        child: GlassSurface(
          radius: 28,
          overArtwork: true,
          child: Padding(
            padding: const EdgeInsets.all(18),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 15,
              children: [
                h.text('kind') == 'person'
                    ? Medallion(
                        letter: h.text('title').split(' ').last[0],
                        color: hueFor(h.text('title')),
                        dark: true,
                      )
                    : SizedBox(
                        width: 56,
                        height: 62,
                        child: ThingIcon(h.text('thing', 'book')),
                      ),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 5,
                    children: [
                      Text(
                        h.text('title'),
                        style: type(18, weight: FontWeight.w700),
                      ),
                      Text(
                        h.text('text'),
                        style: type(
                          15.5,
                          color: const Color(0xffe0d9dd),
                          height: 1.4,
                        ),
                      ),
                      Text(
                        h.text('source'),
                        style: type(13.5, color: cardQuiet),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    ),
  );
}
