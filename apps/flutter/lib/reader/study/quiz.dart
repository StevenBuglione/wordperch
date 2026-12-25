import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/study.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'layout.dart';
import 'phone_page.dart';
import 'phone_quiz.dart';
import 'place.dart';
import 'round_end.dart';
import 'tv_option.dart';

const _skills = {
  'Choice': 'Word choice',
  'Cloze': 'Missing word',
  'TrueFalse': 'True or false',
  'Cause': 'Cause and effect',
  'Sequence': 'Reading order',
  'Match': 'Match chapters',
  'Attribution': 'Who said it?',
};

class StudyQuiz extends StatefulWidget {
  const StudyQuiz(
    this.study,
    this.request,
    this.initial, {
    required this.change,
    required this.reset,
    required this.read,
    required this.done,
    required this.place,
    super.key,
  });
  final StudyPlace place;
  final Study study;
  final Json request;
  final StudyPage initial;
  final ValueChanged<Json> change, read;
  final VoidCallback reset, done;
  @override
  State<StudyQuiz> createState() => _StudyQuizState();
}

class _StudyQuizState extends State<StudyQuiz> {
  late StudyPage page = widget.initial;
  late int at = widget.place.question ?? page.results.length;
  bool sending = false, error = false, conflict = false;
  List<int> get picks => widget.place.picks;
  set picks(List<int> next) => widget.place.picks = next;
  void next() {
    setState(() {
      at = page.results.length;
      widget.place.question = at;
      picks = [];
    });
    widget.reset();
  }

  Future<void> send(List<int> selected) async {
    if (sending || at < page.results.length) return;
    setState(() {
      sending = true;
      error = false;
      picks = selected;
    });
    try {
      final update = await widget.study.grade(page.session!, at, selected);
      if (!mounted) return;
      if (update.mode != 'quiz' || !checkedStudy(update)) {
        conflict = true;
        return;
      }
      widget.place.question = at;
      page = update;
      widget.reset();
    } on Object catch (e) {
      if (e is ApiFailure && e.status == 409) {
        conflict = true;
      } else {
        error = true;
      }
    } finally {
      if (mounted) setState(() => sending = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch, total = page.questions.length;
    final request = widget.request;
    final note = request['noteId'] != null;
    void resume() => widget.change(studyIntent('Resume my quiz.')!);
    if (conflict || page.session == null) {
      return Column(
        children: [
          text(context.words.studyQuizChanged, tv ? 29 : 20),
          gap(16),
          action(
            context.words.studyContinue,
            Icons.play_arrow,
            resume,
            tv: tv,
            primary: true,
          ),
        ],
      );
    }
    if (at == total) {
      return RoundEnd(
        widget.study,
        page,
        request,
        widget.change,
        widget.read,
        widget.done,
      );
    }
    final q = page.questions[at];
    final source = page.sources[q['source'] as int];
    final options = (q['options'] as List).cast<String>();
    final recall = options.length == 1, ordered = StudyPage.ordered(q);
    final verdict = at < page.results.length ? page.results[at] : null;
    final why = (q['why'] as String).trim(), prompt = q['prompt'] as String;
    final weak = (page.record['weak'] as List? ?? const []).contains(q['kind']);
    final last = page.results.length == total;
    final d = displayOf(context);
    final phone = d.readerChrome;
    final simple = phone && !recall && !ordered;
    final compact = simple && d.mobile && d.h < 840;
    final besideChoices = d.short || d.sidePanels;
    final promptSize = switch ((tv, d.sidePanels, prompt.length > 130)) {
      (true, _, final long) => long ? 34.0 : 51.0,
      (_, _, true) => 19.0,
      (_, true, _) => 34.0,
      _ => 26.0,
    };
    final length = '${page.requested ?? request['count'] ?? 5}';
    void resize(String s) =>
        widget.change({...request, 'count': int.parse(s), 'restart': true});
    final allowResize = at == 0 && !note && total >= 3 && page.chapter == null;
    final adjustable = allowResize && verdict == null;
    final heading = text(
      note ? context.words.studyQuizPractice : context.words.studyQuickQuiz,
      tv ? 44 : 26,
      bold: true,
      phone: PhoneText.heading,
    );
    final feedback = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        gap(16),
        Semantics(
          liveRegion: true,
          child: text(
            recall
                ? (verdict == true ? 'Remembered' : 'Marked for review')
                : verdict == true
                ? context.words.studyCorrect
                : context.words.studyNotQuite,
            tv ? 32 : 22,
            bold: true,
            phone: PhoneText.lead,
          ),
        ),
        if (!ordered &&
            why.isNotEmpty &&
            why != options.first &&
            why != source['quote']) ...[
          gap(12),
          text(
            clipped(why, 280),
            tv ? 26 : 18,
            color: muted,
            book: !displayOf(context).mobile,
            height: 1.4,
            phone: PhoneText.body,
          ),
        ],
        if (!ordered && !prompt.contains(source['quote'] as String)) ...[
          gap(12),
          text(
            '“${clipped(source['quote'] as String, 240)}”',
            tv ? 25 : 18,
            book: true,
            height: 1.4,
            phone: PhoneText.body,
          ),
        ],
        gap(20),
        Wrap(
          spacing: 10,
          runSpacing: 8,
          children: [
            action(
              last
                  ? context.words.studySeeResults
                  : context.words.studyNextQuestion,
              Icons.arrow_forward,
              next,
              primary: true,
              tv: tv,
              first: tv,
            ),
            action(
              context.words.studyReadPassage,
              Icons.menu_book,
              () => widget.read(source),
              tv: tv,
            ),
          ],
        ),
      ],
    );
    final inBook = studyShowsBook(context);
    Widget turn(Widget child, {required bool animate}) {
      if (!animate) return child;
      return StudyMotion(
        child,
        key: ValueKey(at),
        initialOpacity: inBook ? .55 : 0,
      );
    }

    return turn(
      animate: !inBook,
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (tv)
            Row(
              spacing: 28,
              children: [
                Expanded(child: heading),
                if (allowResize)
                  Flexible(
                    child: Align(
                      alignment: AlignmentDirectional.centerEnd,
                      child: Visibility.maintain(
                        visible: adjustable,
                        child: Wrap(
                          spacing: 20,
                          runSpacing: 12,
                          crossAxisAlignment: WrapCrossAlignment.center,
                          children: [
                            text(
                              context.words.notesKindQuestions,
                              24,
                              color: muted,
                              phone: PhoneText.heading,
                            ),
                            Options(
                              const {'3': '3', '5': '5', '10': '10'},
                              length,
                              resize,
                              semantics: {
                                for (final n in [3, 5, 10])
                                  '$n': context.words.studyQuestions(n, n),
                              },
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
              ],
            )
          else if (inBook)
            StudyHeading(
              note
                  ? context.words.studyQuizPractice
                  : context.words.studyQuickQuiz,
              trailing: allowResize
                  ? Visibility.maintain(
                      visible: adjustable,
                      child: PhoneQuizLength(int.parse(length), resize),
                    )
                  : null,
            )
          else if (phone)
            ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 46),
              child: Row(
                spacing: 12,
                children: [
                  Expanded(child: heading),
                  if (allowResize)
                    Flexible(
                      child: Align(
                        alignment: AlignmentDirectional.centerEnd,
                        child: Visibility.maintain(
                          visible: adjustable,
                          child: PhoneQuizLength(int.parse(length), resize),
                        ),
                      ),
                    ),
                ],
              ),
            )
          else
            heading,
          gap(compact ? 8 : 14),
          if (!phone && !tv && adjustable)
            Options(const {'3': '3', '5': '5', '10': '10'}, length, resize),
          StudyMeter(at + 1, total),
          gap(
            tv
                ? 56
                : d.sidePanels
                ? 34
                : compact
                ? 12
                : 18,
          ),
          turn(
            animate: inBook,
            StudyColumns(
              Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (!phone || q['kind'] != 'Choice' || q['ai'] == true) ...[
                    text(
                      '${_skills[q['kind']] ?? q['kind']}${q['ai'] == true ? '  ·  AI' : ''}',
                      tv ? 23 : 16,
                      color: muted,
                      phone: PhoneText.second,
                    ),
                    gap(10),
                  ],
                  Semantics(
                    header: true,
                    child: text(prompt, promptSize, label: true, height: 1.32),
                  ),
                  if (weak && verdict == null) ...[
                    gap(12),
                    text(
                      context.words.studyQuizRevisiting,
                      tv ? 21 : 14,
                      color: muted,
                      phone: PhoneText.second,
                    ),
                  ],
                  if (verdict != null && !recall && !simple) feedback,
                  if (besideChoices && simple && verdict != null)
                    PhoneFeedback(
                      verdict,
                      q,
                      source,
                      next,
                      () => widget.read(source),
                      last: last,
                    ),
                ],
              ),
              Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (simple) ...[
                    for (final (i, value) in options.indexed)
                      Padding(
                        padding: EdgeInsets.only(bottom: compact ? 8 : 10),
                        child: PhoneAnswer(
                          value,
                          i,
                          sending || verdict != null ? null : () => send([i]),
                          compact: compact,
                          right:
                              verdict != null &&
                              (q['correct'] as List).contains(i),
                          wrong: verdict == false && picks.contains(i),
                        ),
                      ),
                    if (verdict != null && !besideChoices)
                      PhoneFeedback(
                        verdict,
                        q,
                        source,
                        next,
                        () => widget.read(source),
                        last: last,
                      ),
                  ] else if (recall)
                    _Recall(
                      options.first,
                      sending,
                      verdict,
                      send,
                      key: ValueKey(at),
                    )
                  else
                    _Choices(
                      q,
                      picks,
                      verdict,
                      sending,
                      (i) {
                        if (!ordered) {
                          unawaited(send([i]));
                          return;
                        }
                        setState(
                          () => picks = picks.contains(i)
                              ? ([...picks]..remove(i))
                              : [...picks, i],
                        );
                      },
                      () => send(picks),
                      () => setState(() => picks = []),
                    ),
                  if (verdict != null && recall) feedback,
                  if (sending) const LinearProgressIndicator(),
                  if (error) ...[
                    gap(12),
                    text(
                      context.words.studySyncFailed,
                      tv ? 23 : 16,
                      phone: PhoneText.body,
                    ),
                    gap(10),
                    Wrap(
                      spacing: 12,
                      children: [
                        action(
                          context.words.commonTryAgain,
                          Icons.refresh,
                          () => send(picks),
                          tv: tv,
                        ),
                        action(
                          context.words.studyContinue,
                          Icons.arrow_forward,
                          resume,
                          tv: tv,
                        ),
                      ],
                    ),
                  ],
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Recall extends StatefulWidget {
  const _Recall(this.answer, this.busy, this.finished, this.send, {super.key});
  final String answer;
  final bool busy;
  final bool? finished;
  final ValueChanged<List<int>> send;
  @override
  State<_Recall> createState() => _RecallState();
}

class _RecallState extends State<_Recall> {
  bool reveal = false, typing = false;
  String draft = '';
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (reveal || widget.finished != null) ...[
          text(context.words.studyAnswer, tv ? 23 : 15, color: muted),
          gap(8),
          text(
            widget.answer,
            tv ? 31 : 21,
            book: !displayOf(context).mobile,
            phone: PhoneText.lead,
          ),
          if (widget.finished == null) ...[
            if (draft.trim().isNotEmpty)
              text('You wrote “$draft”', tv ? 25 : 17, color: muted),
            gap(14),
            text(context.words.studyDidYouRemember, tv ? 25 : 17),
            gap(10),
            Wrap(
              spacing: 10,
              children: [
                for (final (i, label) in ['Got it', 'Review'].indexed)
                  action(
                    label,
                    i == 0 ? Icons.check : Icons.refresh,
                    () {
                      if (!widget.busy) widget.send([i]);
                    },
                    primary: i == 0,
                    first: tv && i == 0,
                    tv: tv,
                  ),
              ],
            ),
          ],
        ] else ...[
          text(
            context.words.studyAnswerFromMemory,
            tv ? 24 : 16,
            color: muted,
            phone: PhoneText.second,
          ),
          gap(14),
          if (typing && !tv)
            TextField(
              maxLines: 3,
              autofocus: true,
              decoration: InputDecoration(
                labelText: context.words.studyYourAnswer,
              ),
              onChanged: (s) => draft = s,
            ),
          action(
            context.words.studyRevealAnswer,
            Icons.visibility_outlined,
            () {
              FocusScope.of(context).unfocus();
              setState(() => reveal = true);
            },
            primary: true,
            tv: tv,
            first: tv,
          ),
          if (!typing && !tv)
            action(
              context.words.studyTypeAnswer,
              Icons.keyboard_outlined,
              () => setState(() => typing = true),
              flat: true,
            ),
        ],
      ],
    );
  }
}

class _Choices extends StatelessWidget {
  const _Choices(
    this.q,
    this.picks,
    this.finished,
    this.busy,
    this.tap,
    this.check,
    this.clear,
  );
  final Json q;
  final List<int> picks;
  final bool? finished;
  final bool busy;
  final ValueChanged<int> tap;
  final VoidCallback check, clear;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final options = (q['options'] as List).cast<String>(),
        right = (q['correct'] as List).cast<int>();
    final ordered = StudyPage.ordered(q), graded = finished != null;
    final order = ordered && graded
        ? right
        : List.generate(options.length, (i) => i);
    final colors = Tones.of(context);
    Widget tile(int i) {
      final picked = picks.indexOf(i), answer = right.indexOf(i);
      final lit = graded ? answer >= 0 : picked >= 0;
      final label = graded
          ? (answer >= 0
                ? 'Correct'
                : picked >= 0
                ? 'Not quite'
                : null)
          : null;
      final note = ordered && graded && picked >= 0 && picked != answer
          ? 'You put ${picked + 1}'
          : null;
      if (tv && !ordered) {
        return Padding(
          padding: const EdgeInsets.only(bottom: 18),
          child: TvStudyOption(
            options[i],
            busy || graded ? null : () => tap(i),
            selected: lit,
            label: label == null ? options[i] : '${options[i]}, $label',
            letter: String.fromCharCode(65 + i),
            result: label == null ? null : answer >= 0,
            first: !graded && i == 0,
          ),
        );
      }
      return Padding(
        padding: const EdgeInsets.only(bottom: 10),
        child: Material(
          color: lit
              ? colors.accent.withValues(alpha: .2)
              : colors.surface(context),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(18),
            side: BorderSide(color: lit ? colors.accent : Colors.transparent),
          ),
          clipBehavior: Clip.antiAlias,
          child: ListTile(
            autofocus: tv && !graded && i == 0,
            leading: graded && !ordered && label != null
                ? WpGlyph(
                    answer >= 0 ? Icons.check : Icons.close,
                    semanticLabel: label,
                  )
                : text(
                    ordered
                        ? (graded
                              ? '${answer + 1}'
                              : picked < 0
                              ? '–'
                              : '${picked + 1}')
                        : String.fromCharCode(65 + i),
                    tv ? 24 : 16,
                    color: muted,
                    phone: PhoneText.second,
                  ),
            title: text(options[i], tv ? 27 : 18, phone: PhoneText.body),
            subtitle: note != null ? Text(note) : null,
            onTap: busy || graded ? null : () => tap(i),
          ),
        ),
      );
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final i in order) tile(i),
        if (ordered && !graded)
          Wrap(
            spacing: 10,
            children: [
              FilledButton(
                onPressed: !busy && picks.length == options.length
                    ? check
                    : null,
                child: Text(context.words.studyCheckOrder),
              ),
              TextButton(
                onPressed: !busy && picks.isNotEmpty ? clear : null,
                child: Text(context.words.studyClear),
              ),
            ],
          ),
      ],
    );
  }
}
