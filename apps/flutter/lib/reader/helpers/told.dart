import 'package:material_ui/material_ui.dart';

import '../../data/helpers.dart';
import '../../domain/helper_words.dart';
import '../../kit.dart';
import '../front/parts.dart' show quietOnTint;
import '../i18n/language.dart';

typedef TurnWord = void Function(BuildContext word, HelperTurn turn);

List<Told> allTold(
  List<HelperSentence> sentences,
  List<HelperSentence> also,
  double size,
  TurnWord turn,
) => [
  for (final sentence in sentences.isEmpty ? also : sentences)
    Told(sentence, size, turn: turn),
  if (sentences.isNotEmpty)
    for (final sentence in also) Told.aside(sentence, turn: turn),
];

class Told extends StatelessWidget {
  const Told(
    this.sentence,
    this.size, {
    this.turn,
    this.quiet = false,
    super.key,
  });
  const Told.aside(this.sentence, {this.turn, super.key})
    : size = 17,
      quiet = true;
  final HelperSentence sentence;
  final double size;
  final TurnWord? turn;
  final bool quiet;

  static const _rise = 1.46;

  TextSpan _span(BuildContext context) {
    final tone = Tones.of(context);
    return TextSpan(
      style:
          type(
            size,
            weight: quiet ? FontWeight.w400 : FontWeight.w600,
            height: _rise,
            tracking: -size * .016,
          ).copyWith(
            wordSpacing: size * .05,
            color: quiet ? quietOnTint(context) : tone.ink,
          ),
      children: [
        for (final word in sentence.words)
          TextSpan(
            text: heldTogether(word),
            style: switch (word.turn) {
              null => null,
              final turn when turn.lost ?? false => TextStyle(
                color: tone.canvas,
              ),
              _ => TextStyle(color: tone.accent),
            },
          ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => _Laid(
      sentence,
      _span(context),
      MediaQuery.textScalerOf(context),
      box.maxWidth,
      size,
      turn,
    ),
  );
}

class _Laid extends StatefulWidget {
  const _Laid(
    this.sentence,
    this.span,
    this.scaler,
    this.width,
    this.size,
    this.turn,
  );
  final HelperSentence sentence;
  final TextSpan span;
  final TextScaler scaler;
  final double width, size;
  final TurnWord? turn;

  @override
  State<_Laid> createState() => _LaidState();
}

class _LaidState extends State<_Laid> {
  late final _painter = TextPainter(textDirection: TextDirection.ltr);

  @override
  void dispose() {
    _painter.dispose();
    super.dispose();
  }

  double get _drawn => widget.scaler.scale(widget.size);

  List<(HelperTurn, Rect, bool)> _patches() {
    final patches = <(HelperTurn, Rect, bool)>[];
    var at = 0;
    for (final word in widget.sentence.words) {
      final shown = heldTogether(word);
      if (word.turn case final turn?) {
        final boxes = _painter.getBoxesForSelection(
          TextSelection(baseOffset: at, extentOffset: at + shown.length),
        );
        final lines = <int, Rect>{};
        for (final box in boxes) {
          final part = box.toRect();
          if (part.width <= 0) continue;
          final line = part.center.dy.round();
          lines[line] = lines[line]?.expandToInclude(part) ?? part;
        }
        for (final (i, line) in lines.values.indexed) {
          patches.add((
            turn,
            Rect.fromCenter(
              center: line.center,
              width: line.width + _drawn * .22,
              height: _drawn * 1.26,
            ),
            i == 0,
          ));
        }
      }
      at += shown.length;
    }
    return patches;
  }

  String _named(HelperTurn turn) {
    final said = widget.sentence.words
        .firstWhere((word) => word.turn == turn)
        .text;
    return turn.lost ?? false
        ? said
        : context.words.helpersWordNow(turn.title, said);
  }

  @override
  Widget build(BuildContext context) {
    _painter
      ..text = widget.span
      ..textScaler = widget.scaler
      ..layout(maxWidth: widget.width);
    final accent = Tones.of(context).accent;
    final patches = _patches();
    final act = widget.turn;
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: sentenceWords(widget.sentence),
      child: SizedBox(
        width: widget.width,
        height: _painter.height,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Positioned.fill(
              child: ExcludeSemantics(
                child: CustomPaint(
                  painter: _ToldPainter(
                    _painter,
                    widget.span,
                    widget.scaler,
                    widget.width,
                    [
                      if (act != null)
                        for (final (turn, place, _) in patches)
                          (
                            place,
                            turn.lost ?? false
                                ? accent
                                : accent.withValues(alpha: .15),
                          ),
                    ],
                    const Radius.circular(UiCorner.small),
                  ),
                ),
              ),
            ),
            if (act != null)
              for (final (turn, place, first) in patches)
                Positioned.fromRect(
                  rect: place.inflate(4),
                  child: ExcludeSemantics(
                    excluding: !first,
                    child: Builder(
                      builder: (word) => Press(
                        _named(turn),
                        () => act(word, turn),
                        const SizedBox.expand(),
                        radius: UiCorner.small,
                        grow: false,
                      ),
                    ),
                  ),
                ),
          ],
        ),
      ),
    );
  }
}

class _ToldPainter extends CustomPainter {
  const _ToldPainter(
    this.words,
    this.span,
    this.scaler,
    this.width,
    this.patches,
    this.corner,
  );
  final TextPainter words;
  final TextSpan span;
  final TextScaler scaler;
  final double width;
  final List<(Rect, Color)> patches;
  final Radius corner;

  @override
  void paint(Canvas canvas, Size _) {
    for (final (place, color) in patches) {
      canvas.drawRSuperellipse(
        RSuperellipse.fromRectAndRadius(place, corner),
        Paint()..color = color,
      );
    }
    words.paint(canvas, Offset.zero);
  }

  @override
  bool shouldRepaint(_ToldPainter old) =>
      old.span != span ||
      old.scaler != scaler ||
      old.width != width ||
      !_same(old.patches);

  bool _same(List<(Rect, Color)> before) =>
      before.length == patches.length &&
      before.indexed.every((one) => one.$2 == patches[one.$1]);
}
