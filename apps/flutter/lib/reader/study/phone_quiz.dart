import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/glass_menu.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'layout.dart';
import 'phone_page.dart';

class PhoneQuizLength extends StatelessWidget {
  const PhoneQuizLength(this.count, this.change, {super.key});
  final int count;
  final ValueChanged<String> change;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final label = w.studyQuestions(count, count);
    final tint = GlassSurface.selection(context);
    return Press(
      label,
      () async {
        final next = await showGlassMenu<int>(
          context,
          dismiss: label,
          items: [
            for (final n in [3, 5, 10])
              GlassMenuItem(
                n,
                w.studyQuestions(n, n),
                Icons.format_list_numbered,
                checked: n == count,
              ),
          ],
        );
        if (context.mounted && next != null && next != count) change('$next');
      },
      Container(
        constraints: const BoxConstraints(minHeight: 46),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 5,
          children: [
            Flexible(
              child: text(label, 16, color: tint, phone: PhoneText.body),
            ),
            WpGlyph(Icons.expand_more, size: 18, color: tint),
          ],
        ),
      ),
      menu: true,
      grow: false,
    );
  }
}

class PhoneAnswer extends StatelessWidget {
  const PhoneAnswer(
    this.value,
    this.index,
    this.onTap, {
    required this.right,
    required this.compact,
    required this.wrong,
    super.key,
  });
  final String value;
  final int index;
  final VoidCallback? onTap;
  final bool right, wrong, compact;
  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final active = right || wrong;
    final w = context.words;
    final color = tone == Tones.contrast
        ? tone.ink
        : right
        ? (tone.isDark ? const Color(0xff60dc91) : const Color(0xff136139))
        : wrong
        ? (tone.isDark ? const Color(0xffffac79) : const Color(0xff8b390a))
        : tone.secondary;
    final row = AnimatedContainer(
      duration: motion(context, 210),
      curve: Curves.easeOutCubic,
      constraints: BoxConstraints(
        minHeight: displayOf(context).short
            ? 48
            : compact
            ? 56
            : 64,
      ),
      decoration: pane(
        fill: active
            ? Color.alphaBlend(color.withValues(alpha: .1), tone.raised)
            : tone.surface(context),
        radius: 20,
        line: color.withValues(alpha: active ? .58 : 0),
      ),
      padding: EdgeInsets.symmetric(
        horizontal: 16,
        vertical: displayOf(context).short ? 8 : 13,
      ),
      child: Row(
        spacing: 14,
        children: [
          ExcludeSemantics(
            child: Container(
              width: 30,
              height: 30,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: active ? color : tone.control,
              ),
              child: active
                  ? TweenAnimationBuilder<double>(
                      tween: Tween(
                        begin:
                            studyShowsBook(context) &&
                                !MediaQuery.disableAnimationsOf(context)
                            ? .4
                            : 1,
                        end: 1,
                      ),
                      duration: motion(context, 180),
                      curve: Curves.easeOutCubic,
                      builder: (_, scale, child) =>
                          Transform.scale(scale: scale, child: child),
                      child: WpGlyph(
                        right ? Icons.check : Icons.close,
                        size: 18,
                        color: tone.canvas,
                      ),
                    )
                  : FittedBox(
                      fit: BoxFit.scaleDown,
                      child: text(
                        String.fromCharCode(65 + index),
                        15,
                        weight: FontWeight.w600,
                      ),
                    ),
            ),
          ),
          Expanded(
            child: text(
              value,
              17,
              weight: right ? FontWeight.w600 : FontWeight.w400,
              height: 1.32,
            ),
          ),
        ],
      ),
    );
    if (onTap != null) {
      return Press(value, onTap!, row, radius: 20, grow: false);
    }
    return Semantics(
      label: right
          ? w.studyCorrect
          : wrong
          ? w.studyNotQuite
          : null,
      child: row,
    );
  }
}

class PhoneFeedback extends StatefulWidget {
  const PhoneFeedback(
    this.verdict,
    this.question,
    this.source,
    this.next,
    this.read, {
    required this.last,
    super.key,
  });
  final bool verdict, last;
  final Json question, source;
  final VoidCallback next, read;
  @override
  State<PhoneFeedback> createState() => _PhoneFeedbackState();
}

class _PhoneFeedbackState extends State<PhoneFeedback> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final scroll = Scrollable.maybeOf(context);
      final box = context.findRenderObject();
      if (scroll == null || box is! RenderBox || !box.hasSize) return;
      final top = box
          .localToGlobal(
            Offset.zero,
            ancestor: scroll.context.findRenderObject(),
          )
          .dy;
      if (top >= 0 &&
          top + box.size.height <= scroll.position.viewportDimension) {
        return;
      }
      final tall = box.size.height > scroll.position.viewportDimension;
      unawaited(
        Scrollable.ensureVisible(
          context,
          alignmentPolicy: tall
              ? ScrollPositionAlignmentPolicy.explicit
              : ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
          duration: motion(context, 240),
          curve: Curves.easeOutCubic,
        ),
      );
    });
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return StudyMotion(
      Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          gap(14),
          Semantics(
            liveRegion: true,
            child: text(
              widget.verdict ? w.studyCorrect : w.studyNotQuite,
              22,
              tracking: -.45,
              bold: true,
              phone: PhoneText.lead,
            ),
          ),
          PhoneReason(widget.question, widget.source, widget.read),
          gap(12),
          action(
            widget.last ? w.studySeeResults : w.studyNextQuestion,
            Icons.arrow_forward,
            widget.next,
            primary: true,
            size: 52,
          ),
          gap(8),
        ],
      ),
    );
  }
}

class PhoneReason extends StatelessWidget {
  const PhoneReason(this.question, this.source, this.read, {super.key});
  final Json question, source;
  final VoidCallback read;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final quote = source['quote'] as String;
    final why = (question['why'] as String).trim();
    final showWhy =
        why.isNotEmpty &&
        why != quote &&
        !(question['options'] as List).contains(why);
    final showQuote =
        !(question['prompt'] as String).contains(quote) &&
        !(question['options'] as List).contains(quote);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (showWhy) ...[gap(7), text(why, 17, height: 1.4)],
        if (showQuote) ...[
          gap(16),
          PassageInset(
            text(
              quote,
              19,
              book: true,
              height: 1.32,
              lines: 4,
              phone: PhoneText.body,
            ),
          ),
        ],
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: Press(
            w.studyReadPassage,
            read,
            Container(
              constraints: const BoxConstraints(minHeight: 48),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: 7,
                children: [
                  WpGlyph(
                    Icons.menu_book_outlined,
                    size: 17,
                    color: GlassSurface.selection(context),
                  ),
                  Flexible(
                    child: text(
                      '${w.studyReadPassage} · ${w.studyChapter(source['chapter'])}',
                      15,
                      color: GlassSurface.selection(context),
                    ),
                  ),
                  WpGlyph(
                    Icons.chevron_right,
                    size: 16,
                    color: GlassSurface.selection(context),
                  ),
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}
