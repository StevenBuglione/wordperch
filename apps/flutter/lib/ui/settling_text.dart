import 'dart:math' as math;

import 'package:flutter/widgets.dart';

class SettlingText extends StatefulWidget {
  const SettlingText(
    this.words, {
    required this.style,
    this.align = WrapAlignment.start,
    super.key,
  });
  final String words;
  final TextStyle style;
  final WrapAlignment align;

  @override
  State<SettlingText> createState() => _SettlingTextState();
}

class _SettlingTextState extends State<SettlingText> {
  List<String> words = const [];
  int settled = 0;

  @override
  void initState() {
    super.initState();
    words = _split(widget.words);
  }

  static List<String> _split(String line) =>
      line.trim().split(RegExp(r'\s+')).where((w) => w.isNotEmpty).toList();

  @override
  void didUpdateWidget(SettlingText old) {
    super.didUpdateWidget(old);
    if (old.words == widget.words) return;
    final next = _split(widget.words);
    var same = 0;
    while (same < words.length && same < next.length) {
      if (words[same] != next[same]) break;
      same++;
    }
    settled = same;
    words = next;
  }

  @override
  Widget build(BuildContext context) {
    final still = MediaQuery.disableAnimationsOf(context);
    final scaler = MediaQuery.textScalerOf(context);
    final space = scaler.scale(widget.style.fontSize!) * .235;
    return Semantics(
      label: widget.words,
      child: ExcludeSemantics(
        child: Wrap(
          alignment: widget.align,
          spacing: space,
          children: [
            for (final (i, word) in words.indexed)
              TweenAnimationBuilder<double>(
                key: ValueKey(i),
                tween: Tween(begin: 0, end: 1),
                duration: still
                    ? Duration.zero
                    : Duration(
                        milliseconds:
                            380 + math.min(8, math.max(0, i - settled)) * 45,
                      ),
                curve: Curves.easeOutCubic,
                builder: (context, t, child) => t == 1
                    ? child!
                    : Transform.translate(
                        offset: Offset(0, 9 * (1 - t)),
                        child: Opacity(opacity: t, child: child),
                      ),
                child: Text(word, style: widget.style),
              ),
          ],
        ),
      ),
    );
  }
}
