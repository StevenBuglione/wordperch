import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/study.dart';
import '../../domain/reader_citation.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../intelligence/missing_account.dart';
import '../intelligence/model_words.dart';
import '../intelligence/problem_words.dart';
import '../library_session.dart';
import '../phone_chrome.dart';
import '../reading_page.dart';
import '../settings/heading.dart';
import 'layout.dart';
import 'note_answer.dart';
import 'place.dart';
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
  String Function()? error;
  bool accountMissing = false;
  bool opening = false;
  bool originalNote = false;
  StudyPlace place = StudyPlace();
  StudyPlan? returning;
  bool canRestore = false;
  final kept = <(String, int, String)>{};
  @override
  void initState() {
    super.initState();
    if (request['mode'] == 'recap' &&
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
  }) async {
    unawaited(active?.cancel());
    final run = study.start();
    setState(() {
      originalNote = false;
      request = next;
      place = position ?? StudyPlace();
      returning = restore;
      canRestore = false;
      error = null;
      accountMissing = false;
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
          : await study.restore(restore);
      if (!current()) return;
      setState(() {
        result = answer;
        plan = restore ?? run.plan;
      });
    } on Object catch (e) {
      if (!current()) return;
      if (run.unserved &&
          widget.onUnserved != null &&
          restore == null &&
          next == widget.initial &&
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
        accountMissing =
            restore == null &&
            next['choice'] == null &&
            e is ApiFailure &&
            e.code == 'intelligence_account_required';
        error = () => canRestore
            ? shownWords.studyUnavailableOutage
            : restore != null
            ? shownWords.studyUnavailableExpired
            : switch (e is ApiFailure ? e.code : '') {
                'permission_denied' => aiTurnedOff,
                'intelligence_confirmation_required' =>
                  shownWords.studyErrorConfirmation,
                'intelligence_conflict' => shownWords.studyErrorConflict,
                'study_unchecked' => shownWords.studyErrorUnproven,
                'provider_grant_required' => shownWords.studyErrorSettings,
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
      error = () => aiProblem('ai_task_stopped')!;
    });
  }

  void finish() => unawaited(change(widget.initial));

  Future<void> read(Json source) async {
    if (opening) return;
    opening = true;
    final current = active;
    final ids = plan?.forReturn();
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
        await change(input, restore: ids, position: saved);
      }
      opening = false;
    }
  }

  String _message(StudyPage page) => switch (page) {
    StudyPage(code: 'study_person_unmet', :final person?) =>
      context.words.studyPersonUnmet(person),
    _ => told(context.words, page.code, page.message!),
  };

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
          if (accountMissing)
            PickedAccount(
              widget.session,
              request['mode'] as String,
              changed: () => change(request),
              otherwise: text(error!(), size),
              size: size,
            )
          else
            Semantics(
              liveRegion: true,
              child: text(error?.call() ?? _message(page!), size),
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
                  () => change(request, restore: returning, position: place),
                  tv: tv,
                ),
              if (returning == null && failed) ...[
                if (!accountMissing)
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
                      'recap' => context.words.studyRecapLooking,
                      _ => context.words.studyReadingPassage,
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
              text(
                '${plan!.recipient} · ${modelTitle(context.words, plan!.model!)}',
                size,
                color: muted,
              ),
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
          return SingleChildScrollView(
            controller: scroll,
            padding: EdgeInsets.all(margin),
            child: Center(
              child: ConstrainedBox(
                constraints: BoxConstraints(
                  maxWidth: 1480,
                  minHeight: (bounds.maxHeight - margin * 2).clamp(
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
