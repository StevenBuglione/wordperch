import 'package:material_ui/material_ui.dart';

import '../../domain/answer_part.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'part_table.dart';

class PartContent extends StatelessWidget {
  const PartContent(this.part, {super.key});
  final AnswerPart part;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tv = displayOf(context).couch;
    final size = tv ? 20.0 : 15.0;
    final max = part.bars.fold(1, (n, b) => b.value > n ? b.value : n);
    return switch (part.kind) {
      'table' => PartTable(part),
      'glossary' => _Glossary(part),
      'chapters' => _Chapters(part),
      'quiz' => _Quiz(part),
      'notes' => Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 8,
        children: [
          for (final n in part.notes) ...[
            text(
              '“${n.quote.trim().replaceAll(RegExp(r'^["“”]+|["“”]+$'), "")}”',
              size,
              book: true,
              height: 1.35,
            ),
            text(
              [
                if (n.chapter != null) w.studyChapter(n.chapter),
                if (n.body.isNotEmpty) n.body,
              ].join(' · '),
              size - 2,
              color: muted,
            ),
          ],
        ],
      ),
      'chart' => Column(
        spacing: 10,
        children: [
          for (final bar in part.bars)
            MergeSemantics(
              child: Row(
                spacing: 10,
                children: [
                  Flexible(
                    flex: 2,
                    child: SizedBox(
                      width: tv ? 180 : 110,
                      child: text(bar.label, size - 2, lines: 1, color: muted),
                    ),
                  ),
                  Expanded(
                    flex: 3,
                    child: LinearProgressIndicator(
                      value: (bar.value / max).clamp(0, 1),
                      minHeight: tv ? 18 : 12,
                      borderRadius: BorderRadius.circular(6),
                      color: Tones.of(context).resolve(muted),
                    ),
                  ),
                  text(bar.value.toString(), size - 2),
                ],
              ),
            ),
        ],
      ),
      _ => text(w.studyPartUnsupported, size, color: muted),
    };
  }
}

class _Glossary extends StatefulWidget {
  const _Glossary(this.part);
  final AnswerPart part;
  @override
  State<_Glossary> createState() => _GlossaryState();
}

class _GlossaryState extends State<_Glossary> {
  int index = 0;
  @override
  Widget build(BuildContext context) {
    final tabs = widget.part.tabs;
    final size = displayOf(context).couch ? 20.0 : 15.0;
    if (tabs.isEmpty) return const SizedBox.shrink();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 8,
      children: [
        if (tabs.length > 1)
          Wrap(
            spacing: 8,
            runSpacing: 6,
            children: [
              for (final (i, t) in tabs.indexed)
                ChoiceChip(
                  label: Text('${t.name}  ${t.entries.length}'),
                  selected: index == i,
                  onSelected: (_) => setState(() => index = i),
                ),
            ],
          ),
        for (final entry in tabs[index].entries) ...[
          text(entry.term, size, bold: true),
          text(entry.detail, size - 2, color: muted),
        ],
      ],
    );
  }
}

class _Chapters extends StatefulWidget {
  const _Chapters(this.part);
  final AnswerPart part;
  @override
  State<_Chapters> createState() => _ChaptersState();
}

class _ChaptersState extends State<_Chapters> {
  late int at = (widget.part.tabs.firstOrNull?.entries.length ?? 0) - 1;
  @override
  Widget build(BuildContext context) {
    if (at < 0) return const SizedBox.shrink();
    final entries = widget.part.tabs.first.entries;
    final item = entries[at];
    final tv = displayOf(context).couch;
    final w = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 10,
      children: [
        Semantics(
          liveRegion: true,
          child: text(item.term, tv ? 36 : 26, book: true),
        ),
        text(item.detail, tv ? 23 : 16, color: muted),
        if (entries.length > 1)
          Slider(
            value: at.toDouble(),
            max: (entries.length - 1).toDouble(),
            divisions: entries.length - 1,
            onChanged: (v) => setState(() => at = v.round()),
            semanticFormatterCallback: (v) => entries[v.round()].term,
          ),
        Wrap(
          spacing: 8,
          children: [
            TextButton(
              onPressed: at > 0 ? () => setState(() => at--) : null,
              child: Text(w.studyEarlier),
            ),
            TextButton(
              onPressed: at < entries.length - 1
                  ? () => setState(() => at++)
                  : null,
              child: Text(w.studyLater),
            ),
          ],
        ),
      ],
    );
  }
}

class _Quiz extends StatefulWidget {
  const _Quiz(this.part);
  final AnswerPart part;
  @override
  State<_Quiz> createState() => _QuizState();
}

class _QuizState extends State<_Quiz> {
  final picks = <int, int>{};
  @override
  Widget build(BuildContext context) {
    final questions = widget.part.quiz;
    final size = displayOf(context).couch ? 20.0 : 15.0;
    final w = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 8,
      children: [
        for (final (i, q) in questions.indexed) ...[
          text('${i + 1}. ${q.question}', size, bold: true),
          Wrap(
            spacing: 8,
            runSpacing: 6,
            children: [
              for (final (j, c) in q.choices.indexed)
                ChoiceChip(
                  label: Text(c),
                  selected: picks[i] == j,
                  onSelected: (_) => setState(() => picks[i] = j),
                ),
            ],
          ),
          if (picks.containsKey(i))
            Semantics(
              liveRegion: true,
              child: text(
                picks[i] == q.correct
                    ? w.studyPartRight(q.explain)
                    : w.studyPartNotQuite(q.explain),
                size,
                color: muted,
              ),
            ),
        ],
        if (picks.length == questions.length && questions.isNotEmpty)
          text(
            w.studyPartScore(
              picks.entries
                  .where((p) => questions[p.key].correct == p.value)
                  .length,
              questions.length,
            ),
            size,
            bold: true,
          ),
      ],
    );
  }
}
