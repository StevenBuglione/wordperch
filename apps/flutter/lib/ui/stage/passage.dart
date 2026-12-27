import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/spoken_echo.dart';
import 'glide.dart';
import 'keys.dart';
import 'look.dart';
import 'passage_painter.dart';

class PassagePicture extends StatefulWidget {
  const PassagePicture({
    required this.heading,
    required this.words,
    required this.quote,
    required this.lifted,
    required this.lit,
    this.echo,
    this.echoFrom,
    super.key,
  });
  final String heading, words, quote, lit;
  final bool lifted;
  final String? echo, echoFrom;

  @override
  State<PassagePicture> createState() => _PassagePictureState();
}

class _PassagePictureState extends State<PassagePicture>
    with TickerProviderStateMixin {
  late final glide = Glide<Object>(this);
  PassageType? set;
  bool started = false;
  ValueListenable<String>? said;
  Set<int> marked = const {};

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    set?.dispose();
    set = null;
    final now = StageScope.of(context).said;
    if (now != said) {
      said?.removeListener(_hear);
      said = now?..addListener(_hear);
    }
    if (started) return;
    started = true;
    _aim(fresh: true);
  }

  @override
  void didUpdateWidget(PassagePicture old) {
    super.didUpdateWidget(old);
    if (old.quote != widget.quote ||
        old.words != widget.words ||
        old.echo != widget.echo) {
      set?.dispose();
      set = null;
    }
    _aim();
  }

  @override
  void dispose() {
    said?.removeListener(_hear);
    set?.dispose();
    glide.dispose();
    super.dispose();
  }

  void _hear() {
    if (!widget.lifted || widget.lit.isNotEmpty || widget.quote.isEmpty) return;
    final next = spokenEcho(widget.quote, said?.value ?? '');
    if (setEquals(next, marked)) return;
    setState(() => _aim(heard: true));
  }

  void _aim({bool fresh = false, bool heard = false}) {
    final words = widget.quote.split(' ');
    marked = widget.lit.isNotEmpty || !widget.lifted
        ? markedWords(words, widget.lit)
        : spokenEcho(widget.quote, said?.value ?? '');
    glide.move(
      {
        'page': 1,
        'dim': widget.quote.isEmpty ? 0 : 1,
        'lift': widget.lifted ? 1 : 0,
        'echo': widget.echo == null ? 0 : 1,
        for (var i = 0; i < words.length; i++)
          i: marked.isEmpty || marked.contains(i) ? 1 : .34,
        'mark': marked.isEmpty ? 0 : 1,
        for (var i = 0; i < words.length; i++) (i,): marked.contains(i) ? 1 : 0,
      },
      entering: fresh ? const {'page': 0, 'dim': 0, 'lift': 0} : const {},
      waits: fresh ? const {'dim': .45} : const {},
      still:
          StageScope.of(context).still ||
          fresh && StageScope.of(context).settled,
      time: Duration(
        milliseconds: fresh
            ? 1500
            : heard
            ? 620
            : 1050,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final scaler = MediaQuery.textScalerOf(context);
    return LayoutBuilder(
      builder: (context, box) {
        final size = box.biggest;
        final ready = set?.size == size
            ? set!
            : set = (() {
                set?.dispose();
                return PassageType(
                  look: scope.look,
                  size: size,
                  scaler: scaler,
                  heading: widget.heading,
                  words: widget.words,
                  quote: widget.quote,
                  echo: widget.echo,
                  echoFrom: widget.echoFrom,
                );
              })();
        final pan = ready.pan((i) => marked.contains(i) ? 1 : 0);
        scope.anchors.put('quote', (
          box: ready.quoteAnchor.box.translate(0, pan),
          text: ready.quoteAnchor.text,
          style: ready.quoteAnchor.style,
          wide: ready.quoteAnchor.wide,
        ));
        final ask = scope.asks
            ? () => scope.touch('quote', null, scope.copy.whatHappens)
            : null;
        return Semantics(
          container: true,
          label: ready.words.map((word) => word.text).join(' '),
          hint: ask == null ? null : scope.copy.whatHappens,
          button: ask != null,
          onTap: ask,
          child: StageKeys(
            press: ask,
            radius: 20,
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              excludeFromSemantics: true,
              onTapUp: !scope.asks
                  ? null
                  : (event) {
                      final word = ready.wordAt(
                        event.localPosition.translate(
                          0,
                          widget.lifted ? -pan : 0,
                        ),
                        lifted: widget.lifted,
                      );
                      if (word == null) return;
                      final plain = word.replaceAll(
                        RegExp(r'[^\p{L}\p{N}’-]', unicode: true),
                        '',
                      );
                      scope.touch('word:$plain', plain, scope.copy.what(plain));
                    },
              child: RepaintBoundary(
                child: CustomPaint(
                  size: size,
                  painter: PassagePainter(
                    ready,
                    glide,
                    scope.look,
                    carried: scope.carried == 'quote',
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

Set<int> markedWords(List<String> words, String lit) {
  String bare(String word) => word.toLowerCase().replaceAll(
    RegExp(r'[^\p{L}\p{N}’-]', unicode: true),
    '',
  );
  final wanted = [
    for (final word in lit.split(' '))
      if (bare(word).isNotEmpty) bare(word),
  ];
  if (wanted.isEmpty) return const {};
  final given = [for (final word in words) bare(word)];
  for (var i = 0; i + wanted.length <= given.length; i++) {
    var same = 0;
    while (same < wanted.length && given[i + same] == wanted[same]) {
      same++;
    }
    if (same == wanted.length) {
      return {for (var k = 0; k < same; k++) i + k};
    }
  }
  return const {};
}

double quoteSize(int length) => length <= 60
    ? 46
    : length <= 100
    ? 40
    : length <= 170
    ? 33
    : length <= 260
    ? 28
    : 24;

double heroSize(int length) => length <= 40
    ? 68
    : length <= 100
    ? 58
    : length <= 170
    ? 46
    : length <= 260
    ? 36
    : 28;

double balanced(double wide, double Function(double wide) tall) {
  final whole = tall(wide);
  var least = wide * .5, most = wide;
  for (var i = 0; i < 7; i++) {
    final middle = (least + most) / 2;
    if (tall(middle) > whole + .5) {
      least = middle;
    } else {
      most = middle;
    }
  }
  return most;
}

double fitted(
  double wanted,
  double room,
  double Function(double) tall, {
  double least = 18,
}) {
  var size = wanted;
  while (size > least && tall(size) > room) {
    size -= math.max(1, size * .06);
  }
  return size;
}
