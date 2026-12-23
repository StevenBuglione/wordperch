import 'package:material_ui/material_ui.dart';

import '../../domain/thinking.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'line.dart';
import 'words.dart';

Color heldBack(Tones tone) =>
    tone.isDark ? const Color(0xffe0b06a) : const Color(0xff855200);

class ThinkingTrail extends StatelessWidget {
  const ThinkingTrail(this.thinking, {this.chapter, this.size = 16, super.key});
  final Thinking thinking;
  final int? chapter;
  final double size;

  static double _apart(ThinkingPart before, ThinkingPart now) =>
      switch ((before, now)) {
        (Thought(), ThinkingStep()) => 12,
        (ThinkingStep(), ThinkingStep()) => 10,
        _ => 14,
      };

  bool _named(int at) {
    final parts = thinking.parts;
    if (parts[at] case Thought(summary: true)) {
      final others = parts.whereType<Thought>();
      return others.any((thought) => !thought.summary) ||
          identical(others.first, parts[at]);
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    final parts = thinking.parts;
    return AnimatedSize(
      duration: motion(context, 360),
      curve: curve,
      alignment: Alignment.topCenter,
      child: SizedBox(
        width: double.infinity,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            for (final (i, part) in parts.indexed) ...[
              if (i > 0) SizedBox(height: _apart(parts[i - 1], part)),
              if (_named(i))
                Padding(
                  padding: const EdgeInsets.only(bottom: 8),
                  child: text(
                    context.words.thinkingSummary,
                    size - 2,
                    weight: FontWeight.w600,
                    color: muted,
                    tracking: -.05,
                  ),
                ),
              switch (part) {
                final Thought thought => Semantics(
                  container: true,
                  child: _Thoughts(
                    thought.paragraphs,
                    size,
                    lit: thinking.working && i == parts.length - 1,
                  ),
                ),
                final ThinkingStep step => _Arriving(
                  key: ValueKey(step.id),
                  child: StepRow(step, size, chapter: chapter),
                ),
              },
            ],
          ],
        ),
      ),
    );
  }
}

class _Thoughts extends StatelessWidget {
  const _Thoughts(this.paragraphs, this.size, {required this.lit});
  final List<List<String>> paragraphs;
  final double size;
  final bool lit;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final sentences = [
      for (final (i, paragraph) in paragraphs.indexed)
        for (final (j, sentence) in paragraph.indexed)
          j < paragraph.length - 1
              ? '$sentence '
              : i < paragraphs.length - 1
              ? '$sentence\n\n'
              : sentence,
    ];
    final newest = sentences.length - 1;
    return TweenAnimationBuilder<double>(
      key: ValueKey(sentences.length),
      tween: Tween(begin: lit ? 0 : 1, end: 1),
      duration: motion(context, 620),
      curve: Curves.easeOut,
      builder: (context, t, _) => TweenAnimationBuilder<double>(
        tween: Tween(end: lit ? 1 : 0),
        duration: motion(context, 700),
        builder: (context, bright, _) => Text.rich(
          TextSpan(
            children: [
              if (newest > 1) TextSpan(text: sentences.take(newest - 1).join()),
              if (newest > 0)
                TextSpan(
                  text: sentences[newest - 1],
                  style: TextStyle(
                    color: lit
                        ? Color.lerp(tone.ink, tone.secondary, t)
                        : tone.secondary,
                  ),
                ),
              if (newest >= 0)
                TextSpan(
                  text: sentences[newest],
                  style: TextStyle(
                    color: Color.lerp(
                      tone.secondary,
                      tone.ink,
                      bright,
                    )!.withValues(alpha: t),
                  ),
                ),
            ],
          ),
          style: type(
            size,
            color: tone.secondary,
            height: 1.45,
            tracking: -.12,
            optical: tone == Tones.phoneDark,
          ),
        ),
      ),
    );
  }
}

class StepRow extends StatelessWidget {
  const StepRow(this.step, this.size, {this.chapter, super.key});
  final ThinkingStep step;
  final int? chapter;
  final double size;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final words = context.words;
    final held = step.state == LookState.refused;
    final glyph = MediaQuery.textScalerOf(
      context,
    ).scale(size + 1).clamp(size, size * 1.8);
    return Semantics(
      container: true,
      child: Breathing(
        step.state == LookState.running,
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              height: MediaQuery.textScalerOf(context).scale(size) * 1.35,
              child: WpGlyph(
                held
                    ? Icons.lock_outline
                    : step.reads
                    ? Icons.menu_book_outlined
                    : Icons.search,
                size: glyph,
                color: held ? heldBack(tone) : tone.secondary,
              ),
            ),
            gap(10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(
                    step.state == LookState.running
                        ? words.doing(step)
                        : words.told(step),
                    size,
                    weight: FontWeight.w500,
                    color: step.state == LookState.running
                        ? tone.ink
                        : tone.coverCaption,
                    tracking: -.12,
                    height: 1.35,
                  ),
                  if (words.foundBy(step, chapter: chapter) case final found?)
                    Padding(
                      padding: const EdgeInsets.only(top: 1),
                      child: text(
                        found,
                        size - 1,
                        color: held ? heldBack(tone) : muted,
                        tracking: -.1,
                        height: 1.38,
                      ),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Arriving extends StatelessWidget {
  const _Arriving({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: motion(context, 420),
    curve: Curves.easeOut,
    builder: (context, t, child) => Opacity(opacity: t, child: child),
    child: child,
  );
}
