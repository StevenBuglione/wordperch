import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/discovery.dart' show items;
import '../../domain/chat_answer.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../notes/writing.dart';
import '../study/book_lines.dart';
import 'answer_text.dart';
import 'chat_words.dart';
import 'phone_passage.dart';

class ReaderTurn extends StatelessWidget {
  const ReaderTurn(this.message, {super.key});
  final Json message;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final quote = items(
      message,
      'context',
    ).where((v) => v['kind'] == 'selection').firstOrNull?['quote'];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.end,
      spacing: 8,
      children: [
        if (quote is String) SelectionQuote(quote),
        Container(
          constraints: BoxConstraints(maxWidth: tv ? 900 : 300),
          decoration: pane(
            radius: tv ? 32 : 22,
            fill: Tones.of(context).surface(context),
          ),
          padding: EdgeInsets.symmetric(
            horizontal: tv ? 28 : 16,
            vertical: tv ? 16 : 11,
          ),
          child: text(bodyText(message), tv ? 28 : 17, height: 1.35),
        ),
      ],
    );
  }
}

class StepsLine extends StatelessWidget {
  const StepsLine(this.label, {this.done = false, super.key});
  final String label;
  final bool done;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final size = tv ? 22.0 : 14.0;
    return Semantics(
      liveRegion: true,
      label: label.split(' · ').first,
      excludeSemantics: true,
      child: Row(
        spacing: 8,
        children: [
          if (done)
            WpGlyph(Icons.check, size: size, color: Tones.of(context).secondary)
          else
            SizedBox.square(
              dimension: size,
              child: const CircularProgressIndicator(strokeWidth: 2),
            ),
          Expanded(
            child: text(
              label,
              tv ? 24 : 14,
              color: muted,
              lines: 2,
              phone: PhoneText.second,
            ),
          ),
        ],
      ),
    );
  }
}

class AssistantTurn extends StatelessWidget {
  const AssistantTurn(
    this.message,
    this.task, {
    required this.retry,
    super.key,
  });
  final Json message;
  final Json? task;
  final VoidCallback? retry;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), w = context.words;
    final tv = d.couch;
    final phone = d.readerChrome;
    final content = bodyText(message);
    final hasText = content.trim().isNotEmpty;
    final cites = parts(message, 'citation');
    final steps =
        lookedUp(w, message) ??
        (task == null
            ? null
            : stepsLine(w, task!, DateTime.now().millisecondsSinceEpoch));
    final error = problemText(w, message, task);
    final answered = hasText && (task == null || task?['status'] == 'done');
    final line = answered ? answerLine(w, message, task, short: tv) : '';
    final grouped =
        phone &&
        cites.length == 1 &&
        line.isEmpty &&
        hasText &&
        MediaQuery.textScalerOf(context).scale(14) <= 18;
    Widget source(Json c) =>
        PhoneAttribution(w.placed(c['label'] as String), c['quote'] as String?);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: tv
          ? 16
          : phone
          ? 6
          : 10,
      children: [
        if (steps != null) StepsLine(steps, done: true),
        if (hasText)
          AnswerText(
            content,
            tv
                ? 32
                : d.panelLayout
                ? 19
                : 17,
          ),
        if (error != null)
          Semantics(
            liveRegion: true,
            child: text(error, tv ? 26 : 15, color: muted),
          ),
        if (phone && !grouped && cites.isNotEmpty)
          Wrap(spacing: 10, runSpacing: 6, children: cites.map(source).toList())
        else if (!phone && cites.isNotEmpty)
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              for (final cite in cites)
                Container(
                  padding: EdgeInsets.symmetric(
                    horizontal: tv ? 18 : 10,
                    vertical: tv ? 10 : 6,
                  ),
                  decoration: pane(),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: 6,
                    children: [
                      WpGlyph(
                        Icons.menu_book_outlined,
                        size: tv ? 20 : 13,
                        color: Tones.of(context).secondary,
                      ),
                      Flexible(
                        child: text(
                          w.placed(cite['label'] as String),
                          tv ? 22 : 13,
                          lines: 1,
                          color: muted,
                        ),
                      ),
                    ],
                  ),
                ),
            ],
          ),
        if (line.isNotEmpty || hasText && !tv)
          Row(
            children: [
              Expanded(
                child: grouped
                    ? Align(
                        alignment: Alignment.centerLeft,
                        child: source(cites.single),
                      )
                    : line.isEmpty
                    ? const SizedBox.shrink()
                    : Semantics(
                        label: answerLine(w, message, task),
                        excludeSemantics: true,
                        child: text(
                          line,
                          tv ? 24 : 13,
                          color: muted,
                          height: 1.35,
                          lines: tv ? 1 : 2,
                        ),
                      ),
              ),
              if (!tv && hasText) ...[
                IconButton(
                  style: IconButton.styleFrom(
                    minimumSize: const Size.square(44),
                    visualDensity: VisualDensity.standard,
                    tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  ),
                  tooltip: context.words.aiCopyAnswer,
                  onPressed: () async {
                    try {
                      await Clipboard.setData(
                        ClipboardData(text: copiedText(message)),
                      );
                      if (context.mounted) {
                        toast(context, context.words.aiCopied);
                      }
                    } on Object catch (_) {
                      if (context.mounted) {
                        toast(
                          context,
                          context.words.clientCouldnTCopyTheAnswer,
                        );
                      }
                    }
                  },
                  icon: WpGlyph(
                    Icons.copy_outlined,
                    size: 18,
                    color: Tones.of(context).secondary,
                  ),
                ),
                if (retry != null)
                  IconButton(
                    style: IconButton.styleFrom(
                      minimumSize: const Size.square(44),
                      visualDensity: VisualDensity.standard,
                      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                    ),
                    tooltip: context.words.aiAskAgain,
                    onPressed: retry,
                    icon: WpGlyph(
                      Icons.refresh,
                      size: 19,
                      color: Tones.of(context).secondary,
                    ),
                  ),
              ],
            ],
          ),
      ],
    );
  }
}

class SelectionQuote extends StatelessWidget {
  const SelectionQuote(this.quote, {super.key});
  final String quote;
  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    if (display.mobile && !display.short) {
      return WritingQuote('“$quote”', limit: 4, prominent: true);
    }
    final tv = display.couch;
    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 560),
      child: Row(
        spacing: 12,
        children: [
          Container(
            width: 3,
            height: tv ? 64 : 44,
            color: Tones.of(context).secondary,
          ),
          Expanded(
            child: Text(
              '“$quote”',
              style: type(
                tv ? 28 : 17,
                book: true,
                color: Tones.of(context).ink,
                height: 1.35,
              ).copyWith(fontStyle: FontStyle.italic),
              overflow: TextOverflow.ellipsis,
              maxLines: 4,
            ),
          ),
        ],
      ),
    );
  }
}
