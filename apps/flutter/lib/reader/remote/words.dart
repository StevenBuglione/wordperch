import 'dart:math' as math;

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/word_lookup.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../i18n/language.dart';
import 'passage.dart';

class RemoteWords extends StatefulWidget {
  const RemoteWords(
    this.lines, {
    required this.height,
    required this.turn,
    required this.look,
    super.key,
  });
  final TvLines lines;
  final double height;
  final VoidCallback turn;
  final Future<void> Function(PickedWord word) look;

  static const sizes = [27.0, 24.0, 21.0, 18.0];

  @override
  State<RemoteWords> createState() => _RemoteWordsState();
}

class _RemoteWordsState extends State<RemoteWords> {
  PickedWord? _picked;

  TvLines get lines => widget.lines;

  Future<void> _look(PickedWord word) async {
    if (_picked != null) return;
    Haptics.selection();
    setState(() => _picked = word);
    await widget.look(word);
    if (mounted) setState(() => _picked = null);
  }

  Future<void> _choose() async {
    final seen = <String>{};
    final words = [
      for (final match in RegExp(
        r"[\p{L}][\p{L}'’-]{2,}",
        unicode: true,
      ).allMatches(lines.said))
        if (lines.wordAt(lines.now.start + match.start) case final word?
            when seen.add(word.text.toLowerCase()))
          word,
    ];
    final chosen = await showGlassMenu<PickedWord>(
      context,
      dismiss: context.words.commonClose,
      items: [
        for (final word in words) GlassMenuItem(word, word.text, Icons.search),
      ],
    );
    if (chosen != null && mounted) await _look(chosen);
  }

  TextStyle _style(double size, {double strength = 1}) => type(
    size,
    book: true,
    height: 1.36,
    color: Tones.of(context).ink.withValues(alpha: strength),
  );

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final scaler = MediaQuery.textScalerOf(context);
      final now = _measured(scaler, box.maxWidth);
      final room = math.max(0.0, (widget.height - now.height) / 2 - 18);
      return SizedBox(
        height: widget.height,
        width: double.infinity,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          excludeFromSemantics: true,
          onTap: widget.turn,
          child: Stack(
            children: [
              if (lines.before != null)
                _near(lines.part(lines.before), room, top: true),
              Align(
                alignment: now.height > widget.height
                    ? Alignment.topCenter
                    : Alignment.center,
                child: SingleChildScrollView(
                  physics: now.height > widget.height
                      ? null
                      : const NeverScrollableScrollPhysics(),
                  child: _Arrives(
                    key: ValueKey((lines.href, lines.now)),
                    child: _now(context, now),
                  ),
                ),
              ),
              if (lines.after != null)
                _near(lines.part(lines.after), room, top: false),
            ],
          ),
        ),
      );
    },
  );

  TextPainter _measured(TextScaler scaler, double width) {
    late TextPainter painter;
    for (final size in RemoteWords.sizes) {
      painter = TextPainter(
        text: TextSpan(text: lines.said, style: _style(size)),
        textDirection: TextDirection.ltr,
        textScaler: scaler,
      )..layout(maxWidth: width);
      if (painter.height <= widget.height * .66) break;
      if (size != RemoteWords.sizes.last) painter.dispose();
    }
    return painter;
  }

  Widget _near(String words, double room, {required bool top}) {
    const size = 21.0;
    final line = MediaQuery.textScalerOf(context).scale(size) * 1.36;
    final fits = (room / line).floor().clamp(0, 2);
    if (fits == 0) return const SizedBox.shrink();
    return Positioned(
      left: 0,
      right: 0,
      top: top ? 0 : null,
      bottom: top ? null : 0,
      height: room,
      child: ExcludeSemantics(
        child: Align(
          alignment: top ? Alignment.bottomLeft : Alignment.topLeft,
          child: Text(
            words,
            maxLines: fits,
            overflow: TextOverflow.ellipsis,
            style: _style(size, strength: .42),
          ),
        ),
      ),
    );
  }

  Widget _now(BuildContext context, TextPainter painter) {
    final w = context.words;
    return Semantics(
      label: '${w.tvRemoteOnTvNow}. ${lines.said}',
      customSemanticsActions: {
        CustomSemanticsAction(label: w.remoteLookUp): _choose,
      },
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        excludeFromSemantics: true,
        onTapUp: (at) => _tap(painter, at.localPosition),
        onLongPressStart: (at) => _tap(painter, at.localPosition),
        child: CustomPaint(
          size: painter.size,
          painter: RemoteWordsPainter(
            painter,
            _picked == null
                ? null
                : (
                    start: _picked!.range.start - lines.now.start,
                    end: _picked!.range.end - lines.now.start,
                  ),
            Tones.of(context).ink.withValues(alpha: .24),
          ),
        ),
      ),
    );
  }

  void _tap(TextPainter painter, Offset at) {
    final offset = painter.getPositionForOffset(at).offset;
    for (final near in [offset, offset - 1]) {
      if (near < 0) continue;
      final word = lines.wordAt(lines.now.start + near);
      if (word == null) continue;
      final hit = painter
          .getBoxesForSelection(
            TextSelection(
              baseOffset: word.range.start - lines.now.start,
              extentOffset: word.range.end - lines.now.start,
            ),
          )
          .any((box) => box.toRect().inflate(8).contains(at));
      if (hit) {
        _look(word).ignore();
        return;
      }
    }
    widget.turn();
  }
}

class RemoteWordsPainter extends CustomPainter {
  RemoteWordsPainter(this.words, this.picked, this.light);
  final TextPainter words;
  final ({int start, int end})? picked;
  final Color light;

  @override
  void paint(Canvas canvas, Size size) {
    if (picked case final picked?) {
      final boxes = words.getBoxesForSelection(
        TextSelection(baseOffset: picked.start, extentOffset: picked.end),
      );
      for (final box in boxes) {
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            box.toRect().inflate(3),
            const Radius.circular(6),
          ),
          Paint()..color = light,
        );
      }
    }
    words.paint(canvas, Offset.zero);
  }

  @override
  bool shouldRepaint(RemoteWordsPainter old) =>
      old.words.text != words.text ||
      old.words.size != words.size ||
      old.picked != picked ||
      old.light != light;
}

class _Arrives extends StatelessWidget {
  const _Arrives({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 1, end: 0),
    duration: motion(context, 380),
    curve: Curves.easeOutCubic,
    child: child,
    builder: (_, value, child) => Opacity(
      opacity: 1 - .5 * value,
      child: Transform.translate(offset: Offset(0, 22 * value), child: child),
    ),
  );
}
