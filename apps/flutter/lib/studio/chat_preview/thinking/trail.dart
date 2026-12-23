import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import 'line.dart';
import 'trace.dart';

Color heldBack(Tones tone) =>
    tone.isDark ? const Color(0xffe0b06a) : const Color(0xff855200);

class Trail extends StatelessWidget {
  const Trail(this.trace, {this.size = 16, super.key});
  final Trace trace;
  final double size;

  @override
  Widget build(BuildContext context) {
    final last = trace.blocks.length - 1;
    return AnimatedSize(
      duration: motion(context, 360),
      curve: curve,
      alignment: Alignment.topCenter,
      child: SizedBox(
        width: double.infinity,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (trace.summary && trace.thought)
              Padding(
                padding: const EdgeInsets.only(bottom: 8),
                child: text(
                  'Summary of the model’s thinking',
                  size - 2,
                  weight: FontWeight.w600,
                  color: muted,
                  tracking: -.05,
                ),
              ),
            for (final (i, block) in trace.blocks.indexed) ...[
              if (i > 0) const SizedBox(height: 14),
              if (block.thoughts.isNotEmpty)
                Semantics(
                  container: true,
                  child: _Thoughts(
                    block.thoughts,
                    size,
                    lit: trace.working && i == last && block.steps.isEmpty,
                  ),
                ),
              if (block.thoughts.isNotEmpty && block.steps.isNotEmpty)
                const SizedBox(height: 12),
              for (final (j, step) in block.steps.indexed) ...[
                if (j > 0) const SizedBox(height: 10),
                _Arriving(key: ValueKey((i, j)), child: StepRow(step, size)),
              ],
            ],
          ],
        ),
      ),
    );
  }
}

class _Thoughts extends StatelessWidget {
  const _Thoughts(this.sentences, this.size, {required this.lit});
  final List<String> sentences;
  final double size;
  final bool lit;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final before = sentences.length - 1;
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
              for (final (i, sentence) in sentences.indexed)
                TextSpan(
                  text: i == before ? sentence : '$sentence ',
                  style: TextStyle(
                    color: i == before
                        ? Color.lerp(
                            tone.secondary,
                            tone.ink,
                            bright,
                          )!.withValues(alpha: t)
                        : i == before - 1 && lit
                        ? Color.lerp(tone.ink, tone.secondary, t)
                        : tone.secondary,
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
  const StepRow(this.step, this.size, {super.key});
  final TraceStep step;
  final double size;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final held = step.state == LookupState.refused;
    final glyph = MediaQuery.textScalerOf(
      context,
    ).scale(size + 1).clamp(size, size * 1.8);
    return Semantics(
      container: true,
      child: Breathing(
        step.state == LookupState.running,
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              height: MediaQuery.textScalerOf(context).scale(size) * 1.35,
              child: WpGlyph(
                held
                    ? Icons.lock_outline
                    : step.kind == StepKind.search
                    ? Icons.search
                    : Icons.menu_book_outlined,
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
                    step.label,
                    size,
                    weight: FontWeight.w500,
                    color: step.state == LookupState.running
                        ? tone.ink
                        : tone.coverCaption,
                    tracking: -.12,
                    height: 1.35,
                  ),
                  if (step.found case final found?)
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
