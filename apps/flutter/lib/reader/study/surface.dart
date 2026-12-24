import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/study.dart';
import '../../domain/ai_problems.dart';
import '../../domain/reader_citation.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../phone_chrome.dart';
import '../reading_page.dart';
import '../settings/heading.dart';
import 'layout.dart';
import 'note_answer.dart';
import 'place.dart';
import 'quiz.dart';
import 'recap.dart';
import 'story.dart';

class StudySurface extends StatefulWidget {
  const StudySurface(
    this.session,
    this.book,
    this.title,
    this.initial, {
    required this.onClose,
    this.note,
    this.recapIntro,
    this.onUnserved,
    super.key,
  });
  final Json? note;
  final Widget? recapIntro;
  final VoidCallback? onUnserved;
  final LibrarySession session;
  final String book, title;
  final Json initial;
  final VoidCallback onClose;
  @override
  State<StudySurface> createState() => _StudySurfaceState();
}

class _StudySurfaceState extends State<StudySurface> {
  late final study = Study(
    widget.session.api,
    widget.session.reader.id,
    widget.book,
  );
  final scroll = ScrollController();
  late Json request = widget.initial;
  StudyPage? result;
  StudyRun? active;
  StudyPlan? plan;
  Json? scopes;
  String? error;
  bool opening = false;
  bool originalNote = false;
  StudyPlace place = StudyPlace();
  StudyPlan? returning;
  String? quizSession;
  bool canRestore = false;
  final kept = <(String, int, String)>{};
  ({StudyPlan plan, Json input, StudyPlace place})? parent;
  @override
  void initState() {
    super.initState();
    if (request['mode'] == 'recap' &&
        request['resumeOnly'] != true &&
        ![
          'noteId',
          'from',
          'person',
          'compareTo',
          'operationId',
        ].any((k) => request[k] != null)) {
      unawaited(loadChoices());
    } else {
      unawaited(change(request));
    }
  }

  @override
  void dispose() {
    unawaited(active?.cancel());
    scroll.dispose();
    super.dispose();
  }

  void reset() {
    if (scroll.hasClients) scroll.jumpTo(0);
  }

  Future<void> loadChoices() async {
    Json? choices;
    try {
      choices = await study.scopes();
    } on ApiFailure catch (_) {}
    if (!mounted) return;
    if (choices?['upTo'] == null) {
      await change(request);
    } else {
      setState(() => scopes = choices);
    }
  }

  Future<void> change(
    Json next, {
    StudyPlan? restore,
    StudyPlace? position,
    String? quiz,
  }) async {
    unawaited(active?.cancel());
    if (restore == null &&
        next['mode'] == 'quiz' &&
        result?.blocks.isNotEmpty == true &&
        plan != null) {
      parent = (plan: plan!.forReturn(), input: request, place: place);
    } else if (next['mode'] != 'quiz') {
      parent = null;
    }
    final run = study.start();
    setState(() {
      originalNote = false;
      request = next;
      place = position ?? StudyPlace();
      returning = restore;
      quizSession = quiz;
      canRestore = false;
      error = null;
      scopes = null;
      result = null;
      plan = null;
      active = run;
    });
    reset();
    bool current() => mounted && active == run;
    try {
      final answer = restore == null
          ? await run.read(
              next,
              preview: (frame) {
                if (current()) {
                  setState(() {
                    result = frame;
                    plan = run.plan;
                  });
                }
              },
            )
          : await study.restore(restore, quiz: quiz);
      if (!current()) return;
      if (restore != null && quiz != null) {
        final at = place.question;
        if (at == null ||
            at < 0 ||
            at >= answer.results.length &&
                !(at == answer.questions.length &&
                    at == answer.results.length)) {
          throw const FormatException('Invalid quiz position');
        }
      }
      if (current()) {
        setState(() {
          result = answer;
          plan = restore ?? run.plan;
        });
      }
    } on Object catch (e) {
      if (!current()) return;
      if (run.unserved &&
          widget.onUnserved != null &&
          restore == null &&
          next == widget.initial &&
          next['resumeOnly'] != true &&
          next['choice'] == null) {
        widget.onUnserved!();
        return;
      }
      setState(() {
        result = null;
        originalNote =
            run.unserved &&
            restore == null &&
            widget.note != null &&
            next.length == 2 &&
            next['mode'] == 'explain' &&
            next['noteId'] == widget.note!['id'] &&
            widget.note!['bookId'] == widget.book;
        canRestore =
            restore != null &&
            e is ApiFailure &&
            e.status == 503 &&
            {
              'upstream_unavailable',
              'storage_unavailable',
              'reader_unavailable',
            }.contains(e.code);
        error = canRestore
            ? 'Your library is temporarily unavailable. You can reopen this review without asking a model.'
            : restore != null
            ? 'This answer expired or couldn’t be verified. No new request was sent to a model.'
            : next['resumeOnly'] == true
            ? 'This quiz is no longer available. No new round was started.'
            : switch (e is ApiFailure ? e.code : '') {
                'permission_denied' => aiTurnedOff,
                'intelligence_confirmation_required' =>
                  'This model needs approval before it can use your passages.',
                'intelligence_conflict' =>
                  'Your reading or model settings changed. Start again to use the latest version.',
                'study_unchecked' =>
                  'This answer didn’t pass WordPerch’s checks, so it isn’t shown.',
                'provider_grant_required' =>
                  'Your AI settings changed. You can still review the original passages, or start again.',
                _ => humanError(e),
              };
      });
    }
  }

  void stop() {
    unawaited(active?.cancel());
    setState(() {
      active = null;
      result = null;
      plan = null;
      error = aiProblem('ai_task_stopped');
    });
  }

  void finish() {
    final prior = parent;
    if (prior != null) {
      unawaited(
        change(prior.input, restore: prior.plan, position: prior.place),
      );
    } else if (widget.initial['mode'] != 'quiz') {
      unawaited(change(widget.initial));
    } else {
      widget.onClose();
    }
  }

  Future<void> read(Json source) async {
    if (opening) return;
    opening = true;
    final current = active;
    final ids = plan?.forReturn();
    final quiz = result?.session;
    final saved = place;
    final input = request;
    bool restore = false;
    try {
      final book = CatalogBook.fromJson(
        (await widget.session.catalog.details(widget.book))['book'] as Json,
      );
      if (!mounted || current != active || book.id != widget.book) return;
      final anchor = '${source['href']}#${source['start']}';
      final citation = ReaderCitation(
        book.id,
        anchor,
        source['quote'] as String,
        end: source['end'] as int,
      );
      void covered() {
        if (ids == null ||
            restore ||
            !mounted ||
            active != current ||
            !opening) {
          return;
        }
        restore = true;
        setState(() {
          result = null;
          plan = null;
          active = null;
          returning = ids;
        });
      }

      await openCitedPassage(
        context,
        widget.session,
        book,
        citation,
        covered: covered,
      );
      covered();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (restore && mounted && active == null) {
        await change(input, restore: ids, position: saved, quiz: quiz);
      }
      opening = false;
    }
  }

  Widget content(bool tv) {
    final page = result;
    final scope = scopes;
    final size = tv ? 25.0 : 17.0;
    void source() => change({...request, 'choice': 'source', 'restart': false});
    if (originalNote) {
      return NoteAnswer(widget.session, widget.note!, read, widget.onClose);
    }
    if (scope != null) {
      return RecapSetup(
        request,
        scope,
        change,
        title: widget.title,
        intro: widget.recapIntro,
      );
    }
    final failed = error != null || page?.failed == true;
    if (failed || page?.message != null) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            liveRegion: true,
            child: text(error ?? page!.message!, size),
          ),
          gap(18),
          Wrap(
            spacing: 12,
            runSpacing: 10,
            children: [
              if (canRestore)
                action(
                  context.words.studyRestoreReview,
                  Icons.refresh,
                  () => change(
                    request,
                    restore: returning,
                    position: place,
                    quiz: quizSession,
                  ),
                  tv: tv,
                ),
              if (returning == null &&
                  request['resumeOnly'] != true &&
                  failed) ...[
                action(
                  context.words.commonTryAgain,
                  Icons.refresh,
                  () => change(request),
                  tv: tv,
                ),
                if (request['choice'] != 'source')
                  action(
                    context.words.studyUsePassages,
                    Icons.menu_book,
                    source,
                    tv: tv,
                  ),
              ],
              action(
                context.words.commonDone,
                Icons.check,
                widget.onClose,
                tv: tv,
              ),
            ],
          ),
        ],
      );
    }
    if (page == null || page.preparing) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const LinearProgressIndicator(),
          gap(16),
          Semantics(
            liveRegion: true,
            child: text(
              returning != null
                  ? context.words.clientReopeningYourReview
                  : switch (request['mode']) {
                      'quiz' => 'Preparing your questions…',
                      'recap' => 'Looking at what you’ve read…',
                      _ => 'Reading your passage…',
                    },
              size,
              color: muted,
            ),
          ),
          if (page != null && page.sources.isNotEmpty) ...[
            gap(12),
            text(
              page.sources.last['quote'] as String,
              tv ? 28 : 19,
              book: true,
              phone: PhoneText.body,
            ),
            if (plan?.model != null)
              text('${plan!.recipient} · ${plan!.model}', size, color: muted),
          ],
          if (active != null)
            action(
              context.words.studyStop,
              Icons.stop,
              returning != null || request['choice'] == 'source'
                  ? widget.onClose
                  : stop,
              tv: tv,
            ),
        ],
      );
    }
    if (page.mode == 'resume') {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            context.words.clientContinueYourQuiz,
            tv ? 35 : 24,
            label: true,
            phone: PhoneText.heading,
          ),
          gap(12),
          StudyMeter(page.results.length, page.questions.length),
          gap(18),
          Wrap(
            spacing: 12,
            runSpacing: 10,
            children: [
              action(
                context.words.studyContinue,
                Icons.play_arrow,
                () => change(studyIntent('Resume my quiz.')!),
                tv: tv,
                primary: true,
              ),
              action(
                context.words.studyNewQuiz,
                Icons.refresh,
                () => change({...request, 'restart': true}),
                tv: tv,
              ),
            ],
          ),
        ],
      );
    }
    if (!checkedStudy(page)) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            context.words.studyFallbackTitle,
            tv ? 34 : 23,
            label: true,
            phone: PhoneText.lead,
          ),
          gap(12),
          text(
            context.words.clientThisAnswerDidnTPassWordPerchS,
            size,
            color: muted,
          ),
          for (final s in page.sources) ...[
            gap(18),
            text(s['quote'] as String, size, book: true),
            action(
              context.words.studyReadPassage,
              Icons.menu_book,
              () => read(s),
              tv: tv,
            ),
          ],
          action(context.words.commonDone, Icons.check, finish, tv: tv),
        ],
      );
    }
    if (page.mode == 'quiz') {
      final round = {...request};
      if (round.remove('resumeOnly') == true) round.remove('choice');
      return StudyQuiz(
        study,
        round,
        page,
        key: ObjectKey(page),
        change: change,
        reset: reset,
        place: place,
        read: read,
        done: finish,
      );
    }
    return StudyStory(
      study,
      widget.session,
      widget.title,
      page,
      request,
      plan,
      key: ObjectKey(page),
      place: place,
      kept: kept,
      change: change,
      read: read,
      move: (index) {
        place.cursor = index;
        reset();
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final spread = d.sidePanels && widget.note == null;
    final body = StudyMotion(content(d.couch));
    return LayoutBuilder(
      builder: (context, bounds) {
        final margin = d.couch ? 32.0 : 16.0;
        if (d.couch && widget.note == null && bounds.hasBoundedHeight) {
          final quiz = request['mode'] == 'quiz';
          final top = quiz
              ? (bounds.maxHeight * .13).clamp(32.0, 116.0)
              : margin;
          return SingleChildScrollView(
            controller: scroll,
            padding: EdgeInsets.fromLTRB(margin, top, margin, margin),
            child: Center(
              child: ConstrainedBox(
                constraints: BoxConstraints(
                  maxWidth: 1480,
                  minHeight: quiz
                      ? 0
                      : (bounds.maxHeight - margin * 2).clamp(
                          0.0,
                          double.infinity,
                        ),
                ),
                child: Center(child: body),
              ),
            ),
          );
        }
        final inset = spread && bounds.hasBoundedHeight
            ? ((bounds.maxHeight - 500) / 2).clamp(16.0, 148.0)
            : margin;
        return SingleChildScrollView(
          controller: scroll,
          padding:
              EdgeInsets.fromLTRB(
                margin,
                inset,
                margin,
                margin + PhoneChrome.clearanceOf(context),
              ) +
              HeadingRoom.inset(context),
          child: Align(
            alignment: Alignment.topCenter,
            child: SizedBox(
              width: spread ? 1024 : double.infinity,
              child: body,
            ),
          ),
        );
      },
    );
  }
}
