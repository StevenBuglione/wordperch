import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/study.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'layout.dart';
import 'models.dart';
import 'phone_page.dart';
import 'phone_quiz.dart';

class RoundEnd extends StatefulWidget {
  const RoundEnd(
    this.study,
    this.page,
    this.request,
    this.change,
    this.read,
    this.done, {
    super.key,
  });
  final Study study;
  final StudyPage page;
  final Json request;
  final ValueChanged<Json> change, read;
  final VoidCallback done;
  @override
  State<RoundEnd> createState() => _RoundEndState();
}

class _RoundEndState extends State<RoundEnd> {
  late String? choice = widget.request['choice'] as String?;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch, phone = d.readerChrome;
    final page = widget.page;
    final missed = page.results.indexed
        .where((e) => !e.$2)
        .map((e) => page.questions[e.$1]);
    final total = page.questions.length, hits = total - missed.length;
    final recent = (page.record['recent'] as List? ?? const []).cast<String>();
    final inBook = studyShowsBook(context);
    final ring = SizedBox.square(
      dimension: tv
          ? 100
          : inBook
          ? 144
          : phone
          ? 112
          : 68,
      child: TweenAnimationBuilder<double>(
        tween: Tween(
          begin: MediaQuery.disableAnimationsOf(context) ? hits / total : 0,
          end: hits / total,
        ),
        curve: inBook ? Curves.easeOutCubic : Curves.linear,
        duration: MediaQuery.disableAnimationsOf(context)
            ? Duration.zero
            : const Duration(milliseconds: 430),
        builder: (c, f, _) => CircularProgressIndicator(
          value: f,
          color: inBook
              ? GlassSurface.selection(context)
              : Tones.of(context).accent,
          backgroundColor: Tones.of(context).surface(context),
          strokeWidth: phone ? 9 : 7,
          strokeCap: phone ? StrokeCap.round : null,
        ),
      ),
    );
    final summary = hits == total
        ? context.words.studyQuizPerfect
        : context.words.studyQuizComplete;
    final score = context.words.studyNOfM(hits, total);
    return StudyColumns(
      Column(
        crossAxisAlignment: phone
            ? CrossAxisAlignment.center
            : CrossAxisAlignment.start,
        children: [
          if (phone) ...[
            gap(12),
            Semantics(
              header: true,
              child: text(
                summary,
                inBook ? 31 : onPhone(context, 22, 26),
                book: inBook,
                bold: true,
                align: TextAlign.center,
              ),
            ),
            gap(26),
            Stack(
              alignment: Alignment.center,
              children: [
                ExcludeSemantics(child: ring),
                SizedBox(
                  width: inBook ? 114 : 88,
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    child: text(
                      score,
                      inBook ? 30 : onPhone(context, 20, 22),
                      book: inBook,
                      weight: FontWeight.w600,
                    ),
                  ),
                ),
              ],
            ),
            gap(6),
          ] else ...[
            text(summary, tv ? 25 : 17, color: muted, bold: true),
            gap(14),
            Row(
              children: [
                ring,
                const SizedBox(width: 20),
                Expanded(
                  child: Semantics(
                    header: true,
                    child: text(
                      score,
                      tv ? 56 : 38,
                      phone: PhoneText.page,
                      label: true,
                    ),
                  ),
                ),
              ],
            ),
          ],
          gap(22),
          Wrap(
            alignment: phone ? WrapAlignment.center : WrapAlignment.start,
            spacing: 12,
            runSpacing: 10,
            children: [
              action(
                context.words.commonDone,
                Icons.check,
                widget.done,
                primary: true,
                tv: tv,
                first: tv,
              ),
              action(
                context.words.studyAnotherRound,
                Icons.refresh,
                () => widget.change({
                  ...widget.request,
                  'choice': choice,
                  'count': page.requested ?? widget.request['count'] ?? 5,
                  'restart': true,
                }),
                tv: tv,
              ),
            ],
          ),
          StudyModels(
            widget.study,
            'quiz',
            choice,
            (s) => setState(() => choice = s),
          ),
          if (recent.length > 1) ...[
            gap(20),
            text(
              context.words.studyRecentRounds,
              tv ? 24 : 16,
              color: muted,
              phone: PhoneText.second,
            ),
            gap(6),
            text(
              recent.take(5).toList().reversed.join('   ·   '),
              tv ? 25 : 17,
            ),
          ],
        ],
      ),
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (missed.isEmpty)
            text(
              context.words.studyQuizAllCorrect,
              tv ? 34 : 24,
              label: true,
              phone: PhoneText.heading,
            )
          else ...[
            text(
              context.words.studyReview,
              tv ? 28 : 19,
              bold: true,
              phone: PhoneText.body,
            ),
            for (final q in missed) ...[
              gap(14),
              text(
                q['prompt'] as String,
                tv
                    ? 26
                    : phone
                    ? 20
                    : 18,
                label: true,
                height: 1.38,
              ),
              gap(8),
              text(
                (q['correct'] as List)
                    .map((i) => (q['options'] as List)[i as int])
                    .join(' → '),
                tv ? 24 : 17,
                bold: true,
              ),
              if (phone)
                PhoneReason(
                  q,
                  page.sources[q['source'] as int],
                  () => widget.read(page.sources[q['source'] as int]),
                )
              else
                action(
                  context.words.studyReadPassage,
                  Icons.menu_book,
                  () => widget.read(page.sources[q['source'] as int]),
                  tv: tv,
                  flat: true,
                ),
            ],
          ],
        ],
      ),
    );
  }
}
